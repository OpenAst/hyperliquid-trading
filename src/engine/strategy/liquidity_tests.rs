use super::liquidity::{LiquiditySide, LiquidityTracker};
use super::swings::{SwingPoint, SwingType};

use crate::engine::market_data::candles::{Candle, Timeframe};

fn create_swing(swing_type: SwingType, price: u64) -> SwingPoint {
    SwingPoint {
        symbol: "BTC".to_string(),
        timeframe: Timeframe::FiveMinutes,
        swing_type,
        price,
        candle_time: 300_000,
        confirmed_at: 900_000,
    }
}

fn create_candle(start: u64, high: u64, low: u64, close: u64) -> Candle {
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
fn detects_buy_side_liquidity_sweep() {
    let mut tracker = LiquidityTracker::new();

    tracker.add_swing(create_swing(SwingType::High, 110));

    let candle = create_candle(900_000, 115, 105, 108);

    let sweeps = tracker.process_candle(&candle);

    assert_eq!(sweeps.len(), 1);
    assert_eq!(sweeps[0].side, LiquiditySide::BuySide);
    assert_eq!(sweeps[0].level_price, 110);
    assert_eq!(sweeps[0].sweep_price, 115);

    assert!(tracker.active_levels().is_empty());
    assert_eq!(tracker.detected_sweeps().len(), 1);
}

#[test]
fn detects_sell_side_liquidity_sweep() {
    let mut tracker = LiquidityTracker::new();

    tracker.add_swing(create_swing(SwingType::Low, 90));

    let candle = create_candle(900_000, 95, 85, 92);

    let sweeps = tracker.process_candle(&candle);

    assert_eq!(sweeps.len(), 1);
    assert_eq!(sweeps[0].side, LiquiditySide::SellSide);
    assert_eq!(sweeps[0].level_price, 90);
    assert_eq!(sweeps[0].sweep_price, 85);
}

#[test]
fn does_not_detect_sweep_before_swing_confirmation() {
    let mut tracker = LiquidityTracker::new();

    tracker.add_swing(create_swing(SwingType::High, 110));

    let candle = create_candle(600_000, 115, 105, 108);

    let sweeps = tracker.process_candle(&candle);

    assert!(sweeps.is_empty());
}

#[test]
fn does_not_detect_sweep_when_price_does_not_return_below_level() {
    let mut tracker = LiquidityTracker::new();

    tracker.add_swing(create_swing(SwingType::High, 110));

    let candle = create_candle(900_000, 115, 105, 112);

    let sweeps = tracker.process_candle(&candle);

    assert!(sweeps.is_empty());
    assert_eq!(tracker.active_levels().len(), 1);
}
