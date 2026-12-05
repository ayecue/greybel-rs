#![allow(dead_code)]

pub mod editor;
#[cfg(feature = "game-tests")]
pub mod game;
pub mod pack;
pub mod requests;
pub mod runtime;
pub mod ts;

use std::cell::RefCell;
use std::future::Future;
use std::pin::{Pin, pin};
use std::rc::Rc;
use std::task::Poll;

use duplex_core::{Channel, ChannelOptions, Exchange, Message, NextNotification};
use duplex_test_support::future::poll;
use duplex_test_support::{Memory, MemoryQueue};
use editor::{
    DeployProgress, DeployProgressRef, DeployStage, Editor, EditorRouter, HookVersionNotice,
    HookVersionNoticeRef,
};
use greybel_builder::Builder;
use greybel_documents_host_provider::protocol::Editor as DocumentsEditor;
use greybel_test_support::editor::files::FileEditor;
use greybel_test_support::game::headless::RUN_TIME;

type ResponseHandle<M> = <<M as Message>::Exchange as Exchange>::Handle;

type Response<M> = <ResponseHandle<M> as Future>::Output;

pub const MAIN: &str = "file:///project/main.src";
pub const LIBRARY: &str = "file:///project/lib.src";

pub struct Harness {
    queue: MemoryQueue,
    pub editor: Channel<Editor, Memory>,
    pub hook_versions: Rc<RefCell<Vec<(String, String)>>>,
    pub progress: Rc<RefCell<Vec<ProgressReport>>>,
    serve: Pin<Box<dyn Future<Output = ()>>>,
    _documents: Channel<DocumentsEditor, Memory>,
}

impl Harness {
    pub fn new(files: &[(&str, &str)]) -> Self {
        Self::with_binary_files(files, &[])
    }

    pub fn with_binary_files(files: &[(&str, &str)], binary_files: &[(&str, Vec<u8>)]) -> Self {
        let (editor_transport, builder_transport, queue) = Memory::create_transports();
        let serve = Box::pin(Builder::new(&builder_transport).serve());
        let editor = Channel::new(&editor_transport, ChannelOptions::default());
        let documents = Channel::new(&editor_transport, ChannelOptions::default());

        let hook_versions = Rc::default();
        let progress = Rc::default();

        FileEditor::serve_with_binary_files(&documents, files, binary_files);
        EditorRecorder {
            hook_versions: Rc::clone(&hook_versions),
            progress: Rc::clone(&progress),
        }
        .attach(&editor);

        Self {
            queue,
            editor,
            hook_versions,
            progress,
            serve,
            _documents: documents,
        }
    }

    pub fn wait<F: Future>(&mut self, future: F) -> F::Output {
        let serve = &mut self.serve;

        self.queue.drive_with(future, || {
            let _ = poll(serve);
        })
    }

    pub fn request<M>(&mut self, message: &M) -> Response<M>
    where
        M: Message<Sender = Editor> + duplex_core::OutboundMessage<typecast_binary::Binary>,
        ResponseHandle<M>: Future,
    {
        let response_future = self.editor.send(message).expect("sent");

        self.wait(response_future)
    }

    pub async fn request_on_io<M>(&mut self, message: &M) -> Response<M>
    where
        M: Message<Sender = Editor> + duplex_core::OutboundMessage<typecast_binary::Binary>,
        ResponseHandle<M>: Future,
    {
        let response_future = self.editor.send(message).expect("sent");
        let mut response_future = pin!(response_future);
        let deadline = std::time::Instant::now() + RUN_TIME;

        while std::time::Instant::now() < deadline {
            if let Poll::Ready(output) = poll(&mut response_future) {
                return output;
            }

            let _ = poll(&mut self.serve);

            self.queue.deliver();
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }

        panic!("nothing happened within {RUN_TIME:?}");
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressReport {
    pub stage: DeployStage,
    pub count: u32,
    pub total: u32,
    pub path: Option<String>,
}

struct EditorRecorder {
    hook_versions: Rc<RefCell<Vec<(String, String)>>>,
    progress: Rc<RefCell<Vec<ProgressReport>>>,
}

impl EditorRouter for EditorRecorder {
    fn handle_hook_version_notice(
        &self,
        message: HookVersionNoticeRef<'_>,
        _next: NextNotification<HookVersionNotice<'static>>,
    ) {
        self.hook_versions.borrow_mut().push((
            message.version.to_string(),
            message.target_version.to_string(),
        ));
    }

    fn handle_deploy_progress(
        &self,
        message: DeployProgressRef<'_>,
        _next: NextNotification<DeployProgress<'static>>,
    ) {
        self.progress.borrow_mut().push(ProgressReport {
            stage: message.stage,
            count: message.count,
            total: message.total,
            path: message.path.map(ToOwned::to_owned),
        });
    }
}
