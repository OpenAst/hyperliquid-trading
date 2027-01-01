use std::collections::{HashMap, VecDeque};

use crate::engine::market_data::candles::{Candle, Timeframe};

const CANDLES_REQUIRED: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FvgDirection {
    Bullish,
    Bearish,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FairValueGap {
    pub symbol: String,
    pub timeframe: Timeframe,
    pub direction: FvgDirection,
    pub lower_price: u64,
    pub upper_price: u64,
    pub formed_at: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryModel {
    TwentyFivePercent,
    FiftyPercent,
    SeventyPercent,
}

impl EntryModel {
    pub fn basis_points(&self) -> u32 {
        match self {
            Self::TwentyFivePercent => 2_500,
            Self::FiftyPercent => 5_000,
            Self::SeventyPercent => 7_000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryCandidate {
    pub model: EntryModel,
    pub entry_price: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MitigationLevel {
    TwentyFivePercent,
    FiftyPercent,
    SeventyPercent,
    FullyMitigated,
}

impl MitigationLevel {
    pub fn basis_points(&self) -> u32 {
        match self {
            Self::TwentyFivePercent => 2_500,
            Self::FiftyPercent => 5_000,
            Self::SeventyPercent => 7_000,
            Self::FullyMitigated => 10_000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FvgMitigationEvent {
    pub fvg: FairValueGap,
    pub level: MitigationLevel,
}

#[derive(Debug, Clone)]
pub struct TrackedFvg {
    pub gap: FairValueGap,
    pub max_mitigation_bps: u32,
}

#[derive(Debug, Default)]
pub struct FvgTracker {
    active: HashMap<(String, Timeframe), VecDeque<TrackedFvg>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FvgError {
    OutOfOrderCandle,
    NonConsecutiveCandle,
}

#[derive(Debug, Default)]
pub struct FvgDetector {
    candles: HashMap<(String, Timeframe), VecDeque<Candle>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FvgEntryTrigger {
    pub fvg: FairValueGap,
    pub model: EntryModel,
    pub entry_price: u64,
}

impl FairValueGap {
    pub fn calculate_entry_price(&self, model: EntryModel) -> Option<u64> {
        let width = self.upper_price.checked_sub(self.lower_price)?;

        if width == 0 {
            return None;
        }

        let penetration = (u128::from(width) * u128::from(model.basis_points()) + 5_000) / 10_000;

        let penetration = u64::try_from(penetration).ok()?;

        match self.direction {
            FvgDirection::Bullish => self.upper_price.checked_sub(penetration),
            FvgDirection::Bearish => self.lower_price.checked_add(penetration),
        }
    }

    pub fn entry_candidates(&self) -> Vec<EntryCandidate> {
        [
            EntryModel::TwentyFivePercent,
            EntryModel::FiftyPercent,
            EntryModel::SeventyPercent,
        ]
        .into_iter()
        .filter_map(|model| {
            self.calculate_entry_price(model)
                .map(|entry_price| EntryCandidate { model, entry_price })
        })
        .collect()
    }
}

impl FvgDetector {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn process_candle(&mut self, candle: Candle) -> Result<Option<FairValueGap>, FvgError> {
        let key = (candle.symbol.clone(), candle.timeframe);

        let history = self.candles.entry(key).or_default();

        if let Some(previous) = history.back() {
            if candle.start_time <= previous.start_time {
                return Err(FvgError::OutOfOrderCandle);
            }

            let expected_start = previous
                .start_time
                .checked_add(candle.timeframe.duration_ms())
                .ok_or(FvgError::NonConsecutiveCandle)?;

            if candle.start_time != expected_start {
                history.clear();
                history.push_back(candle);
                return Err(FvgError::NonConsecutiveCandle);
            }
        }

        history.push_back(candle);

        if history.len() < CANDLES_REQUIRED {
            return Ok(None);
        }

        let first = &history[0];
        let third = &history[2];

        let gap = if third.low > first.high {
            Some(FairValueGap {
                symbol: third.symbol.clone(),
                timeframe: third.timeframe,
                direction: FvgDirection::Bullish,
                lower_price: first.high,
                upper_price: third.low,
                formed_at: third.start_time,
            })
        } else if third.high < first.low {
            Some(FairValueGap {
                symbol: third.symbol.clone(),
                timeframe: third.timeframe,
                direction: FvgDirection::Bearish,
                lower_price: third.high,
                upper_price: first.low,
                formed_at: third.start_time,
            })
        } else {
            None
        };

        history.pop_front();

        Ok(gap)
    }
}

impl FvgTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, gap: FairValueGap) {
        let key = (gap.symbol.clone(), gap.timeframe);

        self.active.entry(key).or_default().push_back(TrackedFvg {
            gap,
            max_mitigation_bps: 0,
        });
    }

    pub fn process_candle(&mut self, candle: &Candle) -> Vec<FvgMitigationEvent> {
        let key = (candle.symbol.clone(), candle.timeframe);

        let Some(gaps) = self.active.get_mut(&key) else {
            return Vec::new();
        };

        let mut events = Vec::new();

        for tracked in gaps.iter_mut() {
            // A gap cannot be mitigated by the candle that formed it.
            if candle.start_time <= tracked.gap.formed_at {
                continue;
            }

            let width = tracked.gap.upper_price - tracked.gap.lower_price;

            if width == 0 {
                continue;
            }

            let penetration = match tracked.gap.direction {
                FvgDirection::Bullish => tracked.gap.upper_price.saturating_sub(candle.low),
                FvgDirection::Bearish => candle.high.saturating_sub(tracked.gap.lower_price),
            };

            let penetration = penetration.min(width);

            let mitigation_bps = (u128::from(penetration) * 10_000) / u128::from(width);

            let mitigation_bps = mitigation_bps as u32;

            let previous = tracked.max_mitigation_bps;

            if mitigation_bps <= previous {
                continue;
            }

            tracked.max_mitigation_bps = mitigation_bps;

            for level in [
                MitigationLevel::TwentyFivePercent,
                MitigationLevel::FiftyPercent,
                MitigationLevel::SeventyPercent,
                MitigationLevel::FullyMitigated,
            ] {
                let threshold = level.basis_points();

                if previous < threshold && mitigation_bps >= threshold {
                    events.push(FvgMitigationEvent {
                        fvg: tracked.gap.clone(),
                        level,
                    });
                }
            }
        }

        events
    }

    pub fn active_count(&self, symbol: &str, timeframe: Timeframe) -> usize {
        self.active
            .get(&(symbol.to_string(), timeframe))
            .map_or(0, |gaps| gaps.len())
    }
}

impl FvgMitigationEvent {
    pub fn entry_trigger(&self) -> Option<FvgEntryTrigger> {
        let model = match self.level {
            MitigationLevel::TwentyFivePercent => EntryModel::TwentyFivePercent,
            MitigationLevel::FiftyPercent => EntryModel::FiftyPercent,
            MitigationLevel::SeventyPercent => EntryModel::SeventyPercent,
            MitigationLevel::FullyMitigated => return None,
        };

        let entry_price = self.fvg.calculate_entry_price(model)?;

        Some(FvgEntryTrigger {
            fvg: self.fvg.clone(),
            model,
            entry_price,
        })
    }
}
