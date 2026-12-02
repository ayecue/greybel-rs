use greyhack_browser_bridge::service::{EventQueue, LogLevel};

use crate::support::log;

#[test]
fn should_return_events_in_order() {
    let events = EventQueue::new();

    events.push(log(1));
    events.push(log(2));

    assert_eq!(events.pop(), Some(log(1)));
    assert_eq!(events.pop(), Some(log(2)));
    assert_eq!(events.pop(), None);
}

#[test]
fn should_drop_the_oldest_events_once_full() {
    let events = EventQueue::new();

    for index in 0..5000 {
        events.push(log(index));
    }

    assert_eq!(events.pop(), Some(log(5000 - 4096)));
}

#[test]
fn should_map_ultralight_log_levels() {
    assert_eq!(LogLevel::from_ultralight(0), LogLevel::Fatal);
    assert_eq!(LogLevel::from_ultralight(2), LogLevel::Warning);
    assert_eq!(LogLevel::from_ultralight(4), LogLevel::Debug);
    assert_eq!(LogLevel::from_ultralight(9), LogLevel::Debug);
}
