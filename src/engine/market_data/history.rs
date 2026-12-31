use std::error::Error;
use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::engine::market_data::candles::{Candle, Timeframe};
use crate::exchange::hyperliquid::client::fetch_candles;
use crate::exchange::hyperliquid::conversion::CandleConversionError;
use crate::exchange::hyperliquid::market_data::CandleSnapshot;
use crate::exchange::hyperliquid::metadata::PerpPrecision;

#[derive(Debug)]
pub enum HistoricalDataError {
    ClockError,
    TimestampOverflow,
    Conversion(CandleConversionError),
    DuplicateTimestamp,
    OutsideRequestedWindow,
}

impl fmt::Display for HistoricalDataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ClockError => write!(f, "Failed to retrieve system time"),
            Self::TimestampOverflow => write!(f, "Historical timestamp overflow"),
            Self::Conversion(error) => write!(f, "Candle conversion failed: {error:?}"),
            Self::DuplicateTimestamp => write!(f, "Duplicate historical candle timestamp"),
            Self::OutsideRequestedWindow => {
                write!(f, "Candle is outside the requested time window")
            }
        }
    }
}

impl std::error::Error for HistoricalDataError {}

pub fn convert_historical_snapshots(
    snapshots: Vec<CandleSnapshot>,
    coin: &str,
    timeframe: Timeframe,
    precision: &PerpPrecision,
    requested_start: u64,
    requested_end: u64,
) -> Result<Vec<Candle>, HistoricalDataError> {
    let mut candles = Vec::with_capacity(snapshots.len());

    for snapshot in snapshots {
        if snapshot.t < requested_start || snapshot.close_time > requested_end {
            return Err(HistoricalDataError::OutsideRequestedWindow);
        }

        let candle = snapshot
            .to_candle(coin, timeframe, precision)
            .map_err(HistoricalDataError::Conversion)?;

        candles.push(candle);
    }

    candles.sort_by_key(|candle| candle.start_time);

    for pair in candles.windows(2) {
        if pair[0].start_time == pair[1].start_time {
            return Err(HistoricalDataError::DuplicateTimestamp);
        }
    }

    Ok(candles)
}

pub async fn load_historical_candles(
    coin: &str,
    timeframe: Timeframe,
    count: u64,
    precision: &PerpPrecision,
) -> Result<Vec<Candle>, Box<dyn Error + Send + Sync>> {
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| HistoricalDataError::ClockError)?
        .as_millis() as u64;

    let duration = timeframe.duration_ms();

    // Exclude the currently forming candle.
    let end_boundary = now_ms - (now_ms % duration);

    let end_time = end_boundary - 1;

    let lookback = count
        .checked_mul(duration)
        .ok_or(HistoricalDataError::TimestampOverflow)?;

    let start_time = end_boundary
        .checked_sub(lookback)
        .ok_or(HistoricalDataError::TimestampOverflow)?;

    let snapshots =
        fetch_candles(coin, timeframe.exchange_interval(), start_time, end_time).await?;

    convert_historical_snapshots(snapshots, coin, timeframe, precision, start_time, end_time)
        .map_err(|error| Box::new(error) as Box<dyn Error + Send + Sync>)
}
