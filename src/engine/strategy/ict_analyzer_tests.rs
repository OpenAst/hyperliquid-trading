use super::ict_analyzer::IctAnalyzer;
use super::liquidity::LiquiditySide;

use crate::engine::market_data::candles::{Candle, Timeframe};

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
