use std::error::Error;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use hyperliquid_trading::engine::market_data::candles::{Candle, Timeframe};
use hyperliquid_trading::engine::market_data::history::{
    convert_historical_snapshots, load_historical_candles,
};
use hyperliquid_trading::exchange::hyperliquid::client::fetch_candles;
use hyperliquid_trading::exchange::hyperliquid::metadata::{
    fetch_perp_metadata, find_perp_asset, get_perp_precision, PerpPrecision,
};

pub struct StartupData {
    pub candles: Vec<Candle>,
    pub precision: PerpPrecision,
    pub pending_boundaries: Vec<(Timeframe, u64)>,
}

pub(crate) async fn fetch_closed_boundary_candle(
    timeframe: Timeframe,
    start_time: u64,
    precision: &PerpPrecision,
) -> Result<Candle, Box<dyn Error + Send + Sync>> {
    let end_time = start_time
        .checked_add(timeframe.duration_ms())
        .ok_or_else(|| std::io::Error::other("Boundary candle timestamp overflow"))?;

    let requested_end = end_time - 1;

    for attempt in 0..3 {
        let snapshots = match fetch_candles(
            "BTC",
            timeframe.exchange_interval(),
            start_time,
            requested_end,
        )
        .await
        {
            Ok(snapshots) => snapshots,
            Err(_) if attempt < 2 => {
                tokio::time::sleep(Duration::from_millis(250)).await;
                continue;
            }
            Err(error) => return Err(error),
        };

        let candles = convert_historical_snapshots(
            snapshots,
            "BTC",
            timeframe,
            precision,
            start_time,
            requested_end,
        )
        .map_err(|error| {
            std::io::Error::other(format!("Boundary candle conversion failed: {error}"))
        })?;

        if let Some(candle) = candles
            .into_iter()
            .find(|candle| candle.start_time == start_time)
        {
            return Ok(candle);
        }

        if attempt < 2 {
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    }

    Err(std::io::Error::other(format!(
        "Exchange did not return the closed BTC {:?} startup boundary candle at {}",
        timeframe, start_time
    ))
    .into())
}

pub async fn load_startup_data(
    subscription_ready_at: u64,
) -> Result<StartupData, Box<dyn Error + Send + Sync>> {
    println!("WebSocket subscription requests sent. Loading historical data...");

    let metadata = fetch_perp_metadata().await?;

    let asset = find_perp_asset(&metadata, "BTC")
        .ok_or_else(|| std::io::Error::other("BTC perpetual metadata not found"))?;

    let precision = get_perp_precision(asset)
        .ok_or_else(|| std::io::Error::other("Invalid BTC perpetual precision"))?;

    let timeframes = [
        Timeframe::FiveMinutes,
        Timeframe::FifteenMinutes,
        Timeframe::OneHour,
    ];

    let mut historical_candles = Vec::new();

    for timeframe in timeframes {
        println!("Loading BTC historical candles: {:?}", timeframe);

        let candles = load_historical_candles("BTC", timeframe, 500, &precision).await?;

        println!("Loaded {} candles for {:?}", candles.len(), timeframe);

        historical_candles.extend(candles);
    }

    let mut closed_boundary_intervals = Vec::new();
    let mut pending_boundaries = Vec::new();

    let now_ms = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as u64;

    for timeframe in timeframes {
        let duration = timeframe.duration_ms();
        let start_time = subscription_ready_at - (subscription_ready_at % duration);

        let is_in_history = historical_candles.iter().any(|candle| {
            candle.symbol == "BTC"
                && candle.timeframe == timeframe
                && candle.start_time == start_time
        });

        if !is_in_history {
            let end_time = start_time
                .checked_add(duration)
                .ok_or_else(|| std::io::Error::other("Boundary candle timestamp overflow"))?;

            if now_ms >= end_time {
                closed_boundary_intervals.push((timeframe, start_time));
            } else {
                pending_boundaries.push((timeframe, start_time));
            }
        }
    }

    for (timeframe, start_time) in closed_boundary_intervals {
        let boundary = fetch_closed_boundary_candle(timeframe, start_time, &precision).await?;

        println!(
            "Reconciled startup boundary candle: BTC {:?} at {}",
            timeframe, start_time
        );

        historical_candles.push(boundary);
    }

    // Boundary requests above may have crossed another interval close.
    let mut still_pending = Vec::new();

    for (timeframe, start_time) in pending_boundaries {
        let end_time = start_time
            .checked_add(timeframe.duration_ms())
            .ok_or_else(|| std::io::Error::other("Boundary candle timestamp overflow"))?;

        let now_ms = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as u64;

        if now_ms >= end_time {
            let boundary = fetch_closed_boundary_candle(timeframe, start_time, &precision).await?;

            println!(
                "Reconciled startup boundary candle: BTC {:?} at {}",
                timeframe, start_time
            );

            historical_candles.push(boundary);
        } else {
            still_pending.push((timeframe, start_time));
        }
    }

    Ok(StartupData {
        candles: historical_candles,
        precision,
        pending_boundaries: still_pending,
    })
}
