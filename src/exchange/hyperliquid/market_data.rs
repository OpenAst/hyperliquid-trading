use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct PriceLevel {
    pub px: String,
    pub sz: String,
    pub n: u64,
}

#[derive(Debug, Deserialize)]
pub struct L2BookResponse {
    pub coin: String,
    pub time: u64,
    pub levels: Vec<Vec<PriceLevel>>,
}

#[derive(Debug, Deserialize)]
pub struct WebSocketMessage {
    pub channel: String,
    pub data: L2BookResponse,
}

#[derive(Debug)]
pub struct MarketPriceLevel {
    pub price: u64,
    pub quantity: u64,
    pub order_count: u64,
}

#[derive(Debug)]
pub struct MarketBookSnapshot {
    pub coin: String,
    pub timestamp: u64,
    pub bids: Vec<MarketPriceLevel>,
    pub asks: Vec<MarketPriceLevel>,
}
