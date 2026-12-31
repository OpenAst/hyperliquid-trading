use std::collections::{HashMap, VecDeque};

use crate::engine::market_data::candles::{Candle, Timeframe};

use super::swings::{SwingDetector, SwingError, SwingPoint};

const MAX_RECENT_SWINGS: usize = 500;

type DetectorKey = (String, Timeframe);

#[derive(Debug, Default)]
pub struct SwingDetectorManager {
    detectors: HashMap<DetectorKey, SwingDetector>,
    recent_swings: HashMap<DetectorKey, VecDeque<SwingPoint>>,
}

impl SwingDetectorManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn process_candle(&mut self, candle: Candle) -> Result<Vec<SwingPoint>, SwingError> {
        let key = (candle.symbol.clone(), candle.timeframe);

        let detector = self
            .detectors
            .entry(key.clone())
            .or_insert_with(SwingDetector::new);

        let swings = detector.process_candle(candle)?;

        if !swings.is_empty() {
            let history = self.recent_swings.entry(key).or_default();

            for swing in &swings {
                if history.len() == MAX_RECENT_SWINGS {
                    history.pop_front();
                }

                history.push_back(swing.clone());
            }
        }
        Ok(swings)
    }

    pub fn recent_swings(
        &self,
        symbol: &str,
        timeframe: Timeframe,
    ) -> Option<&VecDeque<SwingPoint>> {
        self.recent_swings.get(&(symbol.to_string(), timeframe))
    }

    pub fn detector_count(&self) -> usize {
        self.detectors.len()
    }
}
