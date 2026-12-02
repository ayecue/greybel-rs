use std::collections::VecDeque;
use std::sync::Mutex;

/// Stage of a main-frame load.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadStage {
    Begin,
    Finish,
    Failure,
    DomReady,
    WindowObjectReady,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogLevel {
    Fatal,
    Error,
    Warning,
    Information,
    Debug,
}

impl LogLevel {
    /// The level of Ultralight's `ULLogLevel` value.
    pub fn from_ultralight(level: u32) -> Self {
        match level {
            0 => Self::Fatal,
            1 => Self::Error,
            2 => Self::Warning,
            3 => Self::Information,
            _ => Self::Debug,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadFailure {
    pub code: i32,
    pub description: String,
    pub domain: String,
}

/// Something the plugin reads with `greyhack_browser_next_event`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A page's script called the command function with the view's token.
    Command {
        view: u32,
        name: String,
        argument: String,
    },
    Console {
        view: u32,
        level: u32,
        message: String,
        source: String,
        line: u32,
        column: u32,
    },
    Cursor {
        view: u32,
        cursor: i32,
    },
    Load {
        view: u32,
        stage: LoadStage,
        url: String,
        failure: Option<LoadFailure>,
    },
    Log {
        level: LogLevel,
        message: String,
    },
}

/// Events from the render thread for the game's main thread. The oldest events go first once the plugin stops
/// reading them.
pub struct EventQueue {
    events: Mutex<VecDeque<Event>>,
}

impl EventQueue {
    const CAPACITY: usize = 4096;

    pub const fn new() -> Self {
        Self {
            events: Mutex::new(VecDeque::new()),
        }
    }

    pub fn push(&self, event: Event) {
        let mut events = self
            .events
            .lock()
            .unwrap_or_else(|error| error.into_inner());

        if events.len() == Self::CAPACITY {
            events.pop_front();
        }

        events.push_back(event);
    }

    pub fn log(&self, level: LogLevel, message: impl Into<String>) {
        self.push(Event::Log {
            level,
            message: message.into(),
        });
    }

    pub fn pop(&self) -> Option<Event> {
        self.events
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .pop_front()
    }

    pub fn clear(&self) {
        self.events
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clear();
    }
}

impl Default for EventQueue {
    fn default() -> Self {
        Self::new()
    }
}

pub static EVENTS: EventQueue = EventQueue::new();
