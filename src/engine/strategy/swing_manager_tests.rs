use super::swing_manager::SwingDetectorManager;
use super::swings::SwingType;

use crate::engine::market_data::candles::{Candle, Timeframe};

fn create_candle(symbol: &str, timeframe: Timeframe, start: u64, high: u64, low: u64) -> Candle {
    Candle {
        symbol: symbol.to_string(),
        timeframe,
        start_time: start,
        end_time: start + timeframe.duration_ms(),
        open: low,
        high,
        low,
        close: high,
        volume: 100,
        trade_count: 5,
    }
}

#[test]
fn creates_separate_detectors_for_different_timeframes() {
    let mut manager = SwingDetectorManager::new();

    manager
        .process_candle(create_candle("BTC", Timeframe::FiveMinutes, 0, 100, 90))
        .unwrap();

    manager
        .process_candle(create_candle("BTC", Timeframe::FifteenMinutes, 0, 100, 90))
        .unwrap();

    assert_eq!(manager.detector_count(), 2);
}

#[test]
fn detects_and_retains_confirmed_swing() {
    let mut manager = SwingDetectorManager::new();

    manager
        .process_candle(create_candle("BTC", Timeframe::FiveMinutes, 0, 100, 90))
        .unwrap();

    manager
        .process_candle(create_candle(
            "BTC",
            Timeframe::FiveMinutes,
            300_000,
            110,
            95,
        ))
        .unwrap();

    let swings = manager
        .process_candle(create_candle(
            "BTC",
            Timeframe::FiveMinutes,
            600_000,
            105,
            92,
        ))
        .unwrap();

    assert_eq!(swings.len(), 1);
    assert_eq!(swings[0].swing_type, SwingType::High);

    let history = manager
        .recent_swings("BTC", Timeframe::FiveMinutes)
        .unwrap();

    assert_eq!(history.len(), 1);
    assert_eq!(history[0].price, 110);
}

#[test]
fn different_symbols_have_independent_histories() {
    let mut manager = SwingDetectorManager::new();

    manager
        .process_candle(create_candle("BTC", Timeframe::FiveMinutes, 0, 100, 90))
        .unwrap();

    manager
        .process_candle(create_candle("ETH", Timeframe::FiveMinutes, 0, 200, 180))
        .unwrap();

    assert_eq!(manager.detector_count(), 2);

    assert!(manager
        .recent_swings("BTC", Timeframe::FiveMinutes)
        .is_none());

    assert!(manager
        .recent_swings("ETH", Timeframe::FiveMinutes)
        .is_none());
}
