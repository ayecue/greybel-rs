use duplex_test_support::local::run_local;

use crate::support::{GameServerProcess, run};

#[test]
fn should_share_the_world_between_the_programs_of_separate_runtimes() {
    let process = GameServerProcess::start();

    run_local(async {
        let writer = process.connect().await;
        let reader = process.connect().await;

        let write_output = run(
            &writer,
            "computer = get_shell.host_computer\nprint computer.touch(home_dir, \"shared.txt\")\nprint computer.File(home_dir + \"/shared.txt\").set_content(\"from the writer\")",
        )
        .await;
        let read_output = run(
            &reader,
            "print get_shell.host_computer.File(home_dir + \"/shared.txt\").get_content",
        )
        .await;

        assert_eq!(write_output, "1\n1");
        assert_eq!(read_output, "from the writer");
    });
}
