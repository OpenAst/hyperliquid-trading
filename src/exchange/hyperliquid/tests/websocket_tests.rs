use crate::engine::market_data::events::{AggressorSide, MarketEvent};

use crate::exchange::hyperliquid::{
    metadata::PerpPrecision,
    websocket::{is_pong_message, parse_market_events},
};

fn test_precision() -> PerpPrecision {
    PerpPrecision {
        price_decimals: 3,
        quantity_decimals: 3,
    }
}

#[test]
fn test_pong_message_is_recognised() {
    let message = r#"{"channel": "pong"}"#;

    assert!(is_pong_message(message).unwrap());
}

#[test]
fn test_non_pong_message_is_not_recognised() {
    let message = r#"{"channel": "l2Book"}"#;

    assert!(!is_pong_message(message).unwrap());
}

#[test]
fn test_parse_l2book_message_returns_order_book_event() {
    let precision = test_precision();

    let message = r#"{
    "channel": "l2Book",
    "data": {
      "coin": "BTC",
      "time": 1754450974231,
      "levels": [
        [
          {"px": "90000", "sz": "2.5", "n": 3}
        ],
        [
          {"px": "90010", "sz": "1.8", "n": 2}
        ]
      ]
    }
  }"#;

    let events = parse_market_events(message, &precision).unwrap();

    assert_eq!(events.len(), 1);

    match &events[0] {
        MarketEvent::OrderBook(snapshot) => {
            assert_eq!(snapshot.symbol, "BTC");
            assert_eq!(snapshot.timestamp, 1754450974231);
            assert_eq!(snapshot.bids[0].price, 90_000_000);
            assert_eq!(snapshot.asks[0].price, 90_010_000);
        }
        _ => panic!("Expected an order book event"),
    }
}

#[test]
fn test_parse_bbo_message_returns_bbo_event() {
    let precision = test_precision();

    let message = r#"{
    "channel": "bbo",
    "data": {
      "coin": "BTC",
      "time": 1754450974231,
      "bbo": [
        {"px": "90000", "sz": "2.5", "n": 3},
        {"px": "90010", "sz": "1.8", "n": 2}
      ]
    }
  }"#;

    let events = parse_market_events(message, &precision).unwrap();

    assert_eq!(events.len(), 1);

    match &events[0] {
        MarketEvent::Bbo(bbo) => {
            assert_eq!(bbo.symbol, "BTC");
            assert_eq!(bbo.bid.as_ref().unwrap().price, 90_000_000);
            assert_eq!(bbo.ask.as_ref().unwrap().price, 90_010_000);
        }
        _ => panic!("Expected a BBO event"),
    }
}

#[test]
fn test_parse_trades_message_returns_multiple_trade_events() {
    let precision = test_precision();

    let message = r#"{
    "channel": "trades",
    "data": [
      {
        "coin": "BTC",
        "side": "B",
        "px": "90000",
        "sz": "0.5",
        "time": 1754450974231,
        "hash": "abc123",
        "tid": 101,
        "users": ["user1", "user2"]
      },
      {
        "coin": "BTC",
        "side": "A",
        "px": "90010",
        "sz": "0.3",
        "time": 1754450974232,
        "hash": "def456",
        "tid": 102,
        "users": ["user3", "user4"]
      }
    ]
  }"#;

    let events = parse_market_events(message, &precision).unwrap();

    assert_eq!(events.len(), 2);

    match &events[0] {
        MarketEvent::Trade(trade) => {
            assert_eq!(trade.trade_id, 101);
            assert_eq!(trade.side, AggressorSide::Buy);
            assert_eq!(trade.price, 90_000_000);
        }
        _ => panic!("Expected a trade event"),
    }

    match &events[1] {
        MarketEvent::Trade(trade) => {
            assert_eq!(trade.trade_id, 102);
            assert_eq!(trade.side, AggressorSide::Sell);
            assert_eq!(trade.price, 90_010_000);
        }
        _ => panic!("Expected a trade event"),
    }
}

#[test]
fn test_parse_unsupported_channel_returns_empty_events() {
    let precision = test_precision();

    let message = r#"{
    "channel": "subscriptionResponse",
    "data": {}
  }"#;

    let events = parse_market_events(message, &precision).unwrap();

    assert!(events.is_empty());
}

#[test]
fn test_parse_market_events_rejects_malformed_json() {
    let precision = test_precision();

    let message = r#"{"channel": "l2Book", "#;

    let result = parse_market_events(message, &precision);

    assert!(result.is_err());
}
