mod order;
mod orderbook;

use orderbook::OrderBook;
use order::Order;

fn main() {
  let mut book = OrderBook::new();

  let order_a = Order {
    id: 1,
    price: 100,
    quantity: 3,
  };

  let order_b = Order {
    id: 2,
    price: 100,
    quantity: 5,
  };

  book.add_sell_order(order_a);
  book.add_sell_order(order_b);

  book.add_buy_order(Order {
    id: 3,
    price: 99,
    quantity: 4,
  });

  println!("Best ask: {:?}", book.best_ask());
  println!("Best bid: {:?}", book.best_bid());

  println!("{:#?}", book.bids);

  println!("{:#?}", book.asks);
  println!("HyperLiquid Trading Engine");
  println!("Order book initialized: {}", book.asks.len());
}