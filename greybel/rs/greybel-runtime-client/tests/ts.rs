//! Set `UPDATE_TS=1` when running the tests to regenerate the files.

use std::path::PathBuf;
use std::time::Duration;

use duplex_ts::{Module, Role};
use greybel_daemon_client::DaemonCommand;
use greybel_daemon_server::DaemonAccess;
use greybel_daemon_server::protocol::client::{ServiceScope, ServiceUse};
use greybel_runtime_client::{WorldServerCommand, WorldService};
use greybel_test_support::definition::protocols::{create_typescript, load_major};

#[test]
fn should_generate_the_world_host_protocol() {
    create_typescript("greybel-runtime-client").assert_up_to_date(
        "src/world-host.generated.ts",
        Module::generate_protocol(load_major("world-host", 1)),
    );
}

#[test]
fn should_generate_the_world_host_admin() {
    create_typescript("greybel-runtime-client").assert_up_to_date(
        "src/world-host-admin.generated.ts",
        Module::generate_role(load_major("world-host", 1), Role::Client)
            .with_protocol("./world-host.generated.js"),
    );
}

/// VS Code and the `greybel` commands share a seed's world server, so both must describe it identically.
#[test]
fn should_describe_the_world_services_of_the_typescript_package() {
    let create_service = |worlds: Option<&str>, idle_timeout: u64| {
        WorldService::new(
            DaemonAccess {
                port: 1,
                token_file: PathBuf::from("token"),
            },
            DaemonCommand::new("greybel-daemon", Vec::<String>::new(), Duration::ZERO),
            WorldServerCommand::new("/programs/greyhack-world-server", Vec::<String>::new())
                .with_worlds(worlds.map(PathBuf::from)),
            Duration::from_secs(idle_timeout),
        )
    };
    let describe =
        |name: &str, seed: &str, worlds: Option<&str>, idle_timeout: u64, service: ServiceUse| {
            serde_json::json!({
                "name": name,
                "seed": seed,
                "worlds": worlds,
                "idleTimeout": idle_timeout,
                "key": service.key,
                "program": service.task.program,
                "programFolder": service.task.program_folder,
                "arguments": service.task.arguments,
                "title": service.task.title,
                "endpointArgument": service.endpoint_argument,
                "scope": match service.scope {
                    ServiceScope::Shared => "shared",
                    ServiceScope::Task => "task",
                },
            })
        };
    let fixture = serde_json::json!([
        describe(
            "shared",
            "test",
            None,
            600,
            create_service(None, 600).create_service_use("test")
        ),
        describe(
            "worlds folder",
            "a \"quoted\" seed",
            Some("/tmp/worlds"),
            30,
            create_service(Some("/tmp/worlds"), 30).create_service_use("a \"quoted\" seed"),
        ),
        describe(
            "own world",
            "test",
            Some("/tmp/worlds"),
            600,
            create_service(Some("/tmp/worlds"), 600).create_private_service_use("test"),
        ),
    ]);

    create_typescript("greybel-runtime-client").assert_up_to_date(
        "test/world-services.json",
        format!(
            "{}\n",
            serde_json::to_string_pretty(&fixture).expect("JSON serializes")
        ),
    );
}
