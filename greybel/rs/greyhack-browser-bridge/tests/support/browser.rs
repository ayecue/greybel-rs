#![allow(unsafe_code)]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use greyhack_browser_bridge::exports::{
    BrowserEvent, BrowserEventKind, BrowserFrame, BrowserFrameStatus, BrowserKeyAction,
    BrowserLoadStage, BrowserStartStatus, BrowserText, greyhack_browser_next_event,
    greyhack_browser_register_image, greyhack_browser_start, greyhack_browser_stop,
    greyhack_browser_view_copy_frame, greyhack_browser_view_create,
    greyhack_browser_view_evaluate_script, greyhack_browser_view_key_event,
    greyhack_browser_view_load_html, greyhack_browser_view_set_focus,
};

/// An event with its text copied.
#[derive(Clone, Debug)]
pub struct ReceivedEvent {
    pub kind: BrowserEventKind,
    pub view: u32,
    pub stage: BrowserLoadStage,
    pub name: String,
    pub argument: String,
    pub message: String,
}

pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Frame {
    /// The BGRA pixel `x` from the left and `y` from the top.
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let row = (self.height - 1 - y) as usize;
        let start = (row * self.width as usize + x as usize) * 4;

        self.pixels[start..start + 4]
            .try_into()
            .expect("a pixel has four bytes")
    }
}

/// The browser started on a plugin folder made of the Ultralight SDK in `ULTRALIGHT_SDK`; stops when dropped.
pub struct Browser {
    folder: PathBuf,
    pub events: Vec<ReceivedEvent>,
}

