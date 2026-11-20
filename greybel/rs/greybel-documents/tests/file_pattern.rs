//! Tests matching files of workspace folders against include and exclude globs.

use greybel_documents::{FilePattern, Uri};

#[test]
fn should_include_a_file_of_a_folder_outside_excluded_folders() {
    let pattern =
        FilePattern::new("**/*.{src,gs,ms}", Some("**/{node_modules,.*}/**")).expect("a glob");
    let folders = [Uri::file("/project")];
    let includes = |path: &str| pattern.includes_uri(&folders, &Uri::file(path));

    assert_eq!(
        [
            "/project/main.src",
            "/project/lib/util.gs",
            "/project/target/debug/libx.rlib",
            "/project/node_modules/pkg/lib.src",
            "/project/.git/hooks/x.src",
            "/other/main.src",
            "/projectile/main.src",
        ]
        .map(includes),
        [true, true, false, false, false, false, false]
    );
}

#[test]
fn should_match_only_the_same_scheme() {
    let pattern = FilePattern::new("**/*.src", None).expect("a glob");
    let folder = Uri::parse("vscode-vfs://github/project").expect("a URI");

    assert_eq!(
        [
            pattern.includes_uri(
                std::slice::from_ref(&folder),
                &Uri::parse("vscode-vfs://github/project/main.src").expect("a URI")
            ),
            pattern.includes_uri(&[folder], &Uri::file("/project/main.src")),
        ],
        [true, false]
    );
}
