use greyhack_test_support_client::TestClient;
use greyhack_test_support_client::protocol::test_support::MemoryReply;

use super::key_capture::{close, connect, run, send_key, wait_for_title};
use crate::support::game::run_game_capture_test;

/// 96 images of 512 × 256 pixels of one byte per index and 4 of color: 60 MiB.
const IMAGE_MEMORY: u64 = 96 * 512 * 256 * 5;
/// The 640 × 360 scene's pixels.
const SCENE_MEMORY: u64 = 640 * 360 * 4;

const PROGRAM: &str = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
#import term from "greybel:terminal"
greybel.init
term.resize(800, 600)
scene.palette(["ff0000", "00ff00"])
wait_for = function(key)
	while poll_input != key
		wait(0.02)
	end while
end function
wait_memory = function(bytes)
	start = time
	state = term.state
	while state.memory < bytes and time - start < 60
		wait(0.1)
		state = term.state
	end while
	wait(0.5)
	return term.state
end function
term.title("ready")
wait_for("w")
pixels = scene.encode([0]) * 131072
images = []
for i in range(1, 96)
	images.push(scene.Image.create(512, 256, pixels))
end for
greybel.flush
state = wait_memory(62914560)
term.title("images;" + state.memory + ";" + state.failure_count)
wait_for("s")
view = scene.Scene.create(0, 0, 640, 360, 1)
for image in images
	view.add_sprite(image, 0, 0)
end for
view.show
state = wait_memory(62914560 + 921600)
term.title("shown;" + state.memory + ";" + state.failure_count)
wait_for("d")
view.destroy
for image in images
	image.destroy
end for
greybel.flush
wait(1)
term.title("done;" + term.state.memory)
while true
	wait(1)
end while
"#;

#[test]
fn should_keep_the_game_running_with_60_mib_of_images_and_report_their_memory() {
    run_game_capture_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let client = connect(port).await;
        let pid = run(&client, PROGRAM).await;

        wait_for_title(&client, pid, "ready").await;

        let before = query(&client).await;

        send_key(&client, pid, "focus:on").await;
        press(&client, pid, "W").await;

        let images = read_figures(&wait_for_title(&client, pid, "images;").await.title);
        let with_images = query(&client).await;

        press(&client, pid, "S").await;

        let shown = read_figures(&wait_for_title(&client, pid, "shown;").await.title);
        let with_scene = query(&client).await;

        press(&client, pid, "D").await;

        let done = read_figures(&wait_for_title(&client, pid, "done;").await.title);
        let after_destruction = query(&client).await;

        close(&client, pid).await;

        let after_close = query(&client).await;

        client.shutdown();

        for (name, counted, memory) in [
            ("IMAGES", images[0], &with_images),
            ("SHOWN", shown[0], &with_scene),
            ("DESTROYED", done[0], &after_destruction),
            ("CLOSED", 0, &after_close),
        ] {
            println!(
                "SCENE_MEMORY {name} counted {counted}; growth since the start: allocated {}, reserved {}, \
                 managed {}, resident {}",
                grow(before.allocated, memory.allocated),
                grow(before.reserved, memory.reserved),
                grow(before.managed, memory.managed),
                grow(before.resident, memory.resident),
            );
        }

        println!("SCENE_MEMORY START {before:?}");
        println!(
            "SCENE_MEMORY SHOWN per counted byte: allocated and managed {:.2}, resident {:.2}",
            ratio(
                grow(before.allocated, with_scene.allocated)
                    + grow(before.managed, with_scene.managed),
                shown[0]
            ),
            ratio(grow(before.resident, with_scene.resident), shown[0]),
        );
        // The managed heap stores the indices; the textures' colors stay out of it once uploaded.
        println!(
            "SCENE_MEMORY SHOWN managed per counted byte {:.2}, with images only {:.2}",
            ratio(grow(before.managed, with_scene.managed), shown[0]),
            ratio(grow(before.managed, with_images.managed), images[0]),
        );
        assert_eq!(images, [IMAGE_MEMORY, 0], "the images' memory and failures");
        assert_eq!(shown[1], 0, "no failures with the scene");
        assert!(shown[0] >= IMAGE_MEMORY + SCENE_MEMORY, "{shown:?}");
        assert_eq!(
            done,
            [0],
            "the memory after destroying the scene and images"
        );
    });
}

async fn query(client: &TestClient) -> MemoryReply {
    client.query_memory().await.expect("the game's memory")
}

async fn press(client: &TestClient, pid: i32, key: &str) {
    send_key(client, pid, &format!("keydown:{key}")).await;
    send_key(client, pid, &format!("keyup:{key}")).await;
}

/// The numbers after the title's first `;`.
fn read_figures(title: &str) -> Vec<u64> {
    title
        .split(';')
        .skip(1)
        .map(|figure| figure.parse().expect("a number"))
        .collect()
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a ratio of byte counts below 2^52"
)]
fn ratio(growth: i64, counted: u64) -> f64 {
    growth as f64 / counted as f64
}

#[expect(
    clippy::cast_possible_wrap,
    reason = "the game's memory is far below 2^63 bytes"
)]
const fn grow(before: u64, after: u64) -> i64 {
    after as i64 - before as i64
}
