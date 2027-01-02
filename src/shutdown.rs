#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShutdownReason {
    Normal,
    MarketDataGap,
}
