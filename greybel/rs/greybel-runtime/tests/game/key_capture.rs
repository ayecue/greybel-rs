use std::cell::Cell;
use std::time::{Duration, Instant};

use greybel_io::{Key, KeyPollResult};
use greybel_io_web::protocol::PollKey;
use greyhack_test_support_client::protocol::test_support::WindowImageReply;
use greyhack_test_support_client::{TestClient, TestClientOptions};

use super::player_window::WindowProgram;
use crate::support::game::{run_game_capture_test, run_game_image_test};
use crate::support::{Harness, MAIN};

const PROGRAM_NAME: &str = "key_capture";
const REQUEST_TIME: Duration = Duration::from_secs(120);

#[test]
fn should_return_a_key_after_size_and_state_requests() {
    run_game_capture_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let client = connect(port).await;
        let pid = run(
            &client,
            r#"#import greybel from "greybel:util"
#import term from "greybel:terminal"
greybel.patch
term.resize(640, 360)
term.title("ready")
while poll_input != "w"
	wait(0.02)
end while
size = term.size
state = term.state
key = poll_input
term.title("done;" + key + ";" + size.width + "x" + size.height + ";" + state.width + "x" + state.height)
while true
	wait(1)
end while
"#,
        )
        .await;

        wait_for_title(&client, pid, "ready").await;
        client
            .press_player_terminal_key(pid, "down:w")
            .await
            .expect("the key goes down");

        let reply = wait_for_title(&client, pid, "done;").await;

        assert_eq!(reply.title, "done;w;640x360;640x360");
        assert_eq!((reply.content.width, reply.content.height), (640, 360));
        client
            .press_player_terminal_key(pid, "up:w")
            .await
            .expect("the key goes up");
        close(&client, pid).await;
        client.shutdown();
    });
}

#[test]
fn should_return_two_presses_from_one_poll_interval() {
    run_game_capture_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let client = connect(port).await;
        let pid = run(
            &client,
            r#"#import greybel from "greybel:util"
#import term from "greybel:terminal"
greybel.patch
term.title("ready")
first = ""
while first != "a"
	first = poll_input
	wait(0.02)
end while
second = ""
while second != "b"
	second = poll_input
	wait(0.02)
end while
term.title("done;" + first + "," + second)
while true
	wait(1)
end while
"#,
        )
        .await;

        wait_for_title(&client, pid, "ready").await;
        client
            .press_player_terminal_key(pid, "a")
            .await
            .expect("the first key is pressed");
        client
            .press_player_terminal_key(pid, "b")
            .await
            .expect("the second key is pressed");

        let reply = wait_for_title(&client, pid, "done;").await;

        assert_eq!(reply.title, "done;a,b");
        close(&client, pid).await;
        client.shutdown();
    });
}

#[test]
fn should_read_a_typed_line_after_canvas_drawing() {
    run_game_capture_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let client = connect(port).await;
        let pid = run(
            &client,
            r#"#import greybel from "greybel:util"
#import gfx from "greybel:canvas"
#import term from "greybel:terminal"
greybel.patch
gfx.palette(["ffffff"])
gfx.canvas(1, 0, 0, 8, 8, 2)
gfx.fill(1, 0, 0, 8, 8, 0)
gfx.present(1)
term.title("ready")
line = user_input("Name? ")
term.title("done;" + line)
while true
	wait(1)
end while
"#,
        )
        .await;

        wait_for_title(&client, pid, "ready").await;
        client
            .press_player_terminal_key(pid, "neo")
            .await
            .expect("the line is typed");

        let reply = wait_for_title(&client, pid, "done;").await;

        assert_eq!(reply.title, "done;neo");
        close(&client, pid).await;
        client.shutdown();
    });
}

#[test]
fn should_report_the_final_maximized_size() {
    run_game_capture_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let client = connect(port).await;
        let pid = run(
            &client,
            r#"#import greybel from "greybel:util"
#import term from "greybel:terminal"
greybel.patch
term.resize(640, 360)
term.maximize
state = term.state
term.title("done;" + state.width + "x" + state.height)
while true
	wait(1)
end while
"#,
        )
        .await;

        let reply = wait_for_title(&client, pid, "done;").await;
        let size = reply.title.strip_prefix("done;").expect("the size title");

        assert_eq!(
            size,
            format!("{}x{}", reply.content.width, reply.content.height)
        );
        assert!(
            reply.content.width > 640 && reply.content.height > 360,
            "{size}"
        );
        close(&client, pid).await;
        client.shutdown();
    });
}

#[test]
fn should_record_a_command_failure() {
    run_game_capture_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let client = connect(port).await;
        let pid = run(
            &client,
            r#"#import greybel from "greybel:util"
#import gfx from "greybel:canvas"
#import term from "greybel:terminal"
greybel.patch
gfx.present(999)
start = time
state = term.state
while (state == null or state.failure_count == 0) and time - start < 10
	wait(0.05)
	state = term.state
end while
kind = "none"
if state != null and state.failure_count > 0 then kind = state.failures[-1].kind
term.title("done;" + kind)
while true
	wait(1)
end while
"#,
        )
        .await;

        let reply = wait_for_title(&client, pid, "done;").await;

        assert_eq!(reply.title, "done;present");
        close(&client, pid).await;
        client.shutdown();
    });
}

#[test]
fn should_capture_keys_sent_by_the_runtime() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = r#"#import greybel from "greybel:util"
greybel.patch
start = time
key = ""
while key != "w" and time - start < 10
	key = poll_input
	wait(0.02)
