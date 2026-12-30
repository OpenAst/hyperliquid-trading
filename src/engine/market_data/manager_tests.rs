use super::events::{
    AggressorSide, BestBidOffer, MarketEvent, MarketLevel, OrderBookSnapshot, PublicTrade,
};
use super::manager::MarketDataManager;
use crate::engine::market_data::manager::MarketState;
use std::time::Instant;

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

fn create_bbo(symbol: &str, timestamp: u64) -> BestBidOffer {
    BestBidOffer {
        symbol: symbol.to_string(),
        timestamp,
        bid: Some(MarketLevel {
            price: 100_000,
            quantity: 500,
            order_count: 3,
        }),
        ask: Some(MarketLevel {
            price: 101_000,
            quantity: 400,
            order_count: 2,
        }),
    }
}

fn create_trade(symbol: &str, timestamp: u64, trade_id: u64) -> PublicTrade {
    PublicTrade {
        symbol: symbol.to_string(),
        timestamp,
        price: 100_000,
        quantity: 10,
        side: AggressorSide::Buy,
        trade_id,
    }
}

#[test]
fn test_initial_market_state_is_empty() {
    let manager = MarketDataManager::new();

    assert!(manager.get_market_state("BTC").is_none());
}

#[test]
fn test_new_order_book_event_is_stored() {
    let mut manager = MarketDataManager::new();

    manager.process_event(MarketEvent::OrderBook(create_snapshot("BTC", 100)));

    let state = manager.get_market_state("BTC").unwrap();

    assert_eq!(state.latest_order_book().unwrap().timestamp, 100);
}

#[test]
fn test_newer_order_book_replaces_previous() {
    let mut manager = MarketDataManager::new();

    manager.process_event(MarketEvent::OrderBook(create_snapshot("BTC", 100)));

    manager.process_event(MarketEvent::OrderBook(create_snapshot("BTC", 200)));

    let state = manager.get_market_state("BTC").unwrap();

    assert_eq!(state.latest_order_book().unwrap().timestamp, 200);
}

#[test]
fn test_older_order_book_is_rejected() {
    let mut manager = MarketDataManager::new();

    manager.process_event(MarketEvent::OrderBook(create_snapshot("BTC", 200)));

    manager.process_event(MarketEvent::OrderBook(create_snapshot("BTC", 100)));

    let state = manager.get_market_state("BTC").unwrap();

    assert_eq!(state.latest_order_book().unwrap().timestamp, 200);
}

#[test]
fn test_bbo_rejects_older_update() {
    let mut manager = MarketDataManager::new();

    manager.process_event(MarketEvent::Bbo(create_bbo("BTC", 200)));

    manager.process_event(MarketEvent::Bbo(create_bbo("BTC", 100)));

    let state = manager.get_market_state("BTC").unwrap();

    assert_eq!(state.latest_bbo().unwrap().timestamp, 200);
}

#[test]
fn test_trades_are_retained() {
    let mut manager = MarketDataManager::new();

    manager.process_event(MarketEvent::Trade(create_trade("BTC", 100, 1)));

    manager.process_event(MarketEvent::Trade(create_trade("BTC", 101, 2)));

    let state = manager.get_market_state("BTC").unwrap();

    assert_eq!(state.recent_trades().len(), 2);
}

#[test]
fn test_recent_trades_are_limited_to_1000() {
    let mut manager = MarketDataManager::new();

    for id in 1..=1_001 {
        manager.process_event(MarketEvent::Trade(create_trade("BTC", id, id)));
    }

    let state = manager.get_market_state("BTC").unwrap();

    assert_eq!(state.recent_trades().len(), 1_000);
    assert_eq!(state.recent_trades().front().unwrap().trade_id, 2);
    assert_eq!(state.recent_trades().back().unwrap().trade_id, 1_001);
}

#[test]
fn test_symbols_have_independent_market_states() {
    let mut manager = MarketDataManager::new();

    manager.process_event(MarketEvent::OrderBook(create_snapshot("BTC", 100)));

    manager.process_event(MarketEvent::OrderBook(create_snapshot("ETH", 200)));

    let btc = manager.get_market_state("BTC").unwrap();
    let eth = manager.get_market_state("ETH").unwrap();

    assert_eq!(btc.latest_order_book().unwrap().timestamp, 100);
    assert_eq!(eth.latest_order_book().unwrap().timestamp, 200);
}

