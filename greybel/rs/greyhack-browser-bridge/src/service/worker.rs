#![allow(unsafe_code)]

use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use super::command::{Command, KeyAction, MouseAction, MouseButton, ScrollUnit};
use super::event::{EVENTS, LogLevel};
use super::frame::FrameTable;
use super::page::Page;
use crate::assets::AssetFolder;
use crate::security::ViewToken;
use crate::ultralight::text::{OwnedString, read};
#[allow(clippy::wildcard_imports)]
use crate::ultralight::types::*;
use crate::ultralight::{Functions, Ultralight};

/// The plugin folder's assets for Ultralight's file system callbacks, which receive no user data.
static ASSETS: RwLock<Option<AssetFolder>> = RwLock::new(None);

/// The render thread: creates the renderer, runs the commands and renders every frame. The renderer is never
/// destroyed, see [`super::Service`].
pub struct Worker {
    functions: &'static Functions,
    renderer: UlRenderer,
    /// Views store no cookies or storage on disk.
    session: UlSession,
    pages: HashMap<u32, Box<Page>>,
    images: HashMap<String, (UlBitmap, UlImageSource)>,
    frames: Arc<FrameTable>,
}

impl Worker {
    const FRAME_DURATION: Duration = Duration::from_micros(1_000_000 / 60);

    /// Sets up Ultralight's platform and creates the renderer.
    pub fn create(
        ultralight: &'static Ultralight,
        folder: std::path::PathBuf,
        frames: Arc<FrameTable>,
    ) -> Self {
        let functions = &ultralight.functions;

        *ASSETS.write().unwrap_or_else(|error| error.into_inner()) = Some(AssetFolder::new(folder));

        // SAFETY: the callbacks match Ultralight's signatures; the renderer copies the config.
        unsafe {
            (functions.platform_set_file_system)(UlFileSystem {
                file_exists,
                get_file_mime_type,
                get_file_charset,
                open_file,
            });
            (functions.platform_set_logger)(UlLogger { log_message });
            (functions.enable_platform_font_loader)();

            let config = (functions.create_config)();
            let prefix = OwnedString::new(functions, &format!("{}/", AssetFolder::RESOURCES));

            let cache = OwnedString::new(functions, &Self::cache_folder());

            (functions.config_set_resource_path_prefix)(config, prefix.handle);
            (functions.config_set_cache_path)(config, cache.handle);

            let renderer = (functions.create_renderer)(config);
            let name = OwnedString::new(functions, "greyhack-browser");
            let session = if renderer.is_null() {
                ptr::null_mut()
            } else {
                (functions.create_session)(renderer, false, name.handle)
            };

            (functions.destroy_config)(config);

            Self {
                functions,
                renderer,
                session,
                pages: HashMap::new(),
                images: HashMap::new(),
                frames,
            }
        }
    }

    /// Folder of Ultralight's default session, which it creates on disk with the renderer though no view uses it.
    fn cache_folder() -> String {
        std::env::temp_dir()
            .join("greyhack-browser")
            .to_string_lossy()
            .into_owned()
    }

    pub fn has_renderer(&self) -> bool {
        !self.renderer.is_null()
    }