end while
print("key " + key)
"#;
        let mut harness = Harness::new(&[(MAIN, source)]);
        let start = Instant::now();
        let is_sent = Cell::new(false);

        harness.page().handle(move |_: PollKey, response, _next| {
            let key = (!is_sent.get() && start.elapsed() >= Duration::from_secs(3)).then(|| {
                is_sent.set(true);

                Key::Char('w')
            });

            response.respond(KeyPollResult {
                key,
                presses: key.into_iter().collect::<Vec<_>>().into(),
                pressed_key: key,
            });
        });

        let launch = harness.launch_in_game(port, false);
        let exit = harness
            .wait_on_io_with_advance(launch, super::RUN_TIME, Duration::from_millis(20))
            .await;
        let output = harness.terminal.print_log.borrow().join("\n");

        assert_eq!(
            exit,
            Ok(crate::support::editor::Exit::Completion),
            "{output}"
        );
        assert!(output.contains("key w"), "{output}");
    });
}

#[test]
#[ignore = "real-game performance measurement"]
fn measure_key_capture_costs() {
    run_game_capture_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let client = connect(port).await;
        let native_pid = run(&client, &latency_source(false)).await;
        let native = measure_latencies(&client, native_pid).await;

        close(&client, native_pid).await;

        let capture_pid = run(&client, &latency_source(true)).await;
        let captured = measure_latencies(&client, capture_pid).await;
        let update = wait_for_title(&client, capture_pid, "done;").await;

        close(&client, capture_pid).await;

        let values = update.title.strip_prefix("done;").expect("measurements");
        let (captured_again, updates) = values.split_once('|').expect("both measurements");
        let captured_from_title = parse_samples(captured_again);
        let updates = parse_samples(updates);

        assert_eq!(captured, captured_from_title);
        assert_eq!(updates.len(), 12);
        println!("KEY_CAPTURE_NATIVE_LATENCY_MS={native:?}");
        println!("KEY_CAPTURE_LATENCY_MS={captured:?}");
        println!("KEY_CAPTURE_UPDATE_MS={updates:?}");
        println!("KEY_CAPTURE_NATIVE_LATENCY_MEDIAN_MS={}", median(native));
        println!(
            "KEY_CAPTURE_LATENCY_MEDIAN_MS={}",
            median(captured_from_title)
        );
        println!(
            "KEY_CAPTURE_UPDATE_MEAN_MS={}",
            updates.iter().sum::<f64>() / updates.len() as f64
        );
        client.shutdown();
    });
}

async fn connect(port: u16) -> TestClient {
    TestClient::connect(TestClientOptions {
        request_timeout: REQUEST_TIME,
        ..TestClientOptions::with_port(port)
    })
    .await
    .expect("the test-support client connects")
}

async fn run(client: &TestClient, source: &str) -> i32 {
    client
        .run_in_player_terminal(&WindowProgram::build(source), PROGRAM_NAME)
        .await
        .expect("the program runs in a Terminal window")
        .pid
}

async fn wait_for_title(client: &TestClient, pid: i32, prefix: &str) -> WindowImageReply {
    client
        .capture_player_terminal(pid, prefix)
        .await
        .unwrap_or_else(|error| panic!("the {prefix} window title: {error}"))
}

async fn close(client: &TestClient, pid: i32) {
    client
        .close_player_terminal(pid)
        .await
        .expect("the window closes");
}

async fn measure_latencies(client: &TestClient, pid: i32) -> Vec<f64> {
    wait_for_title(client, pid, "ready").await;
    for index in 1..=8 {
        client
            .press_player_terminal_key(pid, "timed:x")
            .await
            .expect("the timed key is pressed");
        if index < 8 {
            wait_for_title(client, pid, &format!("sample;{index}")).await;
        }
    }

    let reply = wait_for_title(client, pid, "done;").await;
    let values = reply.title.strip_prefix("done;").expect("latency samples");

    parse_samples(values.split('|').next().expect("latency samples"))
}

fn latency_source(capture: bool) -> String {
    let patch = if capture { "greybel.patch" } else { "" };
    let update = if capture {
        r#"updates = []
for index in range(1, 12)
	gfx.present(999)
	extension.request_snapshot
	previous = extension.state.snapshot_number
	start = time
	while extension.state.snapshot_number == previous
		before = time
		greybel.update
		elapsed = (time - before) * 1000
		if extension.state.snapshot_number != previous then updates.push(elapsed)
		if time - start > 10 then exit("No snapshot")
		wait(0.01)
	end while
end for
term.title("done;" + samples.join(",") + "|" + updates.join(","))"#
    } else {
        r#"term.title("done;" + samples.join(","))"#
    };

    format!(
        r#"#import greybel from "greybel:util"
#import gfx from "greybel:canvas"
#import term from "greybel:terminal"
#import extension from "greybel:extension"
greybel.is_available
{patch}
term.title("ready")
samples = []
previous_key = ""
while samples.len < 8
	key = poll_input
	if key != "" and key != previous_key then
		previous_key = key
		parts = key.split(";")
		if parts.len == 2 then
			samples.push((time - val(parts[1])) * 1000)
			term.title("sample;" + samples.len)
		end if
	end if
	wait(0.02)
end while
{update}
while true
	wait(1)
end while
"#
    )
}

fn parse_samples(text: &str) -> Vec<f64> {
    text.split(',')
        .map(|sample| sample.parse().expect("a numeric sample"))
        .collect()
}

fn median(mut samples: Vec<f64>) -> f64 {
    samples.sort_by(f64::total_cmp);

    samples[samples.len() / 2]
}
