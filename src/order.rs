#[derive(Debug, Clone)]
pub struct Order {
  pub id: u64,
  pub price: u64,
  pub quantity: u64,
}


#[derive(Debug, Clone)]
pub struct Trade {
  pub maker_order_id: u64,
  pub taker_order_id: u64,
  pub price: u64,
  pub quantity: u64,
}


