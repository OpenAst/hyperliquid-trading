use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::{connect_async, tungstenite::Message};

use super::metadata::fetch_perp_metadata;
use super::metadata::{find_perp_asset, get_perp_precision};
use super::market_data::WebSocketMessage;


pub(crate) fn process_l2_book_message(
    text: &str,
    precision: &super::metadata::PerpPrecision,
) -> Result<Option<(u64, u64)>, Box<dyn std::error::Error>> {
  let value: serde_json::Value = serde_json::from_str(text)?;

  let channel = value["channel"].as_str().unwrap_or("");

  if channel != "l2Book" {
      return Ok(None);
  }

  let parsed: WebSocketMessage = serde_json::from_value(value)?;

  let snapshot = parsed.data.to_market_snapshot(precision)?;

  let Some(best_bid) = snapshot.bids.first() else {
      return Ok(None);
  };

  let Some(best_ask) = snapshot.asks.first() else {
      return Ok(None);
  };

  Ok(Some((best_bid.price, best_ask.price)))
}

pub async fn connect_websocket(
  coin: &str,
) -> Result<(), Box<dyn std::error::Error>> {
  let url = "wss://api.hyperliquid.xyz/ws";
  let coin = coin.to_ascii_uppercase();

  // Fetch metadata once.
  let metadata = fetch_perp_metadata().await?;

  let asset = find_perp_asset(&metadata, &coin)
    .ok_or_else(|| {
      std::io::Error::new(
        std::io::ErrorKind::NotFound,
        format!("{coin} metadata not found"),
      )
    })?;

  let precision = get_perp_precision(asset)
    .ok_or_else(|| {
      std::io::Error::new(
        std::io::ErrorKind::InvalidData,
        format!("Invalid {coin} precision metadata"),
      )
    })?;

  // Reconnection loop.
  loop {
    println!("Connecting to Hyperliquid...");

    let connection = connect_async(url).await;

    let (mut ws_stream, response) = match connection {
      Ok(connection) => connection,
      Err(error) => {
        eprintln!("Connection failed: {error}");
        tokio::time::sleep(
          std::time::Duration::from_secs(5)
        ).await;
        continue;
      }
    };

    println!("Connected to Hyperliquid!");
    println!("HTTP status: {}", response.status());

    let subscription = serde_json::json!({
      "method": "subscribe",
      "subscription": {
        "type": "l2Book",
        "coin": &coin,
      }
    });

    if let Err(error) = ws_stream
      .send(Message::Text(subscription.to_string().into()))
      .await
    {
      eprintln!("Subscription failed: {error}");

      tokio::time::sleep(
        std::time::Duration::from_secs(5)
      ).await;

      continue;
    }

    // Receive market data.
    while let Some(message) = ws_stream.next().await {
      match message {
        Ok(Message::Text(text)) => {
          if let Some((best_bid, best_ask)) =
            process_l2_book_message(&text, &precision)?
          {
            println!("Coin: {coin}");
            println!("Best bid: {best_bid}");
            println!("Best ask: {best_ask}");

            match best_ask.checked_sub(best_bid) {
              Some(spread) => println!("Spread: {spread}"),
              None => println!("Spread unavailable: crossed order book"),
            }
          }
        }

        Ok(Message::Close(_)) => {
          println!("WebSocket closed by server.");
          break;
        }

        Ok(_) => {}

        Err(error) => {
          eprintln!("WebSocket error: {error}");
          break;
        }
      }
    }

    println!("WebSocket disconnected. Reconnecting in 5 seconds...");

    tokio::time::sleep(
      std::time::Duration::from_secs(5)
    ).await;
  }
}
