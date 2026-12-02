use crate::service::{Event, LoadStage, LogLevel};

#[repr(C)]
pub struct BrowserText {
    pub data: *const u8,
    pub length: usize,
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserStartStatus {
    Success = 0,
    AlreadyActive = 1,
    /// Ultralight's libraries are missing or incomplete; a log event says why.
    LibraryFailure = 2,
    RendererFailure = 3,
    InvalidFolder = 4,
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserEventKind {
    /// `view`, `name`, `argument`.
    Command = 0,
    /// `view`, `level` ([`BrowserMessageLevel`]), `message`, `source`, `line`, `column`.
    Console = 1,
    /// `view`, `cursor` (Ultralight's `ULCursor`).
    Cursor = 2,
    /// `view`, `stage`, `url`, and for [`BrowserLoadStage::Failure`] `error_code`, `description`, `domain`.
    Load = 3,
    /// `level` ([`BrowserLogLevel`]), `message`.
    Log = 4,
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserLoadStage {
    Begin = 0,
    Finish = 1,
    Failure = 2,
    DomReady = 3,
    WindowObjectReady = 4,
}

/// Severity of a page's console message, Ultralight's `ULMessageLevel`.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserMessageLevel {
    Log = 0,
    Warning = 1,
    Error = 2,
    Debug = 3,
    Information = 4,
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserLogLevel {
    Fatal = 0,
    Error = 1,
    Warning = 2,
    Information = 3,
    Debug = 4,
}

/// The fields of an event; those its kind does not use are zero or empty.
#[repr(C)]
pub struct BrowserEvent {
    pub kind: BrowserEventKind,
    pub view: u32,
    pub level: u32,
    pub cursor: i32,
    pub stage: BrowserLoadStage,
    pub error_code: i32,
    pub line: u32,
    pub column: u32,
    pub name: BrowserText,
    pub argument: BrowserText,
    pub message: BrowserText,
    pub source: BrowserText,
    pub url: BrowserText,
    pub description: BrowserText,
    pub domain: BrowserText,
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserFrameStatus {
    /// Nothing was rendered since the last copy.
    NoNewFrame = 0,
    NewFrame = 1,
    /// The frame has another size than the destination; `frame` has its size.
    SizeMismatch = 2,
    UnknownView = 3,
}

/// Size of a view's frame: BGRA rows from the bottom up, `width * 4` bytes each, as Unity's textures store them.
#[repr(C)]
pub struct BrowserFrame {
    pub width: u32,
    pub height: u32,
}

#[repr(u32)]
pub enum BrowserMouseAction {
    Move = 0,
    Press = 1,
    Release = 2,
}

#[repr(u32)]
pub enum BrowserMouseButton {
    None = 0,
    Left = 1,
    Middle = 2,
    Right = 3,
}

#[repr(u32)]
pub enum BrowserScrollUnit {
    Pixel = 0,
    Page = 1,
}

#[repr(u32)]
pub enum BrowserKeyAction {
    Down = 0,
    Up = 1,
    RawDown = 2,
    /// Text input of the character `character`.
    Character = 3,
}

/// Bits of a key event's modifiers.
#[repr(u32)]
pub enum BrowserKeyModifier {
    Alt = 1,
    Control = 2,
    /// Command on macOS.
    Meta = 4,
    Shift = 8,
}

impl BrowserText {
    pub(super) const EMPTY: Self = Self {
        data: std::ptr::null(),
        length: 0,
    };

    pub(super) fn of(text: &str) -> Self {
        Self {
            data: text.as_ptr(),
            length: text.len(),
        }
    }
}

impl BrowserEvent {
    fn empty(kind: BrowserEventKind) -> Self {
        Self {
            kind,
            view: 0,
            level: 0,
            cursor: 0,
            stage: BrowserLoadStage::Begin,
            error_code: 0,
            line: 0,
            column: 0,
            name: BrowserText::EMPTY,
            argument: BrowserText::EMPTY,
            message: BrowserText::EMPTY,
            source: BrowserText::EMPTY,
            url: BrowserText::EMPTY,
            description: BrowserText::EMPTY,
            domain: BrowserText::EMPTY,
        }
    }

    pub(super) fn describe(event: &Event) -> Self {
        match event {
            Event::Command {
                view,
                name,
                argument,
            } => Self {
                view: *view,
                name: BrowserText::of(name),
                argument: BrowserText::of(argument),
                ..Self::empty(BrowserEventKind::Command)
            },
            Event::Console {
                view,
                level,
                message,
                source,
                line,
                column,
            } => Self {
                view: *view,
                level: *level,
                message: BrowserText::of(message),
                source: BrowserText::of(source),
                line: *line,
                column: *column,
                ..Self::empty(BrowserEventKind::Console)
            },
            Event::Cursor { view, cursor } => Self {
                view: *view,
                cursor: *cursor,
                ..Self::empty(BrowserEventKind::Cursor)
            },
            Event::Load {
                view,
                stage,
                url,
                failure,
            } => {
                let mut load = Self {
                    view: *view,
                    stage: match stage {
                        LoadStage::Begin => BrowserLoadStage::Begin,
                        LoadStage::Finish => BrowserLoadStage::Finish,
                        LoadStage::Failure => BrowserLoadStage::Failure,
                        LoadStage::DomReady => BrowserLoadStage::DomReady,
                        LoadStage::WindowObjectReady => BrowserLoadStage::WindowObjectReady,
                    },
                    url: BrowserText::of(url),
                    ..Self::empty(BrowserEventKind::Load)
                };

                if let Some(failure) = failure {
                    load.error_code = failure.code;
                    load.description = BrowserText::of(&failure.description);
                    load.domain = BrowserText::of(&failure.domain);
                }

                load
            }
            Event::Log { level, message } => Self {
                level: match level {
                    LogLevel::Fatal => BrowserLogLevel::Fatal,
                    LogLevel::Error => BrowserLogLevel::Error,
                    LogLevel::Warning => BrowserLogLevel::Warning,
                    LogLevel::Information => BrowserLogLevel::Information,
                    LogLevel::Debug => BrowserLogLevel::Debug,
                } as u32,
                message: BrowserText::of(message),
                ..Self::empty(BrowserEventKind::Log)
            },
        }
    }
}
