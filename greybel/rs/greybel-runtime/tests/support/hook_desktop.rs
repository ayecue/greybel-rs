use std::path::Path;
use std::time::Duration;

use duplex_test_support::local::run_local;
use greybel_deploy::{DeployFile, DeployPlan, DeploySession};
use greybel_test_support::game::GameDisplay;
use greybel_test_support::game::headless::{Game, RUN_TIME};
use greyhack_message_hook_client::protocol::greyhack::DisposedContextRpc;
use greyhack_message_hook_client::{
    Client, DeployEnd, DeployEvent, Deployment, GreybelNotification, Subscription,
};
use greyhack_test_support_client::protocol::test_support::{HookStateReply, HookWindowState};
use greyhack_test_support_client::{TestClient, TestClientOptions};

pub const FILE_COUNT: usize = 30;
/// Grey Hack saves files of up to 160,000 characters; a batch carries about 13 of these.
pub const FILE_LENGTH: usize = 150_000;
pub const TITLE: &str = "doom";
pub const PROGRAM_NAME: &str = "ticker";
pub const TICKER: &str = r#"for index in range(1, 3000)
	print("tick " + index)
	wait(0.1)
end for"#;
/// A deploy that didn't fail closes its installer window after 8 seconds.
/// A built-in theme whose title bar and window colors differ from those of a new computer's theme.
pub const THEME: &str = "Workbench";
/// Within the title bar, left of its buttons and above them.
pub const TITLE_PIXEL: (u32, i32) = (60, 2);
/// Within the bottom padding of the window's viewport.
pub const VIEWPORT_PIXEL: (u32, i32) = (60, -8);

pub const CLOSE_TIME: Duration = Duration::from_secs(10);

/// Waits for windows and deploys longer than the client's default.
pub const REQUEST_TIME: Duration = Duration::from_secs(90);

pub async fn connect_test_client(test_port: u16) -> TestClient {
    TestClient::connect(TestClientOptions {
        request_timeout: REQUEST_TIME,
        ..TestClientOptions::with_port(test_port)
    })
    .await
    .expect("the test-support plugin listens")
}

/// The hook's state once `condition` is true; the windows change on the game's main thread after the events that
/// change them.
pub async fn wait_for_hook(
    client: &TestClient,
    condition: impl Fn(&HookStateReply) -> bool,
) -> HookStateReply {
    let deadline = tokio::time::Instant::now() + RUN_TIME;

    loop {
        let state = client.query_hook().await.expect("a state");

        if condition(&state) || tokio::time::Instant::now() > deadline {
            return state;
        }

        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

pub fn find_window<'a>(state: &'a HookStateReply, id: &str) -> &'a HookWindowState {
    state
        .windows
        .iter()
        .find(|window| window.id == id)
        .unwrap_or_else(|| panic!("no window {id} in {state:?}"))
}

pub fn create_plan(folder: &str) -> DeployPlan {
    DeployPlan {
        files: (0..FILE_COUNT)
            .map(|index| DeployFile {
                path: format!("{folder}/f{index}.txt"),
                content: format!("{index}").repeat(FILE_LENGTH / format!("{index}").len()),
                is_temporary: false,
            })
            .collect(),
        ..DeployPlan::default()
    }
}

/// Responds to the prompts before the script's `last`th prompt and returns that one without a response.
pub async fn run_until_prompt(
    deployment: &mut Deployment,
    session: &mut DeploySession,
    last: usize,
) -> String {
    let mut prompt_count = 0;

    loop {
        match deployment.receive(Some(RUN_TIME)).await.expect("an event") {
            DeployEvent::Prompt(line) => {
                prompt_count += 1;

                if prompt_count == last {
                    return line;
                }

                let input = session.respond(&line).expect("an input");

                deployment.send_input(&input).await.expect("sent");
            }
            DeployEvent::Progress(_) => {}
            DeployEvent::Finish(end) => panic!("the deploy ended early: {end:?}"),
        }
    }
}

pub async fn run_to_end(
    deployment: &mut Deployment,
    session: &mut DeploySession,
    prompt: String,
) -> DeployEnd {
    let mut next = Some(prompt);

    loop {
        if let Some(line) = next.take() {
            let input = session.respond(&line).expect("an input");

            deployment.send_input(&input).await.expect("sent");
        }

        match deployment.receive(Some(RUN_TIME)).await.expect("an event") {
            DeployEvent::Prompt(line) => next = Some(line),
            DeployEvent::Progress(_) => {}
            DeployEvent::Finish(end) => return end,
        }
    }
}

pub async fn wait_for_disposal(events: &mut Subscription) -> DisposedContextRpc<'static> {
    let wait = async {
        loop {
            if let GreybelNotification::DisposedContextRpc(disposal) =
                events.receive().await.expect("the context runs")
            {
                return disposal;
            }
        }
    };

    tokio::time::timeout(RUN_TIME, wait)
        .await
        .expect("the context is disposed in time")
}

/// With the message hook's client, which stays connected, and the test-support port.
pub fn run_game_desktop_test<F: Future<Output = ()>>(
    folder: impl AsRef<Path>,
    test: impl FnOnce(Client, u16) -> F,
) {
    run_local(async {
        let (game, client) =
            Game::start_with_display_and_player(folder, GameDisplay::Offscreen).await;

        test(client, game.test_port()).await;
    });
}
