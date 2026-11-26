use greybel_test_support::game::headless::Game;

use crate::support::game::{
    connect_test_client, create_old_ssh_network, create_router_update_network, join_fixture,
    setup_player,
};
use crate::support::library_updates::compare_after_report;
use crate::support::parity::compare_in_snapshot;
use crate::support::parity_library_updates::{
    build_ssh_version_script, find_newest_library, report_for_guild,
};

#[tokio::test]
async fn should_match_intrinsics_for_a_computer_library_after_a_reported_update() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let newest_content = find_newest_library(&client, "libssh.so").await;
    let network = create_old_ssh_network(&client).await;
    let snapshot = join_fixture(&client, &network).await;
    let script = build_ssh_version_script(&snapshot);
    let before_outcomes =
        compare_in_snapshot(&client, &user, &snapshot, std::slice::from_ref(&script)).await;
    let after_outcomes = compare_after_report(
        &client,
        &user,
        &snapshot,
        "libssh.so",
        &newest_content,
        None,
        std::slice::from_ref(&script),
    )
    .await;

    assert_ne!(
        before_outcomes[0].output, after_outcomes[0].output,
        "{before_outcomes:?} {after_outcomes:?}"
    );
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_a_router_kernel_after_a_reported_update() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let newest_content = find_newest_library(&client, "kernel_router.so").await;
    let network = create_router_update_network(&client).await;
    let snapshot = join_fixture(&client, &network).await;
    let script = format!(
        "print get_router(\"{}\").kernel_version",
        snapshot.public_ip
    );
    let before_outcomes =
        compare_in_snapshot(&client, &user, &snapshot, std::slice::from_ref(&script)).await;
    let after_outcomes = compare_after_report(
        &client,
        &user,
        &snapshot,
        "kernel_router.so",
        &newest_content,
        None,
        std::slice::from_ref(&script),
    )
    .await;

    assert_ne!(
        before_outcomes[0].output, after_outcomes[0].output,
        "{before_outcomes:?} {after_outcomes:?}"
    );
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_a_library_the_report_did_not_name() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let newest_content = find_newest_library(&client, "libssh.so").await;
    let network = create_old_ssh_network(&client).await;
    let snapshot = join_fixture(&client, &network).await;
    let script = format!(
        "r = get_router(\"{}\")\nfor port in r.used_ports\n  print r.port_info(port)\nend for",
        snapshot.public_ip
    );

    compare_after_report(
        &client,
        &user,
        &snapshot,
        "libssh.so",
        &newest_content,
        None,
        std::slice::from_ref(&script),
    )
    .await;
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_when_the_guild_turned_admin_restore_off() {
    let (before_outcomes, after_outcomes, admin_restore_off) = report_for_guild(true).await;

    assert!(admin_restore_off);
    assert_eq!(
        before_outcomes[0].output, after_outcomes[0].output,
        "{before_outcomes:?} {after_outcomes:?}"
    );
}

#[tokio::test]
async fn should_match_intrinsics_when_the_guild_left_admin_restore_on() {
    let (before_outcomes, after_outcomes, admin_restore_off) = report_for_guild(false).await;

    assert!(!admin_restore_off);
    assert_ne!(
        before_outcomes[0].output, after_outcomes[0].output,
        "{before_outcomes:?} {after_outcomes:?}"
    );
}
