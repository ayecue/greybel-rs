use std::time::Duration;

use greybel_terminal_extension::CommandBatch;

use crate::support::editor::Exit;
use crate::support::library::{EXAMPLE_IMPORTS, LibraryExample, WALLS_PATH};
use crate::support::{Harness, MAIN};

#[test]
fn should_run_every_example_of_the_library_modules() {
    let examples = LibraryExample::read_all();
    let walls = LibraryExample::create_walls_module();

    assert!(examples.len() > 30, "{}", examples.len());

    for example in examples {
        let code = format!("{EXAMPLE_IMPORTS}{}", example.code);
        let mut harness = Harness::new(&[(MAIN, code.as_str()), (WALLS_PATH, walls.as_str())]);
        let launch = harness.launch(false, false);
        let exit = harness.wait_with_advance(launch, Duration::from_millis(50));
        let output = harness.terminal.print_log.borrow().join("\n");
        let text: Vec<&str> = output
            .lines()
            .filter(|line| !CommandBatch::is_line(line))
            .collect();

        assert_eq!(
            exit,
            Ok(Exit::Completion),
            "{}:\n{code}\n{output}",
            example.module
        );
        assert!(
            !text
                .iter()
                .any(|line| line.contains("rror") || line.contains("failed")),
            "{}:\n{code}\n{}",
            example.module,
            text.join("\n")
        );
    }
}
