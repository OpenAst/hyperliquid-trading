use hyperliquid_trading::order::{Order, OrderSide};
use hyperliquid_trading::orderbook::OrderBook;

#[test]
fn test_best_bid() {
  let mut book = OrderBook::new();

  book.add_buy_order(Order {
    id: 1, 
    price: 100,
    quantity: 5,
  });

  book.add_buy_order(Order {
    id: 2, 
    price: 105,
    quantity: 3,
  });

  assert_eq!(book.best_bid(), Some(105));
}

#[test]
fn test_best_ask() {
  let mut book = OrderBook::new();

  book.add_sell_order(Order {
    id: 1,
    price: 105,
    quantity: 5,
  });

  book.add_sell_order(Order {
    id: 2,
    price: 100,
    quantity: 3,
  });

  assert_eq!(book.best_ask(), Some(100));
}

#[test]
fn test_empty_order_book() {
  let book = OrderBook::new();

  assert_eq!(book.best_bid(), None);
  assert_eq!(book.best_ask(), None);
}

#[test]
fn test_buy_order_partial_fill() {
  let mut book = OrderBook::new();

  book.add_sell_order(Order {
    id: 1,
    price: 100,
    quantity: 5,
  });

  book.match_buy_order(Order {
    id: 2,
    price: 100,
    quantity: 3,
  });

  assert_eq!(book.best_ask(), Some(100));

  let asks = book.asks();

  assert_eq!(asks.get(&100).unwrap()[0].quantity, 2);
  assert_eq!(book.trades()[0].quantity, 3);
  assert_eq!(book.trades()[0].price, 100);
}

#[test]
fn test_buy_order_complete_fill() {
  let mut book = OrderBook::new();

  book.add_sell_order(Order {
    id: 1,
    price: 100,
    quantity:5,
  });

  book.match_buy_order(Order {
    id: 2,
    price: 100,
    quantity: 5,
  });

  assert_eq!(book.best_ask(), None);
  assert_eq!(book.trades().len(), 1);
  assert_eq!(book.trades()[0].quantity, 5);
}

#[test]
fn test_fifo_priority() {
  let mut book = OrderBook::new();

  book.add_sell_order(Order {
    id: 1,
    price: 100,
    quantity: 5,
  });

  book.add_sell_order(Order {
    id: 2,
    price: 100,
    quantity: 8,
  });

  book.match_buy_order(Order {
    id: 3,
    price: 100,
    quantity: 7,
  });

  assert_eq!(book.trades().len(), 2);

  assert_eq!(book.trades()[0].maker_order_id, 1);
  assert_eq!(book.trades()[0].quantity, 5);

  assert_eq!(book.trades()[1].quantity, 2);
  assert_eq!(book.asks().get(&100).unwrap()[0].quantity, 6);
}

#[test]
fn test_price_priority() {
  let mut book = OrderBook::new();

  book.add_sell_order(Order {
    id: 1,
    price: 105,
    quantity: 5,
  });

  book.add_sell_order(Order {
    id: 2,
    price: 100,
    quantity: 4,
  });

  book.add_sell_order(Order {
    id: 3,
    price: 103,
    quantity: 6,
  });

  book.match_buy_order(Order {
    id: 4, 
    price: 103,
    quantity: 7,
  });

  assert_eq!(book.trades().len(), 2);

  assert_eq!(book.trades()[0].maker_order_id, 2);
  assert_eq!(book.trades()[0].price, 100);
  assert_eq!(book.trades()[0].quantity, 4);

  assert_eq!(book.trades()[1].maker_order_id, 3);
  assert_eq!(book.trades()[1].price, 103);
  assert_eq!(book.trades()[1].quantity, 3);

  assert_eq!(book.best_ask(), Some(103));
  assert_eq!(book.asks().get(&103).unwrap()[0].quantity, 3);
}


