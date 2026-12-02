use greyhack_browser_bridge::service::{Event, LogLevel};

/// A log event whose message is `index`.
pub fn log(index: usize) -> Event {
    Event::Log {
        level: LogLevel::Information,
        message: index.to_string(),
    }
}
