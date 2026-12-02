use std::sync::mpsc::SyncSender;

use crate::security::ViewToken;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseAction {
    Move,
    Press,
    Release,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButton {
    None,
    Left,
    Middle,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollUnit {
    Pixel,
    Page,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyAction {
    Down,
    Up,
    RawDown,
    /// Text input of one character.
    Character(char),
}

/// Work for the render thread, which owns every Ultralight object.
pub enum Command {
    CreateView {
        view: u32,
        width: u32,
        height: u32,
        token: ViewToken,
    },
    DestroyView {
        view: u32,
    },
    LoadHtml {
        view: u32,
        html: String,
    },
    /// Runs once the page's DOM is ready.
    EvaluateScript {
        view: u32,
        script: String,
    },
    Resize {
        view: u32,
        width: u32,
        height: u32,
    },
    Mouse {
        view: u32,
        action: MouseAction,
        x: i32,
        y: i32,
        button: MouseButton,
    },
    Scroll {
        view: u32,
        unit: ScrollUnit,
        delta_x: i32,
        delta_y: i32,
        x: i32,
        y: i32,
    },
    Key {
        view: u32,
        action: KeyAction,
        virtual_key_code: i32,
        modifiers: u32,
    },
    Focus {
        view: u32,
        focused: bool,
    },
    /// Premultiplied BGRA rows from the top down, `width * 4` bytes each.
    RegisterImage {
        id: String,
        width: u32,
        height: u32,
        pixels: Vec<u8>,
    },
    /// Destroys every view, then signals `reply`.
    Pause {
        reply: SyncSender<()>,
    },
}
