use hyperliquid_trading::order::Order;
use hyperliquid_trading::orderbook::OrderBook;

fn main() {
    let mut book = OrderBook::new();

    let order_a = Order {
        id: 1,
        price: 100,
        quantity: 3,
    };

    let order_b = Order {
        id: 2,
        price: 101,
        quantity: 5,
    };

    let order_c = Order {
        id: 3,
        price: 99,
        quantity: 4,
    };

    let order_d = Order {
        id: 4,
        price: 105,
        quantity: 10,
    };

    let order_e = Order {
        id: 5,
        price: 100,
        quantity: 10,
    };

    book.add_sell_order(order_a);
    book.add_sell_order(order_b);
    book.add_sell_order(order_c);
    book.add_buy_order(Order {
        id: 6,
        price: 102,
        quantity: 7,
    });

    book.add_buy_order(Order {
        id: 7,
        price: 100,
        quantity: 4,
    });

    book.match_buy_order(order_d);

    let sell_order = book.match_sell_order(order_e);

    let cancelled = book.cancel_order(3);

    let result = book.cumulative_bid_depth();

    println!("The book is crossed: {}", book.is_crossed());

    println!("Order cancelled: {}", cancelled);

    println!("The sell order: {:#?}", sell_order);

    println!("Best ask: {:?}", book.best_ask());
    println!("Best bid: {:?}", book.best_bid());

    println!("{:#?}", book.bids());

    println!("{:#?}", book.asks());
    println!("HyperLiquid Trading Engine");
    println!("Order book initialized: {}", book.asks().len());

    println!("Trades executed: {:#?}", book.trades());

    println!("Cummulative bid depth: {:?}", result);
}
