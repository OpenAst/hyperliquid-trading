use std::collections::VecDeque;

use crate::engine::market_data::candles::{Candle, Timeframe};

use super::swings::{SwingPoint, SwingType};

const MAX_LIQUIDITY_LEVELS: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiquiditySide {
    BuySide,
    SellSide,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiquidityLevel {
    pub symbol: String,
    pub timeframe: Timeframe,
    pub side: LiquiditySide,
    pub price: u64,
    pub formed_at: u64,
    pub confirmed_at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiquiditySweep {
    pub symbol: String,
    pub timeframe: Timeframe,
    pub side: LiquiditySide,
    pub level_price: u64,
    pub sweep_price: u64,
    pub candle_time: u64,
}

#[derive(Debug, Default)]
pub struct LiquidityTracker {
    active_levels: VecDeque<LiquidityLevel>,
    detected_sweeps: VecDeque<LiquiditySweep>,
}

impl LiquidityTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_swing(&mut self, swing: SwingPoint) {
        let side = match swing.swing_type {
            SwingType::High => LiquiditySide::BuySide,
            SwingType::Low => LiquiditySide::SellSide,
        };

        if self.active_levels.len() == MAX_LIQUIDITY_LEVELS {
            self.active_levels.pop_front();
        }

        self.active_levels.push_back(LiquidityLevel {
            symbol: swing.symbol,
            timeframe: swing.timeframe,
            side,
            price: swing.price,
            formed_at: swing.candle_time,
            confirmed_at: swing.confirmed_at,
        });
    }

    pub fn process_candle(&mut self, candle: &Candle) -> Vec<LiquiditySweep> {
        let mut sweeps = Vec::new();

        self.active_levels.retain(|level| {
            if level.symbol != candle.symbol
                || level.timeframe != candle.timeframe
                || candle.start_time < level.confirmed_at
            {
                return true;
            }

            let sweep = match level.side {
                LiquiditySide::BuySide
                    if candle.high > level.price && candle.close < level.price =>
                {
                    Some(LiquiditySweep {
                        symbol: candle.symbol.clone(),
                        timeframe: candle.timeframe,
                        side: level.side,
                        level_price: level.price,
                        sweep_price: candle.high,
                        candle_time: candle.start_time,
                    })
                }

                LiquiditySide::SellSide
                    if candle.low < level.price && candle.close > level.price =>
                {
                    Some(LiquiditySweep {
                        symbol: candle.symbol.clone(),
                        timeframe: candle.timeframe,
                        side: level.side,
                        level_price: level.price,
                        sweep_price: candle.low,
                        candle_time: candle.start_time,
                    })
                }

                _ => None,
            };

            if let Some(sweep) = sweep {
                sweeps.push(sweep);
                false
            } else {
                true
            }
        });

        for sweep in &sweeps {
            if self.detected_sweeps.len() == MAX_LIQUIDITY_LEVELS {
                self.detected_sweeps.pop_front();
            }

            self.detected_sweeps.push_back(sweep.clone());
        }

        sweeps
    }

    pub fn active_levels(&self) -> &VecDeque<LiquidityLevel> {
        &self.active_levels
    }

    pub fn detected_sweeps(&self) -> &VecDeque<LiquiditySweep> {
        &self.detected_sweeps
    }
}
