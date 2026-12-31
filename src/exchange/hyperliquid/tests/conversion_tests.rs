use crate::engine::market_data::candles::{Candle, Timeframe};
use crate::engine::market_data::events::AggressorSide;
use crate::exchange::hyperliquid::conversion::CandleConversionError;
use crate::exchange::hyperliquid::market_data::CandleSnapshot;
use crate::exchange::hyperliquid::market_data::{BboResponse, TradeMessage};
use crate::exchange::hyperliquid::metadata::PerpPrecision;
use crate::exchange::hyperliquid::*;

fn test_precision() -> PerpPrecision {
    PerpPrecision {
        price_decimals: 3,
        quantity_decimals: 3,
    }
}

#[test]
fn test_parse_scaled_decimal() {
    let cases = [
        ("47215.25", 3, 47_215_250),
        ("2.5", 3, 2_500),
        ("10", 3, 10_000),
        ("10.125", 3, 10_125),
        ("10.25", 2, 1_025),
    ];

    for (input, decimals, expected) in cases {
        assert_eq!(parse_scaled_decimal(input, decimals).unwrap(), expected);
    }
}

#[test]
fn test_parse_scaled_decimal_rejects_excess_precision() {
    let result = parse_scaled_decimal("10.1234", 3);

    assert_eq!(
        result,
        Err(DecimalConversionError::TooManyDecimalPlaces {
            allowed: 3,
            received: 4,
        })
    );
}

#[test]
fn test_parse_scaled_decimal_rejects_invalid_input() {
    assert_eq!(
        parse_scaled_decimal("abc", 3),
        Err(DecimalConversionError::InvalidFormat)
    );

    assert_eq!(
        parse_scaled_decimal("", 3),
        Err(DecimalConversionError::EmptyInput)
    );
}

#[test]
fn test_parse_scaled_decimal_detects_overflow() {
    assert_eq!(
        parse_scaled_decimal("18446744073709551615", 1),
        Err(DecimalConversionError::Overflow)
    );
}

#[test]
fn test_parse_scaled_decimal_small_fraction() {
    assert_eq!(parse_scaled_decimal("0.001", 3), Ok(1));
}

#[test]
fn test_parse_scaled_decimal_rejects_trailing_decimal_point() {
    assert_eq!(
        parse_scaled_decimal("10.", 3),
        Err(DecimalConversionError::InvalidFormat)
    );
}

#[test]
fn test_parse_scaled_decimal_zero_precision() {
    assert_eq!(parse_scaled_decimal("10", 0), Ok(10));
}

#[test]
fn test_convert_l2_book_to_market_snapshot() {
    let json = r#"{
          "coin": "BTC",
          "time": 1754450974231,
          "levels": [
              [
                  {"px": "90000", "sz": "2.5", "n": 3},
                  {"px": "89990", "sz": "1.2", "n": 2}
              ],
              [
                  {"px": "90010", "sz": "1.8", "n": 2},
                  {"px": "90020", "sz": "3.1", "n": 4}
              ]
          ]
      }"#;

    let book: L2BookResponse = serde_json::from_str(json).unwrap();
    let precision = test_precision();
    let snapshot = book.to_market_snapshot(&precision).unwrap();

    assert_eq!(snapshot.symbol, "BTC");
    assert_eq!(snapshot.timestamp, 1754450974231);

    assert_eq!(snapshot.bids.len(), 2);
    assert_eq!(snapshot.asks.len(), 2);

    assert_eq!(snapshot.bids[0].price, 90_000_000);
    assert_eq!(snapshot.bids[0].quantity, 2_500);

    assert_eq!(snapshot.asks[0].price, 90_010_000);
    assert_eq!(snapshot.asks[0].quantity, 1_800);
}

#[test]
fn test_snapshot_rejects_missing_bids() {
    let book = L2BookResponse {
        coin: "BTC".to_string(),
        time: 12345,
        levels: vec![],
    };
    let precision = test_precision();

    assert_eq!(
        book.to_market_snapshot(&precision).unwrap_err(),
        DecimalConversionError::InvalidBookStructure
    );
}

#[test]
fn test_snapshot_rejects_missing_asks() {
    let book = L2BookResponse {
        coin: "BTC".to_string(),
        time: 12345,
        levels: vec![vec![]],
    };

    let precision = test_precision();

    assert_eq!(
        book.to_market_snapshot(&precision).unwrap_err(),
        DecimalConversionError::InvalidBookStructure
    );
}

#[test]
fn test_snapshot_rejects_extra_book_side() {
    let book = L2BookResponse {
        coin: "BTC".to_string(),
        time: 12345,
        levels: vec![vec![], vec![], vec![]],
    };

    let precision = test_precision();

    assert_eq!(
        book.to_market_snapshot(&precision).unwrap_err(),
        DecimalConversionError::InvalidBookStructure
    );
}

