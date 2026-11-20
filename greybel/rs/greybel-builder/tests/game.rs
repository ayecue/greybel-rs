//! Tests deployment and imports into headless Grey Hack through the builder protocol.

use crate::support::editor::{AutoCompile, Build, DeployStage, Import};
use crate::support::game::{in_game, run_in_game};
use crate::support::requests::build;
use crate::support::{Harness, LIBRARY, MAIN, ProgressReport};

#[test]
fn should_deploy_a_build_into_the_game_and_run_it_there() {
    in_game(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let folder = format!("/root/builder{}", std::process::id());
        let main = "import_code(\"/lib.src\")\nprint(double(21))";
        let library = "double = function(n)\n  return n * 2\nend function";
        let mut harness = Harness::new(&[(MAIN, main), (LIBRARY, library)]);
        let deployment = Build {
            root: Some("file:///project".into()),
            ingame_directory: folder.clone().into(),
            auto_compile: Some(AutoCompile {
                allow_import: false,
            }),
            ..build(&[MAIN], None, Some(port))
        };

        let built = harness.request_on_io(&deployment).await;
        let check = format!(
            "computer = get_shell.host_computer\nprint(typeof(computer.File(\"{folder}/main\")))\nprint(typeof(computer.File(\"{folder}/main.src\")))"
        );
        let (completed, printed) = run_in_game(port, &check).await;

        assert!(built.is_ok(), "{built:?}");
        assert!(completed);
        assert_eq!(printed.join("\n"), "file\nnull");
    });
}

#[test]
fn should_import_files_into_the_game_as_they_are() {
    in_game(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let folder = format!("/root/import{}", std::process::id());
        let mut harness = Harness::new(&[(MAIN, "print(1)"), (LIBRARY, "x = 2")]);
        let import = Import {
            root: "file:///project".into(),
            files: vec![MAIN.to_owned(), LIBRARY.to_owned()].into(),
            ingame_directory: folder.clone().into(),
            port,
        };

        let imported = harness.request_on_io(&import).await;
        let check =
            format!("print(get_shell.host_computer.File(\"{folder}/lib.src\").get_content)");
        let (completed, printed) = run_in_game(port, &check).await;

        assert_eq!(imported, Ok(2));
        assert!(completed);
        assert_eq!(printed, ["x = 2"]);
    });
}

#[test]
fn should_report_each_stage_and_file_of_an_import() {
    in_game(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let folder = format!("/root/progress{}", std::process::id());
        let names: Vec<String> = (1..=12)
            .map(|index| format!("file:///project/lib/f{index}.src"))
            .collect();
        let contents: Vec<String> = (1..=12).map(|index| format!("x = {index}")).collect();
        let files: Vec<(&str, &str)> = names
            .iter()
            .map(String::as_str)
            .zip(contents.iter().map(String::as_str))
            .collect();
        let mut harness = Harness::new(&files);
        let import = Import {
            root: "file:///project".into(),
            files: names.clone().into(),
            ingame_directory: folder.clone().into(),
            port,
        };

        let imported = harness.request_on_io(&import).await;
        let check = format!(
            "for index in range(1, 12)\n  print(get_shell.host_computer.File(\"{folder}/lib/f\" + index + \".src\").get_content)\nend for"
        );
        let (completed, printed) = run_in_game(port, &check).await;
        let progress = harness.progress.borrow();
        let stages: Vec<DeployStage> =
            progress
                .iter()
                .map(|report| report.stage)
                .fold(Vec::new(), |mut stages, stage| {
                    if stages.last() != Some(&stage) {
                        stages.push(stage);
                    }

                    stages
                });
        let created: Vec<ProgressReport> = progress
            .iter()
            .filter(|report| report.stage == DeployStage::FileCreation)
            .cloned()
            .collect();
        let expected_created: Vec<ProgressReport> = std::iter::once(ProgressReport {
            stage: DeployStage::FileCreation,
            done: 0,
            total: 12,
            path: None,
        })
        .chain((1..=12).map(|index| ProgressReport {
            stage: DeployStage::FileCreation,
            done: index,
            total: 12,
            path: Some(format!("{folder}/lib/f{index}.src")),
        }))
        .collect();

        assert_eq!(imported, Ok(12));
        assert!(completed);
        assert_eq!(printed.join("\n"), contents.join("\n"));
        assert_eq!(
            stages,
            [
                DeployStage::Upload,
                DeployStage::Allocation,
                DeployStage::PreScript,
                DeployStage::FileCreation,
                DeployStage::Cleanup,
            ]
        );
        assert_eq!(
            progress
                .iter()
                .rfind(|report| report.stage == DeployStage::Upload)
                .map(|report| report.done),
            Some(12)
        );
        assert_eq!(created, expected_created);
    });
}
