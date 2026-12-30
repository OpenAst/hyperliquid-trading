use std::time::Instant;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignalDirection {
    Buy,
    Sell,
}

#[derive(Debug, Clone)]
pub struct TradingSignal {
    pub strategy_name: String,
    pub symbol: String,
    pub direction: SignalDirection,
    pub reference_price: u64,
    pub generated_at: Instant,
    pub expires_at: Instant,
}
