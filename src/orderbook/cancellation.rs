use super::OrderBook;
use crate::order::OrderSide;

impl OrderBook {
    pub fn cancel_order(&mut self, order_id: u64) -> bool {
        let Some(location) = self.order_index.get(&order_id).copied() else {
            return false;
        };

        if location.side == OrderSide::Buy {
            let removed = {
                let Some(queue) = self.bids.get_mut(&location.price) else {
                    return false;
                };

                let len = queue.len();

                queue.retain(|order| order.id != order_id);

                let removed = queue.len() < len;

                let is_empty = queue.is_empty();

                (removed, is_empty)
            };

            let (removed, is_empty) = removed;

            if removed {
                self.order_index.remove(&order_id);
            }

            if is_empty {
                self.bids.remove(&location.price);
            }

            removed
        } else {
            let (removed, is_empty) = {
                let Some(queue) = self.asks.get_mut(&location.price) else {
                    return false;
                };

                let len = queue.len();

                queue.retain(|order| order.id != order_id);

                let removed = queue.len() < len;

                (removed, queue.is_empty())
            };

            if removed {
                self.order_index.remove(&order_id);
            }

            if is_empty {
                self.asks.remove(&location.price);
            }

            removed
        }
    }
}
