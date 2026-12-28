use std::time::Duration;

use futures_util::SinkExt;
use futures_util::StreamExt;
use tokio::time::timeout;
use tokio_tungstenite::{connect_async, tungstenite::Message};

use crate::exchange::hyperliquid::{
  metadata::{fetch_perp_metadata, find_perp_asset, get_perp_precision},
  websocket::process_l2_book_message,
};

#[tokio::test]
#[ignore = "Requires a live internet connection and Hyperliquid WebSocket"]
async fn test_live_btc_order_book() -> Result<(), Box<dyn std::error::Error>> {
  timeout(Duration::from_secs(20), async {
    let coin = "BTC";

    // Fetch actual asset metadata from Hyperliquid.
    let metadata = fetch_perp_metadata().await?;

    let asset = find_perp_asset(&metadata, coin)
      .ok_or("BTC was not found in Hyperliquid perpetual metadata")?;

    let precision = get_perp_precision(asset)
      .ok_or("Could not determine BTC precision")?;

    // Connect to the actual Hyperliquid WebSocket.
    let (mut ws_stream, _) =
      connect_async("wss://api.hyperliquid.xyz/ws").await?;

    // Subscribe to BTC's live L2 order book.
    let subscription = serde_json::json!({
      "method": "subscribe",
      "subscription": {
        "type": "l2Book",
        "coin": coin,
      }
    });

    ws_stream
      .send(Message::Text(subscription.to_string().into()))
      .await?;

    // Wait for an actual L2 book update.
    loop {
      match ws_stream.next().await {
        Some(Ok(Message::Text(text))) => {
          if let Some((best_bid, best_ask)) =
            process_l2_book_message(text.as_ref(), &precision)?
          {
            println!("Received live BTC order book:");
            println!("Best bid: {best_bid}");
            println!("Best ask: {best_ask}");

            assert!(best_bid > 0, "Best bid must be positive");
            assert!(best_ask > 0, "Best ask must be positive");
            assert!(
              best_bid < best_ask,
              "Best bid should be below best ask"
            );

            return Ok(());
          }
        }

        Some(Ok(Message::Close(_))) => {
          return Err("Hyperliquid closed the WebSocket connection".into());
        }

        Some(Err(error)) => return Err(error.into()),

        None => return Err("WebSocket stream ended unexpectedly".into()),

        Some(Ok(_)) => {}
      }
    }
  })
  .await?
}