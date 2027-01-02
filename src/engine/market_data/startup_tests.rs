use super::candles::{Candle, Timeframe};
use super::startup::StartupCandleBuffer;
use super::startup::{CandleOrderError, CandleOrderGuard};

fn candle(start: u64, timeframe: Timeframe, close: u64) -> Candle {
    let duration = timeframe.duration_ms();

    Candle {
        symbol: "BTC".to_string(),
        timeframe,
        start_time: start,
        end_time: start + duration,
        open: close,
        high: close,
        low: close,
        close,
        volume: 100,
        trade_count: 5,
    }
}

#[test]
fn startup_candles_are_sorted_chronologically() {
    let mut buffer = StartupCandleBuffer::new();

    buffer.push(candle(300_000, Timeframe::FiveMinutes, 105));
    buffer.push(candle(60_000, Timeframe::OneMinute, 101));

    let historical = vec![candle(0, Timeframe::FiveMinutes, 100)];

    let result = buffer.finish(historical);

    assert_eq!(result.len(), 3);
    assert_eq!(result[0].start_time, 60_000);
    assert_eq!(result[1].start_time, 0);
    assert_eq!(result[2].start_time, 300_000);
}

#[test]
fn startup_removes_duplicate_candle_identities() {
    let mut buffer = StartupCandleBuffer::new();

    // Same candle identity as historical, but a different close.
    buffer.push(candle(0, Timeframe::FiveMinutes, 105));

    let historical = vec![candle(0, Timeframe::FiveMinutes, 100)];

    let result = buffer.finish(historical);

    assert_eq!(result.len(), 1);

    // Historical version is retained because it was inserted first.
    assert_eq!(result[0].close, 100);
}

#[test]
fn startup_keeps_different_timeframes() {
    let mut buffer = StartupCandleBuffer::new();

    buffer.push(candle(0, Timeframe::OneMinute, 101));

    let historical = vec![candle(0, Timeframe::FiveMinutes, 100)];

    let result = buffer.finish(historical);

    assert_eq!(result.len(), 2);
}

#[test]
fn order_guard_rejects_duplicate_candles() {
    let mut guard = CandleOrderGuard::new();

    let first = candle(0, Timeframe::FiveMinutes, 100);
    let duplicate = first.clone();

    assert_eq!(guard.check_and_record(&first), Ok(()));
    assert_eq!(
        guard.check_and_record(&duplicate),
        Err(CandleOrderError::Duplicate)
    );
}

#[test]
fn order_guard_rejects_older_candles() {
    let mut guard = CandleOrderGuard::new();

    let newer = candle(300_000, Timeframe::FiveMinutes, 110);
    let older = candle(0, Timeframe::FiveMinutes, 100);

    assert_eq!(guard.check_and_record(&newer), Ok(()));

    assert_eq!(
        guard.check_and_record(&older),
        Err(CandleOrderError::Late {
            candle_end_time: 300_000,
            last_end_time: 600_000,
        })
    );
}

#[test]
fn order_guard_accepts_different_timeframes_at_same_end_time() {
    let mut guard = CandleOrderGuard::new();

    let one_minute = candle(240_000, Timeframe::OneMinute, 100);
    let five_minutes = candle(0, Timeframe::FiveMinutes, 105);

    assert_eq!(one_minute.end_time, five_minutes.end_time);

    assert_eq!(guard.check_and_record(&one_minute), Ok(()));
    assert_eq!(guard.check_and_record(&five_minutes), Ok(()));
}

#[test]
fn order_guard_tracks_symbols_independently() {
    let mut guard = CandleOrderGuard::new();

    let btc = candle(300_000, Timeframe::FiveMinutes, 100);
    let mut eth = candle(0, Timeframe::FiveMinutes, 200);

    eth.symbol = "ETH".to_string();

    assert_eq!(guard.check_and_record(&btc), Ok(()));
    assert_eq!(guard.check_and_record(&eth), Ok(()));
}
