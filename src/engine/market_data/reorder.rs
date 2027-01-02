use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::candles::Candle;
use super::startup::candle_identity;

#[derive(Debug, PartialEq, Eq)]
pub enum ReorderError {
    Duplicate,
    Late {
        candle_end_time: u64,
        last_released_end_time: u64,
    },
}

struct BufferedCandle {
    candle: Candle,
    received_at: Instant,
}

#[derive(Default)]
struct ReleasedState {
    last_end_time: Option<u64>,
    identities: Vec<(String, super::candles::Timeframe, u64)>,
}

pub struct ReorderBuffer {
    pending: Vec<BufferedCandle>,
    max_seen_end: HashMap<String, u64>,
    released: HashMap<String, ReleasedState>,
    allowed_lateness_ms: u64,
    max_wait: Duration,
    max_capacity: usize,
}

impl ReorderBuffer {
    pub fn new(allowed_lateness_ms: u64, max_wait: Duration, max_capacity: usize) -> Self {
        Self {
            pending: Vec::new(),
            max_seen_end: HashMap::new(),
            released: HashMap::new(),
            allowed_lateness_ms,
            max_wait,
            max_capacity: max_capacity.max(1),
        }
    }

    pub fn push(&mut self, candle: Candle, now: Instant) -> Result<Vec<Candle>, ReorderError> {
        let identity = candle_identity(&candle);

        if self
            .pending
            .iter()
            .any(|entry| candle_identity(&entry.candle) == identity)
        {
            return Err(ReorderError::Duplicate);
        }

        let state = self.released.entry(candle.symbol.clone()).or_default();

        if let Some(last_end_time) = state.last_end_time {
            if candle.end_time < last_end_time {
                return Err(ReorderError::Late {
                    candle_end_time: candle.end_time,
                    last_released_end_time: last_end_time,
                });
            }

            if candle.end_time == last_end_time && state.identities.contains(&identity) {
                return Err(ReorderError::Duplicate);
            }
        }

        self.max_seen_end
            .entry(candle.symbol.clone())
            .and_modify(|current| {
                *current = (*current).max(candle.end_time);
            })
            .or_insert(candle.end_time);

        self.pending.push(BufferedCandle {
            candle,
            received_at: now,
        });

        // Enforce capacity immediately.
        let mut ready = Vec::new();
        self.release_for_capacity(&mut ready);

        self.record_released(&ready);
        sort_candles(&mut ready);

        Ok(ready)
    }

    pub fn drain_ready(&mut self, now: Instant) -> Vec<Candle> {
        let mut timed_out_cutoffs: HashMap<String, u64> = HashMap::new();

        // Find the latest event-time candle that has timed out
        // for each symbol.
        for entry in &self.pending {
            let timed_out = now.saturating_duration_since(entry.received_at) >= self.max_wait;

            if timed_out {
                timed_out_cutoffs
                    .entry(entry.candle.symbol.clone())
                    .and_modify(|current| {
                        *current = (*current).max(entry.candle.end_time);
                    })
                    .or_insert(entry.candle.end_time);
            }
        }

        let mut ready = Vec::new();
        let mut remaining = Vec::new();

        for entry in self.pending.drain(..) {
            let symbol = &entry.candle.symbol;

            let watermark = self
                .max_seen_end
                .get(symbol)
                .copied()
                .unwrap_or(entry.candle.end_time)
                .saturating_sub(self.allowed_lateness_ms);

            let timeout_ready = timed_out_cutoffs
                .get(symbol)
                .is_some_and(|cutoff| entry.candle.end_time <= *cutoff);

            let watermark_ready = entry.candle.end_time <= watermark;

            if timeout_ready || watermark_ready {
                ready.push(entry.candle);
            } else {
                remaining.push(entry);
            }
        }

        self.pending = remaining;

        self.record_released(&ready);
        sort_candles(&mut ready);

        ready
    }

    pub fn flush(&mut self) -> Vec<Candle> {
        let mut candles: Vec<Candle> = self.pending.drain(..).map(|entry| entry.candle).collect();

        sort_candles(&mut candles);
        self.record_released(&candles);

        candles
    }

    pub fn len(&self) -> usize {
        self.pending.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    fn release_for_capacity(&mut self, ready: &mut Vec<Candle>) {
        while self.pending.len() > self.max_capacity {
            let Some(oldest_symbol) = self
                .pending
                .iter()
                .min_by_key(|entry| entry.received_at)
                .map(|entry| entry.candle.symbol.clone())
            else {
                break;
            };

            let oldest_end = self
                .pending
                .iter()
                .filter(|entry| entry.candle.symbol == oldest_symbol)
                .map(|entry| entry.candle.end_time)
                .min();

            let Some(oldest_end) = oldest_end else {
                break;
            };

            let mut remaining = Vec::new();

            for entry in self.pending.drain(..) {
                if entry.candle.symbol == oldest_symbol && entry.candle.end_time <= oldest_end {
                    ready.push(entry.candle);
                } else {
                    remaining.push(entry);
                }
            }

            self.pending = remaining;
        }
    }

    fn record_released(&mut self, candles: &[Candle]) {
        for candle in candles {
            let identity = candle_identity(candle);
            let state = self.released.entry(candle.symbol.clone()).or_default();

            match state.last_end_time {
                Some(last) if candle.end_time < last => {}

                Some(last) if candle.end_time == last => {
                    if !state.identities.contains(&identity) {
                        state.identities.push(identity);
                    }
                }

                _ => {
                    state.last_end_time = Some(candle.end_time);
                    state.identities.clear();
                    state.identities.push(identity);
                }
            }
        }
    }
}

fn sort_candles(candles: &mut [Candle]) {
    candles.sort_by_key(|candle| {
        (
            candle.end_time,
            candle.timeframe.duration_ms(),
            candle.symbol.clone(),
            candle.start_time,
        )
    });
}