#[test]
fn test_convert_bbo_response() {
    let response: BboResponse = serde_json::from_str(
        r#"
    {
      "coin": "BTC",
      "time": 1798487899538,
      "bbo": [
        {"px": "48557", "sz": "0.85", "n": 3},
        {"px": "48558", "sz": "0.72", "n": 2}
      ]
    }
    "#,
    )
    .unwrap();

    let precision = test_precision();
    let bbo = response.to_market_bbo(&precision).unwrap();

    assert_eq!(bbo.symbol, "BTC");
    assert!(bbo.bid.is_some());
    assert!(bbo.ask.is_some());

    assert_eq!(bbo.bid.as_ref().unwrap().price, 48557000);
    assert_eq!(bbo.ask.as_ref().unwrap().price, 48558000);
}

#[test]
fn test_convert_bbo_with_missing_side() {
    let response: BboResponse = serde_json::from_str(
        r#"
    {
      "coin": "BTC",
      "time": 1798487899538,
      "bbo": [
        null,
        {"px": "48558", "sz": "0.72", "n": 2}
      ]
    }
    "#,
    )
    .unwrap();

    let precision = test_precision();
    let bbo = response.to_market_bbo(&precision).unwrap();

    assert!(bbo.bid.is_none());
    assert!(bbo.ask.is_some());
}

#[test]
fn test_convert_buy_trade() {
    let trade: TradeMessage = serde_json::from_str(
        r#"
    {
      "coin": "BTC",
      "side": "B",
      "px": "48557",
      "sz": "0.01",
      "time": 1798487899538,
      "hash": "test_hash",
      "tid": 123456,
      "users": ["buyer", "seller"]
    }
    "#,
    )
    .unwrap();

    let precision = test_precision();
    let converted = trade.to_public_trade(&precision).unwrap();

    assert_eq!(converted.symbol, "BTC");
    assert_eq!(converted.price, 48557000);
    assert_eq!(converted.quantity, 10);
    assert_eq!(converted.side, AggressorSide::Buy);
    assert_eq!(converted.trade_id, 123456);
}

#[test]
fn test_convert_sell_trade() {
    let trade: TradeMessage = serde_json::from_str(
        r#"
    {
      "coin": "BTC",
      "side": "A",
      "px": "48557",
      "sz": "0.01",
      "time": 1798487899538,
      "hash": "test_hash",
      "tid": 123456,
      "users": ["buyer", "seller"]
    }
    "#,
    )
    .unwrap();

    let precision = test_precision();
    let converted = trade.to_public_trade(&precision).unwrap();

    assert_eq!(converted.side, AggressorSide::Sell);
}

#[test]
fn test_convert_trade_rejects_invalid_side() {
    let trade: TradeMessage = serde_json::from_str(
        r#"
    {
      "coin": "BTC",
      "side": "X",
      "px": "48557",
      "sz": "0.01",
      "time": 1798487899538,
      "hash": "test_hash",
      "tid": 123456,
      "users": ["buyer", "seller"]
    }
    "#,
    )
    .unwrap();

    let precision = test_precision();

    assert!(trade.to_public_trade(&precision).is_err());
}

fn test_snapshot() -> CandleSnapshot {
    CandleSnapshot {
        close_time: 299_999,
        c: "101.0".to_string(),
        h: "105.0".to_string(),
        i: "5m".to_string(),
        l: "99.0".to_string(),
        n: 12,
        o: "100.0".to_string(),
        s: "BTC".to_string(),
        t: 0,
        v: "2.500".to_string(),
    }
}

#[test]
fn converts_snapshot_into_internal_candle() {
    let snapshot = test_snapshot();

    let candle = snapshot
        .to_candle("BTC", Timeframe::FiveMinutes, &test_precision())
        .unwrap();

    assert_eq!(
        candle,
        Candle {
            symbol: "BTC".to_string(),
            timeframe: Timeframe::FiveMinutes,
            start_time: 0,
            end_time: 300_000,
            open: 100_000,
            high: 105_000,
            low: 99_000,
            close: 101_000,
            volume: 2_500,
            trade_count: 12,
        }
    );
}

#[test]
fn rejects_wrong_symbol() {
    let snapshot = test_snapshot();

    let result = snapshot.to_candle("ETH", Timeframe::FiveMinutes, &test_precision());

    assert_eq!(result, Err(CandleConversionError::WrongSymbol));
}

#[test]
fn rejects_wrong_interval() {
    let snapshot = test_snapshot();

    let result = snapshot.to_candle("BTC", Timeframe::FifteenMinutes, &test_precision());

    assert_eq!(result, Err(CandleConversionError::WrongInterval));
}

#[test]
fn rejects_invalid_ohlc() {
    let mut snapshot = test_snapshot();
    snapshot.h = "98.0".to_string();

    let result = snapshot.to_candle("BTC", Timeframe::FiveMinutes, &test_precision());

    assert_eq!(result, Err(CandleConversionError::InvalidOhlc));
}
