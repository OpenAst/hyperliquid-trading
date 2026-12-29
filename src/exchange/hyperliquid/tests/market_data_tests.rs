use crate::exchange::hyperliquid::market_data::{BboResponse, TradeMessage};
use crate::exchange::hyperliquid::*;

#[test]
fn test_deserialize_price_level() {
    let json = r#"{
            "px": "90000",
            "sz": "2.5",
            "n": 3
        }"#;

    let level: PriceLevel = serde_json::from_str(json).unwrap();

    assert_eq!(level.px, "90000");
    assert_eq!(level.sz, "2.5");
    assert_eq!(level.n, 3);
}

#[test]
fn test_deserialize_l2_book_response() {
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

    assert_eq!(book.coin, "BTC");
    assert_eq!(book.time, 1754450974231);
    assert_eq!(book.levels[0].len(), 2);
    assert_eq!(book.levels[1].len(), 2);
    assert_eq!(book.levels[0][0].px, "90000");
    assert_eq!(book.levels[1][0].px, "90010");
}

#[tokio::test]
async fn test_fetch_l2_book() {
    let book = fetch_l2_book("BTC").await.unwrap();

    println!("Number of levels arrays: {}", book.levels.len());

    if book.levels.len() >= 2 {
        println!("Bid levels: {}", book.levels[0].len());
        println!("Ask levels: {}", book.levels[1].len());
    }

    println!("{:#?}", book);
}

#[test]
fn test_deserialize_websocket_message() {
    let json = r#"
      {
          "channel": "l2Book",
          "data": {
              "coin": "BTC",
              "time": 1798108413181,
              "levels": [
                  [
                      {"px": "48291.0", "sz": "17.54851", "n": 57}
                  ],
                  [
                      {"px": "48292.0", "sz": "0.88254", "n": 9}
                  ]
              ]
          }
      }
      "#;

    let message: WebSocketMessage = serde_json::from_str(json).unwrap();

    assert_eq!(message.channel, "l2Book");
    assert_eq!(message.data.coin, "BTC");
    assert_eq!(message.data.levels.len(), 2);
    assert_eq!(message.data.levels[0][0].px, "48291.0");
}

#[test]
fn test_deserialize_bbo_response() {
    let json = r#"
  {
    "coin": "BTC",
    "time": 1798487899538,
    "bbo": [
      {"px": "48557", "sz": "0.85", "n": 3},
      {"px": "48558", "sz": "0.72", "n": 2}
    ]
  }
  "#;

    let response: BboResponse = serde_json::from_str(json).unwrap();

    assert_eq!(response.coin, "BTC");
    assert_eq!(response.bbo[0].as_ref().unwrap().px, "48557");
    assert_eq!(response.bbo[1].as_ref().unwrap().px, "48558");
}

#[test]
fn test_deserialize_trade_message() {
    let json = r#"
  {
    "coin": "BTC",
    "side": "B",
    "px": "48557",
    "sz": "0.01",
    "time": 1798487899538,
    "hash": "test_hash",
    "tid": 123456,
    "users": [
      "0x1111111111111111111111111111111111111111",
      "0x2222222222222222222222222222222222222222"
    ]
  }
  "#;

    let trade: TradeMessage = serde_json::from_str(json).unwrap();

    assert_eq!(trade.coin, "BTC");
    assert_eq!(trade.side, "B");
    assert_eq!(trade.px, "48557");
    assert_eq!(trade.sz, "0.01");
    assert_eq!(trade.tid, 123456);
    assert_eq!(trade.users.len(), 2);
}
