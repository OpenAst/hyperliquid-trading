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
}