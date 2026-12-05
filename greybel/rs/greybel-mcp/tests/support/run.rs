pub fn read_complete_png(path: &std::path::Path) -> Vec<u8> {
    let png = std::fs::read(path).expect("saved PNG");

    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"), "PNG signature");
    assert!(png.ends_with(b"\0\0\0\0IEND\xAE\x42\x60\x82"), "PNG IEND");
    greyhack_terminal_text::RgbaImage::decode_png(&png).expect("complete PNG");

    png
}

/// A program that prints `ready`, opens a transaction for about 0.5 s, prints its result and then polls keys for 2 s,
/// printing the keys it read.
pub fn create_transaction_key_code() -> String {
    "#import greybel from \"greybel:util\"
#import scene from \"greybel:scene\"
greybel.init
print(\"ready\")
transaction = greybel.Transaction.create
transaction.begin
scene.palette([\"ff0000\"])
greybel.flush
wait(0.5)
result = transaction.commit
print(\"applied \" + result.is_applied)
polled = []
for i in range(1, 40)
\tkey = poll_input
\tif key != \"\" and polled.indexOf(key) == null then polled.push(key)
\twait(0.05)
end for
print(\"polled \" + polled.join(\",\"))"
        .to_owned()
}

/// A message hook that answers health checks as a running single-player game.
pub fn start_single_player_hook() -> greybel_test_support::game::message_hook::MockMessageHook {
    use std::sync::Arc;

    use greybel_test_support::game::message_hook::MockMessageHook;
    use greyhack_message_hook_client::protocol::PLUGIN_VERSION;
    use greyhack_message_hook_client::protocol::provider::{MessageHookNotification, StatusRpc};

    MockMessageHook::start(
        Arc::new(|request| match request {
            MessageHookNotification::HealthCheckRpc(_) => {
                vec![MockMessageHook::create_reply(StatusRpc {
                    status: true,
                    has_player_client: true,
                    is_single_player: true,
                    plugin_version: PLUGIN_VERSION.into(),
                    game_version: "0.9".into(),
                })]
            }
            _ => Vec::new(),
        }),
        None,
    )
}
