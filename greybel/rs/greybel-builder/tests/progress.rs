//! Tests the text of deployment progress reports.

use greybel_builder::protocol::{DeployProgress, DeployStage};

#[test]
fn should_describe_a_stage_with_its_file_count_and_last_file() {
    let progress = DeployProgress {
        stage: DeployStage::FileCreation,
        done: 120,
        total: 250,
        path: Some("/root/app/lib.src".into()),
    };

    assert_eq!(
        progress.to_string(),
        "Creating files in Grey Hack: 120 of 250 (/root/app/lib.src)"
    );
}

#[test]
fn should_describe_a_stage_without_files_by_its_name() {
    let progress = DeployProgress {
        stage: DeployStage::Allocation,
        done: 0,
        total: 0,
        path: None,
    };

    assert_eq!(
        progress.to_string(),
        "Opening CodeEditor and Terminal in Grey Hack"
    );
}
