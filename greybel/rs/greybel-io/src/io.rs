use std::rc::Rc;

use crate::{Stdin, Stdout};

/// A program's stdout and stdin.
pub struct Io {
    pub stdout: Rc<dyn Stdout>,
    pub stdin: Rc<dyn Stdin>,
}
