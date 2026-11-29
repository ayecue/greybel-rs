use std::fmt::Write;

use duplex_core::Error;

use crate::support::editor::{Build, BuildFailure, SplitSettings, Transform, TranspileMode};
use crate::support::requests::{build, settings};
use crate::support::runtime::{Exit, run_in_mock};
use crate::support::{Harness, LIBRARY, MAIN};

#[test]
fn should_transform_code_as_a_build_would() {
    let mut harness = Harness::new(&[]);
    let code = "a=1\nif a==1 then print(\"one\")";
    let beautify = TranspileMode::Beautify {
        retain_parentheses: false,
        indentation_spaces: Some(2),
    };

    let beautified_code = harness.request(&Transform {
        code: code.into(),
        transpile: settings(beautify),
    });
    let failure_result = harness.request(&Transform {
        code: "x = 1 +".into(),
        transpile: settings(TranspileMode::Default),
    });

    assert_eq!(
        beautified_code,
        Ok("a = 1\nif a == 1 then print(\"one\")".to_owned())
    );
    assert!(
        matches!(
            failure_result,
            Err(Error::Failure(BuildFailure::Invalid { .. }))
        ),
        "{failure_result:?}"
    );
}

#[test]
fn should_transform_code_larger_than_the_default_message_limit() {
    let mut harness = Harness::new(&[]);
    let code = (0..10_000).fold(String::new(), |mut code, index| {
        writeln!(code, "x{index}=1").expect("writing to a String cannot fail");

        code
    });

    assert!(code.len() > 64 << 10);

    let transformed_code = harness.request(&Transform {
        code: code.as_str().into(),
        transpile: settings(TranspileMode::Default),
    });

    assert_eq!(transformed_code, Ok(code.trim_end().to_owned()));
}

#[test]
fn should_build_a_project_with_the_files_it_imports_and_its_installer() {
    let main = "import_code(\"/lib.src\")\nprint(double(4))";
    let library = "double = function(n)\n  return n * 2\nend function";
    let mut harness = Harness::new(&[(MAIN, main), (LIBRARY, library)]);

    let result = harness
        .request(&build(&[MAIN], Some(160_000), None))
        .expect("built");

    assert_eq!(result.root, "file:///project");

    let paths: Vec<&str> = result.files.iter().map(|file| file.path.as_str()).collect();

    assert_eq!(paths, ["main.src", "lib.src"]);
    assert!(
        result.files[0]
            .code
            .contains("import_code(\"/root/project/lib.src\")"),
        "{}",
        result.files[0].code
    );
    assert_eq!(result.installer.len(), 1);
    assert_eq!(result.split_parts, None);
}

#[test]
fn should_report_the_parts_of_a_split_build() {
    let mut harness = Harness::new(&[(MAIN, "print 1\nprint 2\nprint 3\nprint 4")]);

    let result = harness
        .request(&Build {
            split: Some(SplitSettings { max_chars: 20 }),
            ..build(&[MAIN], Some(160_000), None)
        })
        .expect("built");
    let paths: Vec<&str> = result.files.iter().map(|file| file.path.as_str()).collect();

    assert_eq!(paths, ["main.src", "main.1.src", "main.2.src"]);
    assert_eq!(result.split_parts, Some(2));
    assert_eq!(result.oversized_files, Some(Vec::new()));
    assert!(result.installer.iter().any(|script| {
        script.code.contains("main.1.src") && script.code.contains("main.2.src")
    }));
}

#[test]
fn should_run_a_split_build_in_a_simulated_world() {
    let mut harness = Harness::new(&[(MAIN, "print 1\nprint 2\nprint 3\nprint 4")]);
    let result = harness
        .request(&Build {
            split: Some(SplitSettings { max_chars: 20 }),
            ..build(&[MAIN], None, None)
        })
        .expect("built");
    let files: Vec<(String, String)> = result
        .files
        .into_iter()
        .map(|file| {
            let uri = if file.path == "main.src" {
                MAIN.to_owned()
            } else {
                format!("file:///project/root/project/{}", file.path)
            };

            (uri, file.code)
        })
        .collect();
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(uri, code)| (uri.as_str(), code.as_str()))
        .collect();

    let (exit, print_log) = run_in_mock(&files);

    assert_eq!(exit, Ok(Exit::Completion));
    assert_eq!(print_log.join("\n"), "1\n2\n3\n4");
}

