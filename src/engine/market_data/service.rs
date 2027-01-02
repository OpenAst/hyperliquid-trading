use std::time::{Duration, Instant};

use super::candles::{Candle, CandleBuilder, Timeframe};
use super::events::{MarketEvent, QueuedMarketEvent};
use super::manager::MarketDataManager;
use crate::shutdown::ShutdownReason;
use tokio::sync::{mpsc, watch};
use tokio::time;

const CANDLE_CHANNEL_CAPACITY: usize = 1_000;

#[derive(Debug, Default)]
pub struct ServiceStats {
    events_processed: u64,
    total_processing_time: Duration,
    max_queue_depth: usize,
    total_queue_wait: Duration,
    max_queue_wait: Duration,
}

impl ServiceStats {
    pub fn events_processed(&self) -> u64 {
        self.events_processed
    }

    pub fn average_processing_time(&self) -> Duration {
        if self.events_processed == 0 {
            return Duration::ZERO;
        }

        self.total_processing_time / self.events_processed as u32
    }

    pub fn max_queue_depth(&self) -> usize {
        self.max_queue_depth
    }

    pub fn average_queue_wait(&self) -> Duration {
        if self.events_processed == 0 {
            return Duration::ZERO;
        }

        self.total_queue_wait / self.events_processed as u32
    }

    pub fn max_queue_wait(&self) -> Duration {
        self.max_queue_wait
    }

    fn record_processing(&mut self, elapsed: Duration) {
        self.events_processed += 1;
        self.total_processing_time += elapsed;
    }

    fn record_queue_depth(&mut self, depth: usize) {
        self.max_queue_depth = self.max_queue_depth.max(depth);
    }

    fn record_queue_wait(&mut self, elapsed: Duration) {
        self.total_queue_wait += elapsed;
        self.max_queue_wait = self.max_queue_wait.max(elapsed);
    }
}

#[derive(Debug, Default)]
pub struct MarketDataService {
    manager: MarketDataManager,
    stats: ServiceStats,
    candle_builder: Option<CandleBuilder>,
    candle_errors: u64,
}

impl MarketDataService {
    pub fn new() -> Self {
        Self {
            manager: MarketDataManager::new(),
            stats: ServiceStats::default(),
            candle_builder: Some(CandleBuilder::new(vec![
                Timeframe::OneMinute,
                Timeframe::FiveMinutes,
                Timeframe::FifteenMinutes,
                Timeframe::OneHour,
                Timeframe::FourHours,
            ])),
            candle_errors: 0,
        }
    }

    pub async fn run(
        &mut self,
        mut receiver: mpsc::Receiver<QueuedMarketEvent>,
        candle_sender: Option<mpsc::Sender<Candle>>,
        mut shutdown_receiver: watch::Receiver<Option<ShutdownReason>>,
    ) -> Result<(), String> {
        let mut report_interval = time::interval(Duration::from_secs(5));

        // The first interval tick happens immediately.
        report_interval.tick().await;

        let mut shutdown_reason = None;

        if shutdown_receiver.borrow().is_some() {
            return Ok(());
        }

        loop {
            if shutdown_reason == Some(ShutdownReason::Normal)
                && receiver.is_closed()
                && receiver.is_empty()
            {
                println!("Market data queue drained. Shutting down service.");
                break;
            }

            if shutdown_reason == Some(ShutdownReason::MarketDataGap) {
                println!("Stopping immediately because of a market-data gap.");
                break;
            }

            tokio::select! {
              maybe_event = receiver.recv() => {
                let Some(queued_event) = maybe_event else {
                    break;
                };

                let queue_depth = receiver.len();
                self.stats.record_queue_depth(queue_depth);

                let queue_wait = Instant::now()
                  .duration_since(queued_event.enqueued_at);

                self.stats.record_queue_wait(queue_wait);

                let started_at = Instant::now();

                if let MarketEvent::Trade(trade) = &queued_event.event {
                  if let Some(builder) = self.candle_builder.as_mut() {
                    match builder.process_trade(trade) {
                      Ok(mut candles) => {
                        candles.sort_by_key(|candle| {
                          (
                            candle.end_time,
                            candle.timeframe.duration_ms(),
                            candle.symbol.clone(),
                            candle.start_time,
                          )
                        });

                        for candle in candles {
                          let Some(sender) = candle_sender.as_ref() else {
                            self.candle_errors += 1;
                            return Err("No candle delivery channel available.".to_string());
                          };

                          if sender.send(candle).await.is_err() {
                            self.candle_errors += 1;
                            return Err("Candle delivery worker disconnected.".to_string());
                          }
                        }
                      }

                      Err(error) => {
                        self.candle_errors += 1;
                        eprintln!("Candle construction error: {:?}", error);
                      }
                    }
                  }
                }

                self.manager.process_event(queued_event.event);
                self.stats.record_processing(started_at.elapsed());
              }

              _ = report_interval.tick() => {
                self.report_market_data(Instant::now());
              }

              result = shutdown_receiver.changed(), if shutdown_reason.is_none() => {
                if result.is_err() {
                    eprintln!("Shutdown sender dropped.");
                    shutdown_reason = Some(ShutdownReason::Normal);
                } else if let Some(reason) = *shutdown_receiver.borrow_and_update() {
                    shutdown_reason = Some(reason);

                    println!("Market data service received shutdown signal: {:?}", reason);
                }
              }
            }
        }

        println!("Market data channel closed.");

        Ok(())
    }

    fn report_market_data(&self, now: Instant) {
        for symbol in self.manager.market_symbols() {
            let Some(state) = self.manager.get_market_state(symbol) else {
                continue;
            };

            let Some(stats) = self.manager.get_market_stats(symbol) else {
                continue;
            };

            let l2_status = match state.is_order_book_stale(now, Duration::from_secs(10)) {
                Some(false) => "Fresh",
                Some(true) => "Stale",
                None => "Not received",
            };

            let bbo_status = match state.is_bbo_stale(now, Duration::from_secs(5)) {
                Some(false) => "Fresh",
                Some(true) => "Stale",
                None => "Not received",
            };

            println!("\n========== {} MARKET DATA ==========", symbol);
            println!("L2 snapshots received:  {}", stats.l2_snapshots_received());
            println!("BBO updates received:   {}", stats.bbo_updates_received());
            println!("Public trades received: {}", stats.public_trades_received());
            println!("Rejected L2 snapshots:  {}", stats.rejected_l2_snapshots());
            println!("Rejected BBO updates:   {}", stats.rejected_bbo_updates());
            println!("L2 status:              {}", l2_status);
            println!("BBO status:             {}", bbo_status);
            println!("====================================");
        }

        println!("\n========== SERVICE PERFORMANCE ==========");
        println!("Events processed:       {}", self.stats.events_processed());
        println!(
            "Average processing time: {:?}",
            self.stats.average_processing_time()
        );
        println!("Maximum queue depth:    {}", self.stats.max_queue_depth());
        println!(
            "Average queue wait:     {:?}",
            self.stats.average_queue_wait()
        );
        println!("Maximum queue wait:     {:?}", self.stats.max_queue_wait());
        println!("Candle errors:          {}", self.candle_errors);
        println!("=========================================");
    }

    pub fn candle_errors(&self) -> u64 {
        self.candle_errors
    }

    pub fn manager(&self) -> &MarketDataManager {
        &self.manager
    }
}

pub fn candle_channel() -> (mpsc::Sender<Candle>, mpsc::Receiver<Candle>) {
    mpsc::channel(CANDLE_CHANNEL_CAPACITY)
}
