use serde::Deserialize;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::connect_async;
use futures_util::{SinkExt, StreamExt};

#[derive(Debug, Deserialize)]
pub struct PriceLevel {
  pub px: String,
  pub sz: String,
  pub n: u64,
}

#[derive(Debug, Deserialize)]
pub struct L2BookResponse {
  pub coin: String,
  pub time: u64,
  pub levels: Vec<Vec<PriceLevel>>,
}

#[derive(Debug, Deserialize)]
pub struct WebSocketMessage {
    pub channel: String,
    pub data: L2BookResponse,
}

#[derive(Debug)]
pub struct MarketPriceLevel {
    pub price: u64,
    pub quantity: u64,
    pub order_count: u64,
}

#[derive(Debug)]
pub struct MarketBookSnapshot {
  pub coin: String,
  pub timestamp: u64,
  pub bids: Vec<MarketPriceLevel>,
  pub asks: Vec<MarketPriceLevel>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum DecimalConversionError {
  EmptyInput,
  InvalidFormat,
  InvalidBookStructure,
  TooManyDecimalPlaces {
    allowed: u32,
    received: usize,
  },
  Overflow,
}

impl std::fmt::Display for DecimalConversionError {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self {
      Self::EmptyInput => write!(f, "Decimal input is empty"),
      Self::InvalidFormat => write!(f, "Invalid decimal format"),
      Self::InvalidBookStructure => write!(f, "Invalid book structure, missing fields."),
      Self::TooManyDecimalPlaces { allowed, received } => {
        write!(
          f,
          "Expected at most {allowed} decimal places, received {received}"
        )
      },
      Self::Overflow => write!(f, "Decimal value exceeds supported range."),
    }
  }
}

impl std::error::Error for DecimalConversionError {}

impl PriceLevel {
  pub fn to_market_price_level(
    &self,
    price_decimals: u32,
    quantity_decimals: u32,
  ) -> Result<MarketPriceLevel, DecimalConversionError> {
    let price = parse_scaled_decimal(
      self.px.as_str(),
      price_decimals,
    )?;

    let quantity = parse_scaled_decimal(
      &self.sz,
      quantity_decimals,
    )?;

    Ok(MarketPriceLevel {
      price,
      quantity,
      order_count: self.n,
    })
  }
}

impl L2BookResponse {
  pub fn to_market_snapshot(
    &self,
    price_decimals: u32,
    quantity_decimals: u32,
  ) -> Result<MarketBookSnapshot, DecimalConversionError> {

    if self.levels.len() != 2 {
      return Err(DecimalConversionError::InvalidBookStructure);
    }
    let bid_levels = self.levels
      .get(0)
      .ok_or(DecimalConversionError::InvalidBookStructure)?;

    let bids = bid_levels
      .iter()
      .map(|element| {
        element.to_market_price_level(
        price_decimals,
        quantity_decimals,
      )
      })
      .collect::<Result<Vec<MarketPriceLevel>, DecimalConversionError>>()?;
    
    let ask_levels = self.levels
      .get(1)
      .ok_or(DecimalConversionError::InvalidBookStructure)?;

    let asks = ask_levels
      .iter()
      .map(|element| {
          element.to_market_price_level(
              price_decimals,
              quantity_decimals,
          )
      })
      .collect::<Result<Vec<MarketPriceLevel>, DecimalConversionError>>()?;

    Ok(MarketBookSnapshot {
      coin: self.coin.clone(),
      timestamp: self.time,
      bids,
      asks,
    })
  }
}

fn parse_scaled_decimal(
  value: &str,
  decimals: u32,
) -> Result<u64, DecimalConversionError> {

  if value.is_empty() {
    return Err(DecimalConversionError::EmptyInput);
  }

  let (whole, fractional) = match value.split_once(".") {
      Some((whole, fractional)) => (whole, fractional),
      None => (value, ""),
  };

  if whole.is_empty() || !whole.bytes().all(|b| b.is_ascii_digit()) {
    return Err(DecimalConversionError::InvalidFormat);
  }

  if value.contains('.') {
    if fractional.is_empty()
        || !fractional.bytes().all(|b| b.is_ascii_digit())
    {
      return Err(DecimalConversionError::InvalidFormat);
    }
  }

  if fractional.len() > decimals as usize {
    return Err(DecimalConversionError::TooManyDecimalPlaces {
      allowed: decimals,
      received: fractional.len(),
    });
  }

  let scale = 10_u64
    .checked_pow(decimals)
    .ok_or(DecimalConversionError::Overflow)?;

  let whole_number: u64 = whole
    .parse::<u64>()
    .map_err(|_| DecimalConversionError::Overflow)?;

  let fraction: u64 = if fractional.is_empty() {
    0
  } else {
    fractional
      .parse()
      .map_err(|_| DecimalConversionError::InvalidFormat)?
  };

  let missing_digits = decimals - fractional.len() as u32;

  let fractional_scale = 10_u64
    .checked_pow(missing_digits)
    .ok_or(DecimalConversionError::Overflow)?;

  let scaled_fraction = fraction
    .checked_mul(fractional_scale)
    .ok_or(DecimalConversionError::Overflow)?;

  // Scale whole-number portion.
  let scaled_whole = whole_number
    .checked_mul(scale)
    .ok_or(DecimalConversionError::Overflow)?;

  // Combine both portions.
  scaled_whole
    .checked_add(scaled_fraction)
    .ok_or(DecimalConversionError::Overflow)

}