    /// Runs commands, and renders at 60 frames per second while there are views, until the sender is gone.
    pub fn run(mut self, commands: &Receiver<Command>) {
        let mut next_frame = Instant::now();

        loop {
            let command = if self.pages.is_empty() {
                commands.recv().map_err(|_| RecvTimeoutError::Disconnected)
            } else {
                commands.recv_timeout(next_frame.saturating_duration_since(Instant::now()))
            };

            match command {
                Ok(command) => self.execute(command),
                Err(RecvTimeoutError::Timeout) => {
                    self.render();
                    next_frame = (next_frame + Self::FRAME_DURATION).max(Instant::now());
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }

        self.pause();
    }

    fn execute(&mut self, command: Command) {
        let functions = self.functions;

        match command {
            Command::CreateView {
                view,
                width,
                height,
                token,
            } => self.create_view(view, width, height, token),
            Command::DestroyView { view } => self.destroy_view(view),
            Command::LoadHtml { view, html } => {
                if let Some(page) = self.pages.get(&view) {
                    page.load_html(functions, &html);
                }
            }
            Command::EvaluateScript { view, script } => {
                if let Some(page) = self.pages.get(&view) {
                    page.evaluate_script(functions, script);
                }
            }
            Command::Resize {
                view,
                width,
                height,
            } => {
                if let Some(page) = self.pages.get(&view) {
                    // SAFETY: the view is alive.
                    unsafe { (functions.view_resize)(page.view, width.max(1), height.max(1)) };
                }
            }
            Command::Mouse {
                view,
                action,
                x,
                y,
                button,
            } => self.fire_mouse(view, action, x, y, button),
            Command::Scroll {
                view,
                unit,
                delta_x,
                delta_y,
                x,
                y,
            } => self.fire_scroll(view, unit, delta_x, delta_y, x, y),
            Command::Key {
                view,
                action,
                virtual_key_code,
                modifiers,
            } => self.fire_key(view, action, virtual_key_code, modifiers),
            Command::Focus { view, focused } => {
                if let Some(page) = self.pages.get(&view) {
                    // SAFETY: the view is alive.
                    unsafe {
                        if focused {
                            (functions.view_focus)(page.view);
                        } else {
                            (functions.view_unfocus)(page.view);
                        }
                    }
                }
            }
            Command::RegisterImage {
                id,
                width,
                height,
                pixels,
            } => self.register_image(id, width, height, &pixels),
            Command::Pause { reply } => {
                self.pause();

                let _ = reply.send(());
            }
        }
    }

    fn destroy_view(&mut self, view: u32) {
        if let Some(page) = self.pages.remove(&view) {
            page.destroy(self.functions);
        }

        self.frames.remove(view);
    }

    fn pause(&mut self) {
        let views = self.pages.keys().copied().collect::<Vec<_>>();

        for view in views {
            self.destroy_view(view);
        }
    }

    fn create_view(&mut self, view: u32, width: u32, height: u32, token: ViewToken) {
        let functions = self.functions;

        // SAFETY: the config is destroyed after the view is created.
        let handle = unsafe {
            let config = (functions.create_view_config)();

            (functions.view_config_set_is_accelerated)(config, false);
            (functions.view_config_set_is_transparent)(config, true);
            (functions.view_config_set_initial_device_scale)(config, 1.0);
            (functions.view_config_set_allow_universal_access_from_file_urls)(config, true);
            (functions.view_config_set_javascript_can_open_windows_automatically)(config, false);

            let handle = (functions.create_view)(
                self.renderer,
                width.max(1),
                height.max(1),
                config,
                self.session,
            );

            (functions.destroy_view_config)(config);

            handle
        };

        if handle.is_null() {
            EVENTS.log(
                LogLevel::Error,
                format!("view {view}: Ultralight created no view"),
            );

            return;
        }

        let page = Page::new(view, handle, token);

        page.listen(functions);
        self.frames.insert(view);
        self.pages.insert(view, page);
    }

    fn fire_mouse(&self, view: u32, action: MouseAction, x: i32, y: i32, button: MouseButton) {
        let Some(page) = self.pages.get(&view) else {
            return;
        };
        let action = match action {
            MouseAction::Move => mouse_event_type::MOVE,
            MouseAction::Press => mouse_event_type::DOWN,
            MouseAction::Release => mouse_event_type::UP,
        };
        let button = match button {
            MouseButton::None => mouse_button::NONE,
            MouseButton::Left => mouse_button::LEFT,
            MouseButton::Middle => mouse_button::MIDDLE,
            MouseButton::Right => mouse_button::RIGHT,
        };

        // SAFETY: the event is destroyed after it is fired at a live view.
        unsafe {
            let event = (self.functions.create_mouse_event)(action, x, y, button);

            (self.functions.view_fire_mouse_event)(page.view, event);
            (self.functions.destroy_mouse_event)(event);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn fire_scroll(&self, view: u32, unit: ScrollUnit, delta_x: i32, delta_y: i32, x: i32, y: i32) {
        let Some(page) = self.pages.get(&view) else {
            return;
        };
        let unit = match unit {
            ScrollUnit::Pixel => scroll_event_type::BY_PIXEL,
            ScrollUnit::Page => scroll_event_type::BY_PAGE,
        };

        // SAFETY: the event is destroyed after it is fired at a live view.
        unsafe {
            let event = (self.functions.create_scroll_event)(unit, delta_x, delta_y, x, y);

            (self.functions.view_fire_scroll_event)(page.view, event);
            (self.functions.destroy_scroll_event)(event);
        }
    }

    fn fire_key(&self, view: u32, action: KeyAction, virtual_key_code: i32, modifiers: u32) {
        let Some(page) = self.pages.get(&view) else {
            return;
        };
        let functions = self.functions;
        let (action, text) = match action {
            KeyAction::Down => (key_event_type::KEY_DOWN, String::new()),
            KeyAction::Up => (key_event_type::KEY_UP, String::new()),
            KeyAction::RawDown => (key_event_type::RAW_KEY_DOWN, String::new()),
            KeyAction::Character(character) => (key_event_type::CHAR, character.to_string()),
        };
        let text = OwnedString::new(functions, &text);

        // SAFETY: the event is destroyed after it is fired at a live view.
        unsafe {
            let event = (functions.create_key_event)(
                action,
                modifiers,
                virtual_key_code,
                0,
                text.handle,
                text.handle,
                false,
                false,
                false,
            );

            (functions.view_fire_key_event)(page.view, event);
            (functions.destroy_key_event)(event);
        }
    }

    fn register_image(&mut self, id: String, width: u32, height: u32, pixels: &[u8]) {
        let functions = self.functions;
        let row_length = width as usize * 4;

        // SAFETY: the bitmap has `height` rows of at least `row_length` bytes; the bitmap and image source live
        // until an image with the same id replaces them.
        unsafe {
            let bitmap = (functions.create_bitmap)(width, height, BITMAP_FORMAT_BGRA8_UNORM_SRGB);

            if bitmap.is_null() {
                EVENTS.log(
                    LogLevel::Error,
                    format!("image {id}: Ultralight created no bitmap"),
                );

                return;
            }

            let stride = (functions.bitmap_get_row_bytes)(bitmap) as usize;
            let target = (functions.bitmap_lock_pixels)(bitmap).cast::<u8>();

            for (row, source) in pixels
                .chunks_exact(row_length)
                .take(height as usize)
                .enumerate()
            {
                ptr::copy_nonoverlapping(source.as_ptr(), target.add(row * stride), row_length);
            }

            (functions.bitmap_unlock_pixels)(bitmap);

            let image_source = (functions.create_image_source_from_bitmap)(bitmap);
            let name = OwnedString::new(functions, &id);

            (functions.image_source_provider_add_image_source)(name.handle, image_source);

            if let Some((bitmap, image_source)) = self.images.insert(id, (bitmap, image_source)) {
                (functions.destroy_image_source)(image_source);
                (functions.destroy_bitmap)(bitmap);
            }
        }
    }

    fn render(&self) {
        let functions = self.functions;

        // SAFETY: the renderer is alive.
        unsafe {
            (functions.update)(self.renderer);
            (functions.refresh_display)(self.renderer, 0);
            (functions.render)(self.renderer);
        }

        for page in self.pages.values() {
            self.capture(page);
        }
    }

    /// Stores the view's image for the main thread when it changed.
    fn capture(&self, page: &Page) {
        let functions = self.functions;

        // SAFETY: the surface belongs to a live view and its pixels are read while locked.
        unsafe {
            let surface = (functions.view_get_surface)(page.view);

            if surface.is_null() || (functions.surface_get_dirty_bounds)(surface).is_empty() {
                return;
            }

            let width = (functions.surface_get_width)(surface);
            let height = (functions.surface_get_height)(surface);
            let row_length = (functions.surface_get_row_bytes)(surface) as usize;
            let pixels = (functions.surface_lock_pixels)(surface).cast::<u8>();

            if !pixels.is_null() && row_length >= width as usize * 4 {
                let pixels = std::slice::from_raw_parts(pixels, row_length * height as usize);

                self.frames
                    .store(page.id, width, height, row_length, pixels);
            }

            (functions.surface_unlock_pixels)(surface);
            (functions.surface_clear_dirty_bounds)(surface);
        }
    }
}

fn with_assets<T>(path: UlString, default: T, action: impl FnOnce(&AssetFolder, &str) -> T) -> T {
    let Some(functions) = Ultralight::get().map(|ultralight| &ultralight.functions) else {
        return default;
    };
    let path = read(functions, path);
    let assets = ASSETS.read().unwrap_or_else(|error| error.into_inner());

    match assets.as_ref() {
        Some(assets) => action(assets, &path),
        None => default,
    }
}

unsafe extern "C" fn file_exists(path: UlString) -> bool {
    with_assets(path, false, |assets, path| assets.resolve(path).is_some())
}

unsafe extern "C" fn get_file_mime_type(path: UlString) -> UlString {
    let mime_type = with_assets(path, "application/unknown", |_, path| {
        AssetFolder::mime_type(path)
    });

    create_string(mime_type)
}

unsafe extern "C" fn get_file_charset(_path: UlString) -> UlString {
    create_string("utf-8")
}

unsafe extern "C" fn open_file(path: UlString) -> UlBuffer {
    let Some(contents) = with_assets(path, None, |assets, path| assets.read(path)) else {
        return ptr::null_mut();
    };
    let Some(functions) = Ultralight::get().map(|ultralight| &ultralight.functions) else {
        return ptr::null_mut();
    };

    // SAFETY: Ultralight copies the contents and owns the buffer.
    unsafe {
        (functions.create_buffer_from_copy)(contents.as_ptr().cast::<c_void>(), contents.len())
    }
}

unsafe extern "C" fn log_message(level: u32, message: UlString) {
    let Some(functions) = Ultralight::get().map(|ultralight| &ultralight.functions) else {
        return;
    };

    EVENTS.log(LogLevel::from_ultralight(level), read(functions, message));
}

/// A string Ultralight takes ownership of.
fn create_string(text: &str) -> UlString {
    let Some(functions) = Ultralight::get().map(|ultralight| &ultralight.functions) else {
        return ptr::null_mut();
    };

    // SAFETY: Ultralight copies the text.
    unsafe { (functions.create_string_utf8)(text.as_ptr().cast(), text.len()) }
}
