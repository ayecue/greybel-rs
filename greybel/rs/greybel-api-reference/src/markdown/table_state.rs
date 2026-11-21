use crate::protocol::{TableCell, TableRow};

/// A table being read: header cells, body rows, and the cells of the current row.
#[derive(Default)]
pub(super) struct TableState {
    pub(super) head: Vec<TableCell>,
    pub(super) rows: Vec<TableRow>,
    pub(super) cells: Vec<TableCell>,
}
