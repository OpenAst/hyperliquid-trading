use super::candles::{CandleBuilder, CandleError, Timeframe};
use super::events::{AggressorSide, PublicTrade};

fn trade(timestamp: u64, price: u64, quantity: u64, trade_id: u64) -> PublicTrade {
    PublicTrade {
        symbol: "BTC".to_string(),
        timestamp,
        price,
        quantity,
        side: AggressorSide::Buy,
        trade_id,
    }
}

#[test]
fn test_first_trade_creates_active_candle() {
    let mut builder = CandleBuilder::new(vec![Timeframe::OneMinute]);

    let result = builder.process_trade(&trade(60_000, 90_000, 500, 1));

    assert!(result.unwrap().is_empty());

    let candle = builder.active_candle("BTC", Timeframe::OneMinute).unwrap();

    assert_eq!(candle.open, 90_000);
    assert_eq!(candle.high, 90_000);
    assert_eq!(candle.low, 90_000);
    assert_eq!(candle.close, 90_000);
    assert_eq!(candle.volume, 500);
    assert_eq!(candle.trade_count, 1);
}

#[test]
fn test_trade_updates_existing_candle() {
    let mut builder = CandleBuilder::new(vec![Timeframe::OneMinute]);

    builder
        .process_trade(&trade(60_000, 90_000, 500, 1))
        .unwrap();
    builder
        .process_trade(&trade(70_000, 90_100, 300, 2))
        .unwrap();
    builder
        .process_trade(&trade(80_000, 89_950, 200, 3))
        .unwrap();

    let candle = builder.active_candle("BTC", Timeframe::OneMinute).unwrap();

    assert_eq!(candle.open, 90_000);
    assert_eq!(candle.high, 90_100);
    assert_eq!(candle.low, 89_950);
    assert_eq!(candle.close, 89_950);
    assert_eq!(candle.volume, 1_000);
    assert_eq!(candle.trade_count, 3);
}

#[test]
fn test_new_interval_completes_previous_candle() {
    let mut builder = CandleBuilder::new(vec![Timeframe::OneMinute]);

    builder
        .process_trade(&trade(60_000, 90_000, 500, 1))
        .unwrap();

    let completed = builder
        .process_trade(&trade(120_000, 90_100, 300, 2))
        .unwrap();

    assert_eq!(completed.len(), 1);
    assert_eq!(completed[0].start_time, 60_000);
    assert_eq!(completed[0].close, 90_000);

    let active = builder.active_candle("BTC", Timeframe::OneMinute).unwrap();

    assert_eq!(active.start_time, 120_000);
}

#[test]
fn test_duplicate_trade_is_rejected() {
    let mut builder = CandleBuilder::new(vec![Timeframe::OneMinute]);

    let first = trade(60_000, 90_000, 500, 1);

    builder.process_trade(&first).unwrap();

    assert_eq!(
        builder.process_trade(&first),
        Err(CandleError::DuplicateTrade)
    );
}

#[test]
fn test_out_of_order_trade_is_rejected() {
    let mut builder = CandleBuilder::new(vec![Timeframe::OneMinute]);

    builder
        .process_trade(&trade(120_000, 90_100, 300, 2))
        .unwrap();

    assert_eq!(
        builder.process_trade(&trade(60_000, 90_000, 500, 1)),
        Err(CandleError::OutOfOrderTrade)
    );
}

#[test]
fn test_multiple_timeframes_are_updated() {
    let mut builder = CandleBuilder::new(vec![Timeframe::OneMinute, Timeframe::FiveMinutes]);

    builder
        .process_trade(&trade(60_000, 90_000, 500, 1))
        .unwrap();
    builder
        .process_trade(&trade(70_000, 90_100, 300, 2))
        .unwrap();

    let one_minute = builder.active_candle("BTC", Timeframe::OneMinute).unwrap();

    let five_minutes = builder
        .active_candle("BTC", Timeframe::FiveMinutes)
        .unwrap();

    assert_eq!(one_minute.trade_count, 2);
    assert_eq!(five_minutes.trade_count, 2);
}
