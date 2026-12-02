#![allow(unsafe_code)]

use std::path::PathBuf;
use std::sync::Mutex;

use super::types::{BrowserEvent, BrowserFrame, BrowserFrameStatus, BrowserStartStatus};
use crate::security::ViewToken;
use crate::service::{
    Command, EVENTS, Event, FrameCopy, KeyAction, LogLevel, MouseAction, MouseButton, ScrollUnit,
    Service, StartError,
};

/// The event whose text the plugin reads.
static CURRENT_EVENT: Mutex<Option<Event>> = Mutex::new(None);

/// # Safety
/// `data` points to `length` readable bytes, or `length` is 0.
unsafe fn text<'a>(data: *const u8, length: usize) -> Option<&'a str> {
    if length == 0 {
        return Some("");
    }

    if data.is_null() {
        return None;
    }

    // SAFETY: guaranteed by the caller.
    std::str::from_utf8(unsafe { std::slice::from_raw_parts(data, length) }).ok()
}

fn send(command: Command) {
    let _ = Service::send(command);
}

/// Loads Ultralight's libraries from `folder`, the plugin folder with them and `resources/`, and starts rendering.
///
/// # Safety
/// `folder` points to `folder_length` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn greyhack_browser_start(
    folder: *const u8,
    folder_length: usize,
) -> BrowserStartStatus {
    // SAFETY: guaranteed by the caller.
    let Some(folder) = (unsafe { text(folder, folder_length) }).filter(|folder| !folder.is_empty())
    else {
        return BrowserStartStatus::InvalidFolder;
    };

    match Service::start(PathBuf::from(folder)) {
        Ok(()) => BrowserStartStatus::Success,
        Err(StartError::Active) => BrowserStartStatus::AlreadyActive,
        Err(error @ StartError::Load(_)) => {
            EVENTS.log(LogLevel::Error, error.to_string());

            BrowserStartStatus::LibraryFailure
        }
        Err(error) => {
            EVENTS.log(LogLevel::Error, error.to_string());

            BrowserStartStatus::RendererFailure
        }
    }
}

/// Destroys every view and pauses rendering; Ultralight's renderer remains for a later start.
#[unsafe(no_mangle)]
pub extern "C" fn greyhack_browser_stop() {
    Service::stop();
}

#[unsafe(no_mangle)]
pub extern "C" fn greyhack_browser_is_active() -> bool {
    Service::is_active()
}

/// Makes `<img src="id.imgsrc">` show an image: `pixels` are premultiplied BGRA rows from the top down,
/// `width * 4` bytes each. The pixels are copied.
///
/// # Safety
/// `id` points to `id_length` bytes and `pixels` to `width * height * 4` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn greyhack_browser_register_image(
    id: *const u8,
    id_length: usize,
    pixels: *const u8,
    width: u32,
    height: u32,
) -> bool {
    // SAFETY: guaranteed by the caller.
    let Some(id) = (unsafe { text(id, id_length) }).filter(|id| !id.is_empty()) else {
        return false;
    };
    let length = width as usize * height as usize * 4;

    if pixels.is_null() || length == 0 {
        return false;
    }

    // SAFETY: guaranteed by the caller.
    let pixels = unsafe { std::slice::from_raw_parts(pixels, length) }.to_vec();

    Service::send(Command::RegisterImage {
        id: id.to_owned(),
        width,
        height,
        pixels,
    })
}

/// Creates a view and writes its token, which its scripts pass to `__ulb_nc__(token, name, argument)`, as 32 bytes
/// of text to `token`. Returns 0 if the browser is not running.
///
/// # Safety
/// `token` points to 32 writable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn greyhack_browser_view_create(
    width: u32,
    height: u32,
    token: *mut u8,
) -> u32 {
    if token.is_null() {
        return 0;
    }

    let Some((view, view_token)) = Service::create_view(width, height) else {
        return 0;
    };

    // SAFETY: guaranteed by the caller.
    unsafe {
        std::ptr::copy_nonoverlapping(view_token.as_str().as_ptr(), token, ViewToken::LENGTH)
    };

    view
}

#[unsafe(no_mangle)]
pub extern "C" fn greyhack_browser_view_destroy(view: u32) {
    send(Command::DestroyView { view });
}

/// Loads `html` with a request policy that blocks every network request.
///
/// # Safety
/// `html` points to `html_length` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn greyhack_browser_view_load_html(
    view: u32,
    html: *const u8,
    html_length: usize,
) {
    // SAFETY: guaranteed by the caller.
    if let Some(html) = unsafe { text(html, html_length) } {
        send(Command::LoadHtml {
            view,
            html: html.to_owned(),
        });
    }
}

