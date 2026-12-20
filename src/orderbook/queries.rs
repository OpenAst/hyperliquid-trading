use std::collections::{BTreeMap, VecDeque};

use super::OrderBook;
use crate::order::{Order, Trade};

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
}