#[test]
fn test_sell_order_matching() {
    let mut book = OrderBook::new();

    book.add_buy_order(Order {
        id: 1,
        price: 100,
        quantity: 5,
    });

    book.add_buy_order(Order {
        id: 2,
        price: 99,
        quantity: 4,
    });

    book.add_buy_order(Order {
        id: 3,
        price: 98,
        quantity: 6,
    });

    book.match_sell_order(Order {
        id: 4,
        price: 99,
        quantity: 7,
    });

    assert_eq!(book.trades().len(), 2);

    assert_eq!(book.trades()[0].maker_order_id, 1);
    assert_eq!(book.trades()[0].price, 100);
    assert_eq!(book.trades()[0].quantity, 5);

    assert_eq!(book.trades()[1].maker_order_id, 2);
    assert_eq!(book.trades()[1].price, 99);
    assert_eq!(book.trades()[1].quantity, 2);

    assert_eq!(book.best_bid(), Some(99));
    assert_eq!(book.bids().get(&99).unwrap()[0].quantity, 2);
}

#[test]
fn test_cancel_existing_order() {
  let mut book = OrderBook::new();

  book.add_buy_order(Order {
    id: 1,
    price: 100,
    quantity: 5,
  });

  let cancelled = book.cancel_order(1);

  assert_eq!(cancelled, true);
  assert_eq!(book.best_bid(), None);
}

#[test]
fn test_cancel_nonexistent_order() {
    let mut book = OrderBook::new();

    book.add_buy_order(Order {
        id: 1,
        price: 100,
        quantity: 5,
    });

    let cancelled = book.cancel_order(99);

    assert_eq!(cancelled, false);
    assert_eq!(book.best_bid(), Some(100));
}

#[test]
fn test_cancel_one_order_at_shared_price() {
    let mut book = OrderBook::new();

    book.add_buy_order(Order {
        id: 1,
        price: 100,
        quantity: 5,
    });

    book.add_buy_order(Order {
        id: 2,
        price: 100,
        quantity: 8,
    });

    book.add_buy_order(Order {
      id: 3,
      price: 100,
      quantity: 3,
    });

    book.add_buy_order(Order {
      id: 4,
      price: 99,
      quantity: 9,
    });

    let cancelled = book.cancel_order(1);

    assert_eq!(cancelled, true);
    assert_eq!(book.best_bid(), Some(100));
    assert_eq!(book.bids().get(&100).unwrap().len(), 2);
    assert_eq!(book.bids().get(&100).unwrap()[1].id, 3);
}

#[test]
fn test_cancel_last_order_at_price_level() {
    let mut book = OrderBook::new();

    book.add_buy_order(Order {
        id: 1,
        price: 100,
        quantity: 5,
    });

    book.add_buy_order(Order {
        id: 2,
        price: 99,
        quantity: 8,
    });

    let cancelled = book.cancel_order(1,);

    assert_eq!(cancelled, true);
    assert_eq!(book.bids().contains_key(&100), false);
    assert_eq!(book.best_bid(), Some(99));
}

#[test]
fn test_uncrossed_order_book() {
    let mut book = OrderBook::new();

    book.add_buy_order(Order {
        id: 1,
        price: 100,
        quantity: 5,
    });

    book.add_sell_order(Order {
        id: 2,
        price: 105,
        quantity: 5,
    });

    assert_eq!(book.is_crossed(), false);
}

#[test]
fn test_crossed_order_book_equal_prices() {
    let mut book = OrderBook::new();

    book.add_buy_order(Order {
        id: 1,
        price: 100,
        quantity: 5,
    });

    book.add_sell_order(Order {
        id: 2,
        price: 100,
        quantity: 5,
    });

    assert_eq!(book.is_crossed(), true);
}

#[test]
fn test_crossed_order_book_bid_higher_than_ask() {
    let mut book = OrderBook::new();

    book.add_buy_order(Order {
        id: 1,
        price: 105,
        quantity: 5,
    });

    book.add_sell_order(Order {
        id: 2,
        price: 100,
        quantity: 5,
    });

    assert_eq!(book.is_crossed(), true);
}

#[test]
fn test_empty_book_is_not_crossed() {
    let book = OrderBook::new();

    assert_eq!(book.is_crossed(), false);
}

