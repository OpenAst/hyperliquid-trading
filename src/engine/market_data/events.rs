use std::time::Instant;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarketLevel {
    pub price: u64,
    pub quantity: u64,
    pub order_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderBookSnapshot {
    pub symbol: String,
    pub timestamp: u64,
    pub bids: Vec<MarketLevel>,
    pub asks: Vec<MarketLevel>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BestBidOffer {
    pub symbol: String,
    pub timestamp: u64,
    pub bid: Option<MarketLevel>,
    pub ask: Option<MarketLevel>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AggressorSide {
    Buy,
    Sell,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicTrade {
    pub symbol: String,
    pub timestamp: u64,
    pub price: u64,
    pub quantity: u64,
    pub side: AggressorSide,
    pub trade_id: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarketEvent {
    OrderBook(OrderBookSnapshot),
    Bbo(BestBidOffer),
    Trade(PublicTrade),
}

#[derive(Debug)]
pub struct QueuedMarketEvent {
    pub event: MarketEvent,
    pub enqueued_at: Instant,
}
