use std::path::{Path, PathBuf};

use typedef_rs::DefinitionFolder;
use typedef_schema::{DefinitionHistory, MigrationResponseTable, Schema, SchemaLibrary};

struct Fixture {
    root: PathBuf,
    dependency: PathBuf,
    local: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
        let dependency = root.join("dependency");
        let local = root.join("local");

        let _ = std::fs::remove_dir_all(&root);

        std::fs::create_dir_all(&dependency).expect("the dependency folder");
        std::fs::create_dir_all(&local).expect("the local folder");
        std::fs::write(dependency.join("model.schema"), "struct B { value: u32 }\n")
            .expect("the dependency model");
        std::fs::write(
            local.join("model.schema"),
            "use dependency 1.0;\nstruct A { value: B }\n",
        )
        .expect("the local model");

        let fixture = Self {
            root,
            dependency,
            local,
        };

        fixture.commit(&fixture.dependency);
        fixture.lock(&fixture.dependency);
        fixture.commit(&fixture.local);
        fixture.lock(&fixture.local);

        fixture
    }

    fn commit(&self, folder: &Path) {
        let mut library = SchemaLibrary::new([self.root.clone()]);
        let mut history = DefinitionHistory::<Schema>::load(folder, &mut library)
            .expect("the definition history");

        history
            .commit(&MigrationResponseTable::default())
            .expect("the commit");
    }

    fn lock(&self, folder: &Path) {
        let mut library = SchemaLibrary::new([self.root.clone()]);
        let mut history = DefinitionHistory::<Schema>::load(folder, &mut library)
            .expect("the definition history");

        history.lock().expect("the lock");
    }

    fn folder(&self) -> DefinitionFolder {
        syn::parse_str(&format!("{:?}", self.local.to_string_lossy())).expect("the folder input")
    }

    fn write_model(folder: &Path, source: &str) {
        std::fs::write(folder.join("model.schema"), source).expect("the model edit");
    }

    fn stale_model_error(&self) -> String {
        match self.folder().load::<Schema>() {
            Ok(_) => panic!("the model guard accepts an edited model"),
            Err(error) => error.to_string(),
        }
    }
}

#[test]
fn should_track_root_and_dependency_data_and_models() {
    let fixture = Fixture::new("macro-dependencies");
    let dependencies = fixture
        .folder()
        .load::<Schema>()
        .expect("the data-only history")
        .generate_file_dependencies()
        .to_string();

    assert!(dependencies.contains("local/.history/1.data"));
    assert!(dependencies.contains("dependency/.history/1.data"));
    assert!(dependencies.contains("local/model.schema"));
    assert!(dependencies.contains("dependency/model.schema"));
    assert!(!dependencies.contains("1.notes"));

    let _ = std::fs::remove_dir_all(&fixture.root);
}

#[test]
fn should_reject_edited_root_and_dependency_models_until_commit() {
    let fixture = Fixture::new("macro-model-guard");
    let local_source =
        std::fs::read_to_string(fixture.local.join("model.schema")).expect("the local source");

    Fixture::write_model(&fixture.local, &(local_source + "// edited\n"));

    let error = fixture.stale_model_error();

    assert!(error.contains("local"), "{error}");
    assert!(error.contains("typedef commit"), "{error}");

    fixture.commit(&fixture.local);
    fixture.folder().load::<Schema>().expect("the local commit");

    let dependency_source = std::fs::read_to_string(fixture.dependency.join("model.schema"))
        .expect("the dependency source");

    Fixture::write_model(&fixture.dependency, &(dependency_source + "// edited\n"));

    let error = fixture.stale_model_error();

    assert!(error.contains("dependency"), "{error}");
    assert!(error.contains("typedef commit"), "{error}");

    fixture.commit(&fixture.dependency);
    fixture
        .folder()
        .load::<Schema>()
        .expect("the dependency commit");

    let _ = std::fs::remove_dir_all(&fixture.root);
}

#[test]
fn should_accept_crlf_model_checkouts() {
    let fixture = Fixture::new("macro-crlf-models");

    for folder in [&fixture.local, &fixture.dependency] {
        let source = std::fs::read_to_string(folder.join("model.schema")).expect("the model");
        let source = source.replace('\n', "\r\n");

        Fixture::write_model(folder, &source);
    }

    fixture
        .folder()
        .load::<Schema>()
        .expect("CRLF normalization");

    let _ = std::fs::remove_dir_all(&fixture.root);
}
