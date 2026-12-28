use crate::exchange::hyperliquid::{
    metadata::PerpPrecision, websocket::is_pong_message, websocket::process_l2_book_message,
};

fn test_precision() -> PerpPrecision {
    PerpPrecision {
        price_decimals: 3,
        quantity_decimals: 3,
    }
}

#[test]
fn test_non_l2book_message_returns_none() {
    let precision = test_precision();

    let message = r#"{
        "channel": "trades",
        "data": []
    }"#;

    let result = process_l2_book_message(message, &precision).unwrap();

    assert_eq!(result, None);
}

#[test]
fn test_malformed_json_returns_error() {
    let precision = test_precision();

    let message = r#"{"channel": "l2Book", "#;

    let result = process_l2_book_message(message, &precision);

    assert!(result.is_err());
}

#[test]
fn test_valid_l2book_message_returns_best_bid_and_ask() {
    let precision = test_precision();

    let message = r#"{
    "channel": "l2Book",
    "data": {
      "coin": "BTC",
      "time": 1754450974231,
      "levels": [
        [
            {"px": "90000", "sz": "2.5", "n": 3},
            {"px": "89990", "sz": "1.8", "n": 2}
        ],
        [
            {"px": "90010", "sz": "1.8", "n": 2},
            {"px": "90020", "sz": "3.0", "n": 4}
        ]
      ]
    }
  }"#;

    let result = process_l2_book_message(message, &precision).unwrap();

    assert_eq!(result, Some((90_000_000, 90_010_000)));
}

#[test]
fn test_empty_ask_side_returns_none() {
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
            []
        ]
    }
  }"#;

    let result = process_l2_book_message(message, &precision).unwrap();

    assert_eq!(result, None);
}

#[test]
fn test_empty_bid_side_returns_none() {
    let precision = test_precision();

    let message = r#"{
    "channel": "l2Book",
    "data": {
        "coin": "BTC",
        "time": 1754450974231,
        "levels": [
            [],
            [
                {"px": "90010", "sz": "1.8", "n": 2}
            ]
        ]
    }
  }"#;

    let result = process_l2_book_message(message, &precision).unwrap();

    assert_eq!(result, None);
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