#[test]
fn test_zero_quantity_order() {
  let mut book = OrderBook::new();

  book.add_buy_order(Order {
    id: 1,
    price: 100,
    quantity: 0,
  });

  assert_eq!(book.bids().contains_key(&100), false);
  assert_eq!(book.best_bid(), None);
}

#[test]
fn test_zero_quantity_sell_order() {
  let mut book = OrderBook::new();

  book.add_sell_order(Order {
    id: 1,
    price: 100,
    quantity: 0,
  });

  assert_eq!(book.asks().contains_key(&100), false);
  assert_eq!(book.best_ask(), None);
}

#[test]
fn test_duplicate_order_id_rejected() {
  let mut book = OrderBook::new();

  book.add_buy_order(Order {
    id: 1,
    price: 100,
    quantity: 5,
  });

  book.add_buy_order(Order {
    id: 1,
    price: 105,
    quantity: 4,
  });

  assert_eq!(book.bids().get(&100).unwrap().len(), 1);
  assert_eq!(book.bids().contains_key(&105), false);
}

#[test]
fn test_duplicate_order_id_across_sides() {
  let mut book = OrderBook::new();

  book.add_buy_order(Order {
    id: 1,
    price: 100,
    quantity: 5,
  });

  book.add_sell_order(Order {
    id: 1,
    price: 110,
    quantity: 8,
  });

  assert_eq!(book.bids().contains_key(&100), true);
  assert_eq!(book.asks().contains_key(&110), false);
}

#[test]
fn test_order_id_not_reusable_after_complete_fill() {
    let mut book = OrderBook::new();

    // Resting sell order with ID 1
    book.add_sell_order(Order {
        id: 1,
        price: 100,
        quantity: 5,
    });

    // Incoming buy order completely fills it
    book.match_buy_order(Order {
        id: 2,
        price: 100,
        quantity: 5,
    });

    // Reuse ID 1 for a new buy order
    book.add_buy_order(Order {
        id: 1,
        price: 95,
        quantity: 3,
    });

    assert_eq!(book.asks().contains_key(&100), false);
    assert_eq!(book.bids().contains_key(&95), false);
}

#[test]
fn test_order_id_not_reusable_after_cancellation() {
    let mut book = OrderBook::new();

    book.add_buy_order(Order {
        id: 1,
        price: 100,
        quantity: 5,
    });

    let cancelled = book.cancel_order(1);

    assert_eq!(cancelled, true);

    book.add_sell_order(Order {
        id: 1,
        price: 110,
        quantity: 3,
    });

    assert_eq!(book.asks().contains_key(&110), false);
}

#[test]
fn test_order_id_retained_after_partial_fill() {
    let mut book = OrderBook::new();

    book.add_sell_order(Order {
        id: 1,
        price: 100,
        quantity: 5,
    });

    book.match_buy_order(Order {
        id: 2,
        price: 100,
        quantity: 2,
    });

    // Attempt to reuse ID 1 while 3 units are still resting.
    book.add_buy_order(Order {
        id: 1,
        price: 95,
        quantity: 4,
    });

    assert_eq!(book.asks().get(&100).unwrap()[0].quantity, 3);
    assert_eq!(book.bids().contains_key(&95), false);
}

#[test]
fn test_order_id_cancellation_failed_duplicate_test() {
  let mut book = OrderBook::new();

  book.add_buy_order(Order {
    id: 1,
    price: 100,
    quantity: 9,
  });

  let cancelled = book.cancel_order(99);
  
  assert_eq!(cancelled, false);

  book.add_sell_order(Order {
    id: 1,
    price: 103,
    quantity: 7
  });

  assert_eq!(book.asks().contains_key(&103), false);
}

#[test]
fn test_incoming_order_id_not_reusable_after_complete_fill() {
    let mut book = OrderBook::new();

    book.add_sell_order(Order {
        id: 1,
        price: 100,
        quantity: 5,
    });

    // ID 2 is completely filled immediately.
    book.match_buy_order(Order {
        id: 2,
        price: 100,
        quantity: 5,
    });

    // Try to reuse ID 2.
    book.add_buy_order(Order {
        id: 2,
        price: 95,
        quantity: 3,
    });

    assert_eq!(book.bids().contains_key(&95), false);
}

