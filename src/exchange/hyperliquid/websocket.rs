use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::{connect_async, tungstenite::Message};

use super::metadata::fetch_perp_metadata;
use super::metadata::{find_perp_asset, get_perp_precision};
use super::market_data::WebSocketMessage;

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

  let metadata = fetch_perp_metadata().await?;

  let btc = find_perp_asset(&metadata, "BTC")
      .ok_or_else(|| {
        std::io::Error::new(
          std::io::ErrorKind::NotFound,
          "BTC metadata not found",
        )
      })?;
  
  let precision = get_perp_precision(btc)
      .ok_or_else(|| {
        std::io::Error::new(
          std::io::ErrorKind::InvalidData,
          "Invalid BTC precision metadata",
        )
      })?;

  while let Some(message) = ws_stream.next().await {
    let message = message?;
    
    match message {
      Message::Text(text) => {
        let value: serde_json::Value = serde_json::from_str(&text)?;
        
        let channel = value["channel"].as_str().unwrap_or("");
        
        if channel == "l2Book" {
          let parsed: WebSocketMessage = serde_json::from_value(value)?;
          
          let snapshot = parsed.data.to_market_snapshot(&precision)?;

          let Some(best_bid) = snapshot.bids.first() else {
            continue;
          };

          let Some(best_ask) = snapshot.asks.first() else {
            continue;
          };
          
          println!("Channel: {}", parsed.channel);
          println!("Coin: {}", parsed.data.coin);

          println!("Best bid: {}", best_bid.price);
          println!("Best ask: {}", best_ask.price);

          let spread = best_ask.price - best_bid.price;
          println!("Spread: {}", spread);  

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

