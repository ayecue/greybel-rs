#![allow(unsafe_code)]

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::{CStr, c_char, c_void};
use std::ptr;

use super::event::{EVENTS, Event, LoadFailure, LoadStage, LogLevel};
use crate::security::{RequestGuard, ViewToken};
use crate::ultralight::text::{OwnedString, read};
#[allow(clippy::wildcard_imports)]
use crate::ultralight::types::*;
use crate::ultralight::{Functions, Ultralight};

thread_local! {
    /// The view and token of each page's command function, by the function's address.
    static COMMAND_FUNCTIONS: RefCell<HashMap<usize, (u32, ViewToken)>> = RefCell::new(HashMap::new());
}

/// A view and its page state. Ultralight's callbacks receive a pointer to it, so it is only ever shared and its
/// state is in cells.
pub struct Page {
    pub id: u32,
    pub view: UlView,
    token: ViewToken,
    ready: Cell<bool>,
    pending_scripts: RefCell<Vec<String>>,
    command_function: Cell<usize>,
}

impl Page {
    /// URL of every page the bridge loads, for relative image paths.
    pub const BASE_URL: &str = "file:///asset/";
    /// Name of the global function scripts send commands with: `__ulb_nc__(token, name, argument)`.
    pub const COMMAND_FUNCTION: &CStr = c"__ulb_nc__";

    pub fn new(id: u32, view: UlView, token: ViewToken) -> Box<Self> {
        Box::new(Self {
            id,
            view,
            token,
            ready: Cell::new(false),
            pending_scripts: RefCell::new(Vec::new()),
            command_function: Cell::new(0),
        })
    }

    /// Registers the callbacks; `self` must outlive the view.
    pub fn listen(&self, functions: &Functions) {
        let data = ptr::from_ref(self).cast_mut().cast::<c_void>();
        let view = self.view;

        // SAFETY: the callbacks match Ultralight's signatures and `data` lives until the view is destroyed.
        unsafe {
            (functions.view_set_change_cursor_callback)(view, report_cursor, data, None);
            (functions.view_set_add_console_message_callback)(
                view,
                report_console_message,
                data,
                None,
            );
            (functions.view_set_begin_loading_callback)(view, guard_load_begin, data, None);
            (functions.view_set_finish_loading_callback)(view, report_load_finish, data, None);
            (functions.view_set_fail_loading_callback)(view, report_load_failure, data, None);
            (functions.view_set_window_object_ready_callback)(
                view,
                prepare_window_object,
                data,
                None,
            );
            (functions.view_set_dom_ready_callback)(view, run_pending_scripts, data, None);
            (functions.view_set_create_child_view_callback)(view, refuse_child_view, data, None);
            (functions.view_set_download_request_callback)(view, refuse_download, data, None);
        }
    }

    pub fn load_html(&self, functions: &Functions, html: &str) {
        self.ready.set(false);

        let html = OwnedString::new(functions, &RequestGuard::protect(html));
        let url = OwnedString::new(functions, Self::BASE_URL);

        // SAFETY: the view and strings are valid.
        unsafe { (functions.view_load_html_with_params)(self.view, html.handle, url.handle, false) }
    }

    /// Runs `script` now if the DOM is ready, otherwise once it is.
    pub fn evaluate_script(&self, functions: &Functions, script: String) {
        if self.ready.get() {
            self.run_script(functions, &script);
        } else {
            self.pending_scripts.borrow_mut().push(script);
        }
    }

    /// Destroys the view and forgets the command function.
    pub fn destroy(&self, functions: &Functions) {
        self.unregister_command_function();

        // SAFETY: the view is destroyed once, by its owner.
        unsafe { (functions.destroy_view)(self.view) }
    }

    fn run_script(&self, functions: &Functions, script: &str) {
        let script = OwnedString::new(functions, script);
        let mut exception: UlString = ptr::null_mut();

        // SAFETY: the view owns the returned strings.
        unsafe { (functions.view_evaluate_script)(self.view, script.handle, &raw mut exception) };

        let exception = read(functions, exception);

        if !exception.is_empty() {
            EVENTS.log(
                LogLevel::Error,
                format!("view {}: script failed: {exception}", self.id),
            );
        }
    }

