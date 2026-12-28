use crate::exchange::hyperliquid::heartbeat::{Heartbeat, PongOutcome};

use std::time::Duration;
use tokio::time::Instant;

fn test_heartbeat() -> (Heartbeat, Instant) {
    let start = Instant::now();

    let heartbeat = Heartbeat::new(start, Duration::from_secs(50), Duration::from_secs(10));

    (heartbeat, start)
}

#[test]
fn test_ping_is_not_due_initially() {
    let (heartbeat, start) = test_heartbeat();

    assert!(!heartbeat.should_send_ping(start));
}

#[test]
fn test_ping_becomes_due_after_interval() {
    let (heartbeat, start) = test_heartbeat();

    let later = start + Duration::from_secs(50);

    assert!(heartbeat.should_send_ping(later));
}

#[test]
fn test_ping_deadline_is_created_after_sending() {
    let (mut heartbeat, start) = test_heartbeat();

    let sent_at = start + Duration::from_secs(50);

    heartbeat.mark_ping_sent(sent_at);

    assert_eq!(
        heartbeat.pong_deadline(),
        Some(sent_at + Duration::from_secs(10))
    );
}

#[test]
fn test_another_ping_is_not_sent_while_waiting_for_pong() {
    let (mut heartbeat, start) = test_heartbeat();

    let sent_at = start + Duration::from_secs(50);

    heartbeat.mark_ping_sent(sent_at);

    let later = sent_at + Duration::from_secs(5);

    assert!(!heartbeat.should_send_ping(later));
}

#[test]
fn test_pong_received_before_deadline_is_accepted() {
    let (mut heartbeat, start) = test_heartbeat();

    let sent_at = start + Duration::from_secs(50);

    heartbeat.mark_ping_sent(sent_at);

    let pong_time = sent_at + Duration::from_secs(4);

    assert_eq!(heartbeat.on_pong_received(pong_time), PongOutcome::Accepted);

    assert_eq!(heartbeat.pong_deadline(), None);
}

#[test]
fn test_late_pong_is_rejected() {
    let (mut heartbeat, start) = test_heartbeat();

    let sent_at = start + Duration::from_secs(50);

    heartbeat.mark_ping_sent(sent_at);

    let late_pong = sent_at + Duration::from_secs(10);

    assert_eq!(heartbeat.on_pong_received(late_pong), PongOutcome::Late);
}

#[test]
fn test_unexpected_pong_is_rejected() {
    let (mut heartbeat, start) = test_heartbeat();

    assert_eq!(heartbeat.on_pong_received(start), PongOutcome::Unexpected);
}

#[test]
fn test_heartbeat_times_out_at_deadline() {
    let (mut heartbeat, start) = test_heartbeat();

    let sent_at = start + Duration::from_secs(50);

    heartbeat.mark_ping_sent(sent_at);

    let deadline = sent_at + Duration::from_secs(10);

    assert!(!heartbeat.is_timed_out(deadline - Duration::from_secs(1)));

    assert!(heartbeat.is_timed_out(deadline));
}

#[test]
fn test_next_ping_is_scheduled_after_accepted_pong() {
    let (mut heartbeat, start) = test_heartbeat();

    let sent_at = start + Duration::from_secs(50);

    heartbeat.mark_ping_sent(sent_at);

    let pong_time = sent_at + Duration::from_secs(4);

    heartbeat.on_pong_received(pong_time);

    assert_eq!(
        heartbeat.next_ping_at(),
        pong_time + Duration::from_secs(50)
    );
}
