use tokio::sync::mpsc;

use super::events::{MarketEvent, MarketLevel, OrderBookSnapshot};
use super::service::MarketDataService;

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

    let mut service = MarketDataService::new();

    sender
        .send(MarketEvent::OrderBook(create_snapshot("BTC", 100)))
        .await
        .unwrap();

    drop(sender);

    service.run(receiver).await;

    let state = service.manager().get_market_state("BTC").unwrap();

    assert_eq!(state.latest_order_book().unwrap().timestamp, 100);
}

#[tokio::test]
async fn test_service_processes_multiple_symbols() {
    let (sender, receiver) = mpsc::channel(10);

    let mut service = MarketDataService::new();

    sender
        .send(MarketEvent::OrderBook(create_snapshot("BTC", 100)))
        .await
        .unwrap();

    sender
        .send(MarketEvent::OrderBook(create_snapshot("ETH", 200)))
        .await
        .unwrap();

    drop(sender);

    service.run(receiver).await;

    assert!(service.manager().get_market_state("BTC").is_some());
    assert!(service.manager().get_market_state("ETH").is_some());
}
