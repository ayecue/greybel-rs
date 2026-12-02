use std::fmt::Write as _;

use crate::support::editor::{
    AssetSettings, AutoCompile, Build, DeployStage, Import, SplitSettings,
};
use crate::support::game::{run_game_test, run_in_game};
use crate::support::requests::build;
use crate::support::{Harness, LIBRARY, MAIN, ProgressReport};

#[test]
fn should_deploy_a_build_into_the_game_and_run_it_there() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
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

        let build_result = harness.request_on_io(&deployment).await;
        let check = format!(
            "computer = get_shell.host_computer\nprint(typeof(computer.File(\"{folder}/main\")))\nprint(typeof(computer.File(\"{folder}/main.src\")))"
        );
        let (completed, print_log) = run_in_game(port, &check).await;

        assert!(build_result.is_ok(), "{build_result:?}");
        assert!(completed);
        assert_eq!(print_log.join("\n"), "file\nnull");
    });
}

#[test]
fn should_deploy_assets_that_auto_compile_retains() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let folder = format!("/root/assets{}", std::process::id());
        let mut harness =
            Harness::new(&[(MAIN, "print 1"), ("file:///project/maps/e1m1.txt", "#..#")]);
        let deployment = Build {
            root: Some("file:///project".into()),
            ingame_directory: folder.clone().into(),
            auto_compile: Some(AutoCompile {
                allow_import: false,
            }),
            assets: Some(AssetSettings {
                files: vec!["maps/*.txt".to_owned()],
                exclude: Vec::new(),
                ingame_folder: format!("{folder}/assets"),
            }),
            ..build(&[MAIN], None, Some(port))
        };

        let build_result = harness.request_on_io(&deployment).await;
        let check = format!(
            "print(get_shell.host_computer.File(\"{folder}/assets/maps/e1m1.txt\").get_content)"
        );
        let (completed, print_log) = run_in_game(port, &check).await;

        assert!(build_result.is_ok(), "{build_result:?}");
        assert!(completed);
        assert_eq!(print_log.join("\n"), "#..#");
    });
}

#[test]
fn should_run_a_split_build_and_locate_an_error_inside_a_part() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let folder = format!("/root/split{}", std::process::id());
        let mut main = String::new();

        for index in 0..4_100 {
            let _ = writeln!(main, "value{index} = \"{}\"", "a".repeat(90));
        }

        main.push_str("print \"split-done\"\nprint [1][8]");

        let mut harness = Harness::new(&[(MAIN, &main)]);
        let deployment = Build {
            root: Some("file:///project".into()),
            ingame_directory: folder.clone().into(),
            auto_compile: Some(AutoCompile {
                allow_import: false,
            }),
            split: Some(SplitSettings { max_chars: 160_000 }),
            ..build(&[MAIN], None, Some(port))
        };

        let build_result = harness.request_on_io(&deployment).await;
        let check = format!("result = get_shell.launch(\"{folder}/main\")\nprint result");
        let (completed, print_log) = run_in_game(port, &check).await;
        let output = print_log.join("\n");

        assert!(build_result.is_ok(), "{build_result:?}");
        assert_eq!(
            build_result.ok().and_then(|result| result.split_parts),
            Some(3)
        );
        assert!(completed);
        assert!(output.contains("split-done"), "{output}");
        assert!(output.contains("main.3.src"), "{output}");
    });
}

#[test]
fn should_run_a_split_build_cut_inside_functions_loops_and_literals() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let folder = format!("/root/splitsyntax{}", std::process::id());
        let mut main = String::from("total = function(values)\n  sum = 0\n");

        for index in 0..120 {
            let _ = writeln!(main, "  padding{index} = \"{index}\"");
        }

        main.push_str(
            "  for value in values\n    if value % 2 == 0 then\n      sum = sum + value\n    else if value % 3 == 0 then\n      sum = sum - 1\n    else\n",
        );

        for index in 0..60 {
            let _ = writeln!(main, "      sum = sum + 0 * {index}");
        }

        main.push_str(
            "      sum = sum + 1\n    end if\n  end for\n  return sum\nend function\nvalues = [\n",
        );

        for index in 1..=150 {
            let _ = writeln!(main, "  {index},");
        }

        main.push_str("]\nprint \"split-total=\" + total(values)");

        let expected: i64 = (1..=150)
            .map(|value| match value {
                value if value % 2 == 0 => value,
                value if value % 3 == 0 => -1,
                _ => 1,
            })
            .sum();
        let mut harness = Harness::new(&[(MAIN, &main)]);
        let deployment = Build {
            root: Some("file:///project".into()),
            ingame_directory: folder.clone().into(),
            auto_compile: Some(AutoCompile {
                allow_import: false,
            }),
            split: Some(SplitSettings { max_chars: 1_000 }),
            ..build(&[MAIN], None, Some(port))
        };

        let build_result = harness.request_on_io(&deployment).await;
        let check = format!("result = get_shell.launch(\"{folder}/main\")\nprint result");
        let (completed, print_log) = run_in_game(port, &check).await;
        let output = print_log.join("\n");

        assert!(build_result.is_ok(), "{build_result:?}");
        assert!(
            build_result
                .ok()
                .and_then(|result| result.split_parts)
                .is_some_and(|parts| parts > 3)
        );
        assert!(completed);
        assert!(
            output.contains(&format!("split-total={expected}")),
            "{output}"
        );
    });
}

#[test]
fn should_import_files_into_the_game_as_they_are() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let folder = format!("/root/import{}", std::process::id());
        let mut harness = Harness::new(&[(MAIN, "print(1)"), (LIBRARY, "x = 2")]);
        let import = Import {
            root: "file:///project".into(),
            files: vec![MAIN.to_owned(), LIBRARY.to_owned()].into(),
            ingame_directory: folder.clone().into(),
            port,
        };

        let import_result = harness.request_on_io(&import).await;
        let check =
            format!("print(get_shell.host_computer.File(\"{folder}/lib.src\").get_content)");
        let (completed, print_log) = run_in_game(port, &check).await;

        assert_eq!(import_result, Ok(2));
        assert!(completed);
        assert_eq!(print_log, ["x = 2"]);
    });
}

#[test]
fn should_report_each_stage_and_file_of_an_import() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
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

        let import_result = harness.request_on_io(&import).await;
        let check = format!(
            "for index in range(1, 12)\n  print(get_shell.host_computer.File(\"{folder}/lib/f\" + index + \".src\").get_content)\nend for"
        );
        let (completed, print_log) = run_in_game(port, &check).await;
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
        let created_reports: Vec<ProgressReport> = progress
            .iter()
            .filter(|report| report.stage == DeployStage::FileCreation)
            .cloned()
            .collect();
        let expected_created_reports: Vec<ProgressReport> = std::iter::once(ProgressReport {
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

        assert_eq!(import_result, Ok(12));
        assert!(completed);
        assert_eq!(print_log.join("\n"), contents.join("\n"));
        assert_eq!(
            stages,
            [
                DeployStage::Upload,
                DeployStage::Allocation,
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
        assert_eq!(created_reports, expected_created_reports);
    });
}
