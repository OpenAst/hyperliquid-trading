use std::time::{Duration, Instant};

use tokio::sync::mpsc;
use tokio::time;

use super::candles::{Candle, CandleBuilder, CandleError, Timeframe};
use super::events::{MarketEvent, QueuedMarketEvent};
use super::manager::MarketDataManager;

#[derive(Debug, Default)]
pub struct ServiceStats {
    events_processed: u64,
    total_processing_time: Duration,
    max_queue_depth: usize,
    total_queue_wait: Duration,
    max_queue_wait: Duration,
}

#[derive(Debug, Default)]
pub struct MarketDataService {
    manager: MarketDataManager,
    stats: ServiceStats,
    candle_builder: Option<CandleBuilder>,
    candle_errors: u64,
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

    pub fn average_queue_wait(&self) -> Duration {
        if self.events_processed == 0 {
            return Duration::ZERO;
        }

        self.total_queue_wait / self.events_processed as u32
    }

    pub fn max_queue_wait(&self) -> Duration {
        self.max_queue_wait
    }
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
        mut candle_sender: Option<mpsc::Sender<Candle>>,
    ) {
        let mut report_interval = time::interval(Duration::from_secs(5));

        // The first interval tick happens immediately.
        // Skip it so our first report comes after five seconds.
        report_interval.tick().await;

        loop {
            tokio::select! {
              event = receiver.recv() => {
                match event {
                  Some(queued_event) => {
                    let queue_depth = receiver.len();

                    self.stats.record_queue_depth(queue_depth);

                    let queue_wait = Instant::now()
                      .duration_since(queued_event.enqueued_at);

                    self.stats.record_queue_wait(queue_wait);

                    let started_at = Instant::now();

                    if let MarketEvent::Trade(trade) = &queued_event.event {
                      if let Some(builder) = self.candle_builder.as_mut() {
                        match builder.process_trade(trade) {
                          Ok(candles) => {
                            for candle in candles {
                              if let Some(sender) = candle_sender.as_ref() {
                                if sender.send(candle).await.is_err() {
                                  eprintln!("Candle consumer has disconnected.");
                                  candle_sender = None;
                                  break;
                                }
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
                    let processing_time = started_at.elapsed();

                    self.stats.record_processing(processing_time);
                  }
                  None => {
                    println!("Market data channel closed.");
                    break;
                  }
                }
              }

              _ = report_interval.tick() => {
                self.report_market_data(std::time::Instant::now());
              }
            }
        }
    }

    fn report_market_data(&self, now: std::time::Instant) {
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

            println!("\n========== SERVICE PERFORMANCE ==========");
            println!("Events processed:       {}", self.stats.events_processed());
            println!(
                "Average processing time: {:?}",
                self.stats.average_processing_time()
            );
            println!("Maximum queue depth:    {}", self.stats.max_queue_depth());
            println!("=========================================");
            println!(
                "Average queue wait:     {:?}",
                self.stats.average_queue_wait()
            );

            println!("Maximum queue wait:     {:?}", self.stats.max_queue_wait());
        }
    }

    pub fn candle_errors(&self) -> u64 {
        self.candle_errors
    }

    pub fn manager(&self) -> &MarketDataManager {
        &self.manager
    }
}
