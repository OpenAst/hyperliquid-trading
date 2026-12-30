use std::time::Instant;

use super::signals::TradingSignal;
use crate::engine::market_data::manager::MarketState;

pub trait Strategy: Send + Sync {
    fn name(&self) -> &str;

    fn evaluate(&mut self, market_state: &MarketState, now: Instant) -> Option<TradingSignal>;
}
