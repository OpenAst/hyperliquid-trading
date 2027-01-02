use std::collections::{HashMap, HashSet, VecDeque};

use super::events::PublicTrade;

const MAX_RECENT_TRADE_IDS_PER_SYMBOL: usize = 100_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Timeframe {
    OneMinute,
    FiveMinutes,
    FifteenMinutes,
    OneHour,
    FourHours,
}

impl Timeframe {
    pub fn duration_ms(&self) -> u64 {
        match self {
            Self::OneMinute => 60_000,
            Self::FiveMinutes => 300_000,
            Self::FifteenMinutes => 900_000,
            Self::OneHour => 3_600_000,
            Self::FourHours => 14_400_000,
        }
    }

    pub fn exchange_interval(&self) -> &'static str {
        match self {
            Self::OneMinute => "1m",
            Self::FiveMinutes => "5m",
            Self::FifteenMinutes => "15m",
            Self::OneHour => "1h",
            Self::FourHours => "4h",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candle {
    pub symbol: String,
    pub timeframe: Timeframe,
    pub start_time: u64,
    pub end_time: u64,
    pub open: u64,
    pub high: u64,
    pub low: u64,
    pub close: u64,
    pub volume: u64,
    pub trade_count: u64,
}

impl Candle {
    fn from_trade(trade: &PublicTrade, timeframe: Timeframe) -> Result<Self, CandleError> {
        let duration = timeframe.duration_ms();
        let start_time = (trade.timestamp / duration) * duration;
        let end_time = start_time
            .checked_add(duration)
            .ok_or(CandleError::TimestampOverflow)?;

        Ok(Self {
            symbol: trade.symbol.clone(),
            timeframe,
            start_time,
            end_time,
            open: trade.price,
            high: trade.price,
            low: trade.price,
            close: trade.price,
            volume: trade.quantity,
            trade_count: 1,
        })
    }

    fn update(&mut self, trade: &PublicTrade) -> Result<(), CandleError> {
        let new_volume = self
            .volume
            .checked_add(trade.quantity)
            .ok_or(CandleError::VolumeOverflow)?;

        let new_trade_count = self
            .trade_count
            .checked_add(1)
            .ok_or(CandleError::TradeCountOverflow)?;

        self.high = self.high.max(trade.price);
        self.low = self.low.min(trade.price);
        self.close = trade.price;
        self.volume = new_volume;
        self.trade_count = new_trade_count;

        Ok(())
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum CandleError {
    DuplicateTrade,
    OutOfOrderTrade,
    TimestampOverflow,
    VolumeOverflow,
    TradeCountOverflow,
}

#[derive(Debug)]
pub struct CandleBuilder {
    timeframes: Vec<Timeframe>,
    active_candles: HashMap<(String, Timeframe), Candle>,
    last_trade_timestamps: HashMap<String, u64>,
    seen_trade_ids: HashMap<String, RecentTradeIds>,
}

#[derive(Debug, Default)]
struct RecentTradeIds {
    ids: HashSet<u64>,
    insertion_order: VecDeque<u64>,
}

impl RecentTradeIds {
    fn contains(&self, trade_id: u64) -> bool {
        self.ids.contains(&trade_id)
    }

    fn insert(&mut self, trade_id: u64) {
        if !self.ids.insert(trade_id) {
            return;
        }

        self.insertion_order.push_back(trade_id);

        while self.insertion_order.len() > MAX_RECENT_TRADE_IDS_PER_SYMBOL {
            if let Some(expired_id) = self.insertion_order.pop_front() {
                self.ids.remove(&expired_id);
            }
        }
    }
}

impl CandleBuilder {
    pub fn new(timeframes: Vec<Timeframe>) -> Self {
        Self {
            timeframes,
            active_candles: HashMap::new(),
            last_trade_timestamps: HashMap::new(),
            seen_trade_ids: HashMap::new(),
        }
    }

    pub fn process_trade(&mut self, trade: &PublicTrade) -> Result<Vec<Candle>, CandleError> {
        if self
            .seen_trade_ids
            .get(&trade.symbol)
            .is_some_and(|ids| ids.contains(trade.trade_id))
        {
            return Err(CandleError::DuplicateTrade);
        }

        if self
            .last_trade_timestamps
            .get(&trade.symbol)
            .is_some_and(|last| trade.timestamp < *last)
        {
            return Err(CandleError::OutOfOrderTrade);
        }

        // Validate all timeframe calculations before changing any candle.
        let mut boundaries = Vec::with_capacity(self.timeframes.len());

        for timeframe in &self.timeframes {
            let duration = timeframe.duration_ms();
            let start_time = (trade.timestamp / duration) * duration;
            let end_time = start_time
                .checked_add(duration)
                .ok_or(CandleError::TimestampOverflow)?;

            let key = (trade.symbol.clone(), *timeframe);

            if let Some(candle) = self.active_candles.get(&key) {
                if start_time == candle.start_time {
                    candle
                        .volume
                        .checked_add(trade.quantity)
                        .ok_or(CandleError::VolumeOverflow)?;

                    candle
                        .trade_count
                        .checked_add(1)
                        .ok_or(CandleError::TradeCountOverflow)?;
                }
            }

            boundaries.push((*timeframe, start_time, end_time));
        }

        let mut completed_candles = Vec::new();

        for (timeframe, start_time, _) in boundaries {
            let key = (trade.symbol.clone(), timeframe);

            match self.active_candles.get(&key) {
                Some(candle) if start_time == candle.start_time => {
                    self.active_candles.get_mut(&key).unwrap().update(trade)?;
                }

                Some(candle) if start_time > candle.start_time => {
                    let completed = self.active_candles.remove(&key).unwrap();

                    completed_candles.push(completed);

                    let new_candle = Candle::from_trade(trade, timeframe)?;
                    self.active_candles.insert(key, new_candle);
                }

                None => {
                    let new_candle = Candle::from_trade(trade, timeframe)?;
                    self.active_candles.insert(key, new_candle);
                }

                _ => return Err(CandleError::OutOfOrderTrade),
            }
        }

        self.last_trade_timestamps
            .insert(trade.symbol.clone(), trade.timestamp);

        self.seen_trade_ids
            .entry(trade.symbol.clone())
            .or_default()
            .insert(trade.trade_id);

        Ok(completed_candles)
    }

    pub fn active_candle(&self, symbol: &str, timeframe: Timeframe) -> Option<&Candle> {
        self.active_candles.get(&(symbol.to_string(), timeframe))
    }
}
