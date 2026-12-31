use crate::engine::market_data::candles::Candle;

use super::liquidity::{LiquiditySide, LiquiditySweep, LiquidityTracker};
use super::mss::{MarketStructureShift, MssDetector};
use super::swing_manager::SwingDetectorManager;
use super::swings::{SwingError, SwingType};

#[derive(Debug, Default)]
pub struct IctAnalyzer {
    swing_manager: SwingDetectorManager,
    liquidity_tracker: LiquidityTracker,
    mss_detector: MssDetector,
}

impl IctAnalyzer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn process_candle(&mut self, candle: Candle) -> Result<Vec<LiquiditySweep>, SwingError> {
        // Process previously registered MSS setups.
        self.mss_detector.process_candle(&candle);

        // Check existing liquidity levels for sweeps.
        let sweeps = self.liquidity_tracker.process_candle(&candle);

        // For each sweep, capture the opposite swing structure
        // that was already confirmed before this candle.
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
            }
        }

        // Detect newly confirmed swing points.
        let swings = self.swing_manager.process_candle(candle)?;

        // Register newly confirmed swings as liquidity levels.
        for swing in swings {
            self.liquidity_tracker.add_swing(swing);
        }

        Ok(sweeps)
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
        self.mss_detector.take_confirmed()
    }
}
