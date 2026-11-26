use std::cell::{Cell, RefCell};
use std::rc::Rc;

use greybel_documents::{PathResolution, Uri};
use greybel_interpreter::DebugControl;

use super::host::Host;
use super::yielder::Yielder;
use crate::breakpoints::BreakpointTable;
use crate::protocol::{Launch, StopReason};
use crate::uri::EditorUri as _;

pub(crate) struct RuntimeState<H: Host> {
    pub host: H,
    pub control: Rc<DebugControl>,
    pub breakpoints: RefCell<BreakpointTable>,
    pub stop_reason: Cell<Option<StopReason>>,
    pub yielder: RefCell<Option<Yielder>>,
}

impl<H: Host> RuntimeState<H> {
    pub(super) fn new(host: H) -> Self {
        Self {
            host,
            control: DebugControl::new(),
            breakpoints: RefCell::default(),
            stop_reason: Cell::new(None),
            yielder: RefCell::new(None),
        }
    }

    pub(crate) fn provider(&self, launch: &Launch<'_>) -> H::Provider {
        let parse = |uri: &str| Uri::parse(&uri.to_canonical()).ok();
        let resolution = launch.resolution();
        let resolution = match parse(&launch.entry) {
            Some(entry) => {
                resolution.with_base_folder(launch.root.as_deref().and_then(parse), &entry)
            }
            None => resolution,
        };

        self.host.provider(resolution)
    }
}

impl Launch<'_> {
    pub(crate) fn resolution(&self) -> PathResolution {
        PathResolution::new(self.extensions.iter().map(ToString::to_string))
    }
}
