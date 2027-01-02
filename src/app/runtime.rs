use hyperliquid_trading::shutdown::ShutdownReason;
use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::{mpsc, oneshot, watch};

use hyperliquid_trading::engine::market_data::candles::{Candle, Timeframe};
use hyperliquid_trading::engine::market_data::reorder::{ReorderBuffer, ReorderError};
use hyperliquid_trading::engine::market_data::service::MarketDataService;
use hyperliquid_trading::engine::market_data::startup::{
    CandleOrderError, CandleOrderGuard, StartupCandleBuffer,
};
use hyperliquid_trading::engine::strategy::ict_analyzer::IctAnalyzer;
use hyperliquid_trading::exchange::hyperliquid::metadata::PerpPrecision;
use hyperliquid_trading::exchange::hyperliquid::websocket::connect_websocket;

use super::startup::{fetch_closed_boundary_candle, load_startup_data, StartupData};

fn enqueue_candle(candle: Candle, reorder_buffer: &mut ReorderBuffer, now: Instant) -> Vec<Candle> {
    let released = match reorder_buffer.push(candle, now) {
        Ok(released) => released,
        Err(ReorderError::Duplicate) => return Vec::new(),
        Err(ReorderError::Late {
            candle_end_time,
            last_released_end_time,
        }) => {
            eprintln!(
                "Reorder buffer rejected late candle: end time {} is older than released end time {}",
                candle_end_time, last_released_end_time
            );
            return Vec::new();
        }
    };

    let mut ready = released;
    ready.extend(reorder_buffer.drain_ready(Instant::now()));
    sort_candles(&mut ready);
    ready
}

fn sort_candles(candles: &mut [Candle]) {
    candles.sort_by_key(|candle| {
        (
            candle.end_time,
            candle.timeframe.duration_ms(),
            candle.symbol.clone(),
            candle.start_time,
        )
    });
}

fn process_ready_candles(
    candles: Vec<Candle>,
    order_guard: &mut CandleOrderGuard,
    analyzer: &mut IctAnalyzer,
) {
    for candle in candles {
        match order_guard.check_and_record(&candle) {
            Ok(()) => {}
            Err(CandleOrderError::Duplicate) => continue,
            Err(CandleOrderError::Late {
                candle_end_time,
                last_end_time,
            }) => {
                eprintln!(
                    "Rejected late candle for {}: end time {} is older than last processed end time {}",
                    candle.symbol, candle_end_time, last_end_time
                );
                continue;
            }
        }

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
            Err(error) => eprintln!("ICT analyzer error: {:?}", error),
        }
    }
}

type BoundaryJobResult = (Timeframe, u64, Result<Candle, String>);

fn start_boundary_job(
    timeframe: Timeframe,
    start_time: u64,
    precision: &Arc<PerpPrecision>,
    in_flight: &mut HashSet<(Timeframe, u64)>,
    jobs: &mut tokio::task::JoinSet<BoundaryJobResult>,
) {
    let key = (timeframe, start_time);
    if !in_flight.insert(key) {
        return;
    }

    let precision = Arc::clone(precision);
    jobs.spawn(async move {
        let result = fetch_closed_boundary_candle(timeframe, start_time, &precision)
            .await
            .map_err(|error| error.to_string());
        (timeframe, start_time, result)
    });
}

