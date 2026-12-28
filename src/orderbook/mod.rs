use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use crate::order::{Order, OrderLocation, OrderSide, Trade};

mod cancellation;
mod matching;
mod queries;

pub struct OrderBook {
    bids: BTreeMap<u64, VecDeque<Order>>,
    asks: BTreeMap<u64, VecDeque<Order>>,
    trades: Vec<Trade>,
    order_ids: HashSet<u64>,
    order_index: HashMap<u64, OrderLocation>,
}

impl OrderBook {
    pub fn new() -> Self {
        Self {
            bids: BTreeMap::new(),
            asks: BTreeMap::new(),
            trades: Vec::new(),
            order_ids: HashSet::new(),
            order_index: HashMap::new(),
        }
    }

    pub fn add_sell_order(&mut self, order: Order) {
        if order.quantity == 0 {
            return;
        }

        if !self.order_ids.insert(order.id) {
            return;
        }

        self.order_index.insert(
            order.id,
            OrderLocation {
                side: OrderSide::Sell,
                price: order.price,
            },
        );

        self.asks.entry(order.price).or_default().push_back(order);
    }

    pub fn add_buy_order(&mut self, order: Order) {
        if order.quantity == 0 {
            return;
        }

        if !self.order_ids.insert(order.id) {
            return;
        }

        self.order_index.insert(
            order.id,
            OrderLocation {
                side: OrderSide::Buy,
                price: order.price,
            },
        );

        self.bids.entry(order.price).or_default().push_back(order);
    }
}
