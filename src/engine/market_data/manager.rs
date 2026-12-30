use std::collections::{HashMap, VecDeque};

use super::events::{BestBidOffer, MarketEvent, OrderBookSnapshot, PublicTrade};

const MAX_RECENT_TRADES: usize = 1_000;

#[derive(Debug, Default)]
pub struct MarketState {
    latest_order_book: Option<OrderBookSnapshot>,
    latest_bbo: Option<BestBidOffer>,
    recent_trades: VecDeque<PublicTrade>,
    last_event_timestamp: Option<u64>,
    order_book_timestamp: Option<u64>,
    bbo_timestamp: Option<u64>,
}

#[derive(Debug, Default)]
pub struct MarketDataManager {
    markets: HashMap<String, MarketState>,
}

impl MarketDataManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn process_event(&mut self, event: MarketEvent) {
        match event {
            MarketEvent::OrderBook(snapshot) => {
                let symbol = snapshot.symbol.clone();

                let state = self.markets.entry(symbol).or_default();
                let timestamp = snapshot.timestamp;

                state.update_timestamp(snapshot.timestamp);

                if state
                    .order_book_timestamp
                    .map_or(true, |previous| timestamp >= previous)
                {
                    state.order_book_timestamp = Some(timestamp);
                    state.latest_order_book = Some(snapshot);
                }
            }

            MarketEvent::Bbo(bbo) => {
                let symbol = bbo.symbol.clone();

                let state = self.markets.entry(symbol).or_default();
                let timestamp = bbo.timestamp;

                state.update_timestamp(bbo.timestamp);

                if state
                    .bbo_timestamp
                    .map_or(true, |previous| timestamp >= previous)
                {
                    state.bbo_timestamp = Some(timestamp);
                    state.latest_bbo = Some(bbo);
                }
            }

            MarketEvent::Trade(trade) => {
                let symbol = trade.symbol.clone();

                let state = self.markets.entry(symbol).or_default();

                state.update_timestamp(trade.timestamp);

                if state.recent_trades.len() == MAX_RECENT_TRADES {
                    state.recent_trades.pop_front();
                }

                state.recent_trades.push_back(trade);
            }
        }
    }

    pub fn get_market_state(&self, symbol: &str) -> Option<&MarketState> {
        self.markets.get(symbol)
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
}
