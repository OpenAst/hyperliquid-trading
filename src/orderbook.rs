use std::collections::{BTreeMap, VecDeque};

use crate::order::Order;

pub struct OrderBook {
  pub bids: BTreeMap<u64, VecDeque<Order>>,
  pub asks: BTreeMap<u64, VecDeque<Order>>,
}


impl OrderBook {
  pub fn new() -> Self {
    Self {
      bids: BTreeMap::new(),
      asks: BTreeMap::new(),
    }
  }

  pub fn add_sell_order(&mut self, order: Order) {
    self.asks
      .entry(order.price)
      .or_default()
      .push_back(order);
  }

  pub fn add_buy_order(&mut self, order: Order) {
    self.bids
      .entry(order.price)
      .or_default()
      .push_back(order);
  }

  pub fn best_ask(&self) -> Option<u64> {
    self.asks.first_key_value().map(|(price, _)| *price)
  }

  pub fn best_bid(&self) -> Option<u64> {
    self.bids.last_key_value().map(|(price, _)| *price)
  }

  pub fn match_buy_order(&mut self, mut incoming: Order) {
    while incoming.quantity > 0 {
      let Some(best_ask) = self.best_ask() else {
        break;
      };

      if best_ask > incoming.price {
        break;
      }

      // We'll implement the actual trade here.
      let queue = self.asks.get_mut(&best_ask);

      let Some(queue) = queue else {
        break;
      }
      let should_remove = {

        let Some(resting) = queue.front_mut() else {
          break;
        }

        let fill_quantity = incoming.quantity.min(resting.quantity);

        incoming.quantity -= fill_quantity;
        resting.quantity -= fill_quantity;

        resting.quantity == 0
      };
    }
  }
}