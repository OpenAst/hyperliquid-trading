use hyperliquid_trading::order::Order;
use hyperliquid_trading::orderbook::OrderBook;

#[test]
fn test_bid_depth() {
    let mut book = OrderBook::new();

    book.add_buy_order(Order {
        id: 1,
        price: 100,
        quantity: 5,
    });
    book.add_buy_order(Order {
        id: 2,
        price: 100,
        quantity: 3,
    });
    book.add_buy_order(Order {
        id: 3,
        price: 95,
        quantity: 10,
    });
    book.add_buy_order(Order {
        id: 4,
        price: 90,
        quantity: 15,
    });

    assert_eq!(book.bid_depth(), vec![(100, 8), (95, 10), (90, 15),]);
}

#[test]
fn test_ask_depth() {
    let mut book = OrderBook::new();

    book.add_sell_order(Order {
        id: 1,
        price: 105,
        quantity: 4,
    });
    book.add_sell_order(Order {
        id: 2,
        price: 105,
        quantity: 6,
    });
    book.add_sell_order(Order {
        id: 3,
        price: 110,
        quantity: 8,
    });
    book.add_sell_order(Order {
        id: 4,
        price: 115,
        quantity: 12,
    });

    assert_eq!(book.ask_depth(), vec![(105, 10), (110, 8), (115, 12),]);
}

#[test]
fn test_cumulative_bid_depth() {
    let mut book = OrderBook::new();

    book.add_buy_order(Order {
        id: 1,
        price: 105,
        quantity: 4,
    });
    book.add_buy_order(Order {
        id: 2,
        price: 105,
        quantity: 6,
    });
    book.add_buy_order(Order {
        id: 3,
        price: 110,
        quantity: 8,
    });
    book.add_buy_order(Order {
        id: 4,
        price: 115,
        quantity: 12,
    });

    assert_eq!(
        book.cumulative_bid_depth(),
        vec![(115, 12), (110, 20), (105, 30),]
    );
}

#[test]
fn test_cumulative_ask_depth() {
    let mut book = OrderBook::new();

    book.add_sell_order(Order {
        id: 1,
        price: 105,
        quantity: 4,
    });
    book.add_sell_order(Order {
        id: 2,
        price: 105,
        quantity: 6,
    });
    book.add_sell_order(Order {
        id: 3,
        price: 110,
        quantity: 8,
    });
    book.add_sell_order(Order {
        id: 4,
        price: 115,
        quantity: 12,
    });

    assert_eq!(
        book.cumulative_ask_depth(),
        vec![(105, 10), (110, 18), (115, 30),]
    );
}

#[test]
fn test_market_depth_imbalance_equal() {
    let mut book = OrderBook::new();

    book.add_sell_order(Order {
        id: 1,
        price: 105,
        quantity: 4,
    });
    book.add_sell_order(Order {
        id: 2,
        price: 105,
        quantity: 6,
    });
    book.add_buy_order(Order {
        id: 3,
        price: 110,
        quantity: 5,
    });
    book.add_buy_order(Order {
        id: 4,
        price: 115,
        quantity: 5,
    });

    assert_eq!(book.order_book_imbalance(), Some(0.0));
}

#[test]
fn test_market_depth_imbalance_more_bid() {
    let mut book = OrderBook::new();

    book.add_sell_order(Order {
        id: 1,
        price: 105,
        quantity: 4,
    });
    book.add_sell_order(Order {
        id: 2,
        price: 105,
        quantity: 6,
    });
    book.add_buy_order(Order {
        id: 3,
        price: 110,
        quantity: 10,
    });
    book.add_buy_order(Order {
        id: 4,
        price: 115,
        quantity: 5,
    });

    let imbalance = book.order_book_imbalance().unwrap();
    assert!((imbalance - 0.2).abs() < 1e-10);
}

#[test]
fn test_market_depth_imbalance_more_ask() {
    let mut book = OrderBook::new();

    book.add_sell_order(Order {
        id: 1,
        price: 105,
        quantity: 10,
    });
    book.add_sell_order(Order {
        id: 2,
        price: 105,
        quantity: 10,
    });
    book.add_buy_order(Order {
        id: 3,
        price: 110,
        quantity: 10,
    });
    book.add_buy_order(Order {
        id: 4,
        price: 115,
        quantity: 5,
    });

    let imbalance = book.order_book_imbalance().unwrap();

    assert!((imbalance - (-1.0 / 7.0)).abs() < 1e-10);
}

#[test]
fn test_best_ask_market_quantity() {
    let mut book = OrderBook::new();

    book.add_sell_order(Order {
        id: 1,
        price: 112,
        quantity: 8,
    });
    book.add_sell_order(Order {
        id: 2,
        price: 112,
        quantity: 4,
    });
    book.add_sell_order(Order {
        id: 3,
        price: 115,
        quantity: 15,
    });

    assert_eq!(book.best_ask_quantity(), 12);
}

#[test]
fn test_best_bid_market_quantity() {
    let mut book = OrderBook::new();

    book.add_buy_order(Order {
        id: 1,
        price: 112,
        quantity: 5,
    });
    book.add_buy_order(Order {
        id: 2,
        price: 112,
        quantity: 7,
    });
    book.add_buy_order(Order {
        id: 3,
        price: 110,
        quantity: 10,
    });

    assert_eq!(book.best_bid_quantity(), 12);
}

#[test]
fn test_weighted_mid_price_equal_quantities() {
    let mut book = OrderBook::new();

    book.add_buy_order(Order {
        id: 1,
        price: 100,
        quantity: 10,
    });

    book.add_sell_order(Order {
        id: 2,
        price: 110,
        quantity: 10,
    });

    assert_eq!(book.weighted_mid_price(), Some(105.0));
}

#[test]
fn test_weighted_mid_price_more_bid_quantity() {
    let mut book = OrderBook::new();

    book.add_buy_order(Order {
        id: 1,
        price: 100,
        quantity: 15,
    });

    book.add_sell_order(Order {
        id: 2,
        price: 110,
        quantity: 5,
    });

    let result = book.weighted_mid_price();

    assert!((result.unwrap() - 107.5).abs() < 1e-10);
}

#[test]
fn test_weighted_mid_price_more_ask_quantity() {
    let mut book = OrderBook::new();

    book.add_buy_order(Order {
        id: 1,
        price: 100,
        quantity: 5,
    });

    book.add_sell_order(Order {
        id: 2,
        price: 110,
        quantity: 15,
    });

    let result = book.weighted_mid_price();

    assert!((result.unwrap() - 102.5).abs() < 1e-10);
}

#[test]
fn test_weighted_mid_price_empty_book() {
    let book = OrderBook::new();

    assert_eq!(book.weighted_mid_price(), None);
}

#[test]
fn test_weighted_mid_price_only_bids() {
    let mut book = OrderBook::new();

    book.add_buy_order(Order {
        id: 1,
        price: 100,
        quantity: 10,
    });

    assert_eq!(book.weighted_mid_price(), None);
}
