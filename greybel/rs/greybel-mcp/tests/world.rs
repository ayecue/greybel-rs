//! Tests `world` in the simulated world.

use serde_json::json;

use crate::support::{Client, options, run};

#[test]
fn should_describe_the_world_its_networks_and_computers() {
    run(async {
        let mut client = Client::connect(options()).await;

        let (overview, _) = client.call("world", json!({ "limit": 3 })).await;
        let (network, _) = client.call("world", json!({ "ip": "1.1.1.1" })).await;
        let (computer, _) = client
            .call(
                "world",
                json!({ "ip": "1.1.1.1", "lan_ip": "192.168.0.2", "limit": 5 }),
            )
            .await;

        assert!(
            overview.contains(
                "Player: computer test, public IP 1.1.1.1, LAN IP 192.168.0.2, user test"
            ),
            "{overview}"
        );
        assert!(overview.contains("\n  1.1.1.1"), "{overview}");
        assert!(network.starts_with("Network 1.1.1.1: router "), "{network}");
        assert!(network.contains("\nDevices:\n"), "{network}");
        assert!(
            computer.starts_with("Computer test at 192.168.0.2 in 1.1.1.1\nUsers: root, "),
            "{computer}"
        );
        assert!(computer.contains("Files (at most 5):\n  /"), "{computer}");
    });
}
