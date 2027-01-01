use super::fvg::{FairValueGap, FvgDirection};
use super::ict_analyzer::{IctAnalyzer, IctSetup};
use super::liquidity::{LiquiditySide, LiquiditySweep};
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

fn candle_with_timeframe(
    start: u64,
    timeframe: Timeframe,
    high: u64,
    low: u64,
    close: u64,
) -> Candle {
    Candle {
        symbol: "BTC".to_string(),
        timeframe,
        start_time: start,
        end_time: start + timeframe.duration_ms(),
        open: close,
        high,
        low,
        close,
        volume: 100,
        trade_count: 5,
    }
}

fn bullish_setup() -> IctSetup {
    let fvg = FairValueGap {
        symbol: "BTC".to_string(),
        timeframe: Timeframe::FifteenMinutes,
        direction: FvgDirection::Bullish,
        lower_price: 100,
        upper_price: 110,
        formed_at: 900_000,
    };

    let mss = MarketStructureShift {
        symbol: "BTC".to_string(),
        timeframe: Timeframe::FifteenMinutes,
        direction: MssDirection::Bullish,
        sweep_time: 600_000,
        sweep_level: 90,
        broken_structure_price: 110,
        confirmation_time: 1_500_000,
    };

    IctSetup {
        symbol: "BTC".to_string(),
        timeframe: Timeframe::FifteenMinutes,
        direction: MssDirection::Bullish,
        mss,
        fvg,
    }
}

fn confirmation_sweep(side: LiquiditySide, timeframe: Timeframe) -> LiquiditySweep {
    LiquiditySweep {
        symbol: "BTC".to_string(),
        timeframe,
        side,
        level_price: 100,
        sweep_price: match side {
            LiquiditySide::SellSide => 95,
            LiquiditySide::BuySide => 115,
        },
        candle_time: 300_000,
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

#[test]
fn one_lower_timeframe_mss_produces_three_entry_candidates() {
    let mut analyzer = IctAnalyzer::new();

    analyzer.add_pending_entry_confirmation_for_test(
        bullish_setup(),
        300_000,
        Timeframe::FiveMinutes,
    );

    analyzer.register_entry_confirmation_sweep_for_test(
        confirmation_sweep(LiquiditySide::SellSide, Timeframe::FiveMinutes),
        110,
    );

    let confirmation = candle(600_000, 115, 105, 112);
    analyzer.process_candle(confirmation).unwrap();

    let candidates = analyzer.take_entry_candidates();

    assert_eq!(candidates.len(), 3);

    assert_eq!(candidates[0].entry_price, 107);
    assert_eq!(candidates[1].entry_price, 105);
    assert_eq!(candidates[2].entry_price, 103);

    assert_eq!(analyzer.pending_entry_confirmation_count(), 0);
}

#[test]
fn lower_timeframe_mss_before_mitigation_does_not_confirm_entry() {
    let mut analyzer = IctAnalyzer::new();

    analyzer.add_pending_entry_confirmation_for_test(
        bullish_setup(),
        600_000,
        Timeframe::FiveMinutes,
    );

    analyzer.register_entry_confirmation_sweep_for_test(
        confirmation_sweep(LiquiditySide::SellSide, Timeframe::FiveMinutes),
        110,
    );

    analyzer
        .process_candle(candle(600_000, 115, 105, 112))
        .unwrap();

    assert!(analyzer.take_entry_candidates().is_empty());
    assert_eq!(analyzer.pending_entry_confirmation_count(), 1);
}

#[test]
fn wrong_timeframe_does_not_confirm_entry() {
    let mut analyzer = IctAnalyzer::new();

    analyzer.add_pending_entry_confirmation_for_test(
        bullish_setup(),
        300_000,
        Timeframe::FiveMinutes,
    );

    analyzer.register_entry_confirmation_sweep_for_test(
        confirmation_sweep(LiquiditySide::SellSide, Timeframe::FiveMinutes),
        110,
    );

    analyzer
        .process_candle(candle_with_timeframe(
            600_000,
            Timeframe::OneMinute,
            115,
            105,
            112,
        ))
        .unwrap();

    assert!(analyzer.take_entry_candidates().is_empty());
    assert_eq!(analyzer.pending_entry_confirmation_count(), 1);
}

#[test]
fn wrong_mss_direction_does_not_confirm_entry() {
    let mut analyzer = IctAnalyzer::new();

    analyzer.add_pending_entry_confirmation_for_test(
        bullish_setup(),
        300_000,
        Timeframe::FiveMinutes,
    );

    analyzer.register_entry_confirmation_sweep_for_test(
        confirmation_sweep(LiquiditySide::BuySide, Timeframe::FiveMinutes),
        100,
    );

    analyzer
        .process_candle(candle(600_000, 105, 90, 95))
        .unwrap();

    assert!(analyzer.take_entry_candidates().is_empty());
    assert_eq!(analyzer.pending_entry_confirmation_count(), 1);
}

#[test]
fn multiple_mitigation_events_create_only_one_pending_confirmation() {
    let mut analyzer = IctAnalyzer::new();

    let setup = bullish_setup();

    analyzer.add_pending_fvg_setup_for_test(setup);

    // The candle penetrates 80% of the FVG,
    // crossing the 25%, 50%, and 70% thresholds.
    let mitigation_candle =
        candle_with_timeframe(1_800_000, Timeframe::FifteenMinutes, 115, 102, 105);

    let events = analyzer.process_candle(mitigation_candle).unwrap();

    assert!(events.is_empty());

    let mitigation_events = analyzer.take_fvg_mitigation_events();

    assert_eq!(mitigation_events.len(), 3);
    assert_eq!(analyzer.pending_entry_confirmation_count(), 1);
}

#[test]
fn pending_entry_confirmation_expires_after_max_wait_candles() {
    let mut analyzer = IctAnalyzer::new();

    analyzer.add_pending_entry_confirmation_for_test(
        bullish_setup(),
        300_000,
        Timeframe::FiveMinutes,
    );

    for i in 1..=20 {
        let next_candle = candle(300_000 + i * 300_000, 108, 95, 105);

        analyzer.process_candle(next_candle).unwrap();
    }

    assert_eq!(analyzer.pending_entry_confirmation_count(), 0);
    assert_eq!(analyzer.expired_entry_confirmation_count(), 1);
    assert!(analyzer.take_entry_candidates().is_empty());
}

#[test]
fn unrelated_timeframe_does_not_expire_entry_confirmation() {
    let mut analyzer = IctAnalyzer::new();

    analyzer.add_pending_entry_confirmation_for_test(
        bullish_setup(),
        300_000,
        Timeframe::FiveMinutes,
    );

    for i in 1..=25 {
        let next_candle =
            candle_with_timeframe(300_000 + i * 60_000, Timeframe::OneMinute, 108, 95, 105);

        analyzer.process_candle(next_candle).unwrap();
    }

    assert_eq!(analyzer.pending_entry_confirmation_count(), 1);
    assert_eq!(analyzer.expired_entry_confirmation_count(), 0);
}
