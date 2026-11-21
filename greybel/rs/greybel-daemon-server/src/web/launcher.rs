use std::cell::RefCell;
use std::collections::BTreeMap;
use std::future::Future;
use std::rc::Rc;

use futures_channel::oneshot;
use js_sys::{Array, Object, Reflect, Uint32Array};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{MessageEvent, MessagePort};

use crate::ProgramEnd;

/// The initialization message from the daemon worker's host, which transfers the launcher port:
/// `{ greybelLauncher: [program names] }`.
const INIT_KEY: &str = "greybelLauncher";

/// Starts and ends the workers of the daemon's tasks through the host of the daemon worker, which owns the workers:
/// the daemon posts `launch`, `connect` and `terminate` messages on the launcher port, and the host posts `end` when a
/// worker ended. A worker's ports travel with its messages.
pub(super) struct WorkerLauncher {
    port: MessagePort,
    programs: Vec<String>,
    /// Receivers of the end of each task's worker.
    ends: Rc<RefCell<BTreeMap<u64, oneshot::Sender<ProgramEnd>>>>,
    _listener: Closure<dyn FnMut(MessageEvent)>,
}

impl WorkerLauncher {
    /// Resolves once the host posted the launcher port; call during module initialization, before the host's first
    /// message arrives.
    pub(super) fn accept() -> impl Future<Output = Self> {
        let (sender, receiver) = oneshot::channel();
        let sender = RefCell::new(Some(sender));
        let scope: web_sys::EventTarget = js_sys::global().unchecked_into();
        let listener = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
            let Some(programs) = Reflect::get(&event.data(), &JsValue::from_str(INIT_KEY))
                .ok()
                .filter(Array::is_array)
            else {
                return;
            };
            let Some(port) = event.ports().get(0).dyn_into::<MessagePort>().ok() else {
                return;
            };
            let programs = Array::from(&programs)
                .iter()
                .filter_map(|name| name.as_string())
                .collect();

            if let Some(sender) = sender.borrow_mut().take() {
                let _ = sender.send(Self::new(port, programs));
            }
        });
        let _ =
            scope.add_event_listener_with_callback("message", listener.as_ref().unchecked_ref());

        async move {
            let launcher = receiver
                .await
                .expect("the host hands over the launcher port");
            let _ = scope
                .remove_event_listener_with_callback("message", listener.as_ref().unchecked_ref());

            launcher
        }
    }

    fn new(port: MessagePort, programs: Vec<String>) -> Self {
        let ends: Rc<RefCell<BTreeMap<u64, oneshot::Sender<ProgramEnd>>>> = Rc::default();
        let listener = Closure::<dyn FnMut(MessageEvent)>::new({
            let ends = Rc::clone(&ends);

            move |event: MessageEvent| {
                let data = event.data();

                if Reflect::get(&data, &JsValue::from_str("type"))
                    .ok()
                    .and_then(|kind| kind.as_string())
                    != Some("end".to_owned())
                {
                    return;
                }

                let Some(task) = Self::task_of(&data) else {
                    return;
                };
                let end = match Reflect::get(&data, &JsValue::from_str("message"))
                    .ok()
                    .and_then(|message| message.as_string())
                {
                    Some(message) => ProgramEnd::Failure { message },
                    None => ProgramEnd::Exit { code: None },
                };

                if let Some(sender) = ends.borrow_mut().remove(&task) {
                    let _ = sender.send(end);
                }
            }
        });

        port.set_onmessage(Some(listener.as_ref().unchecked_ref()));

        Self {
            port,
            programs,
            ends,
            _listener: listener,
        }
    }

    /// Whether the host starts workers of `program`.
    pub(super) fn has_program(&self, program: &str) -> bool {
        self.programs.iter().any(|name| name == program)
    }

    /// Requests that the host start a worker of `program` for `task` with `parameters` in its URL query, transferring
    /// `main` as its own port and each port in `relays` with its channel id; resolves when the worker ends.
    ///
    /// # Errors
    ///
    /// Returns the host's error when the request can't be posted, such as after the host closed its port.
    pub(super) fn launch(
        &self,
        task: u64,
        program: &str,
        parameters: &[(String, String)],
        main: &MessagePort,
        relays: &[(u32, MessagePort)],
    ) -> Result<oneshot::Receiver<ProgramEnd>, String> {
        let (sender, receiver) = oneshot::channel();
        let query = Object::new();

        for (name, value) in parameters {
            let _ = Reflect::set(&query, &JsValue::from_str(name), &JsValue::from_str(value));
        }

        let channels = Uint32Array::from(
            relays
                .iter()
                .map(|(channel, _)| *channel)
                .collect::<Vec<_>>()
                .as_slice(),
        );
        let transfer = Array::of1(main);

        for (_, port) in relays {
            transfer.push(port);
        }

        self.ends.borrow_mut().insert(task, sender);

        let post_result = self.post(
            &[
                ("type", JsValue::from_str("launch")),
                ("task", Self::task_value(task)),
                ("program", JsValue::from_str(program)),
                ("parameters", query.into()),
                ("channels", channels.into()),
            ],
            &transfer,
        );

        if let Err(error) = post_result {
            self.ends.borrow_mut().remove(&task);

            return Err(error);
        }

        Ok(receiver)
    }

    /// Requests that the host transfer `port` to task `task`'s worker as a new connection, as for a service worker.
    ///
    /// # Errors
    ///
    /// Returns the host's error when the request can't be posted.
    pub(super) fn connect(&self, task: u64, port: &MessagePort) -> Result<(), String> {
        self.post(
            &[
                ("type", JsValue::from_str("connect")),
                ("task", Self::task_value(task)),
            ],
            &Array::of1(port),
        )
    }

    /// Has the host terminate the worker of `task`, which it reports with `end`; when the request can't be posted, the
    /// task ends at once with the failure.
    pub(super) fn terminate(&self, task: u64) {
        let post_result = self.post(
            &[
                ("type", JsValue::from_str("terminate")),
                ("task", Self::task_value(task)),
            ],
            &Array::new(),
        );

        if let Err(message) = post_result
            && let Some(sender) = self.ends.borrow_mut().remove(&task)
        {
            let _ = sender.send(ProgramEnd::Failure { message });
        }
    }

    fn post(&self, fields: &[(&str, JsValue)], transfer: &Array) -> Result<(), String> {
        let message = Object::new();

        for (name, value) in fields {
            let _ = Reflect::set(&message, &JsValue::from_str(name), value);
        }

        self.port
            .post_message_with_transferable(&message, transfer)
            .map_err(|error| {
                error
                    .as_string()
                    .or_else(|| js_sys::Error::from(error).message().as_string())
                    .unwrap_or_else(|| "the host's port refused the message".to_owned())
            })
    }

    /// Task ids travel as numbers; ids stay far below 2^53.
    #[expect(clippy::cast_precision_loss, reason = "task ids stay below 2^53")]
    fn task_value(task: u64) -> JsValue {
        JsValue::from_f64(task as f64)
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "task ids are whole numbers below 2^53"
    )]
    fn task_of(data: &JsValue) -> Option<u64> {
        Reflect::get(data, &JsValue::from_str("task"))
            .ok()
            .and_then(|task| task.as_f64())
            .map(|task| task as u64)
    }
}
