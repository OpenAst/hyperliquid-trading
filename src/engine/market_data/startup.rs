use std::collections::{HashMap, HashSet};

use super::candles::{Candle, Timeframe};

pub type CandleIdentity = (String, Timeframe, u64);

pub fn candle_identity(candle: &Candle) -> CandleIdentity {
    (candle.symbol.clone(), candle.timeframe, candle.start_time)
}

#[derive(Debug, Default)]
pub struct StartupCandleBuffer {
    live_candles: Vec<Candle>,
}

impl StartupCandleBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, candle: Candle) {
        self.live_candles.push(candle);
    }

    pub fn len(&self) -> usize {
        self.live_candles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.live_candles.is_empty()
    }

    pub fn finish(self, historical_candles: Vec<Candle>) -> Vec<Candle> {
        let mut unique = HashMap::new();

        // Historical candles take precedence over live duplicates.
        for candle in historical_candles {
            unique.insert(candle_identity(&candle), candle);
        }

        for candle in self.live_candles {
            unique.entry(candle_identity(&candle)).or_insert(candle);
        }

        let mut candles: Vec<Candle> = unique.into_values().collect();

        candles.sort_by_key(|candle| {
            (
                candle.end_time,
                candle.timeframe.duration_ms(),
                candle.symbol.clone(),
                candle.start_time,
            )
        });

        candles
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum CandleOrderError {
    Duplicate,
    Late {
        candle_end_time: u64,
        last_end_time: u64,
    },
}

#[derive(Debug, Default)]
struct SymbolOrderState {
    last_end_time: Option<u64>,
    identities_at_last_end_time: HashSet<CandleIdentity>,
}

#[derive(Debug, Default)]
pub struct CandleOrderGuard {
    symbols: HashMap<String, SymbolOrderState>,
}

impl CandleOrderGuard {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn check_and_record(&mut self, candle: &Candle) -> Result<(), CandleOrderError> {
        let state = self.symbols.entry(candle.symbol.clone()).or_default();

        let identity = candle_identity(candle);

        match state.last_end_time {
            Some(last_end_time) if candle.end_time < last_end_time => {
                return Err(CandleOrderError::Late {
                    candle_end_time: candle.end_time,
                    last_end_time,
                });
            }

            Some(last_end_time) if candle.end_time == last_end_time => {
                if !state.identities_at_last_end_time.insert(identity) {
                    return Err(CandleOrderError::Duplicate);
                }
            }

            _ => {
                state.last_end_time = Some(candle.end_time);
                state.identities_at_last_end_time.clear();
                state.identities_at_last_end_time.insert(identity);
            }
        }

        Ok(())
    }
}
