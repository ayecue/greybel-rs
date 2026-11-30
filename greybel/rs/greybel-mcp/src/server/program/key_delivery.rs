use std::fmt::Write as _;
use std::time::Duration;

use greybel_io::Key;

/// A key the program read: when it first read it and how many consecutive keyboard-reading polls returned it.
struct KeyDelivery {
    key: Key,
    time: Duration,
    first_poll: Option<u32>,
    last_poll: Option<u32>,
    frame: Option<usize>,
}

/// The keys the program read, in order, for the run's result.
#[derive(Default)]
pub struct KeyDeliveryLog {
    deliveries: Vec<KeyDelivery>,
}

impl KeyDeliveryLog {
    const LIMIT: usize = 40;

    /// Records a key a keyboard-reading `poll_input` call returned; consecutive polls of one key count as one entry.
    pub fn record_poll(&mut self, key: Key, time: Duration, poll: u32, frame: Option<usize>) {
        if let Some(last) = self.deliveries.last_mut()
            && last.key == key
            && last
                .last_poll
                .is_some_and(|last_poll| last_poll + 1 == poll)
        {
            last.last_poll = Some(poll);

            return;
        }

        self.deliveries.push(KeyDelivery {
            key,
            time,
            first_poll: Some(poll),
            last_poll: Some(poll),
            frame,
        });
    }

    /// Records a key an any-key `user_input` call returned.
    pub fn record_read(&mut self, key: Key, time: Duration, frame: Option<usize>) {
        self.deliveries.push(KeyDelivery {
            key,
            time,
            first_poll: None,
            last_poll: None,
            frame,
        });
    }

    /// One line per key read, such as "`w` at 1.25 s (frame 6), polls 5 to 9".
    pub fn format(&self) -> Option<String> {
        if self.deliveries.is_empty() {
            return None;
        }

        let mut text = "Keys read by the program:".to_owned();

        for delivery in self.deliveries.iter().take(Self::LIMIT) {
            let _ = write!(
                text,
                "\n  `{}` at {:.2} s",
                Self::format_key(delivery.key),
                delivery.time.as_secs_f64()
            );

            if let Some(frame) = delivery.frame {
                let _ = write!(text, " (frame {frame})");
            }

            match (delivery.first_poll, delivery.last_poll) {
                (Some(first), Some(last)) if first == last => {
                    let _ = write!(text, ", poll {first}");
                }
                (Some(first), Some(last)) => {
                    let _ = write!(text, ", polls {first} to {last}");
                }
                _ => text.push_str(", any-key input"),
            }
        }

        if self.deliveries.len() > Self::LIMIT {
            let _ = write!(
                text,
                "\n  ... and {} more",
                self.deliveries.len() - Self::LIMIT
            );
        }

        Some(text)
    }

    fn format_key(key: Key) -> String {
        match key {
            Key::Char(' ') => "Space".to_owned(),
            Key::Char(char) => char.to_string(),
            key => format!("{key:?}"),
        }
    }
}