async fn run_strategy(
    mut candle_receiver: mpsc::Receiver<Candle>,
    mut historical_receiver: oneshot::Receiver<StartupData>,
    mut gap_receiver: watch::Receiver<u64>,
) -> ShutdownReason {
    let mut analyzer = IctAnalyzer::new();
    let mut order_guard = CandleOrderGuard::new();
    let mut live_buffer = StartupCandleBuffer::new();

    println!("Waiting for historical data while buffering live candles...");

    let startup_data = loop {
        tokio::select! {
            result = &mut historical_receiver => {
                match result {
                    Ok(data) => break data,
                    Err(_) => {
                        eprintln!("Historical data initialisation was cancelled.");
                        return ShutdownReason::Normal;
                    }
                }
            }

            candle = candle_receiver.recv() => {
                match candle {
                    Some(candle) => live_buffer.push(candle),
                    None => {
                        eprintln!("Candle channel closed before historical initialisation.");
                        return ShutdownReason::Normal;
                    }
                }
            }

            changed = gap_receiver.changed() => {
                if changed.is_ok() {
                    let epoch = *gap_receiver.borrow_and_update();
                    eprintln!("Market data gap detected (epoch {}). Stopping strategy.", epoch);
                    return ShutdownReason::MarketDataGap;
                }
            }
        }
    };

    println!(
        "Historical candles received: {}",
        startup_data.candles.len()
    );
    println!("Buffered live candles: {}", live_buffer.len());

    let startup_candles = live_buffer.finish(startup_data.candles);
    let mut pending_boundaries: HashSet<(Timeframe, u64)> =
        startup_data.pending_boundaries.into_iter().collect();
    let precision = Arc::new(startup_data.precision);
    let mut in_flight_boundaries = HashSet::new();
    let mut boundary_jobs = tokio::task::JoinSet::new();

    println!(
        "Processing {} reconciled startup candles.",
        startup_candles.len()
    );

    for candle in startup_candles {
        let boundary_key = (candle.timeframe, candle.start_time);
        if pending_boundaries.contains(&boundary_key) {
            start_boundary_job(
                candle.timeframe,
                candle.start_time,
                &precision,
                &mut in_flight_boundaries,
                &mut boundary_jobs,
            );
            continue;
        }

        match order_guard.check_and_record(&candle) {
            Ok(()) => {
                if let Err(error) = analyzer.process_candle(candle) {
                    eprintln!("Startup candle processing error: {:?}", error);
                }
            }
            Err(error) => eprintln!("Startup candle ordering error: {:?}", error),
        }
    }

    let mut reorder_buffer = ReorderBuffer::new(300_000, Duration::from_secs(2), 1_000);
    let mut boundary_interval = tokio::time::interval(Duration::from_millis(250));

    loop {
        tokio::select! {
            maybe_candle = candle_receiver.recv() => {
                let Some(candle) = maybe_candle else {
                    break;
                };

                let boundary_key = (candle.timeframe, candle.start_time);
                if pending_boundaries.contains(&boundary_key) {
                    start_boundary_job(
                        candle.timeframe,
                        candle.start_time,
                        &precision,
                        &mut in_flight_boundaries,
                        &mut boundary_jobs,
                    );
                    continue;
                }

                let ready = enqueue_candle(candle, &mut reorder_buffer, Instant::now());
                process_ready_candles(ready, &mut order_guard, &mut analyzer);
            }

            changed = gap_receiver.changed() => {
                if changed.is_ok() {
                    let epoch = *gap_receiver.borrow_and_update();
                    eprintln!("Market data gap detected (epoch {}). Stopping strategy.", epoch);
                    return ShutdownReason::MarketDataGap;
                }
            }

            _ = boundary_interval.tick() => {
                let Ok(now_ms) = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|duration| duration.as_millis() as u64)
                else {
                    eprintln!("Unable to read system time while checking boundary candles.");
                    continue;
                };

                let due_boundaries: Vec<_> = pending_boundaries
                    .iter()
                    .copied()
                    .filter(|(timeframe, start_time)| {
                        start_time.saturating_add(timeframe.duration_ms()) <= now_ms
                    })
                    .collect();

                for (timeframe, start_time) in due_boundaries {
                    start_boundary_job(
                        timeframe,
                        start_time,
                        &precision,
                        &mut in_flight_boundaries,
                        &mut boundary_jobs,
                    );
                }

                let ready = reorder_buffer.drain_ready(Instant::now());
                process_ready_candles(ready, &mut order_guard, &mut analyzer);
            }

            result = boundary_jobs.join_next(), if !boundary_jobs.is_empty() => {
                match result {
                    Some(Ok((timeframe, start_time, Ok(candle)))) => {
                        let key = (timeframe, start_time);
                        in_flight_boundaries.remove(&key);
                        pending_boundaries.remove(&key);

                        let ready = enqueue_candle(candle, &mut reorder_buffer, Instant::now());
                        process_ready_candles(ready, &mut order_guard, &mut analyzer);
                    }
                    Some(Ok((timeframe, start_time, Err(error)))) => {
                        in_flight_boundaries.remove(&(timeframe, start_time));
                        eprintln!(
                            "Boundary reconciliation failed for {:?} at {}: {}",
                            timeframe, start_time, error
                        );
                    }
                    Some(Err(error)) => eprintln!("Boundary reconciliation task failed: {error}"),
                    None => {}
                }
            }
        }
    }

    println!("Strategy candle channel closed. Flushing reorder buffer...");
    let mut remaining = reorder_buffer.flush();
    sort_candles(&mut remaining);

    process_ready_candles(remaining, &mut order_guard, &mut analyzer);

    println!("Historical initialisation completed.");
    println!("Strategy candle channel closed.");

    ShutdownReason::Normal
}