    /// Defines the command function before any of the page's scripts run, read-only and not deletable.
    fn register_command_function(&self, functions: &Functions) {
        self.unregister_command_function();

        // SAFETY: the context stays locked while it is used.
        unsafe {
            let context = (functions.view_lock_js_context)(self.view);
            let name =
                (functions.js_string_create_with_utf8_c_string)(Self::COMMAND_FUNCTION.as_ptr());
            let function = (functions.js_object_make_function_with_callback)(
                context,
                name,
                call_command_function,
            );
            let global = (functions.js_context_get_global_object)(context);

            (functions.js_object_set_property)(
                context,
                global,
                name,
                function.cast_const(),
                JS_PROPERTY_HIDDEN_CONSTANT,
                ptr::null_mut(),
            );
            (functions.js_string_release)(name);
            (functions.view_unlock_js_context)(self.view);

            self.command_function.set(function as usize);
            COMMAND_FUNCTIONS.with(|table| {
                table
                    .borrow_mut()
                    .insert(function as usize, (self.id, self.token.clone()));
            });
        }
    }

    fn unregister_command_function(&self) {
        let function = self.command_function.replace(0);

        if function != 0 {
            COMMAND_FUNCTIONS.with(|table| table.borrow_mut().remove(&function));
        }
    }

    fn flush_pending_scripts(&self, functions: &Functions) {
        self.ready.set(true);

        let scripts = self.pending_scripts.take();

        for script in scripts {
            self.run_script(functions, &script);
        }
    }

    fn push_load(&self, stage: LoadStage, url: String, failure: Option<LoadFailure>) {
        EVENTS.push(Event::Load {
            view: self.id,
            stage,
            url,
            failure,
        });
    }
}

/// # Safety
/// `data` is the page [`Page::listen`] registered.
unsafe fn page<'a>(data: *mut c_void) -> &'a Page {
    // SAFETY: guaranteed by the caller.
    unsafe { &*data.cast::<Page>() }
}

fn functions() -> Option<&'static Functions> {
    Ultralight::get().map(|ultralight| &ultralight.functions)
}

unsafe extern "C" fn report_cursor(data: *mut c_void, _view: UlView, cursor: i32) {
    // SAFETY: `data` is the registered page.
    let page = unsafe { page(data) };

    EVENTS.push(Event::Cursor {
        view: page.id,
        cursor,
    });
}

#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn report_console_message(
    data: *mut c_void,
    _view: UlView,
    _source: u32,
    level: u32,
    message: UlString,
    line: u32,
    column: u32,
    source_id: UlString,
) {
    let Some(functions) = functions() else {
        return;
    };
    // SAFETY: `data` is the registered page.
    let page = unsafe { page(data) };

    EVENTS.push(Event::Console {
        view: page.id,
        level,
        message: read(functions, message),
        source: read(functions, source_id),
        line,
        column,
    });
}

unsafe extern "C" fn guard_load_begin(
    data: *mut c_void,
    view: UlView,
    _frame: u64,
    main_frame: bool,
    url: UlString,
) {
    let Some(functions) = functions() else {
        return;
    };

    if !main_frame {
        return;
    }

    // SAFETY: `data` is the registered page.
    let page = unsafe { page(data) };
    let url = read(functions, url);

    if !RequestGuard::allows_navigation(&url) {
        // SAFETY: the view is the caller.
        unsafe { (functions.view_stop)(view) };

        EVENTS.log(
            LogLevel::Warning,
            format!("view {}: blocked navigation to {url}", page.id),
        );

        return;
    }

    page.push_load(LoadStage::Begin, url, None);
}

unsafe extern "C" fn report_load_finish(
    data: *mut c_void,
    _view: UlView,
    _frame: u64,
    main_frame: bool,
    url: UlString,
) {
    let Some(functions) = functions().filter(|_| main_frame) else {
        return;
    };
    // SAFETY: `data` is the registered page.
    let page = unsafe { page(data) };

    page.push_load(LoadStage::Finish, read(functions, url), None);
}

