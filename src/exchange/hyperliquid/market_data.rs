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

#[derive(Debug, Deserialize)]
pub struct BboResponse {
    pub coin: String,
    pub time: u64,
    pub bbo: [Option<PriceLevel>; 2],
}

#[derive(Debug, Deserialize)]
pub struct TradeMessage {
    pub coin: String,
    pub side: String,
    pub px: String,
    pub sz: String,
    pub time: u64,
    pub hash: String,
    pub tid: u64,
    pub users: [String; 2],
}