#[test]
fn test_order_book_freshness() {
    use std::time::{Duration, Instant};

    let start = Instant::now();
    let mut manager = MarketDataManager::new();

    manager.process_event_at(
        MarketEvent::OrderBook(OrderBookSnapshot {
            symbol: "BTC".to_string(),
            timestamp: 100,
            bids: vec![],
            asks: vec![],
        }),
        start,
    );

    let state = manager.get_market_state("BTC").unwrap();

    assert_eq!(
        state.is_order_book_stale(start + Duration::from_secs(2), Duration::from_secs(5),),
        Some(false)
    );

    assert_eq!(
        state.is_order_book_stale(start + Duration::from_secs(6), Duration::from_secs(5),),
        Some(true)
    );
}

#[test]
fn test_unreceived_order_book_has_unknown_freshness() {
    use std::time::{Duration, Instant};

    let manager = MarketDataManager::new();

    let now = Instant::now();

    assert!(manager.get_market_state("BTC").is_none());

    let state = MarketState::default();

    assert_eq!(state.is_order_book_stale(now, Duration::from_secs(5)), None);
}

#[test]
fn test_bbo_freshness() {
    use std::time::{Duration, Instant};

    let start = Instant::now();
    let mut manager = MarketDataManager::new();

    manager.process_event_at(
        MarketEvent::Bbo(BestBidOffer {
            symbol: "BTC".to_string(),
            timestamp: 100,
            bid: None,
            ask: None,
        }),
        start,
    );

    let state = manager.get_market_state("BTC").unwrap();

    assert_eq!(
        state.is_bbo_stale(start + Duration::from_secs(2), Duration::from_secs(5),),
        Some(false)
    );

    assert_eq!(
        state.is_bbo_stale(start + Duration::from_secs(6), Duration::from_secs(5),),
        Some(true)
    );
}

#[test]
fn test_trade_feed_age() {
    use std::time::{Duration, Instant};

    let start = Instant::now();
    let mut manager = MarketDataManager::new();

    manager.process_event_at(
        MarketEvent::Trade(PublicTrade {
            symbol: "BTC".to_string(),
            timestamp: 100,
            price: 48_000,
            quantity: 100,
            side: AggressorSide::Buy,
            trade_id: 1,
        }),
        start,
    );

    let state = manager.get_market_state("BTC").unwrap();

    assert_eq!(
        state.trade_feed_age(start + Duration::from_secs(3)),
        Some(Duration::from_secs(3))
    );
}

#[test]
fn test_market_data_statistics_count_received_events() {
    let mut manager = MarketDataManager::new();

    manager.process_event_at(
        MarketEvent::OrderBook(OrderBookSnapshot {
            symbol: "BTC".to_string(),
            timestamp: 100,
            bids: vec![],
            asks: vec![],
        }),
        Instant::now(),
    );

    manager.process_event_at(
        MarketEvent::Bbo(BestBidOffer {
            symbol: "BTC".to_string(),
            timestamp: 100,
            bid: None,
            ask: None,
        }),
        Instant::now(),
    );

    let stats = manager.get_market_stats("BTC").unwrap();

    assert_eq!(stats.l2_snapshots_received(), 1);
    assert_eq!(stats.bbo_updates_received(), 1);
    assert_eq!(stats.rejected_l2_snapshots(), 0);
    assert_eq!(stats.rejected_bbo_updates(), 0);
}

#[test]
fn test_market_data_statistics_count_rejected_snapshots() {
    let mut manager = MarketDataManager::new();

    let snapshot = |timestamp| OrderBookSnapshot {
        symbol: "BTC".to_string(),
        timestamp,
        bids: vec![],
        asks: vec![],
    };

    manager.process_event_at(MarketEvent::OrderBook(snapshot(200)), Instant::now());

    manager.process_event_at(MarketEvent::OrderBook(snapshot(100)), Instant::now());

    let stats = manager.get_market_stats("BTC").unwrap();

    assert_eq!(stats.l2_snapshots_received(), 2);
    assert_eq!(stats.rejected_l2_snapshots(), 1);

    let state = manager.get_market_state("BTC").unwrap();

    assert_eq!(state.latest_order_book().unwrap().timestamp, 200);
}
