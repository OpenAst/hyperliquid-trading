use std::time::Instant;
use tokio::sync::{mpsc, watch};

use super::candles::Timeframe;
use super::events::{AggressorSide, MarketEvent, MarketLevel, OrderBookSnapshot, PublicTrade};
use super::service::MarketDataService;
use crate::engine::market_data::events::QueuedMarketEvent;
use crate::shutdown::ShutdownReason;

fn create_snapshot(symbol: &str, timestamp: u64) -> OrderBookSnapshot {
    OrderBookSnapshot {
        symbol: symbol.to_string(),
        timestamp,
        bids: vec![MarketLevel {
            price: 100_000,
            quantity: 500,
            order_count: 3,
        }],
        asks: vec![MarketLevel {
            price: 101_000,
            quantity: 400,
            order_count: 2,
        }],
    }
}

#[tokio::test]
async fn test_service_processes_received_order_book_event() {
    let (sender, receiver) = mpsc::channel(10);
    let (candle_sender, _candle_receiver) = mpsc::channel(10);
    let (_shutdown_sender, shutdown_receiver) = watch::channel::<Option<ShutdownReason>>(None);

    let mut service = MarketDataService::new();

    let snapshot = create_snapshot("BTC", 100);

    sender
        .send(QueuedMarketEvent {
            event: MarketEvent::OrderBook(snapshot),
            enqueued_at: Instant::now(),
        })
        .await
        .unwrap();

    drop(sender);

    service
        .run(receiver, Some(candle_sender), shutdown_receiver)
        .await
        .unwrap();

    let state = service.manager().get_market_state("BTC").unwrap();

    assert_eq!(state.latest_order_book().unwrap().timestamp, 100);
}

#[tokio::test]
async fn test_service_processes_multiple_symbols() {
    let mut service = MarketDataService::new();

    let (candle_sender, _candle_receiver) = mpsc::channel(10);
    let (sender, receiver) = mpsc::channel(10);
    let (_shutdown_sender, shutdown_receiver) = watch::channel::<Option<ShutdownReason>>(None);

    let btc_snapshot = create_snapshot("BTC", 100);
    let eth_snapshot = create_snapshot("ETH", 200);

    sender
        .send(QueuedMarketEvent {
            event: MarketEvent::OrderBook(btc_snapshot),
            enqueued_at: Instant::now(),
        })
        .await
        .unwrap();

    sender
        .send(QueuedMarketEvent {
            event: MarketEvent::OrderBook(eth_snapshot),
            enqueued_at: Instant::now(),
        })
        .await
        .unwrap();

    drop(sender);

    service
        .run(receiver, Some(candle_sender), shutdown_receiver)
        .await
        .unwrap();

    assert!(service.manager().get_market_state("BTC").is_some());
    assert!(service.manager().get_market_state("ETH").is_some());
}

#[tokio::test]
async fn test_service_sends_completed_candles_through_channel() {
    let (sender, receiver) = mpsc::channel(10);
    let (candle_sender, mut candle_receiver) = mpsc::channel(10);
    let (_shutdown_sender, shutdown_receiver) = watch::channel::<Option<ShutdownReason>>(None);

    let mut service = MarketDataService::new();

    let trades = [
        PublicTrade {
            symbol: "BTC".to_string(),
            timestamp: 60_000,
            price: 90_000,
            quantity: 500,
            side: AggressorSide::Buy,
            trade_id: 1,
        },
        PublicTrade {
            symbol: "BTC".to_string(),
            timestamp: 70_000,
            price: 90_100,
            quantity: 300,
            side: AggressorSide::Buy,
            trade_id: 2,
        },
        PublicTrade {
            symbol: "BTC".to_string(),
            timestamp: 120_000,
            price: 90_200,
            quantity: 400,
            side: AggressorSide::Buy,
            trade_id: 3,
        },
    ];

    for trade in trades {
        sender
            .send(QueuedMarketEvent {
                event: MarketEvent::Trade(trade),
                enqueued_at: Instant::now(),
            })
            .await
            .unwrap();
    }

    drop(sender);

    service
        .run(receiver, Some(candle_sender), shutdown_receiver)
        .await
        .unwrap();

    let mut completed_candles = Vec::new();

    while let Some(candle) = candle_receiver.recv().await {
        completed_candles.push(candle);
    }

    let one_minute_candle = completed_candles
        .iter()
        .find(|candle| candle.symbol == "BTC" && candle.timeframe == Timeframe::OneMinute)
        .unwrap();

    assert_eq!(one_minute_candle.open, 90_000);
    assert_eq!(one_minute_candle.high, 90_100);
    assert_eq!(one_minute_candle.low, 90_000);
    assert_eq!(one_minute_candle.close, 90_100);
    assert_eq!(one_minute_candle.volume, 800);
    assert_eq!(one_minute_candle.trade_count, 2);
}

#[tokio::test]
async fn test_service_drains_queue_on_normal_shutdown() {
    let mut service = MarketDataService::new();

    let (candle_sender, _candle_receiver) = mpsc::channel(10);
    let (sender, receiver) = mpsc::channel(10);
    let (_shutdown_sender, shutdown_receiver) = watch::channel::<Option<ShutdownReason>>(None);

    sender
        .send(QueuedMarketEvent {
            event: MarketEvent::OrderBook(create_snapshot("BTC", 100)),
            enqueued_at: Instant::now(),
        })
        .await
        .unwrap();

    drop(sender);

    service
        .run(receiver, Some(candle_sender), shutdown_receiver)
        .await
        .unwrap();

    assert!(
        service.manager().get_market_state("BTC").is_some(),
        "BTC snapshot should be processed before normal shutdown"
    );
}

#[tokio::test]
async fn test_service_stops_immediately_on_market_data_gap() {
    let mut service = MarketDataService::new();

    let (candle_sender, _candle_receiver) = mpsc::channel(10);
    let (sender, receiver) = mpsc::channel(10);
    let (shutdown_sender, shutdown_receiver) = watch::channel::<Option<ShutdownReason>>(None);

    sender
        .send(QueuedMarketEvent {
            event: MarketEvent::OrderBook(create_snapshot("BTC", 100)),
            enqueued_at: Instant::now(),
        })
        .await
        .unwrap();

    shutdown_sender
        .send(Some(ShutdownReason::MarketDataGap))
        .unwrap();

    drop(sender);

    service
        .run(receiver, Some(candle_sender), shutdown_receiver)
        .await
        .unwrap();

    assert!(
        service.manager().get_market_state("BTC").is_none(),
        "BTC snapshot should not be processed after a market-data gap"
    );
}
