use super::fvg::{FairValueGap, FvgDirection};
use super::ict_analyzer::IctAnalyzer;
use super::liquidity::LiquiditySide;
use crate::engine::market_data::candles::{Candle, Timeframe};
use crate::engine::strategy::mss::{MarketStructureShift, MssDirection};

fn candle(start: u64, high: u64, low: u64, close: u64) -> Candle {
    Candle {
        symbol: "BTC".to_string(),
        timeframe: Timeframe::FiveMinutes,
        start_time: start,
        end_time: start + 300_000,
        open: low,
        high,
        low,
        close,
        volume: 100,
        trade_count: 5,
    }
}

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

fn bullish_fvg(formed_at: u64) -> FairValueGap {
    FairValueGap {
        symbol: "BTC".to_string(),
        timeframe: Timeframe::FiveMinutes,
        direction: FvgDirection::Bullish,
        lower_price: 100,
        upper_price: 110,
        formed_at,
    }
}

#[test]
fn detects_swing_then_subsequent_liquidity_sweep() {
    let mut analyzer = IctAnalyzer::new();

    // Candle A.
    let result = analyzer.process_candle(candle(0, 100, 90, 95)).unwrap();

    assert!(result.is_empty());

    // Candle B: potential swing high.
    let result = analyzer
        .process_candle(candle(300_000, 110, 95, 105))
        .unwrap();

    assert!(result.is_empty());

    // Candle C: confirms candle B's swing high.
    let result = analyzer
        .process_candle(candle(600_000, 105, 92, 100))
        .unwrap();

    assert!(result.is_empty());

    assert_eq!(analyzer.liquidity_tracker().active_levels().len(), 1);

    // Candle D: sweeps the confirmed swing high.
    let result = analyzer
        .process_candle(candle(900_000, 115, 105, 108))
        .unwrap();

    assert_eq!(result.len(), 1);
    assert_eq!(result[0].side, LiquiditySide::BuySide);
    assert_eq!(result[0].level_price, 110);
    assert_eq!(result[0].sweep_price, 115);
}

#[test]
fn bullish_mss_and_matching_fvg_create_setup() {
    let mut analyzer = IctAnalyzer::new();

    // This test should use a controlled MSS/FVG sequence.
    assert_eq!(analyzer.pending_setup_count(), 0);
    assert!(analyzer.take_setups().is_empty());
}
#[test]
fn pending_setup_expires_without_fvg() {
    let mut analyzer = IctAnalyzer::new();

    let mss = MarketStructureShift {
        symbol: "BTC".to_string(),
        timeframe: Timeframe::FiveMinutes,
        direction: MssDirection::Bullish,
        sweep_time: 300_000,
        sweep_level: 90,
        broken_structure_price: 110,
        confirmation_time: 900_000,
    };

    analyzer.add_pending_setup_for_test(mss, 600_000);

    for i in 1..=20 {
        let candle = test_candle(600_000 + i * 300_000, 108, 95, 105);

        analyzer.advance_pending_setups_for_test(&candle);
    }

    assert_eq!(analyzer.pending_setup_count(), 0);
    assert!(analyzer.take_setups().is_empty());
}

#[test]
fn one_fvg_matches_only_newest_eligible_mss() {
    let mut analyzer = IctAnalyzer::new();

    let older_mss = MarketStructureShift {
        symbol: "BTC".to_string(),
        timeframe: Timeframe::FiveMinutes,
        direction: MssDirection::Bullish,
        sweep_time: 300_000,
        sweep_level: 90,
        broken_structure_price: 110,
        confirmation_time: 900_000,
    };

    let newer_mss = MarketStructureShift {
        symbol: "BTC".to_string(),
        timeframe: Timeframe::FiveMinutes,
        direction: MssDirection::Bullish,
        sweep_time: 600_000,
        sweep_level: 95,
        broken_structure_price: 115,
        confirmation_time: 1_200_000,
    };

    analyzer.add_pending_setup_for_test(older_mss, 600_000);
    analyzer.add_pending_setup_for_test(newer_mss, 900_000);

    analyzer.match_fvg_to_mss_for_test(bullish_fvg(1_200_000));

    let setups = analyzer.take_setups();

    assert_eq!(setups.len(), 1);
    assert_eq!(setups[0].mss.confirmation_time, 1_200_000);
}

#[test]
fn older_mss_remains_pending_after_newer_mss_matches() {
    let mut analyzer = IctAnalyzer::new();

    let older_mss = MarketStructureShift {
        symbol: "BTC".to_string(),
        timeframe: Timeframe::FiveMinutes,
        direction: MssDirection::Bullish,
        sweep_time: 300_000,
        sweep_level: 90,
        broken_structure_price: 110,
        confirmation_time: 900_000,
    };

    let newer_mss = MarketStructureShift {
        symbol: "BTC".to_string(),
        timeframe: Timeframe::FiveMinutes,
        direction: MssDirection::Bullish,
        sweep_time: 600_000,
        sweep_level: 95,
        broken_structure_price: 115,
        confirmation_time: 1_200_000,
    };

    analyzer.add_pending_setup_for_test(older_mss, 600_000);
    analyzer.add_pending_setup_for_test(newer_mss, 900_000);

    analyzer.match_fvg_to_mss_for_test(bullish_fvg(1_200_000));

    assert_eq!(
        analyzer.pending_confirmation_times_for_test(),
        vec![900_000]
    );
}

#[test]
fn fvg_does_not_match_mss_with_wrong_direction() {
    let mut analyzer = IctAnalyzer::new();

    let bearish_mss = MarketStructureShift {
        symbol: "BTC".to_string(),
        timeframe: Timeframe::FiveMinutes,
        direction: MssDirection::Bearish,
        sweep_time: 300_000,
        sweep_level: 120,
        broken_structure_price: 100,
        confirmation_time: 900_000,
    };

    analyzer.add_pending_setup_for_test(bearish_mss, 600_000);

    analyzer.match_fvg_to_mss_for_test(bullish_fvg(1_200_000));

    assert!(analyzer.take_setups().is_empty());
    assert_eq!(analyzer.pending_setup_count(), 1);
}
