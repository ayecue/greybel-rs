use std::cell::{Cell, RefCell};
use std::rc::Rc;

use greybel_interpreter::{Pin, Value};

use super::object::Access;
use super::session::Session;
use super::terminal::TerminalOutput;
use crate::protocol::{ProgramId, ProgramSession};
use crate::runtime::ServerConnection;

#[derive(Clone)]
pub struct Game {
    pub server: ServerConnection,
    pub program: ProgramId,
    pub session: Session,
    pub admin: bool,
    pub(crate) custom_object: Rc<RefCell<Option<Value>>>,
    pub(crate) custom_pin: Rc<RefCell<Option<(Value, Pin)>>>,
    pub(crate) launches: Rc<RefCell<Vec<ProgramId>>>,
    pub(crate) login_encryption: bool,
    pub(crate) output: Rc<TerminalOutput>,
    pub(crate) launcher_folder: Option<Rc<RefCell<Option<String>>>>,
    pub(crate) terminal_exit: Option<Rc<Cell<bool>>>,
}

impl Game {
    #[must_use]
    pub fn new(
        server: ServerConnection,
        session: ProgramSession,
        output: Rc<TerminalOutput>,
    ) -> Self {
        Self {
            program: session.program,
            session: Session {
                shell: Access::new(server.object(session.shell)),
                user: session.user,
                current_path: session.home,
                launch_path: session.path.clone(),
                program_path: session.path,
            },
            server,
            admin: true,
            custom_object: Rc::new(RefCell::new(None)),
            custom_pin: Rc::default(),
            launches: Rc::default(),
            login_encryption: false,
            output,
            launcher_folder: None,
            terminal_exit: None,
        }
    }

    #[must_use]
    pub(crate) fn create_child(&self, session: Session, program: ProgramId) -> Self {
        Self {
            server: self.server.clone(),
            program,
            session,
            admin: self.admin,
            custom_object: Rc::clone(&self.custom_object),
            custom_pin: Rc::clone(&self.custom_pin),
            launches: Rc::clone(&self.launches),
            login_encryption: self.login_encryption,
            output: Rc::clone(&self.output),
            launcher_folder: None,
            terminal_exit: None,
        }
    }
}
