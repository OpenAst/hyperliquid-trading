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

  println!("{:#?}", book.asks);
  println!("HyperLiquid Trading Engine");
  println!("Order book initialized: {}", book.asks.len());
}