pub async fn fetch_l2_book(
    coin: &str,
) -> Result<L2BookResponse, Box<dyn std::error::Error>> {
  let client = reqwest::Client::new();

  let response = client
      .post("https://api.hyperliquid.xyz/info")
      .json(&serde_json::json!({
        "type": "l2Book",
        "coin": coin
      }))
      .send()
      .await?;
  let response = response.error_for_status()?;

  let book = response.json::<L2BookResponse>().await?;

  Ok(book)
}

pub async fn connect_websocket() -> Result<(), Box<dyn std::error::Error>> {
  let url = "wss://api.hyperliquid.xyz/ws";

  let (mut ws_stream, response) = connect_async(url).await?;

  println!("Connected to Hyperliquid!");
  println!("HTTP status: {}", response.status());

  let subscription = serde_json::json!({
    "method": "subscribe",
    "subscription": {
      "type": "l2Book",
      "coin": "BTC",
    }
  });

  ws_stream
    .send(Message::Text(subscription.to_string().into()))
    .await?;
  
  let mut received_books = 0;

  while let Some(message) = ws_stream.next().await {
    let message = message?;
    
    match message {
      Message::Text(text) => {
        let value: serde_json::Value = serde_json::from_str(&text)?;
        
        let channel = value["channel"].as_str().unwrap_or("");
        
        if channel == "l2Book" {
          let parsed: WebSocketMessage = serde_json::from_value(value)?;
          
          println!("Channel: {}", parsed.channel);
          println!("Coin: {}", parsed.data.coin);

          received_books += 1;
      
          if received_books >= 3 {
            break;
          }
        }

      }
      _ => {}
    }
  }

  Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[tokio::test]
    async fn test_websocket_connection() {
      connect_websocket().await.unwrap();

      println!("The connection test passd!");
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
        assert_eq!(
          parse_scaled_decimal(input, decimals).unwrap(),
          expected
        );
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
      assert_eq!(
          parse_scaled_decimal("0.001", 3),
          Ok(1)
      );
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
      assert_eq!(
          parse_scaled_decimal("10", 0),
          Ok(10)
      );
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

      let snapshot = book.to_market_snapshot(3, 3).unwrap();

      assert_eq!(snapshot.coin, "BTC");
      assert_eq!(snapshot.timestamp, 1754450974231);

      assert_eq!(snapshot.bids.len(), 2);
      assert_eq!(snapshot.asks.len(), 2);

      assert_eq!(snapshot.bids[0].price, 90_000_000);
      assert_eq!(snapshot.bids[0].quantity, 2_500);

      assert_eq!(snapshot.asks[0].price, 90_010_000);
      assert_eq!(snapshot.asks[0].quantity, 1_800);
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
    fn test_snapshot_rejects_missing_bids() {
      let book = L2BookResponse {
          coin: "BTC".to_string(),
          time: 12345,
          levels: vec![],
      };

      assert_eq!(
          book.to_market_snapshot(3, 3).unwrap_err(),
          DecimalConversionError::InvalidBookStructure
      );
    }

    #[test]
    fn test_snapshot_rejects_missing_asks() {
      let book = L2BookResponse {
          coin: "BTC".to_string(),
          time: 12345,
          levels: vec![
              vec![],
          ],
      };

      assert_eq!(
          book.to_market_snapshot(3, 3).unwrap_err(),
          DecimalConversionError::InvalidBookStructure
      );
    }

    #[test]
    fn test_snapshot_rejects_extra_book_side() {
      let book = L2BookResponse {
          coin: "BTC".to_string(),
          time: 12345,
          levels: vec![
              vec![],
              vec![],
              vec![],
          ],
      };

      assert_eq!(
          book.to_market_snapshot(3, 3).unwrap_err(),
          DecimalConversionError::InvalidBookStructure
      );
    }
}