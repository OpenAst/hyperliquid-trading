use std::collections::{BTreeMap, VecDeque};

use crate::order::{Order, Trade};

pub struct OrderBook {
  bids: BTreeMap<u64, VecDeque<Order>>,
  asks: BTreeMap<u64, VecDeque<Order>>,
  trades: Vec<Trade>,
}


impl OrderBook {
  pub fn new() -> Self {
    Self {
      bids: BTreeMap::new(),
      asks: BTreeMap::new(),
      trades: Vec::new(),
    }
  }

  pub fn add_sell_order(&mut self, order: Order) {
    if order.quantity == 0 {
      return;
    }

    self.asks
      .entry(order.price)
      .or_default()
      .push_back(order);
  }

  pub fn add_buy_order(&mut self, order: Order) {
    if order.quantity == 0 {
      return;
    }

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

  pub fn bids(&self) -> &BTreeMap<u64, VecDeque<Order>> {
    &self.bids
  }

  pub fn asks(&self) -> &BTreeMap<u64, VecDeque<Order>> {
    &self.asks
  }

  pub fn trades(&self) -> &[Trade] {
    &self.trades
  }

  pub fn match_buy_order(&mut self, mut incoming: Order) {

    if incoming.quantity == 0 {
      return;
    }

    while incoming.quantity > 0 {
      let Some(best_ask) = self.best_ask() else {
        break;
      };

      if best_ask > incoming.price {
        break;
      }

      let is_queue_empty = {
          let queue = self.asks.get_mut(&best_ask);

          let Some(queue) = queue else {
            break;
          };

          
          let should_remove = {

            let Some(resting) = queue.front_mut() else {
              break;
            };

            let fill_quantity = incoming.quantity.min(resting.quantity);

            let trade = Trade {
              maker_order_id: resting.id,
              taker_order_id: incoming.id,
              price: resting.price,
              quantity: fill_quantity,
            };

            self.trades.push(trade);

            incoming.quantity -= fill_quantity;
            resting.quantity -= fill_quantity;

            resting.quantity == 0
          };


          if should_remove {
            queue.pop_front();
          }

          queue.is_empty()
      };
      
      if is_queue_empty {
        self.asks.remove(&best_ask);
      }
      
    }
    if incoming.quantity > 0 {
        self.add_buy_order(incoming);
    }
  }

  pub fn match_sell_order(&mut self, mut incoming: Order) {
    if incoming.quantity == 0 {
      return;
    }
    
    while incoming.quantity > 0 {
      let Some(best_bid) = self.best_bid() else {
        break;
      };

      if best_bid < incoming.price {
        break;
      }

      let is_queue_empty = {
       
        let Some(queue) = self.bids.get_mut(&best_bid) else {
          break;
        };

        let should_remove = {
          let Some(resting) = queue.front_mut() else {
            break;
          };

          let fill_quantity = incoming.quantity.min(resting.quantity);

          let trade = Trade {
            maker_order_id: resting.id,
            taker_order_id: incoming.id,
            price: resting.price,
            quantity: fill_quantity,
          };

          self.trades.push(trade);
          
          incoming.quantity -= fill_quantity;
          resting.quantity -= fill_quantity;

          resting.quantity == 0
        };

        if should_remove {
          queue.pop_front();
        }

        queue.is_empty()
      };

      if is_queue_empty {
        self.bids.remove(&best_bid);
      }
     
    }

    if incoming.quantity > 0 {
      self.add_sell_order(incoming);
    }
  }

  pub fn cancel_order(&mut self, order_id: u64, price: u64, is_buy: bool) -> bool {
    if is_buy {

      let removed = {
        let Some(queue) = self.bids.get_mut(&price) else {
          return false;
        };

        let len = queue.len();

        queue.retain(|order| order.id != order_id);

        let removed = queue.len() < len;

        let is_empty = queue.is_empty();

        (removed, is_empty)
      };

      let (removed, is_empty) = removed;

      if is_empty {
        self.bids.remove(&price);
      }

      removed

    } else {
      let (removed, is_empty) = {
        let Some(queue) = self.asks.get_mut(&price) else {
          return false;
        };

        let len = queue.len();

        queue.retain(|order| order.id != order_id);

        (queue.len() < len, queue.is_empty())

      };
      
      if is_empty {
        self.asks.remove(&price);
      }

      removed
    }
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