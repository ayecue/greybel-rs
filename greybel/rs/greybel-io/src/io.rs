use std::rc::Rc;

use crate::{Stdin, Stdout};

pub struct Io {
    pub stdout: Rc<dyn Stdout>,
    pub stdin: Rc<dyn Stdin>,
}
