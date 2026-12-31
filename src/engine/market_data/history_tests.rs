use crate::engine::market_data::candles::Timeframe;
use crate::engine::market_data::history::{convert_historical_snapshots, HistoricalDataError};
use crate::exchange::hyperliquid::market_data::CandleSnapshot;
use crate::exchange::hyperliquid::metadata::PerpPrecision;

fn test_precision() -> PerpPrecision {
    PerpPrecision {
        price_decimals: 3,
        quantity_decimals: 3,
    }
}

fn snapshot(start: u64) -> CandleSnapshot {
    CandleSnapshot {
        close_time: start + 299_999,
        c: "101.0".to_string(),
        h: "105.0".to_string(),
        i: "5m".to_string(),
        l: "99.0".to_string(),
        n: 12,
        o: "100.0".to_string(),
        s: "BTC".to_string(),
        t: start,
        v: "2.500".to_string(),
    }
}

#[test]
fn converts_and_sorts_historical_candles() {
    let snapshots = vec![snapshot(300_000), snapshot(0)];

    let candles = convert_historical_snapshots(
        snapshots,
        "BTC",
        Timeframe::FiveMinutes,
        &test_precision(),
        0,
        599_999,
    )
    .unwrap();

    assert_eq!(candles.len(), 2);
    assert_eq!(candles[0].start_time, 0);
    assert_eq!(candles[1].start_time, 300_000);
}

#[test]
fn accepts_empty_historical_response() {
    let candles = convert_historical_snapshots(
        vec![],
        "BTC",
        Timeframe::FiveMinutes,
        &test_precision(),
        0,
        599_999,
    )
    .unwrap();

    assert!(candles.is_empty());
}

#[test]
fn rejects_duplicate_timestamps() {
    let snapshots = vec![snapshot(0), snapshot(0)];

    let result = convert_historical_snapshots(
        snapshots,
        "BTC",
        Timeframe::FiveMinutes,
        &test_precision(),
        0,
        299_999,
    );

    assert!(matches!(
        result,
        Err(HistoricalDataError::DuplicateTimestamp)
    ));
}

#[test]
fn rejects_candle_outside_requested_window() {
    let snapshots = vec![snapshot(300_000)];

    let result = convert_historical_snapshots(
        snapshots,
        "BTC",
        Timeframe::FiveMinutes,
        &test_precision(),
        0,
        299_999,
    );

    assert!(matches!(
        result,
        Err(HistoricalDataError::OutsideRequestedWindow)
    ));
}

#[test]
fn rejects_invalid_candle_data() {
    let mut invalid = snapshot(0);
    invalid.h = "98.0".to_string();

    let result = convert_historical_snapshots(
        vec![invalid],
        "BTC",
        Timeframe::FiveMinutes,
        &test_precision(),
        0,
        299_999,
    );

    assert!(matches!(result, Err(HistoricalDataError::Conversion(_))));
}
