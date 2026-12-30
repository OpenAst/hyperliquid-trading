use hyperliquid_trading::engine::market_data::service::MarketDataService;
use hyperliquid_trading::exchange::hyperliquid::websocket::connect_websocket;

use tokio::sync::mpsc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let (sender, receiver) = mpsc::channel(1_000);

    let mut market_data_service = MarketDataService::new();

    let market_data_task = tokio::spawn(async move {
        market_data_service.run(receiver).await;
    });

    let websocket_task = tokio::spawn(async move { connect_websocket("BTC", sender).await });

    let (market_data_result, websocket_result) = tokio::join!(market_data_task, websocket_task);

    market_data_result?;
    websocket_result??;

    Ok(())
}