// The methods take `self` so they only run on a started browser.
#[allow(clippy::unused_self)]
impl Browser {
    pub fn start() -> Self {
        let folder = Self::create_plugin_folder();
        let text = folder.to_str().expect("the folder is UTF-8");
        // SAFETY: the text is valid for its length.
        let status = unsafe { greyhack_browser_start(text.as_ptr(), text.len()) };
        let mut browser = Self {
            folder,
            events: Vec::new(),
        };

        browser.poll();
        assert_eq!(status, BrowserStartStatus::Success, "{:?}", browser.events);

        browser
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn create_view(&self, width: u32, height: u32) -> (u32, String) {
        let mut token = [0_u8; 32];
        // SAFETY: the token buffer holds 32 bytes.
        let view = unsafe { greyhack_browser_view_create(width, height, token.as_mut_ptr()) };

        assert_ne!(view, 0, "the view is created");

        (
            view,
            String::from_utf8(token.to_vec()).expect("the token is text"),
        )
    }

    pub fn load_html(&self, view: u32, html: &str) {
        // SAFETY: the text is valid for its length.
        unsafe { greyhack_browser_view_load_html(view, html.as_ptr(), html.len()) };
    }

    pub fn evaluate_script(&self, view: u32, script: &str) {
        // SAFETY: the text is valid for its length.
        unsafe { greyhack_browser_view_evaluate_script(view, script.as_ptr(), script.len()) };
    }

    /// Focuses the view and fires a key's raw down and up events, as the plugin does for a key without text.
    pub fn press_key(&self, view: u32, virtual_key_code: i32, modifiers: u32) {
        greyhack_browser_view_set_focus(view, true);
        greyhack_browser_view_key_event(
            view,
            BrowserKeyAction::RawDown as u32,
            virtual_key_code,
            modifiers,
            0,
        );
        greyhack_browser_view_key_event(
            view,
            BrowserKeyAction::Up as u32,
            virtual_key_code,
            modifiers,
            0,
        );
    }

    /// Focuses the view and fires a character event, as the plugin does for text input.
    pub fn type_character(&self, view: u32, character: char) {
        greyhack_browser_view_set_focus(view, true);
        greyhack_browser_view_key_event(
            view,
            BrowserKeyAction::Character as u32,
            0,
            0,
            character as u32,
        );
    }

    pub fn register_image(&self, id: &str, width: u32, height: u32, pixels: &[u8]) -> bool {
        assert_eq!(pixels.len(), (width * height * 4) as usize);

        // SAFETY: the pointers are valid for the given lengths.
        unsafe {
            greyhack_browser_register_image(id.as_ptr(), id.len(), pixels.as_ptr(), width, height)
        }
    }

    /// Loads `html` and waits for its DOM.
    pub fn show(&mut self, view: u32, html: &str) {
        self.load_html(view, html);
        self.wait_for_load(view, BrowserLoadStage::DomReady);
    }

    pub fn wait_for_load(&mut self, view: u32, stage: BrowserLoadStage) {
        self.wait_for(|event| {
            event.kind == BrowserEventKind::Load && event.view == view && event.stage == stage
        });
    }

    /// Reads events until one matches `predicate`; panics after ten seconds.
    pub fn wait_for(&mut self, predicate: impl Fn(&ReceivedEvent) -> bool) -> ReceivedEvent {
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut start = 0;

        loop {
            self.poll();

            if let Some(event) = self.events[start..].iter().find(|event| predicate(event)) {
                return event.clone();
            }

            start = self.events.len();
            assert!(
                Instant::now() < deadline,
                "no matching event in {:#?}",
                self.events
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Reads events for `duration`.
    pub fn idle(&mut self, duration: Duration) {
        let deadline = Instant::now() + duration;

        while Instant::now() < deadline {
            self.poll();
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Waits for a frame rendered after this call.
    pub fn frame(&mut self, view: u32) -> Frame {
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut image = Frame {
            width: 0,
            height: 0,
            pixels: Vec::new(),
        };

        Self::copy_frame(view, &mut image);

        loop {
            match Self::copy_frame(view, &mut image) {
                BrowserFrameStatus::NewFrame => return image,
                BrowserFrameStatus::SizeMismatch => {}
                BrowserFrameStatus::UnknownView => panic!("view {view} is unknown"),
                BrowserFrameStatus::NoNewFrame => {
                    assert!(Instant::now() < deadline, "view {view} rendered no frame");
                    std::thread::sleep(Duration::from_millis(10));
                }
            }
        }
    }

    /// Commands the pages sent.
    pub fn commands(&self) -> Vec<(u32, String, String)> {
        self.events
            .iter()
            .filter(|event| event.kind == BrowserEventKind::Command)
            .map(|event| (event.view, event.name.clone(), event.argument.clone()))
            .collect()
    }

    /// Copies the view's frame into `image`, resized to the frame's size on a mismatch.
    fn copy_frame(view: u32, image: &mut Frame) -> BrowserFrameStatus {
        let mut size = BrowserFrame {
            width: 0,
            height: 0,
        };
        // SAFETY: the pixels are `width * height * 4` bytes.
        let status = unsafe {
            greyhack_browser_view_copy_frame(
                view,
                image.pixels.as_mut_ptr(),
                image.width,
                image.height,
                &raw mut size,
            )
        };

        if status == BrowserFrameStatus::SizeMismatch {
            image.width = size.width;
            image.height = size.height;
            image
                .pixels
                .resize((size.width * size.height * 4) as usize, 0);
        }

        status
    }

    fn poll(&mut self) {
        let mut event = std::mem::MaybeUninit::<BrowserEvent>::uninit();

        // SAFETY: the event is written before it is read, and its text is copied before the next call.
        while unsafe { greyhack_browser_next_event(event.as_mut_ptr()) } {
            let event = unsafe { event.assume_init_ref() };

            self.events.push(ReceivedEvent {
                kind: event.kind,
                view: event.view,
                stage: event.stage,
                name: read(&event.name),
                argument: read(&event.argument),
                message: read(&event.message),
            });
        }
    }

    /// A temporary plugin folder linking the SDK's libraries and resources.
    fn create_plugin_folder() -> PathBuf {
        let sdk = PathBuf::from(
            std::env::var_os("ULTRALIGHT_SDK").expect("ULTRALIGHT_SDK names the extracted SDK"),
        );
        let folder =
            std::env::temp_dir().join(format!("greyhack-browser-bridge-{}", std::process::id()));

        let _ = std::fs::remove_dir_all(&folder);

        std::fs::create_dir_all(&folder).expect("the plugin folder is created");

        for entry in std::fs::read_dir(sdk.join("bin")).expect("the SDK has a bin folder") {
            let entry = entry.expect("the SDK's bin folder is readable");

            link(&entry.path(), &folder.join(entry.file_name()));
        }

        link(&sdk.join("resources"), &folder.join("resources"));

        folder
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        greyhack_browser_stop();

        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn read(text: &BrowserText) -> String {
    if text.length == 0 {
        return String::new();
    }

    // SAFETY: the bridge's text is valid until the next event is read.
    String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(text.data, text.length) })
        .into_owned()
}

#[cfg(unix)]
fn link(source: &Path, link: &Path) {
    std::os::unix::fs::symlink(source, link).expect("the SDK file is linked");
}

#[cfg(windows)]
fn link(source: &Path, link: &Path) {
    if source.is_dir() {
        std::fs::create_dir_all(link).expect("the folder is created");

        for entry in std::fs::read_dir(source).expect("the folder is readable") {
            let entry = entry.expect("the folder entry is readable");

            std::fs::copy(entry.path(), link.join(entry.file_name()))
                .expect("the SDK file is copied");
        }
    } else {
        std::fs::copy(source, link).expect("the SDK file is copied");
    }
}
