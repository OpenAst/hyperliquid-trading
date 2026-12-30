use super::events::{BestBidOffer, MarketEvent, OrderBookSnapshot, PublicTrade};
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

const MAX_RECENT_TRADES: usize = 1_000;

#[derive(Debug, Default)]
pub struct MarketState {
    latest_order_book: Option<OrderBookSnapshot>,
    latest_bbo: Option<BestBidOffer>,
    recent_trades: VecDeque<PublicTrade>,
    last_event_timestamp: Option<u64>,
    order_book_timestamp: Option<u64>,
    bbo_timestamp: Option<u64>,
    last_order_book_received_at: Option<Instant>,
    last_bbo_received_at: Option<Instant>,
    last_trade_received_at: Option<Instant>,
}

#[derive(Debug, Default)]
pub struct MarketDataStats {
    l2_snapshots_received: u64,
    bbo_updates_received: u64,
    public_trades_received: u64,
    rejected_l2_snapshots: u64,
    rejected_bbo_updates: u64,
}

#[derive(Debug, Default)]
pub struct MarketDataManager {
    markets: HashMap<String, MarketState>,
    stats: HashMap<String, MarketDataStats>,
}

impl MarketDataManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn process_event(&mut self, event: MarketEvent) {
        self.process_event_at(event, Instant::now());
    }

    pub fn process_event_at(&mut self, event: MarketEvent, received_at: Instant) {
        match event {
            MarketEvent::OrderBook(snapshot) => {
                let symbol = snapshot.symbol.clone();
                let timestamp = snapshot.timestamp;

                let stats = self.stats.entry(symbol.clone()).or_default();
                stats.l2_snapshots_received += 1;

                let state = self.markets.entry(symbol).or_default();

                if state
                    .order_book_timestamp
                    .map_or(true, |previous| timestamp >= previous)
                {
                    state.update_timestamp(timestamp);
                    state.order_book_timestamp = Some(timestamp);
                    state.latest_order_book = Some(snapshot);
                    state.last_order_book_received_at = Some(received_at);
                } else {
                    stats.rejected_l2_snapshots += 1;
                }
            }

            MarketEvent::Bbo(bbo) => {
                let symbol = bbo.symbol.clone();
                let timestamp = bbo.timestamp;

                let stats = self.stats.entry(symbol.clone()).or_default();
                stats.bbo_updates_received += 1;

                let state = self.markets.entry(symbol).or_default();

                if state
                    .bbo_timestamp
                    .map_or(true, |previous| timestamp >= previous)
                {
                    state.update_timestamp(timestamp);
                    state.bbo_timestamp = Some(timestamp);
                    state.latest_bbo = Some(bbo);
                    state.last_bbo_received_at = Some(received_at);
                } else {
                    stats.rejected_bbo_updates += 1;
                }
            }

            MarketEvent::Trade(trade) => {
                let symbol = trade.symbol.clone();

                let stats = self.stats.entry(symbol.clone()).or_default();
                stats.public_trades_received += 1;

                let state = self.markets.entry(symbol).or_default();

                state.update_timestamp(trade.timestamp);

                if state.recent_trades.len() == MAX_RECENT_TRADES {
                    state.recent_trades.pop_front();
                }

                state.recent_trades.push_back(trade);
                state.last_trade_received_at = Some(received_at);
            }
        }
    }

    pub fn get_market_state(&self, symbol: &str) -> Option<&MarketState> {
        self.markets.get(symbol)
    }

    pub fn get_market_stats(&self, symbol: &str) -> Option<&MarketDataStats> {
        self.stats.get(symbol)
    }

    pub fn market_symbols(&self) -> impl Iterator<Item = &str> {
        self.markets.keys().map(String::as_str)
    }
}

impl MarketState {
    fn update_timestamp(&mut self, timestamp: u64) {
        self.last_event_timestamp = Some(
            self.last_event_timestamp
                .map_or(timestamp, |previous| previous.max(timestamp)),
        );
    }

    pub fn latest_order_book(&self) -> Option<&OrderBookSnapshot> {
        self.latest_order_book.as_ref()
    }

    pub fn latest_bbo(&self) -> Option<&BestBidOffer> {
        self.latest_bbo.as_ref()
    }

    pub fn recent_trades(&self) -> &VecDeque<PublicTrade> {
        &self.recent_trades
    }

    pub fn last_event_timestamp(&self) -> Option<u64> {
        self.last_event_timestamp
    }

    pub fn is_order_book_stale(&self, now: Instant, max_age: Duration) -> Option<bool> {
        self.last_order_book_received_at
            .map(|received_at| now.duration_since(received_at) > max_age)
    }

    pub fn is_bbo_stale(&self, now: Instant, max_age: Duration) -> Option<bool> {
        self.last_bbo_received_at
            .map(|received_at| now.duration_since(received_at) > max_age)
    }

    pub fn trade_feed_age(&self, now: Instant) -> Option<Duration> {
        self.last_trade_received_at
            .map(|received_at| now.duration_since(received_at))
    }
}

impl MarketDataStats {
    pub fn l2_snapshots_received(&self) -> u64 {
        self.l2_snapshots_received
    }

    pub fn bbo_updates_received(&self) -> u64 {
        self.bbo_updates_received
    }

    pub fn public_trades_received(&self) -> u64 {
        self.public_trades_received
    }

    pub fn rejected_l2_snapshots(&self) -> u64 {
        self.rejected_l2_snapshots
    }

    pub fn rejected_bbo_updates(&self) -> u64 {
        self.rejected_bbo_updates
    }
}
