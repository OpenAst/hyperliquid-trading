use crate::engine::market_data::candles::{Candle, Timeframe};

use super::fvg::{
    EntryModel, FairValueGap, FvgDetector, FvgDirection, FvgError, FvgMitigationEvent, FvgTracker,
    MitigationLevel,
};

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

fn mitigation_test_candle(start: u64, high: u64, low: u64) -> Candle {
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

fn mitigation_test_gap(direction: FvgDirection) -> FairValueGap {
    FairValueGap {
        symbol: "BTC".to_string(),
        timeframe: Timeframe::FiveMinutes,
        direction,
        lower_price: 100,
        upper_price: 110,
        formed_at: 0,
    }
}

#[test]
fn detects_bullish_fvg() {
    let mut detector = FvgDetector::new();

    assert!(detector
        .process_candle(test_candle(0, 105, 95, 100))
        .unwrap()
        .is_none());
    assert!(detector
        .process_candle(test_candle(300_000, 120, 105, 115))
        .unwrap()
        .is_none());

    let gap = detector
        .process_candle(test_candle(600_000, 130, 110, 125))
        .unwrap()
        .unwrap();

    assert_eq!(gap.direction, FvgDirection::Bullish);
    assert_eq!(gap.lower_price, 105);
    assert_eq!(gap.upper_price, 110);
}

#[test]
fn detects_bearish_fvg() {
    let mut detector = FvgDetector::new();

    detector
        .process_candle(test_candle(0, 110, 100, 105))
        .unwrap();
    detector
        .process_candle(test_candle(300_000, 105, 90, 95))
        .unwrap();

    let gap = detector
        .process_candle(test_candle(600_000, 95, 80, 85))
        .unwrap()
        .unwrap();

    assert_eq!(gap.direction, FvgDirection::Bearish);
    assert_eq!(gap.lower_price, 95);
    assert_eq!(gap.upper_price, 100);
}

#[test]
fn no_fvg_when_candles_overlap() {
    let mut detector = FvgDetector::new();

    detector
        .process_candle(test_candle(0, 105, 95, 100))
        .unwrap();
    detector
        .process_candle(test_candle(300_000, 110, 100, 105))
        .unwrap();

    let gap = detector
        .process_candle(test_candle(600_000, 108, 98, 102))
        .unwrap();

    assert!(gap.is_none());
}

#[test]
fn rejects_out_of_order_candles() {
    let mut detector = FvgDetector::new();

    detector
        .process_candle(test_candle(300_000, 110, 100, 105))
        .unwrap();

    let result = detector.process_candle(test_candle(0, 105, 95, 100));

    assert_eq!(result, Err(FvgError::OutOfOrderCandle));
}

#[test]
fn fvg_requires_three_candles() {
    let mut detector = FvgDetector::new();

    detector
        .process_candle(test_candle(0, 105, 95, 100))
        .unwrap();

    let result = detector
        .process_candle(test_candle(300_000, 120, 105, 115))
        .unwrap();

    assert!(result.is_none());
}

#[test]
fn resets_sequence_after_missing_candle() {
    let mut detector = FvgDetector::new();

    detector
        .process_candle(test_candle(0, 105, 95, 100))
        .unwrap();
    detector
        .process_candle(test_candle(300_000, 120, 105, 115))
        .unwrap();

    let result = detector.process_candle(test_candle(900_000, 130, 110, 125));

    assert_eq!(result, Err(FvgError::NonConsecutiveCandle));

    // The 900,000 candle became the first candle of a new sequence.
    assert!(detector
        .process_candle(test_candle(1_200_000, 135, 115, 130))
        .unwrap()
        .is_none());

    // The third consecutive candle completes the new sequence.
    let gap = detector
        .process_candle(test_candle(1_500_000, 150, 135, 145))
        .unwrap();

    assert!(gap.is_some());
}

#[test]
fn bullish_fvg_detects_mitigation_levels_using_wicks() {
    let mut tracker = FvgTracker::new();

    tracker.register(mitigation_test_gap(FvgDirection::Bullish));

    // Low of 107.5 reaches 25%.
    let events = tracker.process_candle(&mitigation_test_candle(300_000, 115, 107));

    assert_eq!(events.len(), 1);
    assert_eq!(events[0].level, MitigationLevel::TwentyFivePercent);

    // Low of 105 reaches 50%.
    let events = tracker.process_candle(&mitigation_test_candle(600_000, 112, 105));

    assert_eq!(events.len(), 1);
    assert_eq!(events[0].level, MitigationLevel::FiftyPercent);

    // Low of 103 reaches 70%.
    let events = tracker.process_candle(&mitigation_test_candle(900_000, 110, 103));

    assert_eq!(events.len(), 1);
    assert_eq!(events[0].level, MitigationLevel::SeventyPercent);
}
#[test]
fn bearish_fvg_detects_mitigation_levels_using_wicks() {
    let mut tracker = FvgTracker::new();

    tracker.register(mitigation_test_gap(FvgDirection::Bearish));

    // High of 103 reaches 70% mitigation.
    let events = tracker.process_candle(&mitigation_test_candle(300_000, 107, 95));

    assert_eq!(events.len(), 3);

    assert_eq!(events[0].level, MitigationLevel::TwentyFivePercent);

    assert_eq!(events[1].level, MitigationLevel::FiftyPercent);

    assert_eq!(events[2].level, MitigationLevel::SeventyPercent);
}

#[test]
fn mitigation_thresholds_are_not_emitted_twice() {
    let mut tracker = FvgTracker::new();

    tracker.register(mitigation_test_gap(FvgDirection::Bullish));

    let first = tracker.process_candle(&mitigation_test_candle(300_000, 115, 105));

    assert_eq!(first.len(), 2);

    // Price retreats. Previously reached mitigation must remain recorded.
    let second = tracker.process_candle(&mitigation_test_candle(600_000, 115, 108));

    assert!(second.is_empty());

    // Reaches 70%, but should not emit 25% or 50% again.
    let third = tracker.process_candle(&mitigation_test_candle(900_000, 115, 103));

    assert_eq!(third.len(), 1);
    assert_eq!(third[0].level, MitigationLevel::SeventyPercent);
}

#[test]
fn fvg_formation_candle_does_not_count_as_mitigation() {
    let mut tracker = FvgTracker::new();

    tracker.register(mitigation_test_gap(FvgDirection::Bullish));

    let events = tracker.process_candle(&mitigation_test_candle(0, 115, 100));

    assert!(events.is_empty());
}
#[test]
fn calculates_bullish_fvg_entry_prices() {
    let gap = FairValueGap {
        symbol: "BTC".to_string(),
        timeframe: Timeframe::FiveMinutes,
        direction: FvgDirection::Bullish,
        lower_price: 100,
        upper_price: 110,
        formed_at: 300_000,
    };

    assert_eq!(
        gap.calculate_entry_price(EntryModel::TwentyFivePercent),
        Some(107)
    );

    assert_eq!(
        gap.calculate_entry_price(EntryModel::FiftyPercent),
        Some(105)
    );

    assert_eq!(
        gap.calculate_entry_price(EntryModel::SeventyPercent),
        Some(103)
    );
}

#[test]
fn calculates_bearish_fvg_entry_prices() {
    let gap = FairValueGap {
        symbol: "BTC".to_string(),
        timeframe: Timeframe::FiveMinutes,
        direction: FvgDirection::Bearish,
        lower_price: 100,
        upper_price: 110,
        formed_at: 300_000,
    };

    assert_eq!(
        gap.calculate_entry_price(EntryModel::TwentyFivePercent),
        Some(103)
    );

    assert_eq!(
        gap.calculate_entry_price(EntryModel::FiftyPercent),
        Some(105)
    );

    assert_eq!(
        gap.calculate_entry_price(EntryModel::SeventyPercent),
        Some(107)
    );
}

#[test]
fn generates_three_independent_entry_candidates() {
    let gap = FairValueGap {
        symbol: "BTC".to_string(),
        timeframe: Timeframe::FiveMinutes,
        direction: FvgDirection::Bullish,
        lower_price: 100,
        upper_price: 110,
        formed_at: 300_000,
    };

    let candidates = gap.entry_candidates();

    assert_eq!(candidates.len(), 3);
    assert_eq!(candidates[0].entry_price, 107);
    assert_eq!(candidates[1].entry_price, 105);
    assert_eq!(candidates[2].entry_price, 103);
}

#[test]
fn mitigation_event_creates_matching_entry_trigger() {
    let gap = FairValueGap {
        symbol: "BTC".to_string(),
        timeframe: Timeframe::FiveMinutes,
        direction: FvgDirection::Bullish,
        lower_price: 100,
        upper_price: 110,
        formed_at: 0,
    };

    let event = FvgMitigationEvent {
        fvg: gap,
        level: MitigationLevel::FiftyPercent,
    };

    let trigger = event.entry_trigger().unwrap();

    assert_eq!(trigger.model, EntryModel::FiftyPercent);
    assert_eq!(trigger.entry_price, 105);
}
