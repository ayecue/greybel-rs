use std::cell::RefCell;
use std::future::Future;

use futures_channel::oneshot;
use js_sys::{Object, Reflect};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{EventTarget, MessageEvent};

/// The message every host of a worker posts before the worker's ports with the worker's parameters,
/// `{ greybelParameters: { name: value } }`, also with no parameters, as the host of the web daemon does for each task's
/// worker.
const MESSAGE_KEY: &str = "greybelParameters";

/// The parameters of a web worker, such as `seed`, and `task` for a worker the web daemon started, which its host posts
/// before the worker's ports.
pub struct WorkerParameterTable {
    entries: Vec<(String, String)>,
}

impl WorkerParameterTable {
    /// Resolves with the parameters message of the host; call during module initialization, before the host's first
    /// message arrives.
    pub fn accept() -> impl Future<Output = Self> {
        let (sender, receiver) = oneshot::channel();
        let sender = RefCell::new(Some(sender));
        let scope: EventTarget = js_sys::global().unchecked_into();
        let listener = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
            let Ok(parameters) = Reflect::get(&event.data(), &JsValue::from_str(MESSAGE_KEY))
            else {
                return;
            };

            if !parameters.is_object() {
                return;
            }

            let parameters = Self::of_object(&parameters.unchecked_into());

            if let Some(sender) = sender.borrow_mut().take() {
                let _ = sender.send(parameters);
            }
        });
        let _ =
            scope.add_event_listener_with_callback("message", listener.as_ref().unchecked_ref());

        async move {
            let parameters = receiver.await.unwrap_or(Self {
                entries: Vec::new(),
            });
            let _ = scope
                .remove_event_listener_with_callback("message", listener.as_ref().unchecked_ref());

            parameters
        }
    }

    /// The value of parameter `name`.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|(entry, _)| entry == name)
            .map(|(_, value)| value.as_str())
    }

    /// The task id of a worker the web daemon started.
    #[must_use]
    pub fn task(&self) -> Option<u64> {
        self.get("task").and_then(|task| task.parse().ok())
    }

    fn of_object(object: &Object) -> Self {
        Self {
            entries: Object::entries(object)
                .iter()
                .filter_map(|entry| {
                    let entry: js_sys::Array = entry.unchecked_into();

                    Some((entry.get(0).as_string()?, entry.get(1).as_string()?))
                })
                .collect(),
        }
    }
}
