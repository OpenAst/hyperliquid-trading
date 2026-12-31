use super::ict_analyzer::IctAnalyzer;
use super::liquidity::{LiquiditySide, LiquiditySweep};
use super::mss::{MssDetector, MssDirection};
use crate::engine::market_data::candles::{Candle, Timeframe};

fn test_candle(start_time: u64, high: u64, low: u64, close: u64) -> Candle {
    Candle {
        symbol: "BTC".to_string(),
        timeframe: Timeframe::FiveMinutes,
        start_time,
        end_time: start_time + 300_000,
        open: close,
        high,
        low,
        close,
        volume: 100,
        trade_count: 10,
    }
}

fn test_sweep(side: LiquiditySide) -> LiquiditySweep {
    LiquiditySweep {
        symbol: "BTC".to_string(),
        timeframe: Timeframe::FiveMinutes,
        side,
        level_price: 100,
        sweep_price: match side {
            LiquiditySide::SellSide => 95,
            LiquiditySide::BuySide => 105,
        },
        candle_time: 300_000,
    }
}

#[test]
fn detects_bullish_mss() {
    let mut detector = MssDetector::new();

    detector.register_sweep(test_sweep(LiquiditySide::SellSide), 110);

    detector.process_candle(&test_candle(600_000, 115, 105, 112));

    let events = detector.take_confirmed();

    assert_eq!(events.len(), 1);
    assert_eq!(events[0].direction, MssDirection::Bullish);
    assert_eq!(events[0].broken_structure_price, 110);
}

#[test]
fn detects_bearish_mss() {
    let mut detector = MssDetector::new();

    detector.register_sweep(test_sweep(LiquiditySide::BuySide), 90);

    detector.process_candle(&test_candle(600_000, 95, 85, 88));

    let events = detector.take_confirmed();

    assert_eq!(events.len(), 1);
    assert_eq!(events[0].direction, MssDirection::Bearish);
    assert_eq!(events[0].broken_structure_price, 90);
}

#[test]
fn wick_crossing_does_not_confirm_mss() {
    let mut detector = MssDetector::new();

    detector.register_sweep(test_sweep(LiquiditySide::SellSide), 110);

    detector.process_candle(&test_candle(600_000, 115, 105, 108));

    assert!(detector.confirmed().is_empty());
    assert_eq!(detector.pending_count(), 1);
}

#[test]
fn same_candle_cannot_confirm_mss() {
    let mut detector = MssDetector::new();

    detector.register_sweep(test_sweep(LiquiditySide::SellSide), 110);

    detector.process_candle(&test_candle(300_000, 120, 95, 115));

    assert!(detector.confirmed().is_empty());
    assert_eq!(detector.pending_count(), 1);
}

#[test]
fn structure_target_remains_frozen() {
    let mut detector = MssDetector::new();

    detector.register_sweep(test_sweep(LiquiditySide::SellSide), 110);

    // Price breaks above 110 but not above a hypothetical newer swing at 120.
    detector.process_candle(&test_candle(600_000, 115, 105, 112));

    let events = detector.take_confirmed();

    assert_eq!(events.len(), 1);
    assert_eq!(events[0].broken_structure_price, 110);
}

#[test]
fn analyzer_uses_structure_that_existed_at_sweep_time() {
    let mut analyzer = IctAnalyzer::new();

    let candles = vec![
        // Establish the first swing high.
        test_candle(0, 105, 95, 100),
        test_candle(300_000, 110, 98, 105),
        test_candle(600_000, 106, 90, 95),
        // Confirm the swing low at 90.
        test_candle(900_000, 104, 92, 100),
        // Sweep below 90 and close back above it.
        test_candle(1_200_000, 105, 85, 95),
        // A newer swing high will form at 120.
        test_candle(1_500_000, 108, 94, 100),
        test_candle(1_800_000, 120, 96, 105),
        test_candle(2_100_000, 115, 97, 108),
        // Close above the original 110, but below the newer 120.
        test_candle(2_400_000, 114, 100, 112),
    ];

    for candle in candles {
        analyzer.process_candle(candle).unwrap();
    }

    let events = analyzer.take_mss_events();

    assert_eq!(events.len(), 1);
    assert_eq!(events[0].direction, MssDirection::Bullish);
    assert_eq!(events[0].sweep_level, 90);
    assert_eq!(events[0].broken_structure_price, 110);
}

#[test]
fn pending_mss_expires_after_max_wait_candles() {
    let mut detector = MssDetector::with_max_wait_candles(3);

    detector.register_sweep(test_sweep(LiquiditySide::SellSide), 110);

    detector.process_candle(&test_candle(600_000, 108, 95, 105));
    assert_eq!(detector.pending_count(), 1);

    detector.process_candle(&test_candle(900_000, 109, 96, 107));
    assert_eq!(detector.pending_count(), 1);

    detector.process_candle(&test_candle(1_200_000, 108, 97, 106));

    assert_eq!(detector.pending_count(), 0);
    assert_eq!(detector.expired_count(), 1);
    assert!(detector.confirmed().is_empty());
}

#[test]
fn mss_confirms_on_last_valid_candle_before_expiry() {
    let mut detector = MssDetector::with_max_wait_candles(3);

    detector.register_sweep(test_sweep(LiquiditySide::SellSide), 110);

    detector.process_candle(&test_candle(600_000, 108, 95, 105));
    detector.process_candle(&test_candle(900_000, 109, 96, 107));

    // The third candle breaks structure, so confirmation takes priority.
    detector.process_candle(&test_candle(1_200_000, 115, 100, 112));

    assert_eq!(detector.pending_count(), 0);
    assert_eq!(detector.expired_count(), 0);
    assert_eq!(detector.confirmed().len(), 1);
}

#[test]
fn unrelated_timeframes_do_not_expire_pending_mss() {
    let mut detector = MssDetector::with_max_wait_candles(2);

    detector.register_sweep(test_sweep(LiquiditySide::SellSide), 110);

    let mut unrelated_candle = test_candle(600_000, 108, 95, 105);
    unrelated_candle.timeframe = Timeframe::FifteenMinutes;

    detector.process_candle(&unrelated_candle);

    assert_eq!(detector.pending_count(), 1);
    assert_eq!(detector.expired_count(), 0);
}
