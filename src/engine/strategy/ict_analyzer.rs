use std::collections::VecDeque;

use crate::engine::market_data::candles::Candle;
use crate::engine::market_data::candles::Timeframe;

use super::fvg::{
    EntryModel, FairValueGap, FvgDetector, FvgDirection, FvgError, FvgMitigationEvent, FvgTracker,
};
use super::liquidity::{LiquiditySide, LiquiditySweep, LiquidityTracker};
use super::mss::{MarketStructureShift, MssDetector, MssDirection};
use super::swing_manager::SwingDetectorManager;
use super::swings::{SwingError, SwingType};

const MAX_FVG_WAIT_CANDLES: usize = 20;
const MAX_COMPLETED_SETUPS: usize = 500;
const MAX_RECORDED_MSS: usize = 500;
const MAX_RECORDED_MITIGATION_EVENTS: usize = 500;
const MAX_ENTRY_CANDIDATES: usize = 500;
const MAX_ENTRY_CONFIRMATION_WAIT_CANDLES: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IctSetup {
    pub symbol: String,
    pub timeframe: crate::engine::market_data::candles::Timeframe,
    pub direction: MssDirection,
    pub mss: MarketStructureShift,
    pub fvg: FairValueGap,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryCandidate {
    pub symbol: String,
    pub direction: MssDirection,
    pub setup_timeframe: Timeframe,
    pub confirmation_timeframe: Timeframe,
    pub entry_model: EntryModel,
    pub entry_price: u64,
    pub mitigation_time: u64,
    pub confirmation_time: u64,
}

#[derive(Debug)]
pub enum IctAnalyzerError {
    Swing(SwingError),
    Fvg(FvgError),
}

#[derive(Debug)]
struct PendingSetup {
    mss: MarketStructureShift,
    confirmation_candle_start: u64,
    candles_waited: usize,
}
#[derive(Debug, Clone)]
struct PendingEntryConfirmation {
    setup: IctSetup,
    entry_candidates: Vec<super::fvg::EntryCandidate>,
    mitigation_time: u64,
    confirmation_timeframe: Timeframe,
    candles_waited: usize,
}

#[derive(Debug, Default)]
pub struct IctAnalyzer {
    swing_manager: SwingDetectorManager,
    liquidity_tracker: LiquidityTracker,
    mss_detector: MssDetector,
    fvg_detector: FvgDetector,
    pending_setups: VecDeque<PendingSetup>,
    detected_mss: VecDeque<MarketStructureShift>,
    completed_setups: VecDeque<IctSetup>,
    fvg_tracker: FvgTracker,
    mitigation_events: VecDeque<FvgMitigationEvent>,
    entry_confirmation_mss_detector: MssDetector,
    pending_entry_confirmations: VecDeque<PendingEntryConfirmation>,
    pending_fvg_entry_setups: VecDeque<IctSetup>,
    entry_candidates: VecDeque<EntryCandidate>,
    expired_entry_confirmations: usize,
}

fn confirmation_timeframe(setup_timeframe: Timeframe) -> Option<Timeframe> {
    match setup_timeframe {
        Timeframe::FiveMinutes => Some(Timeframe::OneMinute),
        Timeframe::FifteenMinutes => Some(Timeframe::FiveMinutes),
        Timeframe::OneHour => Some(Timeframe::FifteenMinutes),
        _ => None,
    }
}

impl From<SwingError> for IctAnalyzerError {
    fn from(error: SwingError) -> Self {
        Self::Swing(error)
    }
}

impl From<FvgError> for IctAnalyzerError {
    fn from(error: FvgError) -> Self {
        Self::Fvg(error)
    }
}

impl IctAnalyzer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn process_candle(
        &mut self,
        candle: Candle,
    ) -> Result<Vec<LiquiditySweep>, IctAnalyzerError> {
        self.mss_detector.process_candle(&candle);

        // Capture newly confirmed MSS events for FVG matching.
        let confirmed_mss = self.mss_detector.take_confirmed();

        for mss in confirmed_mss {
            let confirmation_candle_start = mss
                .confirmation_time
                .checked_sub(candle.timeframe.duration_ms())
                .unwrap_or(mss.confirmation_time);

            if self.detected_mss.len() == MAX_RECORDED_MSS {
                self.detected_mss.pop_front();
            }

            self.detected_mss.push_back(mss.clone());

            self.pending_setups.push_back(PendingSetup {
                mss,
                confirmation_candle_start,
                candles_waited: 0,
            });
        }

        // Process lower-timeframe entry confirmations.
        self.entry_confirmation_mss_detector.process_candle(&candle);

        let confirmed_entries = self.entry_confirmation_mss_detector.take_confirmed();

        for mss in confirmed_entries {
            let matching_index = self.pending_entry_confirmations.iter().position(|pending| {
                pending.setup.symbol == mss.symbol
                    && pending.confirmation_timeframe == mss.timeframe
                    && pending.setup.direction == mss.direction
                    && mss.sweep_time >= pending.mitigation_time
            });

            if let Some(index) = matching_index {
                let pending = self
                    .pending_entry_confirmations
                    .remove(index)
                    .expect("matching pending entry must exist");

                for entry in pending.entry_candidates {
                    if self.entry_candidates.len() == MAX_ENTRY_CANDIDATES {
                        self.entry_candidates.pop_front();
                    }

                    self.entry_candidates.push_back(EntryCandidate {
                        symbol: pending.setup.symbol.clone(),
                        direction: pending.setup.direction,
                        setup_timeframe: pending.setup.timeframe,
                        confirmation_timeframe: pending.confirmation_timeframe,
                        entry_model: entry.model,
                        entry_price: entry.entry_price,
                        mitigation_time: pending.mitigation_time,
                        confirmation_time: mss.confirmation_time,
                    });
                }
            }
        }

        self.advance_pending_entry_confirmations(&candle);

        // Update previously detected FVGs before detecting new ones.
        let mitigation_events = self.fvg_tracker.process_candle(&candle);

        for event in mitigation_events {
            if self.mitigation_events.len() == MAX_RECORDED_MITIGATION_EVENTS {
                self.mitigation_events.pop_front();
            }

            self.mitigation_events.push_back(event.clone());

            // Ignore fully mitigated events.
            if event.entry_trigger().is_none() {
                continue;
            }

            let Some(setup) = self
                .pending_fvg_entry_setups
                .iter()
                .find(|setup| setup.fvg == event.fvg)
                .cloned()
            else {
                continue;
            };

            let Some(confirmation_timeframe) = confirmation_timeframe(setup.timeframe) else {
                continue;
            };

            // Only create one pending confirmation per FVG.
            let already_pending = self
                .pending_entry_confirmations
                .iter()
                .any(|pending| pending.setup.fvg == setup.fvg);

            if already_pending {
                continue;
            }

            let entry_candidates = setup.fvg.entry_candidates();

            self.pending_entry_confirmations
                .push_back(PendingEntryConfirmation {
                    setup,
                    entry_candidates,
                    mitigation_time: candle.end_time,
                    confirmation_timeframe,
                    candles_waited: 0,
                });
        }
        self.advance_pending_setups(&candle);

        // Detect new FVGs and match them with pending MSS setups.
        let detected_fvgs = self.fvg_detector.process_candle(candle.clone())?;

        if let Some(fvg) = detected_fvgs {
            self.fvg_tracker.register(fvg.clone());
            self.match_fvg_to_mss(fvg);
        }
        // Process liquidity sweeps.
        let sweeps = self.liquidity_tracker.process_candle(&candle);

        for sweep in &sweeps {
            let target_type = match sweep.side {
                LiquiditySide::SellSide => SwingType::High,
                LiquiditySide::BuySide => SwingType::Low,
            };

            let structure = self
                .swing_manager
                .recent_swings(&sweep.symbol, sweep.timeframe)
                .and_then(|swings| {
                    swings
                        .iter()
                        .filter(|swing| {
                            swing.swing_type == target_type
                                && swing.confirmed_at <= sweep.candle_time
                        })
                        .max_by_key(|swing| swing.confirmed_at)
                });

            if let Some(structure) = structure {
                self.mss_detector
                    .register_sweep(sweep.clone(), structure.price);

                let has_matching_entry = self.pending_entry_confirmations.iter().any(|pending| {
                    pending.setup.symbol == sweep.symbol
                        && pending.confirmation_timeframe == sweep.timeframe
                        && sweep.candle_time >= pending.mitigation_time
                        && matches!(
                            (pending.setup.direction, sweep.side),
                            (MssDirection::Bullish, LiquiditySide::SellSide)
                                | (MssDirection::Bearish, LiquiditySide::BuySide)
                        )
                });

                if has_matching_entry {
                    self.entry_confirmation_mss_detector
                        .register_sweep(sweep.clone(), structure.price);
                }
            }
        }

        // Register newly confirmed swings after processing existing liquidity.
        let swings = self.swing_manager.process_candle(candle)?;

        for swing in swings {
            self.liquidity_tracker.add_swing(swing);
        }

        Ok(sweeps)
    }

    fn match_fvg_to_mss(&mut self, fvg: FairValueGap) {
        let matching_index = self
            .pending_setups
            .iter()
            .enumerate()
            .filter(|(_, pending)| {
                let direction_matches = match pending.mss.direction {
                    MssDirection::Bullish => fvg.direction == FvgDirection::Bullish,
                    MssDirection::Bearish => fvg.direction == FvgDirection::Bearish,
                };

                let same_market =
                    pending.mss.symbol == fvg.symbol && pending.mss.timeframe == fvg.timeframe;

                let formed_after_confirmation = fvg.formed_at >= pending.confirmation_candle_start;

                same_market && direction_matches && formed_after_confirmation
            })
            .max_by_key(|(_, pending)| pending.mss.confirmation_time)
            .map(|(index, _)| index);

        if let Some(index) = matching_index {
            let pending = self
                .pending_setups
                .remove(index)
                .expect("matching index must exist");

            if self.completed_setups.len() == MAX_COMPLETED_SETUPS {
                self.completed_setups.pop_front();
            }

            let setup = IctSetup {
                symbol: fvg.symbol.clone(),
                timeframe: fvg.timeframe,
                direction: pending.mss.direction,
                mss: pending.mss,
                fvg,
            };

            if self.completed_setups.len() == MAX_COMPLETED_SETUPS {
                self.completed_setups.pop_front();
            }

            self.completed_setups.push_back(setup.clone());

            if self.pending_fvg_entry_setups.len() == MAX_COMPLETED_SETUPS {
                self.pending_fvg_entry_setups.pop_front();
            }

            self.pending_fvg_entry_setups.push_back(setup);
        }
    }

    fn advance_pending_setups(&mut self, candle: &Candle) {
        let mut remaining = VecDeque::new();

        while let Some(mut pending) = self.pending_setups.pop_front() {
            let same_market =
                pending.mss.symbol == candle.symbol && pending.mss.timeframe == candle.timeframe;

            let after_confirmation = candle.start_time > pending.confirmation_candle_start;

            if same_market && after_confirmation {
                pending.candles_waited += 1;
            }

            if pending.candles_waited < MAX_FVG_WAIT_CANDLES {
                remaining.push_back(pending);
            }
        }

        self.pending_setups = remaining;
    }

    fn advance_pending_entry_confirmations(&mut self, candle: &Candle) {
        let mut remaining = VecDeque::new();

        while let Some(mut pending) = self.pending_entry_confirmations.pop_front() {
            let same_market = pending.setup.symbol == candle.symbol
                && pending.confirmation_timeframe == candle.timeframe;

            let after_mitigation = candle.start_time >= pending.mitigation_time;

            if same_market && after_mitigation {
                pending.candles_waited += 1;
            }

            if pending.candles_waited >= MAX_ENTRY_CONFIRMATION_WAIT_CANDLES {
                self.expired_entry_confirmations += 1;
            } else {
                remaining.push_back(pending);
            }
        }

        self.pending_entry_confirmations = remaining;
    }

    pub fn swing_manager(&self) -> &SwingDetectorManager {
        &self.swing_manager
    }

    pub fn liquidity_tracker(&self) -> &LiquidityTracker {
        &self.liquidity_tracker
    }

    pub fn mss_detector(&self) -> &MssDetector {
        &self.mss_detector
    }

    pub fn take_mss_events(&mut self) -> Vec<MarketStructureShift> {
        self.detected_mss.drain(..).collect()
    }

    pub fn take_setups(&mut self) -> Vec<IctSetup> {
        self.completed_setups.drain(..).collect()
    }

    pub fn pending_setup_count(&self) -> usize {
        self.pending_setups.len()
    }

    pub fn pending_entry_confirmation_count(&self) -> usize {
        self.pending_entry_confirmations.len()
    }

    pub fn take_fvg_mitigation_events(&mut self) -> Vec<FvgMitigationEvent> {
        self.mitigation_events.drain(..).collect()
    }

    pub fn take_entry_candidates(&mut self) -> Vec<EntryCandidate> {
        self.entry_candidates.drain(..).collect()
    }

    pub fn expired_entry_confirmation_count(&self) -> usize {
        self.expired_entry_confirmations
    }
    #[cfg(test)]
    pub(crate) fn add_pending_setup_for_test(
        &mut self,
        mss: MarketStructureShift,
        confirmation_candle_start: u64,
    ) {
        self.pending_setups.push_back(PendingSetup {
            mss,
            confirmation_candle_start,
            candles_waited: 0,
        });
    }

    #[cfg(test)]
    pub(crate) fn advance_pending_setups_for_test(&mut self, candle: &Candle) {
        self.advance_pending_setups(candle);
    }

    #[cfg(test)]
    pub(crate) fn match_fvg_to_mss_for_test(&mut self, fvg: FairValueGap) {
        self.match_fvg_to_mss(fvg);
    }

    #[cfg(test)]
    pub(crate) fn pending_confirmation_times_for_test(&self) -> Vec<u64> {
        self.pending_setups
            .iter()
            .map(|pending| pending.mss.confirmation_time)
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn add_pending_entry_confirmation_for_test(
        &mut self,
        setup: IctSetup,
        mitigation_time: u64,
        confirmation_timeframe: Timeframe,
    ) {
        let entry_candidates = setup.fvg.entry_candidates();

        self.pending_entry_confirmations
            .push_back(PendingEntryConfirmation {
                setup,
                entry_candidates,
                mitigation_time,
                confirmation_timeframe,
                candles_waited: 0,
            });
    }

    #[cfg(test)]
    pub(crate) fn register_entry_confirmation_sweep_for_test(
        &mut self,
        sweep: LiquiditySweep,
        structure_price: u64,
    ) {
        self.entry_confirmation_mss_detector
            .register_sweep(sweep, structure_price);
    }

    #[cfg(test)]
    pub(crate) fn add_pending_fvg_setup_for_test(&mut self, setup: IctSetup) {
        self.fvg_tracker.register(setup.fvg.clone());
        self.pending_fvg_entry_setups.push_back(setup);
    }
}
