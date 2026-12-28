use super::OrderBook;
use crate::order::{Order, OrderLocation, OrderSide, Trade};

impl OrderBook {
    pub fn match_buy_order(&mut self, mut incoming: Order) {
        if incoming.quantity == 0 {
            return;
        }

        if !self.order_ids.insert(incoming.id) {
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
                    if let Some(removed_order) = queue.pop_front() {
                        self.order_index.remove(&removed_order.id);
                    }
                }

                queue.is_empty()
            };

            if is_queue_empty {
                self.asks.remove(&best_ask);
            }
        }
        if incoming.quantity > 0 {
            self.order_index.insert(
                incoming.id,
                OrderLocation {
                    side: OrderSide::Buy,
                    price: incoming.price,
                },
            );

            self.bids
                .entry(incoming.price)
                .or_default()
                .push_back(incoming);
        }
    }

    pub fn match_sell_order(&mut self, mut incoming: Order) {
        if incoming.quantity == 0 {
            return;
        }

        if !self.order_ids.insert(incoming.id) {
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
                    if let Some(removed_order) = queue.pop_front() {
                        self.order_index.remove(&removed_order.id);
                    }
                }

                queue.is_empty()
            };

            if is_queue_empty {
                self.bids.remove(&best_bid);
            }
        }

        if incoming.quantity > 0 {
            self.order_index.insert(
                incoming.id,
                OrderLocation {
                    side: OrderSide::Sell,
                    price: incoming.price,
                },
            );

            self.asks
                .entry(incoming.price)
                .or_default()
                .push_back(incoming);
        }
    }
}