pub async fn run() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let (sender, receiver) = mpsc::channel(1_000);
    let (candle_sender, candle_receiver) = mpsc::channel::<Candle>(1_000);
    let (historical_sender, historical_receiver) = oneshot::channel::<StartupData>();
    let (ready_sender, ready_receiver) = oneshot::channel::<u64>();

    // Notifies the strategy when the WebSocket event queue overflows.
    let (gap_sender, gap_receiver) = watch::channel(0_u64);

    let (shutdown_sender, shutdown_receiver) = watch::channel::<Option<ShutdownReason>>(None);

    let mut market_data_service = MarketDataService::new();

    let market_shutdown_receiver = shutdown_receiver.clone();
    let websocket_shutdown_receiver = shutdown_receiver.clone();

    let market_data_task = tokio::spawn(async move {
        market_data_service
            .run(receiver, Some(candle_sender), market_shutdown_receiver)
            .await
    });

    let websocket_task = tokio::spawn(async move {
        connect_websocket(
            "BTC",
            sender,
            ready_sender,
            gap_sender,
            websocket_shutdown_receiver,
        )
        .await
    });

    let strategy_shutdown_sender = shutdown_sender.clone();

    let strategy_task = tokio::spawn(async move {
        let reason = run_strategy(candle_receiver, historical_receiver, gap_receiver).await;

        let _ = strategy_shutdown_sender.send(Some(reason));
    });
    let subscription_ready_at = match ready_receiver.await {
        Ok(ready_at) => ready_at,

        Err(_) => {
            eprintln!("WebSocket stopped before initial subscriptions.");

            let _ = shutdown_sender.send(Some(ShutdownReason::Normal));

            drop(historical_sender);

            let (market_data_result, websocket_result, strategy_result) =
                tokio::join!(market_data_task, websocket_task, strategy_task);
            market_data_result??;
            websocket_result??;
            strategy_result?;

            return Err(
                std::io::Error::other("WebSocket stopped before initial subscriptions").into(),
            );
        }
    };

    let startup_data = match load_startup_data(subscription_ready_at).await {
        Ok(data) => data,

        Err(error) => {
            eprintln!("Historical startup loading failed: {error}");

            let _ = shutdown_sender.send(Some(ShutdownReason::Normal));

            drop(historical_sender);

            let (market_data_result, websocket_result, strategy_result) =
                tokio::join!(market_data_task, websocket_task, strategy_task);

            market_data_result??;
            websocket_result??;
            strategy_result?;

            return Err(error);
        }
    };

    if historical_sender.send(startup_data).is_err() {
        let error =
            std::io::Error::other("Strategy worker stopped before historical initialisation");

        eprintln!("{error}");

        if shutdown_sender.borrow().is_none() {
            let _ = shutdown_sender.send(Some(ShutdownReason::Normal));
        }


        let (market_data_result, websocket_result, strategy_result) =
            tokio::join!(market_data_task, websocket_task, strategy_task);

        market_data_result??;
        websocket_result??;
        strategy_result?;

        return Err(error.into());
    }


    let (market_data_result, websocket_result, strategy_result) =
        tokio::join!(market_data_task, websocket_task, strategy_task);

    market_data_result??;
    websocket_result??;
    strategy_result?;
    Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;

  #[tokio::test]
  async fn strategy_stops_when_historical_sender_is_dropped() {
    let (historical_sender, historical_receiver) =
      oneshot::channel::<StartupData>();

    let (_candle_sender, candle_receiver) =
      mpsc::channel::<Candle>(1);

    let (_gap_sender, gap_receiver) = watch::channel(0_u64);

    drop(historical_sender);

    let reason = tokio::time::timeout(
      Duration::from_secs(1),
      run_strategy(candle_receiver, historical_receiver, gap_receiver),
    )
    .await
    .expect("Strategy should not hang when historical sender is dropped");

    assert_eq!(reason, ShutdownReason::Normal);
  }
}