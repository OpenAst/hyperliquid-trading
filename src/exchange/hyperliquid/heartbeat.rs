use std::time::Duration;
use tokio::time::Instant;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum PongOutcome {
    Accepted,
    Late,
    Unexpected,
}

pub(crate) struct Heartbeat {
    ping_interval: Duration,
    pong_timeout: Duration,
    next_ping_at: Instant,
    pong_deadline: Option<Instant>,
}

impl Heartbeat {
    pub(crate) fn new(now: Instant, ping_interval: Duration, pong_timeout: Duration) -> Self {
        Self {
            ping_interval,
            pong_timeout,
            next_ping_at: now + ping_interval,
            pong_deadline: None,
        }
    }

    pub(crate) fn should_send_ping(&self, now: Instant) -> bool {
        self.pong_deadline.is_none() && now >= self.next_ping_at
    }

    pub(crate) fn mark_ping_sent(&mut self, now: Instant) {
        self.pong_deadline = Some(now + self.pong_timeout);
    }

    pub(crate) fn on_pong_received(&mut self, now: Instant) -> PongOutcome {
        match self.pong_deadline {
            None => PongOutcome::Unexpected,

            Some(deadline) if now >= deadline => PongOutcome::Late,

            Some(_) => {
                self.pong_deadline = None;

                self.next_ping_at = now + self.ping_interval;

                PongOutcome::Accepted
            }
        }
    }

    pub(crate) fn is_timed_out(&self, now: Instant) -> bool {
        matches!(
          self.pong_deadline,
          Some(deadline) if now >= deadline
        )
    }

    pub(crate) fn next_ping_at(&self) -> Instant {
        self.next_ping_at
    }

    pub(crate) fn pong_deadline(&self) -> Option<Instant> {
        self.pong_deadline
    }
}
