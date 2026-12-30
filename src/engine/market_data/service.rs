use tokio::sync::mpsc;

use super::events::MarketEvent;
use super::manager::MarketDataManager;

#[derive(Debug, Default)]
pub struct MarketDataService {
    manager: MarketDataManager,
}

impl MarketDataService {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn run(&mut self, mut receiver: mpsc::Receiver<MarketEvent>) {
        while let Some(event) = receiver.recv().await {
            match &event {
                MarketEvent::OrderBook(snapshot) => {
                    let best_bid = snapshot.bids.first().map(|level| level.price);
                    let best_ask = snapshot.asks.first().map(|level| level.price);

                    println!(
                        "[L2] {} | Bid: {:?} | Ask: {:?} | Timestamp: {}",
                        snapshot.symbol, best_bid, best_ask, snapshot.timestamp
                    );
                }

                MarketEvent::Bbo(bbo) => {
                    let bid = bbo.bid.as_ref().map(|level| level.price);
                    let ask = bbo.ask.as_ref().map(|level| level.price);

                    println!(
                        "[BBO] {} | Bid: {:?} | Ask: {:?} | Timestamp: {}",
                        bbo.symbol, bid, ask, bbo.timestamp
                    );
                }

                MarketEvent::Trade(trade) => {
                    println!(
                        "[TRADE] {} | Price: {} | Quantity: {} | Side: {:?} | ID: {}",
                        trade.symbol, trade.price, trade.quantity, trade.side, trade.trade_id
                    );
                }
            }

            self.manager.process_event(event);
        }
    }

    pub fn manager(&self) -> &MarketDataManager {
        &self.manager
    }
}
