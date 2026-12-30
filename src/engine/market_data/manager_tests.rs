use super::events::{
    AggressorSide, BestBidOffer, MarketEvent, MarketLevel, OrderBookSnapshot, PublicTrade,
};
use super::manager::MarketDataManager;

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
