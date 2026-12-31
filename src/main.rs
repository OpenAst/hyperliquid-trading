use hyperliquid_trading::engine::market_data::candles::Candle;
use hyperliquid_trading::engine::market_data::service::MarketDataService;
use hyperliquid_trading::engine::strategy::ict_analyzer::IctAnalyzer;
use hyperliquid_trading::exchange::hyperliquid::websocket::connect_websocket;

use tokio::sync::mpsc;

use hyperliquid_trading::engine::market_data::candles::Timeframe;
use hyperliquid_trading::engine::market_data::history::load_historical_candles;
use hyperliquid_trading::exchange::hyperliquid::metadata::{
    fetch_perp_metadata, find_perp_asset, get_perp_precision,
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // WebSocket -> MarketDataService
    let (sender, receiver) = mpsc::channel(1_000);

    // MarketDataService -> Strategy worker
    let (candle_sender, mut candle_receiver) = mpsc::channel::<Candle>(1_000);

    let mut market_data_service = MarketDataService::new();

    let metadata = fetch_perp_metadata().await?;

    let asset = find_perp_asset(&metadata, "BTC")
        .ok_or_else(|| std::io::Error::other("BTC perpetual metadata not found"))?;

    let precision = get_perp_precision(asset)
        .ok_or_else(|| std::io::Error::other("Invalid BTC perpetual precision"))?;

    let mut analyzer = IctAnalyzer::new();

    let timeframes = [
        Timeframe::FiveMinutes,
        Timeframe::FifteenMinutes,
        Timeframe::OneHour,
    ];

    for timeframe in timeframes {
        println!("Loading BTC historical candles: {:?}", timeframe);

        let candles = load_historical_candles("BTC", timeframe, 500, &precision).await?;

        println!("Loaded {} candles for {:?}", candles.len(), timeframe);

        for candle in candles {
            if let Err(error) = analyzer.process_candle(candle) {
                eprintln!("Historical candle processing error: {:?}", error);
            }
        }
    }
    let market_data_task = tokio::spawn(async move {
        market_data_service.run(receiver, Some(candle_sender)).await;
    });

    let websocket_task = tokio::spawn(async move { connect_websocket("BTC", sender).await });

    // Strategy worker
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

            match analyzer.process_candle(candle) {
                Ok(sweeps) => {
                    for sweep in sweeps {
                        println!("Liquidity sweep detected: {:?}", sweep);
                    }
                }
                Err(error) => {
                    eprintln!("ICT analyzer error: {:?}", error);
                }
            }
        }
    });
    let (market_data_result, websocket_result, strategy_result) =
        tokio::join!(market_data_task, websocket_task, strategy_task);

    market_data_result?;
    websocket_result??;
    strategy_result?;

    Ok(())
}
