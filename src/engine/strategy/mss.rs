use std::collections::VecDeque;

use crate::engine::market_data::candles::{Candle, Timeframe};

use super::liquidity::{LiquiditySide, LiquiditySweep};

const DEFAULT_MSS_EXPIRY: usize = 20;
const MAX_CONFIRMED_MSS: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MssDirection {
    Bullish,
    Bearish,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarketStructureShift {
    pub symbol: String,
    pub timeframe: Timeframe,
    pub direction: MssDirection,
    pub sweep_time: u64,
    pub sweep_level: u64,
    pub broken_structure_price: u64,
    pub confirmation_time: u64,
}

#[derive(Debug, Clone)]
struct PendingMss {
    sweep: LiquiditySweep,
    direction: MssDirection,
    structure_price: u64,
    candles_waited: usize,
}

#[derive(Debug)]
pub struct MssDetector {
    pending: VecDeque<PendingMss>,
    confirmed: VecDeque<MarketStructureShift>,
    max_wait_candles: usize,
    expired_count: usize,
}

impl Default for MssDetector {
    fn default() -> Self {
        Self {
            pending: VecDeque::new(),
            confirmed: VecDeque::new(),
            max_wait_candles: DEFAULT_MSS_EXPIRY,
            expired_count: 0,
        }
    }
}

impl MssDetector {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_max_wait_candles(max_wait_candles: usize) -> Self {
        Self {
            max_wait_candles: max_wait_candles.max(1),
            ..Self::default()
        }
    }

    pub fn register_sweep(&mut self, sweep: LiquiditySweep, structure_price: u64) {
        self.pending.push_back(PendingMss {
            direction: match sweep.side {
                LiquiditySide::SellSide => MssDirection::Bullish,
                LiquiditySide::BuySide => MssDirection::Bearish,
            },
            sweep,
            structure_price,
            candles_waited: 0,
        });
    }

    pub fn process_candle(&mut self, candle: &Candle) {
        let mut remaining = VecDeque::new();

        while let Some(mut pending) = self.pending.pop_front() {
            if candle.symbol != pending.sweep.symbol
                || candle.timeframe != pending.sweep.timeframe
                || candle.start_time <= pending.sweep.candle_time
            {
                remaining.push_back(pending);
                continue;
            }

            pending.candles_waited += 1;

            let structure_broken = match pending.direction {
                MssDirection::Bullish => candle.close > pending.structure_price,
                MssDirection::Bearish => candle.close < pending.structure_price,
            };

            if structure_broken {
                if self.confirmed.len() == MAX_CONFIRMED_MSS {
                    self.confirmed.pop_front();
                }

                self.confirmed.push_back(MarketStructureShift {
                    symbol: candle.symbol.clone(),
                    timeframe: candle.timeframe,
                    direction: pending.direction,
                    sweep_time: pending.sweep.candle_time,
                    sweep_level: pending.sweep.level_price,
                    broken_structure_price: pending.structure_price,
                    confirmation_time: candle.end_time,
                });
            } else if pending.candles_waited >= self.max_wait_candles {
                self.expired_count += 1;
            } else {
                remaining.push_back(pending);
            }
        }

        self.pending = remaining;
    }

    pub fn confirmed(&self) -> &VecDeque<MarketStructureShift> {
        &self.confirmed
    }

    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    pub fn expired_count(&self) -> usize {
        self.expired_count
    }

    pub fn take_confirmed(&mut self) -> Vec<MarketStructureShift> {
        self.confirmed.drain(..).collect()
    }
}
