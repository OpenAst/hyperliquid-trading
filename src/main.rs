use hyperliquid_trading::engine::market_data::candles::Candle;
use hyperliquid_trading::engine::market_data::service::MarketDataService;
use hyperliquid_trading::exchange::hyperliquid::websocket::connect_websocket;

use tokio::sync::mpsc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
  // Channel 1: WebSocket -> MarketDataService
  let (sender, receiver) = mpsc::channel(1_000);

  // Channel 2: MarketDataService -> Strategy worker
  let (candle_sender, mut candle_receiver) = mpsc::channel::<Candle>(1_000);

  let mut market_data_service = MarketDataService::new();

  let market_data_task = tokio::spawn(async move {
    market_data_service
      .run(receiver, Some(candle_sender))
      .await;
  });

  let websocket_task = tokio::spawn(async move {
    connect_websocket("BTC", sender).await
  });

  // Temporary consumer.
  let strategy_task = tokio::spawn(async move {
    while let Some(candle) = candle_receiver.recv().await {
      println!(
        "Completed candle: {} | {:?} | O: {} H: {} L: {} C: {} | Volume: {}",
        candle.symbol,
        candle.timeframe,
        candle.open,
        candle.high,
        candle.low,
        candle.close,
        candle.volume
      );
    }
  });

  let (market_data_result, websocket_result, strategy_result) =
    tokio::join!(
      market_data_task,
      websocket_task,
      strategy_task
    );

  market_data_result?;
  websocket_result??;
  strategy_result?;

  Ok(())
}