use futures_util::{SinkExt, StreamExt};
use std::time::Instant;
use tokio::sync::mpsc;
use tokio_tungstenite::{connect_async, tungstenite::Message};

use super::heartbeat::{Heartbeat, PongOutcome};
use super::metadata::fetch_perp_metadata;
use super::metadata::{find_perp_asset, get_perp_precision};

use crate::engine::market_data::events::MarketEvent;

use super::market_data::{BboResponse, L2BookResponse, TradeMessage};
use super::metadata::PerpPrecision;
use crate::engine::market_data::events::QueuedMarketEvent;

pub(crate) fn parse_market_events(
    text: &str,
    precision: &PerpPrecision,
) -> Result<Vec<MarketEvent>, Box<dyn std::error::Error + Send + Sync>> {
    let value: serde_json::Value = serde_json::from_str(text)?;

    let channel = value["channel"].as_str().unwrap_or("");

    let data = &value["data"];

    let mut events = Vec::new();

    match channel {
        "l2Book" => {
            let response: L2BookResponse = serde_json::from_value(data.clone())?;

            let snapshot = response.to_market_snapshot(precision)?;

            events.push(MarketEvent::OrderBook(snapshot));
        }

        "bbo" => {
            let response: BboResponse = serde_json::from_value(data.clone())?;

            let bbo = response.to_market_bbo(precision)?;

            events.push(MarketEvent::Bbo(bbo));
        }

        "trades" => {
            let trades: Vec<TradeMessage> = serde_json::from_value(data.clone())?;

            for trade in trades {
                let public_trade = trade.to_public_trade(precision)?;

                events.push(MarketEvent::Trade(public_trade));
            }
        }

        _ => {}
    }

    Ok(events)
}

pub(crate) fn is_pong_message(text: &str) -> Result<bool, serde_json::Error> {
    let value: serde_json::Value = serde_json::from_str(text)?;

    Ok(value["channel"].as_str() == Some("pong"))
}

pub async fn connect_websocket(
    coin: &str,
    sender: mpsc::Sender<QueuedMarketEvent>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let url = "wss://api.hyperliquid.xyz/ws";
    let coin = coin.to_ascii_uppercase();

    // Fetch metadata once.
    let metadata = fetch_perp_metadata().await?;

    let asset = find_perp_asset(&metadata, &coin).ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("{coin} metadata not found"),
        )
    })?;

    let precision = get_perp_precision(asset).ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("Invalid {coin} precision metadata"),
        )
    })?;

    let mut retry_delay = std::time::Duration::from_secs(1);
    let max_retry_delay = std::time::Duration::from_secs(30);

    // Reconnection loop.
    loop {
        println!("Connecting to Hyperliquid...");

        let connection = connect_async(url).await;

        let (mut ws_stream, response) = match connection {
            Ok(connection) => connection,
            Err(error) => {
                eprintln!("Connection failed: {error}");

                tokio::time::sleep(retry_delay).await;

                retry_delay = (retry_delay * 2).min(max_retry_delay);

                continue;
            }
        };

        println!("Connected to Hyperliquid!");
        println!("HTTP status: {}", response.status());

        let subscriptions = [
            serde_json::json!({
              "method": "subscribe",
              "subscription": {
                "type": "l2Book",
                "coin": &coin,
              }
            }),
            serde_json::json!({
              "method": "subscribe",
              "subscription": {
                "type": "bbo",
                "coin": &coin,
              }
            }),
            serde_json::json!({
              "method": "subscribe",
              "subscription": {
                "type": "trades",
                "coin": &coin,
              }
            }),
        ];

        let mut subscription_failed = false;

        for subscription in subscriptions {
            if let Err(error) = ws_stream
                .send(Message::Text(subscription.to_string().into()))
                .await
            {
                eprintln!("Subscription failed: {error}");
                subscription_failed = true;
                break;
            }
        }

        if subscription_failed {
            tokio::time::sleep(retry_delay).await;
            retry_delay = (retry_delay * 2).min(max_retry_delay);
            continue;
        }

        let (mut ws_sender, mut ws_receiver) = ws_stream.split();

        let mut heartbeat = Heartbeat::new(
            tokio::time::Instant::now(),
            std::time::Duration::from_secs(50),
            std::time::Duration::from_secs(10),
        );

        loop {
            // Check the deadline before processing another message.
            let now = tokio::time::Instant::now();

            if heartbeat.is_timed_out(now) {
                eprintln!("Heartbeat acknowledgement timed out.");
                break;
            }

            // Take snapshots of the heartbeat timing state.
            let next_ping_at = heartbeat.next_ping_at();
            let ping_due = heartbeat.should_send_ping(now);
            let pong_deadline = heartbeat.pong_deadline();

            tokio::select! {
              // Wait until the next ping is due.
              _ = tokio::time::sleep_until(next_ping_at), if ping_due => {
                let ping = serde_json::json!({
                  "method": "ping"
                });

                if let Err(error) = ws_sender
                  .send(Message::Text(ping.to_string().into()))
                  .await
                {
                  eprintln!("Heartbeat send failed: {error}");
                  break;
                }

                // Start the acknowledgement deadline after sending.
                heartbeat.mark_ping_sent(
                  tokio::time::Instant::now()
                );

                println!("Heartbeat ping sent.");
              }

              // Wait for the outstanding Pong deadline.
              _ = async move {
                match pong_deadline {
                  Some(deadline) => {
                    tokio::time::sleep_until(deadline).await;
                  }

                  None => {
                    std::future::pending::<()>().await;
                  }
                }
              } => {
                eprintln!("Heartbeat acknowledgement timed out.");
                break;
              }

              // Receive incoming WebSocket messages.
              message = ws_receiver.next() => {
                match message {
                  Some(Ok(Message::Text(text))) => {
                    match is_pong_message(&text) {
                      Ok(true) => {
                        match heartbeat.on_pong_received(
                          tokio::time::Instant::now()
                        ) {
                          PongOutcome::Accepted => {
                            println!("Heartbeat pong received.");
                          }

                          PongOutcome::Late => {
                            eprintln!("Pong arrived after the deadline.");
                            break;
                          }

                          PongOutcome::Unexpected => {
                            eprintln!("Unexpected Pong received.");
                          }
                        }

                        continue;
                      }

                      Ok(false) => {}

                      Err(error) => {
                        eprintln!("Invalid WebSocket message: {error}");
                        continue;
                      }
                    }

                   match parse_market_events(&text, &precision) {
                      Ok(events) => {
                        for event in events {
                          let permit = match sender.reserve().await {
                            Ok(permit) => permit,
                            Err(_) => {
                              println!("Market data receiver closed.");
                              return Ok(());
                            }
                          };

                          permit.send(QueuedMarketEvent {
                            event,
                            enqueued_at: Instant::now(),
                          });
                        }

                        retry_delay = std::time::Duration::from_secs(1);
                      }

                      Err(error) => {
                        eprintln!("Failed to process market data: {error}");
                      }
                    }
                  }

                  Some(Ok(Message::Close(_))) => {
                    println!("WebSocket closed by server.");
                    break;
                  }

                  Some(Ok(_)) => {}

                  Some(Err(error)) => {
                    eprintln!("WebSocket error: {error}");
                    break;
                  }

                  None => {
                    println!("WebSocket stream ended.");
                    break;
                  }
                }
              }
            }
        }

        drop(ws_receiver);

        println!(
            "WebSocket disconnected. Reconnecting in {:?}...",
            retry_delay
        );

        tokio::time::sleep(retry_delay).await;

        retry_delay = (retry_delay * 2).min(max_retry_delay);
    }
}
