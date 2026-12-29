use super::errors::DecimalConversionError;
use super::market_data::{BboResponse, L2BookResponse, PriceLevel, TradeMessage};
use super::metadata::PerpPrecision;

use crate::engine::market_data::events::{
    AggressorSide, BestBidOffer, MarketLevel, OrderBookSnapshot, PublicTrade,
};

impl PriceLevel {
    pub fn to_market_price_level(
        &self,
        precision: &super::metadata::PerpPrecision,
    ) -> Result<MarketLevel, DecimalConversionError> {
        let price = parse_scaled_decimal(&self.px, precision.price_decimals)?;

        let quantity = parse_scaled_decimal(&self.sz, precision.quantity_decimals)?;

        Ok(MarketLevel {
            price,
            quantity,
            order_count: self.n,
        })
    }
}

impl L2BookResponse {
    pub fn to_market_snapshot(
        &self,
        precision: &PerpPrecision,
    ) -> Result<OrderBookSnapshot, DecimalConversionError> {
        if self.levels.len() != 2 {
            return Err(DecimalConversionError::InvalidBookStructure);
        }

        let bids = self.levels[0]
            .iter()
            .map(|level| level.to_market_price_level(precision))
            .collect::<Result<Vec<MarketLevel>, DecimalConversionError>>()?;

        let asks = self.levels[1]
            .iter()
            .map(|level| level.to_market_price_level(precision))
            .collect::<Result<Vec<MarketLevel>, DecimalConversionError>>()?;

        Ok(OrderBookSnapshot {
            symbol: self.coin.clone(),
            timestamp: self.time,
            bids,
            asks,
        })
    }
}

impl BboResponse {
    pub fn to_market_bbo(
        &self,
        precision: &PerpPrecision,
    ) -> Result<BestBidOffer, DecimalConversionError> {
        let bid = self.bbo[0]
            .as_ref()
            .map(|level| level.to_market_price_level(precision))
            .transpose()?;

        let ask = self.bbo[1]
            .as_ref()
            .map(|level| level.to_market_price_level(precision))
            .transpose()?;

        Ok(BestBidOffer {
            symbol: self.coin.clone(),
            timestamp: self.time,
            bid,
            ask,
        })
    }
}

impl TradeMessage {
    pub fn to_public_trade(
        &self,
        precision: &PerpPrecision,
    ) -> Result<PublicTrade, DecimalConversionError> {
        let side = match self.side.as_str() {
            "B" => AggressorSide::Buy,
            "A" => AggressorSide::Sell,
            _ => return Err(DecimalConversionError::InvalidFormat),
        };

        let price = parse_scaled_decimal(&self.px, precision.price_decimals,)?;

        let quantity = parse_scaled_decimal(&self.sz, precision.quantity_decimals,)?;

        Ok(PublicTrade {
            symbol: self.coin.clone(),
            timestamp: self.time,
            price,
            quantity,
            side,
            trade_id: self.tid,
        })
    }
}

pub fn parse_scaled_decimal(value: &str, decimals: u32) -> Result<u64, DecimalConversionError> {
    if value.is_empty() {
        return Err(DecimalConversionError::EmptyInput);
    }

    let (whole, fractional) = match value.split_once(".") {
        Some((whole, fractional)) => (whole, fractional),
        None => (value, ""),
    };

    if whole.is_empty() || !whole.bytes().all(|b| b.is_ascii_digit()) {
        return Err(DecimalConversionError::InvalidFormat);
    }

    if value.contains('.') {
        if fractional.is_empty() || !fractional.bytes().all(|b| b.is_ascii_digit()) {
            return Err(DecimalConversionError::InvalidFormat);
        }
    }

    if fractional.len() > decimals as usize {
        return Err(DecimalConversionError::TooManyDecimalPlaces {
            allowed: decimals,
            received: fractional.len(),
        });
    }

    let scale = 10_u64
        .checked_pow(decimals)
        .ok_or(DecimalConversionError::Overflow)?;

    let whole_number: u64 = whole
        .parse::<u64>()
        .map_err(|_| DecimalConversionError::Overflow)?;

    let fraction: u64 = if fractional.is_empty() {
        0
    } else {
        fractional
            .parse()
            .map_err(|_| DecimalConversionError::InvalidFormat)?
    };

    let missing_digits = decimals - fractional.len() as u32;

    let fractional_scale = 10_u64
        .checked_pow(missing_digits)
        .ok_or(DecimalConversionError::Overflow)?;

    let scaled_fraction = fraction
        .checked_mul(fractional_scale)
        .ok_or(DecimalConversionError::Overflow)?;

    // Scale whole-number portion.
    let scaled_whole = whole_number
        .checked_mul(scale)
        .ok_or(DecimalConversionError::Overflow)?;

    // Combine both portions.
    scaled_whole
        .checked_add(scaled_fraction)
        .ok_or(DecimalConversionError::Overflow)
}