#[test]
fn should_count_an_absolute_import_from_the_root_or_the_entry_folder() {
    let nested = "file:///project/src/main.src";
    let files = [
        (nested, "import_code(\"/lib.src\")"),
        ("file:///project/src/lib.src", "x = 1"),
        (LIBRARY, "x = 2"),
    ];
    let mut harness = Harness::new(&files);
    let paths = |result: Result<_, Error<BuildFailure>>| -> Vec<String> {
        let result: crate::support::editor::BuildResult = result.expect("built");

        result.files.into_iter().map(|file| file.path).collect()
    };

    let from_entry = paths(harness.request(&build(&[nested], None, None)));
    let from_root = paths(harness.request(&Build {
        root: Some("file:///project".into()),
        ..build(&[nested], None, None)
    }));

    assert_eq!(from_entry, ["main.src", "lib.src"]);
    assert_eq!(from_root, ["src/main.src", "lib.src"]);
}

#[test]
fn should_resolve_an_import_with_the_extensions_of_the_build() {
    let library = "file:///project/lib.gs";
    let files = [(MAIN, "import_code(\"/lib\")"), (library, "x = 1")];
    let mut harness = Harness::new(&files);

    let resolved_build = harness.request(&build(&[MAIN], None, None));
    let unresolved_build = harness.request(&Build {
        extensions: vec!["src".to_owned()].into(),
        ..build(&[MAIN], None, None)
    });

    let paths: Vec<String> = resolved_build
        .expect("built")
        .files
        .into_iter()
        .map(|file| file.path)
        .collect();

    assert_eq!(paths, ["main.src", "lib.gs"]);
    assert!(
        matches!(
            unresolved_build,
            Err(Error::Failure(BuildFailure::Invalid { .. }))
        ),
        "{unresolved_build:?}"
    );
}

#[test]
fn should_report_where_a_build_has_a_syntax_error() {
    let mut harness = Harness::new(&[
        (MAIN, "import_code(\"/lib.src\")"),
        (LIBRARY, "a = 1\nb = ("),
    ]);

    let result = harness.request(&build(&[MAIN], None, None));

    let Err(Error::Failure(BuildFailure::Invalid {
        location: Some(location),
        ..
    })) = result
    else {
        panic!("expected a syntax error with its place, got {result:?}");
    };

    assert_eq!((location.uri.as_str(), location.line), (LIBRARY, 2));
}

#[test]
fn should_report_a_build_that_fails() {
    let mut harness = Harness::new(&[(MAIN, "import_code(\"/missing.src\")")]);

    let result = harness.request(&build(&[MAIN], None, None));

    assert!(
        matches!(result, Err(Error::Failure(BuildFailure::Invalid { .. }))),
        "{result:?}"
    );
}

#[cfg(not(feature = "game"))]
#[test]
fn should_refuse_to_deploy_into_the_game_here() {
    let mut harness = Harness::new(&[(MAIN, "print(1)")]);

    let result = harness.request(&build(&[MAIN], None, Some(7777)));

    assert_eq!(result, Err(Error::Failure(BuildFailure::Unavailable)));
}

#[test]
fn should_refuse_to_deploy_a_file_longer_than_the_game_saves() {
    let library = format!("x = \"{}\"", "a".repeat(160_000));
    let mut harness = Harness::new(&[(MAIN, "import_code(\"/lib.src\")"), (LIBRARY, &library)]);

    let result = harness.request(&build(&[MAIN], None, Some(7777)));

    assert_eq!(
        result.map(|_| ()),
        Err(Error::Failure(BuildFailure::Invalid {
            message: "lib.src has 160,004 characters; Grey Hack saves at most 160,000 per file."
                .into(),
            location: None,
        }))
    );
}
