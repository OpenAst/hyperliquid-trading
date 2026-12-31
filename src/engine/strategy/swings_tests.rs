use super::swings::{SwingDetector, SwingType};
use crate::engine::market_data::candles::{Candle, Timeframe};

fn candle(start: u64, high: u64, low: u64) -> Candle {
    Candle {
        symbol: "BTC".to_string(),
        timeframe: Timeframe::FiveMinutes,
        start_time: start,
        end_time: start + 300_000,
        open: low,
        high,
        low,
        close: high,
        volume: 100,
        trade_count: 5,
    }
}

#[test]
fn detects_swing_high() {
    let mut detector = SwingDetector::new();

    assert!(detector
        .process_candle(candle(0, 100, 90))
        .unwrap()
        .is_empty());
    assert!(detector
        .process_candle(candle(300_000, 110, 95))
        .unwrap()
        .is_empty());

    let swings = detector.process_candle(candle(600_000, 105, 92)).unwrap();

    assert_eq!(swings.len(), 1);
    assert_eq!(swings[0].swing_type, SwingType::High);
    assert_eq!(swings[0].price, 110);
    assert_eq!(swings[0].candle_time, 300_000);
    assert_eq!(swings[0].confirmed_at, 900_000);
}

#[test]
fn detects_swing_low() {
    let mut detector = SwingDetector::new();

    detector.process_candle(candle(0, 110, 100)).unwrap();
    detector.process_candle(candle(300_000, 105, 90)).unwrap();

    let swings = detector.process_candle(candle(600_000, 108, 95)).unwrap();

    assert_eq!(swings.len(), 1);
    assert_eq!(swings[0].swing_type, SwingType::Low);
    assert_eq!(swings[0].price, 90);
}

#[test]
fn rejects_out_of_order_candles() {
    let mut detector = SwingDetector::new();

    detector.process_candle(candle(300_000, 100, 90)).unwrap();

    let result = detector.process_candle(candle(0, 110, 80));

    assert!(result.is_err());
}

#[test]
fn rejects_different_symbols() {
    let mut detector = SwingDetector::new();

    detector.process_candle(candle(0, 100, 90)).unwrap();

    let mut other = candle(300_000, 110, 95);
    other.symbol = "ETH".to_string();

    assert!(detector.process_candle(other).is_err());
}
