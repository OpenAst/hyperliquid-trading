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

  let order_c = Order {
    id: 3,
    price: 102,
    quantity: 4,
  };

  let order_d = Order {
    id: 4, 
    price: 105,
    quantity: 10
  };

  book.add_sell_order(order_a);
  book.add_sell_order(order_b);
  book.add_sell_order(order_c);
  book.match_buy_order(order_d);
  

  println!("Best ask: {:?}", book.best_ask());
  println!("Best bid: {:?}", book.best_bid());

  println!("{:#?}", book.bids);

  println!("{:#?}", book.asks);
  println!("HyperLiquid Trading Engine");
  println!("Order book initialized: {}", book.asks.len());

  println!("Trades executed: {:#?}", book.trades);
}