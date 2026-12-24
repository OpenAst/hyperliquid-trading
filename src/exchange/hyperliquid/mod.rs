pub mod client;
pub mod conversion;
pub mod errors;
pub mod market_data;
pub mod metadata;
pub mod websocket;

pub use client::fetch_l2_book;
pub use conversion::parse_scaled_decimal;
pub use errors::DecimalConversionError;

pub use market_data::{
    L2BookResponse,
    MarketBookSnapshot,
    MarketPriceLevel,
    PriceLevel,
    WebSocketMessage,
};

pub use metadata::{
    fetch_perp_metadata,
    find_perp_asset,
    get_perp_precision,
    PerpAsset,
    PerpMetaResponse,
    PerpPrecision,
};

pub use websocket::connect_websocket;
