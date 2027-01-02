use std::time::{Duration, Instant};

use super::candles::{Candle, Timeframe};
use super::reorder::{ReorderBuffer, ReorderError};

fn candle(start_time: u64, close: u64) -> Candle {
    Candle {
        symbol: "BTC".to_string(),
        timeframe: Timeframe::FiveMinutes,
        start_time,
        end_time: start_time + Timeframe::FiveMinutes.duration_ms(),
        open: close,
        high: close,
        low: close,
        close,
        volume: 100,
        trade_count: 5,
    }
}

#[test]
fn reorder_buffer_holds_candle_until_watermark_advances() {
    let now = Instant::now();

    let mut buffer = ReorderBuffer::new(300_000, Duration::from_secs(10), 100);

    buffer.push(candle(0, 100), now).unwrap();

    // Only one event-time position has been observed.
    assert!(buffer.drain_ready(now).is_empty());

    // A newer candle advances the watermark.
    buffer.push(candle(600_000, 110), now).unwrap();

    let ready = buffer.drain_ready(now);

    assert_eq!(ready.len(), 1);
    assert_eq!(ready[0].start_time, 0);
}

#[test]
fn reorder_buffer_reorders_delayed_candles() {
    let now = Instant::now();

    let mut buffer = ReorderBuffer::new(300_000, Duration::from_secs(10), 100);

    buffer.push(candle(300_000, 110), now).unwrap();

    buffer.push(candle(0, 100), now).unwrap();

    buffer.push(candle(600_000, 120), now).unwrap();

    let ready = buffer.drain_ready(now);

    assert_eq!(ready.len(), 2);
    assert_eq!(ready[0].start_time, 0);
    assert_eq!(ready[1].start_time, 300_000);

    assert_eq!(buffer.len(), 1);
    assert_eq!(buffer.len(), 1);
}

#[test]
fn reorder_buffer_rejects_duplicate_pending_candles() {
    let now = Instant::now();

    let mut buffer = ReorderBuffer::new(300_000, Duration::from_secs(10), 100);

    let first = candle(0, 100);
    let duplicate = first.clone();

    assert!(buffer.push(first, now).unwrap().is_empty());
    assert_eq!(buffer.push(duplicate, now), Err(ReorderError::Duplicate));
}

#[test]
fn reorder_buffer_rejects_candle_older_than_released_data() {
    let now = Instant::now();

    let mut buffer = ReorderBuffer::new(0, Duration::from_secs(10), 100);

    buffer.push(candle(300_000, 110), now).unwrap();

    let ready = buffer.drain_ready(now);

    assert_eq!(ready.len(), 1);

    let result = buffer.push(candle(0, 100), now);

    assert_eq!(
        result,
        Err(ReorderError::Late {
            candle_end_time: 300_000,
            last_released_end_time: 600_000,
        })
    );
}

#[test]
fn reorder_buffer_releases_candles_after_maximum_wait() {
    let now = Instant::now();

    let mut buffer = ReorderBuffer::new(1_000_000, Duration::from_secs(2), 100);

    buffer.push(candle(0, 100), now).unwrap();

    assert!(buffer.drain_ready(now).is_empty());

    let ready = buffer.drain_ready(now + Duration::from_secs(3));

    assert_eq!(ready.len(), 1);
    assert_eq!(ready[0].start_time, 0);
}

#[test]
fn reorder_buffer_enforces_capacity() {
    let now = Instant::now();

    let mut buffer = ReorderBuffer::new(1_000_000, Duration::from_secs(10), 1);

    let first = buffer.push(candle(0, 100), now).unwrap();
    assert!(first.is_empty());

    let released = buffer.push(candle(300_000, 110), now).unwrap();

    assert_eq!(released.len(), 1);
    assert_eq!(released[0].start_time, 0);
    assert_eq!(buffer.len(), 1);
}

#[test]
fn reorder_buffer_flushes_remaining_candles() {
    let now = Instant::now();

    let mut buffer = ReorderBuffer::new(1_000_000, Duration::from_secs(10), 100);

    buffer.push(candle(300_000, 110), now).unwrap();
    buffer.push(candle(0, 100), now).unwrap();

    let flushed = buffer.flush();

    assert_eq!(flushed.len(), 2);
    assert_eq!(flushed[0].start_time, 0);
    assert_eq!(flushed[1].start_time, 300_000);

    assert!(buffer.is_empty());
}

#[test]
fn reorder_buffer_does_not_release_newer_candles_when_older_candle_times_out() {
    let now = Instant::now();

    let mut buffer = ReorderBuffer::new(1_000_000, Duration::from_secs(2), 100);

    // First candle has been waiting for 3 seconds.
    buffer
        .push(candle(0, 100), now - Duration::from_secs(3))
        .unwrap();

    // Second candle has only been waiting for 1 second.
    buffer
        .push(candle(300_000, 110), now - Duration::from_secs(1))
        .unwrap();

    let ready = buffer.drain_ready(now);

    // Only the older, timed-out candle should be released.
    assert_eq!(ready.len(), 1);
    assert_eq!(ready[0].start_time, 0);

    // The newer candle should remain buffered.
    assert_eq!(buffer.len(), 1);
    assert!(!buffer.is_empty());
}
