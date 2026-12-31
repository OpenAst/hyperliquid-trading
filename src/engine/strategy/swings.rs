use std::collections::VecDeque;

use crate::engine::market_data::candles::{Candle, Timeframe};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwingType {
    High,
    Low,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwingPoint {
    pub symbol: String,
    pub timeframe: Timeframe,
    pub swing_type: SwingType,
    pub price: u64,
    pub candle_time: u64,
    pub confirmed_at: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum SwingError {
    DifferentSymbol,
    DifferentTimeframe,
    OutOfOrderCandle,
}

#[derive(Debug)]
pub struct SwingDetector {
    history: VecDeque<Candle>,
    symbol: Option<String>,
    timeframe: Option<Timeframe>,
}

impl SwingDetector {
    pub fn new() -> Self {
        Self {
            history: VecDeque::with_capacity(3),
            symbol: None,
            timeframe: None,
        }
    }

    pub fn process_candle(&mut self, candle: Candle) -> Result<Vec<SwingPoint>, SwingError> {
        if let Some(symbol) = &self.symbol {
            if symbol != &candle.symbol {
                return Err(SwingError::DifferentSymbol);
            }
        }

        if let Some(timeframe) = self.timeframe {
            if timeframe != candle.timeframe {
                return Err(SwingError::DifferentTimeframe);
            }
        }

        if let Some(previous) = self.history.back() {
            if candle.start_time <= previous.start_time {
                return Err(SwingError::OutOfOrderCandle);
            }
        }

        self.symbol.get_or_insert_with(|| candle.symbol.clone());
        self.timeframe.get_or_insert(candle.timeframe);

        self.history.push_back(candle);

        if self.history.len() < 3 {
            return Ok(Vec::new());
        }

        let previous = &self.history[0];
        let middle = &self.history[1];
        let current = &self.history[2];

        let mut swings = Vec::new();

        if middle.high > previous.high && middle.high > current.high {
            swings.push(SwingPoint {
                symbol: middle.symbol.clone(),
                timeframe: middle.timeframe,
                swing_type: SwingType::High,
                price: middle.high,
                candle_time: middle.start_time,
                confirmed_at: current.end_time,
            });
        }

        if middle.low < previous.low && middle.low < current.low {
            swings.push(SwingPoint {
                symbol: middle.symbol.clone(),
                timeframe: middle.timeframe,
                swing_type: SwingType::Low,
                price: middle.low,
                candle_time: middle.start_time,
                confirmed_at: current.end_time,
            });
        }

        self.history.pop_front();

        Ok(swings)
    }
}