#[test]
fn test_partially_filled_incoming_order_can_be_cancelled() {
    let mut book = OrderBook::new();

    book.add_sell_order(Order {
        id: 1,
        price: 100,
        quantity: 5,
    });

    book.match_buy_order(Order {
        id: 2,
        price: 100,
        quantity: 8,
    });

    // 5 units were filled; 3 units remain resting.
    assert_eq!(book.best_bid(), Some(100));
    assert_eq!(book.bids().get(&100).unwrap()[0].quantity, 3);

    let cancelled = book.cancel_order(2);

    assert_eq!(cancelled, true);
    assert_eq!(book.best_bid(), None);
}

#[test]
fn test_duplicate_sell_order_does_not_corrupt_existing_buy_order() {
    let mut book = OrderBook::new();

    book.add_buy_order(Order {
        id: 1,
        price: 100,
        quantity: 5,
    });

    // Attempt to reuse ID 1 on the sell side.
    book.add_sell_order(Order {
        id: 1,
        price: 110,
        quantity: 3,
    });

    // The original buy order should still be cancellable.
    assert_eq!(book.cancel_order(1), true);

    assert_eq!(book.best_bid(), None);
    assert_eq!(book.asks().contains_key(&110), false);
}

#[test]
fn test_mid_price() {
  let mut book = OrderBook::new();

  book.add_buy_order(Order {
    id: 1,
    price: 100,
    quantity: 5,
  });

  book.add_sell_order(Order {
    id: 2,
    price: 105,
    quantity: 7,
  });

  book.add_buy_order(Order {
    id: 3,
    price: 90,
    quantity: 5,
  });

  assert_eq!(book.mid_price(), Some(102.5));
}

#[test]
fn test_mid_price_empty_book() {
    let book = OrderBook::new();

    assert_eq!(book.mid_price(), None);
}

#[test]
fn test_quantity_at_buy_price() {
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
        price: 100,
        quantity: 7,
    });

    assert_eq!(book.quantity_at_price(100, OrderSide::Buy), 15);
}

#[test]
fn test_quantity_at_sell_price() {
    let mut book = OrderBook::new();

    book.add_sell_order(Order {
        id: 4,
        price: 105,
        quantity: 4,
    });

    book.add_sell_order(Order {
        id: 5,
        price: 105,
        quantity: 6,
    });

    assert_eq!(book.quantity_at_price(105, OrderSide::Sell), 10);
}

#[test]
fn test_quantity_at_nonexistent_price() {
    let book = OrderBook::new();

    assert_eq!(book.quantity_at_price(100, OrderSide::Buy), 0);
    assert_eq!(book.quantity_at_price(105, OrderSide::Sell), 0);
}

#[test]
fn test_bid_depth() {
    let mut book = OrderBook::new();

    book.add_buy_order(Order { id: 1, price: 100, quantity: 5 });
    book.add_buy_order(Order { id: 2, price: 100, quantity: 3 });
    book.add_buy_order(Order { id: 3, price: 95, quantity: 10 });
    book.add_buy_order(Order { id: 4, price: 90, quantity: 15 });

    assert_eq!(
        book.bid_depth(),
        vec![
          (100, 8),
          (95, 10),
          (90, 15),
        ]
    );
}

#[test]
fn test_ask_depth() {
    let mut book = OrderBook::new();

    book.add_sell_order(Order { id: 1, price: 105, quantity: 4 });
    book.add_sell_order(Order { id: 2, price: 105, quantity: 6 });
    book.add_sell_order(Order { id: 3, price: 110, quantity: 8 });
    book.add_sell_order(Order { id: 4, price: 115, quantity: 12 });

    assert_eq!(
        book.ask_depth(),
        vec![
            (105, 10),
            (110, 8),
            (115, 12),
        ]
    );
}