/// Runs `script` in the page once its DOM is ready.
///
/// # Safety
/// `script` points to `script_length` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn greyhack_browser_view_evaluate_script(
    view: u32,
    script: *const u8,
    script_length: usize,
) {
    // SAFETY: guaranteed by the caller.
    if let Some(script) = unsafe { text(script, script_length) } {
        send(Command::EvaluateScript {
            view,
            script: script.to_owned(),
        });
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn greyhack_browser_view_resize(view: u32, width: u32, height: u32) {
    send(Command::Resize {
        view,
        width,
        height,
    });
}

/// `action` is a [`BrowserMouseAction`] and `button` a [`BrowserMouseButton`]; positions are pixels from the top
/// left.
#[unsafe(no_mangle)]
pub extern "C" fn greyhack_browser_view_mouse_event(
    view: u32,
    action: u32,
    x: i32,
    y: i32,
    button: u32,
) {
    let action = match action {
        0 => MouseAction::Move,
        1 => MouseAction::Press,
        2 => MouseAction::Release,
        _ => return,
    };
    let button = match button {
        1 => MouseButton::Left,
        2 => MouseButton::Middle,
        3 => MouseButton::Right,
        _ => MouseButton::None,
    };

    send(Command::Mouse {
        view,
        action,
        x,
        y,
        button,
    });
}

/// `unit` is a [`BrowserScrollUnit`]; `x` and `y` are the pointer's position.
#[unsafe(no_mangle)]
pub extern "C" fn greyhack_browser_view_scroll_event(
    view: u32,
    unit: u32,
    delta_x: i32,
    delta_y: i32,
    x: i32,
    y: i32,
) {
    let unit = match unit {
        0 => ScrollUnit::Pixel,
        1 => ScrollUnit::Page,
        _ => return,
    };

    send(Command::Scroll {
        view,
        unit,
        delta_x,
        delta_y,
        x,
        y,
    });
}

/// `action` is a [`BrowserKeyAction`], `modifiers` a combination of [`BrowserKeyModifier`] bits and `character` the
/// Unicode scalar of a [`BrowserKeyAction::Character`] event.
#[unsafe(no_mangle)]
pub extern "C" fn greyhack_browser_view_key_event(
    view: u32,
    action: u32,
    virtual_key_code: i32,
    modifiers: u32,
    character: u32,
) {
    let action = match action {
        0 => KeyAction::Down,
        1 => KeyAction::Up,
        2 => KeyAction::RawDown,
        3 => match char::from_u32(character) {
            Some(character) => KeyAction::Character(character),
            None => return,
        },
        _ => return,
    };

    send(Command::Key {
        view,
        action,
        virtual_key_code,
        modifiers,
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn greyhack_browser_view_set_focus(view: u32, focused: bool) {
    send(Command::Focus { view, focused });
}

/// Copies the view's newest frame into `destination`, an image of `width` by `height` pixels in [`BrowserFrame`]'s
/// layout, if it changed since the last copy and has that size. Writes the frame's size to `frame` in any case.
///
/// # Safety
/// `destination` points to `width * height * 4` writable bytes and `frame` to a writable [`BrowserFrame`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn greyhack_browser_view_copy_frame(
    view: u32,
    destination: *mut u8,
    width: u32,
    height: u32,
    frame: *mut BrowserFrame,
) -> BrowserFrameStatus {
    let length = width as usize * height as usize * 4;
    let destination: &mut [u8] = if destination.is_null() || length == 0 {
        &mut []
    } else {
        // SAFETY: guaranteed by the caller.
        unsafe { std::slice::from_raw_parts_mut(destination, length) }
    };
    let (copy, frame_width, frame_height) = Service::copy_frame(view, destination, width, height);

    if !frame.is_null() {
        // SAFETY: guaranteed by the caller.
        unsafe {
            frame.write(BrowserFrame {
                width: frame_width,
                height: frame_height,
            });
        };
    }

    match copy {
        FrameCopy::NoNewFrame => BrowserFrameStatus::NoNewFrame,
        FrameCopy::NewFrame => BrowserFrameStatus::NewFrame,
        FrameCopy::SizeMismatch => BrowserFrameStatus::SizeMismatch,
        FrameCopy::UnknownView => BrowserFrameStatus::UnknownView,
    }
}

/// Writes the oldest unread event to `event`; false if there is none. Its text stays valid until the next call.
///
/// # Safety
/// `event` points to a writable [`BrowserEvent`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn greyhack_browser_next_event(event: *mut BrowserEvent) -> bool {
    let mut current = CURRENT_EVENT
        .lock()
        .unwrap_or_else(|error| error.into_inner());

    *current = EVENTS.pop();

    let Some(next) = current.as_ref() else {
        return false;
    };

    if !event.is_null() {
        // SAFETY: guaranteed by the caller; the text lives in `CURRENT_EVENT` until the next call.
        unsafe { event.write(BrowserEvent::describe(next)) };
    }

    true
}
