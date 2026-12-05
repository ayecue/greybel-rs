use greybel_interpreter::RuntimeErrorKind;
use greybel_test_support::future::block_on;
use greybel_test_support::greyhack::run_on_host_at;
use greybel_test_support::interpreter::create_constant_clock_options;
use greyhack_test_support_client::TestClient;
use greyhack_test_support_client::protocol::test_support::{GuildsReply, NetworkSnapshot};
use greyhack_world_libraries::LibraryReportFailure;

use super::intrinsics::{PROGRAM_NAME, build_world_from_snapshot};
use super::mirror::parse_library;
use super::parity::{Outcome, extract_game_error, without_ack_counts};
use super::parity_guilds::build_mirrored_world;

pub async fn compare_after_report(
    client: &TestClient,
    user: &str,
    snapshot: &NetworkSnapshot,
    name: &str,
    newest_library: &str,
    guilds: Option<&GuildsReply>,
    scripts: &[String],
) -> Vec<Outcome> {
    let public_ip = snapshot.public_ip.clone();

    let is_report_empty = client
        .report_library_update(&public_ip, name)
        .await
        .expect("the game reports the library")
        .content
        .is_empty();

    let mut actual_outcomes = Vec::new();
    let mut expected_outcomes = Vec::new();

    for script in scripts {
        let result = client
            .execute(script, "/project/test.src", "/project", PROGRAM_NAME)
            .await
            .unwrap_or_else(|error| panic!("{script}: {error}"));
        let output = result.output.clone();

        actual_outcomes.push(Outcome {
            script: script.clone(),
            is_failure: result.is_failed,
            error: result
                .is_failed
                .then(|| extract_game_error(&output))
                .flatten(),
            output: (!result.is_failed).then(|| without_ack_counts(&output)),
        });

        // On a thread of its own: the run blocks on its own executor, which can't run inside the test's runtime.
        let (output, error) =
            std::thread::scope(|scope| {
                scope
                    .spawn(|| {
                        let world = match guilds {
                            Some(reply) => build_mirrored_world(user, snapshot, reply),
                            None => build_world_from_snapshot(user, snapshot),
                        };

                        block_on(
                            world.modules.libraries.updates.register_library(
                                &parse_library(newest_library).expect("a library"),
                            ),
                        )
                        .expect("the game's newest library is registered");

                        let report_result = block_on(
                            world
                                .modules
                                .libraries
                                .updates
                                .report_library_update(&public_ip, name),
                        )
                        .expect("the update is reported")
                        .expect("a network");

                        assert_eq!(
                            report_result,
                            if is_report_empty {
                                Err(LibraryReportFailure::AdminRestoreOff)
                            } else {
                                Ok(())
                            }
                        );

                        let path = format!("/home/{user}/{PROGRAM_NAME}");
                        let run = run_on_host_at(
                            script,
                            world,
                            user,
                            true,
                            &path,
                            create_constant_clock_options(),
                        );

                        (run.terminal, run.error)
                    })
                    .join()
                    .expect("the intrinsics run")
            });

        expected_outcomes.push(Outcome {
            script: script.clone(),
            is_failure: error.is_some(),
            output: error.is_none().then(|| without_ack_counts(&output)),
            error: error.filter(|error| *error != RuntimeErrorKind::GameCrash.to_string()),
        });
    }

    assert_eq!(actual_outcomes, expected_outcomes);

    actual_outcomes
}
