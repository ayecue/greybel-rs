use std::path::PathBuf;

use typedef_schema::{Schema, SchemaLibrary};
use typedef_test_support::HistoryRecorder;

pub const POINT: &str = "struct Point { x: f64, label?: string }\nenum Axis { X, Y }";
pub const POINT_1_1: &str = "struct Point { x: f64, label?: string, z?: f64 }\nenum Axis { X, Y }";
pub const NOTE: &str =
    "protocol P = \"p\" { client C { message Note { point: Point, axis: Axis } } provider D {} }";

pub struct SchemaRoot {
    pub path: PathBuf,
}

impl SchemaRoot {
    pub fn new(name: &str, schema_name: &str, versions: &[(&str, &str)]) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
        let folder = path.join(schema_name);

        let _ = std::fs::remove_dir_all(&path);

        let root = Self { path };

        HistoryRecorder::new(&mut root.create_library()).record::<Schema>(&folder, versions);

        root
    }

    pub fn create_library(&self) -> SchemaLibrary {
        SchemaLibrary::new([self.path.clone()])
    }
}

impl Drop for SchemaRoot {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}
