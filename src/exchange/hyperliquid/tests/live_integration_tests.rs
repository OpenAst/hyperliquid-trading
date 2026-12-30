use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use tokio::time::timeout;
use tokio_tungstenite::{connect_async, tungstenite::Message};

use crate::exchange::hyperliquid::{
    market_data::{BboResponse, TradeMessage, WebSocketMessage},
    metadata::{fetch_perp_metadata, find_perp_asset, get_perp_precision},
};

#[tokio::test]
#[ignore = "Requires a live internet connection and Hyperliquid WebSocket"]
async fn test_live_btc_market_data_feeds() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    timeout(Duration::from_secs(30), async {
        let coin = "BTC";

        let metadata = fetch_perp_metadata().await?;

        let asset =
            find_perp_asset(&metadata, coin).ok_or("BTC not found in perpetual metadata")?;

        let precision = get_perp_precision(asset).ok_or("Could not determine BTC precision")?;

        let (mut ws_stream, _) = connect_async("wss://api.hyperliquid.xyz/ws").await?;

        // Subscribe to all three public market-data feeds.
        for channel in ["l2Book", "bbo", "trades"] {
            let subscription = serde_json::json!({
              "method": "subscribe",
              "subscription": {
                "type": channel,
                "coin": coin,
              }
            });

            ws_stream
                .send(Message::Text(subscription.to_string().into()))
                .await?;

            println!("Subscribed to {channel}");
        }

        let mut received_l2_book = false;
        let mut received_bbo = false;
        let mut received_trade = false;

        while !(received_l2_book && received_bbo && received_trade) {
            match ws_stream.next().await {
                Some(Ok(Message::Text(text))) => {
                    let value: serde_json::Value = serde_json::from_str(text.as_ref())?;

                    let channel = value["channel"].as_str().unwrap_or("");

                    match channel {
                        "l2Book" => {
                            let message: WebSocketMessage = serde_json::from_value(value)?;

                            let snapshot = message.data.to_market_snapshot(&precision)?;

                            let best_bid = snapshot.bids.first().ok_or("L2 book has no bids")?;

                            let best_ask = snapshot.asks.first().ok_or("L2 book has no asks")?;

                            assert!(best_bid.price < best_ask.price);

                            println!(
                                "\nL2 BOOK: bid={}, ask={}, levels={}/{}",
                                best_bid.price,
                                best_ask.price,
                                snapshot.bids.len(),
                                snapshot.asks.len()
                            );

                            received_l2_book = true;
                        }

                        "bbo" => {
                            let response: BboResponse =
                                serde_json::from_value(value["data"].clone())?;

                            assert_eq!(response.coin, coin);

                            if let (Some(bid), Some(ask)) = (&response.bbo[0], &response.bbo[1]) {
                                let bid_price =
                                    crate::exchange::hyperliquid::conversion::parse_scaled_decimal(
                                        &bid.px,
                                        precision.price_decimals,
                                    )?;

                                let ask_price =
                                    crate::exchange::hyperliquid::conversion::parse_scaled_decimal(
                                        &ask.px,
                                        precision.price_decimals,
                                    )?;

                                assert!(bid_price < ask_price);

                                println!(
                                    "\nBBO: bid={} ({}), ask={} ({})",
                                    bid_price, bid.sz, ask_price, ask.sz
                                );

                                received_bbo = true;
                            }
                        }

                        "trades" => {
                            let trades: Vec<TradeMessage> =
                                serde_json::from_value(value["data"].clone())?;

                            for trade in &trades {
                                assert_eq!(trade.coin, coin);
                                assert!(trade.side == "B" || trade.side == "A");

                                let price =
                                    crate::exchange::hyperliquid::conversion::parse_scaled_decimal(
                                        &trade.px,
                                        precision.price_decimals,
                                    )?;

                                let quantity =
                                    crate::exchange::hyperliquid::conversion::parse_scaled_decimal(
                                        &trade.sz,
                                        precision.quantity_decimals,
                                    )?;

                                assert!(price > 0);
                                assert!(quantity > 0);

                                println!(
                                    "\nTRADE: side={}, price={}, quantity={}, tid={}",
                                    trade.side, price, quantity, trade.tid
                                );

                                received_trade = true;
                            }
                        }

                        _ => {}
                    }
                }

                Some(Ok(Message::Close(_))) => {
                    return Err("Hyperliquid closed the connection".into());
                }

                Some(Err(error)) => return Err(error.into()),

                None => return Err("WebSocket stream ended unexpectedly".into()),

                Some(Ok(_)) => {}
            }
        }

        ws_stream.close(None).await?;

        println!("\nAll three live market-data feeds received successfully.");

        Ok(())
    })
    .await?
}