#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn report_load_failure(
    data: *mut c_void,
    _view: UlView,
    _frame: u64,
    main_frame: bool,
    url: UlString,
    description: UlString,
    domain: UlString,
    code: i32,
) {
    let Some(functions) = functions().filter(|_| main_frame) else {
        return;
    };
    // SAFETY: `data` is the registered page.
    let page = unsafe { page(data) };

    page.push_load(
        LoadStage::Failure,
        read(functions, url),
        Some(LoadFailure {
            code,
            description: read(functions, description),
            domain: read(functions, domain),
        }),
    );
}

unsafe extern "C" fn prepare_window_object(
    data: *mut c_void,
    _view: UlView,
    _frame: u64,
    main_frame: bool,
    url: UlString,
) {
    let Some(functions) = functions().filter(|_| main_frame) else {
        return;
    };
    // SAFETY: `data` is the registered page.
    let page = unsafe { page(data) };

    page.register_command_function(functions);
    page.push_load(LoadStage::WindowObjectReady, read(functions, url), None);
}

unsafe extern "C" fn run_pending_scripts(
    data: *mut c_void,
    _view: UlView,
    _frame: u64,
    main_frame: bool,
    url: UlString,
) {
    let Some(functions) = functions().filter(|_| main_frame) else {
        return;
    };
    // SAFETY: `data` is the registered page.
    let page = unsafe { page(data) };

    page.flush_pending_scripts(functions);
    page.push_load(LoadStage::DomReady, read(functions, url), None);
}

unsafe extern "C" fn refuse_child_view(
    _data: *mut c_void,
    _view: UlView,
    _opener: UlString,
    _target: UlString,
    _popup: bool,
    _rectangle: UlIntRect,
) -> UlView {
    ptr::null_mut()
}

unsafe extern "C" fn refuse_download(
    _data: *mut c_void,
    _view: UlView,
    _id: u32,
    _url: UlString,
) -> bool {
    false
}

unsafe extern "C" fn call_command_function(
    context: JsContextRef,
    function: JsObjectRef,
    _this: JsObjectRef,
    argument_count: usize,
    arguments: *const JsValueRef,
    _exception: *mut JsValueRef,
) -> JsValueRef {
    let Some(functions) = functions() else {
        return ptr::null();
    };
    // SAFETY: the context is the caller's.
    let null = unsafe { (functions.js_value_make_null)(context) };

    if argument_count < 3 || arguments.is_null() {
        return null;
    }

    let Some((view, token)) =
        COMMAND_FUNCTIONS.with(|table| table.borrow().get(&(function as usize)).cloned())
    else {
        return null;
    };
    // SAFETY: JavaScriptCore passes `argument_count` arguments.
    let arguments = unsafe { std::slice::from_raw_parts(arguments, argument_count) };
    // SAFETY: the values belong to the caller's context.
    let text = |value| unsafe { read_js_value(functions, context, value) };

    if text(arguments[0]) != token.as_str() {
        return null;
    }

    EVENTS.push(Event::Command {
        view,
        name: text(arguments[1]),
        argument: text(arguments[2]),
    });

    null
}

/// # Safety
/// `value` belongs to `context`.
unsafe fn read_js_value(functions: &Functions, context: JsContextRef, value: JsValueRef) -> String {
    // SAFETY: guaranteed by the caller; the string is released after it is copied.
    unsafe {
        let string = (functions.js_value_to_string_copy)(context, value, ptr::null_mut());

        if string.is_null() {
            return String::new();
        }

        let mut buffer = vec![0_u8; (functions.js_string_get_maximum_utf8_c_string_size)(string)];
        let length = (functions.js_string_get_utf8_c_string)(
            string,
            buffer.as_mut_ptr().cast::<c_char>(),
            buffer.len(),
        );

        (functions.js_string_release)(string);
        buffer.truncate(length.saturating_sub(1));

        String::from_utf8_lossy(&buffer).into_owned()
    }
}
