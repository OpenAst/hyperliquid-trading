use std::collections::{BTreeMap, VecDeque};

use super::OrderBook;
use crate::order::{Order, OrderSide, Trade};

impl OrderBook {
    pub fn best_ask(&self) -> Option<u64> {
        self.asks.first_key_value().map(|(price, _)| *price)
    }

    pub fn best_bid(&self) -> Option<u64> {
        self.bids.last_key_value().map(|(price, _)| *price)
    }

    pub fn bids(&self) -> &BTreeMap<u64, VecDeque<Order>> {
        &self.bids
    }

    pub fn asks(&self) -> &BTreeMap<u64, VecDeque<Order>> {
        &self.asks
    }

    pub fn trades(&self) -> &[Trade] {
        &self.trades
    }

    pub fn is_crossed(&self) -> bool {
        let Some(best_bid) = self.best_bid() else {
            return false;
        };

        let Some(best_ask) = self.best_ask() else {
            return false;
        };

        best_bid >= best_ask
    }

    pub fn spread(&self) -> Option<u64> {
        let best_ask = self.best_ask()?;
        let best_bid = self.best_bid()?;

        Some(best_ask.abs_diff(best_bid))
    }

    pub fn mid_price(&self) -> Option<f64> {
        let best_ask = self.best_ask()?;
        let best_bid = self.best_bid()?;

        Some((best_ask as f64 + best_bid as f64) / 2.0)
    }

    pub fn quantity_at_price(&self, price: u64, side: OrderSide) -> u64 {
        if side == OrderSide::Buy {
            let Some(queue) = self.bids.get(&price) else {
                return 0;
            };

            let total: u64 = queue.iter().map(|order| order.quantity).sum();

            return total;
        } else {
            let Some(queue) = self.asks.get(&price) else {
                return 0;
            };

            let total: u64 = queue.iter().map(|order| order.quantity).sum();

            return total;
        }
    }

    pub fn bid_depth(&self) -> Vec<(u64, u64)> {
        let mut price_quantity: Vec<(u64, u64)> = Vec::new();

        for (price, queue) in self.bids.iter().rev() {
            let total: u64 = queue.iter().map(|order| order.quantity).sum();

            price_quantity.push((*price, total));
        }

        return price_quantity;
    }

    pub fn ask_depth(&self) -> Vec<(u64, u64)> {
        let mut price_quantity: Vec<(u64, u64)> = Vec::new();

        for (price, queue) in self.asks.iter() {
            let total: u64 = queue.iter().map(|order| order.quantity).sum();

            price_quantity.push((*price, total));
        }

        price_quantity
    }

    pub fn cumulative_bid_depth(&self) -> Vec<(u64, u64)> {
        let mut result: Vec<(u64, u64)> = Vec::new();
        let mut total = 0;

        for (price, queue) in self.bids.iter().rev() {
            total += queue.iter().map(|order| order.quantity).sum::<u64>();

            result.push((*price, total));
        }

        println!("The result: {:?}", result);

        result
    }

    pub fn cumulative_ask_depth(&self) -> Vec<(u64, u64)> {
        let mut result: Vec<(u64, u64)> = Vec::new();
        let mut total = 0;

        for (price, queue) in self.asks.iter() {
            total += queue.iter().map(|order| order.quantity).sum::<u64>();

            result.push((*price, total));
        }

        println!("The result: {:?}", result);

        result
    }

    pub fn order_book_imbalance(&self) -> Option<f64> {
        let total_bid = self
            .cumulative_bid_depth()
            .last()
            .map(|(_, quantity)| *quantity)
            .unwrap_or(0);

        let total_ask = self
            .cumulative_ask_depth()
            .last()
            .map(|(_, quantity)| *quantity)
            .unwrap_or(0);

        if total_bid + total_ask == 0 {
            return None;
        }

        let imbalance =
            (total_bid as f64 - total_ask as f64) / (total_bid as f64 + total_ask as f64);

        Some(imbalance)
    }

    pub fn best_bid_quantity(&self) -> u64 {
        let Some(best_bid) = self.best_bid() else {
            return 0;
        };

        let Some(queue) = self.bids.get(&best_bid) else {
            return 0;
        };

        let total = queue.iter().map(|order| order.quantity).sum::<u64>();

        total
    }

    pub fn best_ask_quantity(&self) -> u64 {
        let Some(best_ask) = self.best_ask() else {
            return 0;
        };

        let Some(queue) = self.asks.get(&best_ask) else {
            return 0;
        };

        let total = queue.iter().map(|order| order.quantity).sum::<u64>();

        total
    }

    pub fn weighted_mid_price(&self) -> Option<f64> {
        let Some(best_bid) = self.best_bid() else {
            return None;
        };

        let Some(best_ask) = self.best_ask() else {
            return None;
        };

        let bid_quantity = self.best_bid_quantity();
        let ask_quantity = self.best_ask_quantity();

        if bid_quantity + ask_quantity == 0 {
            return None;
        }

        let weighted_mid = ((best_ask as f64 * bid_quantity as f64)
            + (best_bid as f64 * ask_quantity as f64))
            / (bid_quantity as f64 + ask_quantity as f64);

        Some(weighted_mid)
    }
}
