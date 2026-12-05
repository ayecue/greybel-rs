use std::path::{Path, PathBuf};
use std::time::Duration;

use greybel_core::Dialect;
use greybel_documents_memory_provider::MemoryProvider;
use greybel_transpiler::{TranspileOptions, Transpiler};
use greyhack_behaviour::{Import, inline_imports};
use greyhack_terminal_text::RgbaImage;
use greyhack_test_support_client::protocol::test_support::{ImageArea, WindowImageReply};
use greyhack_test_support_client::{TestClient, TestClientOptions};

use super::parity::{InkRow, decode_png, measure_rows, pixel};
use crate::support::game::run_game_capture_test;

const PROGRAM: &str = "/project/window.src";
const PROGRAM_NAME: &str = "window";
const SOURCE: &str = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
#import term from "greybel:terminal"

step = function(name)
	size = term.size
	text = term.text_size
	term.title(name + ";" + greybel.init + ";" + size.width + "x" + size.height + ";" + text.width + "x" + text.height)
	while greybel.poll_input != "n"
		wait(0.05)
	end while
end function

greybel.init
term.resize(640, 360)
scene.palette(["ff0000", "00ff00", "0000ff", "ffff00"])
picture = scene.Image.create(4, 4, scene.encode([0, 1, 2, 3, 1, 2, 3, 0, 2, 3, 0, 1, 3, 0, 1, 2]))
view = scene.Scene.create(0, 0, 4, 4, 8)
view.add_sprite(picture, 0, 0)
view.show
print("first")
print("second")
print("third")
step("top")
term.dock(term.DockSide.Bottom)
step("bottom")
term.replace_line(1, "<color=#ff00ff>SECOND</color>")
term.remove_lines(1)
step("edited")
term.resize(720, 400)
step("resized")
term.dock(term.DockSide.Top)
view.destroy
step("destroyed")
"#;
const MAXIMIZE_SOURCE: &str = r#"#import greybel from "greybel:util"
#import term from "greybel:terminal"

step = function(name)
	size = term.size
	text = term.text_size
	term.title(name + ";" + greybel.init + ";" + size.width + "x" + size.height + ";" + text.width + "x" + text.height)
	while greybel.poll_input != "n"
		wait(0.05)
	end while
end function

greybel.init
term.resize(640, 360)
step("initial")
term.maximize
step("maximize")
term.restore
step("restore")
"#;
const COLLAPSE_SOURCE: &str = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
#import term from "greybel:terminal"

step = function(name)
	size = term.size
	text = term.text_size
	term.title(name + ";" + greybel.init + ";" + size.width + "x" + size.height + ";" + text.width + "x" + text.height)
	while greybel.poll_input != "n"
		wait(0.05)
	end while
end function

greybel.init
term.resize(640, 360)
scene.palette(["ff0000", "00ff00", "0000ff", "ffff00"])
picture = scene.Image.create(4, 4, scene.encode([0, 1, 2, 3, 1, 2, 3, 0, 2, 3, 0, 1, 3, 0, 1, 2]))
view = scene.Scene.create(0, 0, 4, 4, 8)
view.add_sprite(picture, 0, 0)
view.show
print("first")
print("second")
print("third")
step("expanded")
picture.frame(scene.encode([1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]))
view.show
step("shown")
term.dock(term.DockSide.Bottom)
step("bottom-collapse")
"#;
const CLEARED_SOURCE: &str = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
#import term from "greybel:terminal"

greybel.init
term.resize(640, 360)
clear_screen
scene.palette(["ff0000", "00ff00", "0000ff", "ffff00"])
picture = scene.Image.create(4, 4, scene.encode([0, 1, 2, 3, 1, 2, 3, 0, 2, 3, 0, 1, 3, 0, 1, 2]))
view = scene.Scene.create(0, 0, 4, 4, 8)
view.add_sprite(picture, 0, 0)
view.show
size = term.size
text = term.text_size
term.title("cleared;" + greybel.init + ";" + size.width + "x" + size.height + ";" + text.width + "x" + text.height)
while greybel.poll_input != "n"
	wait(0.05)
end while
"#;
const PALETTE: [[u8; 4]; 4] = [
    [255, 0, 0, 255],
    [0, 255, 0, 255],
    [0, 0, 255, 255],
    [255, 255, 0, 255],
];
const FRAME: &str = "ABCDBCDACDABDABC";
const CANVAS_SIZE: u32 = 4;
const CANVAS_SCALE: u32 = 8;
const REGION_HEIGHT: u32 = CANVAS_SIZE * CANVAS_SCALE;
const REQUEST_TIME: Duration = Duration::from_secs(120);

#[test]
fn should_show_the_terminal_extension_in_a_player_terminal_window() {
    run_game_capture_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let client = TestClient::connect(TestClientOptions {
            request_timeout: REQUEST_TIME,
            ..TestClientOptions::with_port(port)
        })
        .await
        .expect("the test-support client connects");
        let pid = client
            .run_in_player_terminal(&WindowProgram::build(SOURCE), PROGRAM_NAME)
            .await
            .expect("the program runs in a Terminal window")
            .pid;

        let top = WindowStep::capture(&client, pid, "top").await;

        top.assert_sizes(640, 360, 360 - REGION_HEIGHT);
        top.assert_canvas(0);

        let top_rows = top.measure_text_rows(0, REGION_HEIGHT + 16, 360);

        assert!(top_rows.len() >= 3, "printed rows: {top_rows:?}");

        let bottom = WindowStep::capture(&client, pid, "bottom").await;

        assert_eq!(bottom.text_size, top.text_size, "{}", bottom.title);
        bottom.assert_canvas(360 - REGION_HEIGHT);

        let bottom_rows = bottom.measure_text_rows(0, 0, 360 - REGION_HEIGHT - 16);

        assert_eq!(
            bottom_rows.len(),
            top_rows.len(),
            "printed text moves above the region: {bottom_rows:?}"
        );

        let edit_step = WindowStep::capture(&client, pid, "edited").await;
        let edit_rows = edit_step.measure_text_rows(0, 0, 360 - REGION_HEIGHT - 16);

        assert_eq!(
            edit_rows.len(),
            bottom_rows.len() - 1,
            "remove_lines removes the last line: {edit_rows:?}"
        );

        let replacement = edit_rows.last().expect("a replacement row");

        // The blinking caret can follow the last line, so the row's text is found by its magenta pixels.
        let replacement_top = edit_step.find_top(replacement, |color| {
            color[0] > 200 && color[1] < 80 && color[2] > 200
        });

        assert!(
            replacement_top.is_some(),
            "replace_line(1) makes the second-to-last line the magenta last line: {edit_rows:?}"
        );
        // Capitals and the lowercase ascenders start a pixel apart.
        assert!(
            replacement_top
                .unwrap_or_default()
                .abs_diff(bottom_rows[bottom_rows.len() - 2].top)
                <= 2,
            "the replacement line retains its position: {edit_rows:?}"
        );

        let resize_step = WindowStep::capture(&client, pid, "resized").await;

        resize_step.assert_sizes(720, 400, 400 - REGION_HEIGHT);
        assert_eq!(
            (
                resize_step.image.width - edit_step.image.width,
                resize_step.image.height - edit_step.image.height
            ),
            (80, 40),
            "the window grows with its text area"
        );
        resize_step.assert_canvas(400 - REGION_HEIGHT);

        let destroy_step = WindowStep::capture(&client, pid, "destroyed").await;

        assert_eq!(
            destroy_step.text_size, "720x400",
            "the text area gets its height back: {}",
            destroy_step.title
        );
        assert_ne!(
            destroy_step.read_content_pixel(4, 4),
            PALETTE[0],
            "destroy removes the canvas"
        );

        let destroy_rows = destroy_step.measure_text_rows(0, 0, 400);

        assert!(
            destroy_rows
                .first()
                .is_some_and(|row| row.top < REGION_HEIGHT),
            "the text moves into the region's place: {destroy_rows:?}"
        );

        client
            .close_player_terminal(pid)
            .await
            .expect("the window closes");
        client.shutdown();
    });
}

#[test]
fn should_show_a_scene_in_a_player_terminal_window_cleared_before_its_first_line() {
    run_game_capture_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let client = TestClient::connect(TestClientOptions {
            request_timeout: REQUEST_TIME,
            ..TestClientOptions::with_port(port)
        })
        .await
        .expect("the test-support client connects");
        let pid = client
            .run_in_player_terminal(&WindowProgram::build(CLEARED_SOURCE), PROGRAM_NAME)
            .await
            .expect("the program runs in a Terminal window")
            .pid;

        let cleared = WindowStep::capture(&client, pid, "cleared").await;

        cleared.assert_sizes(640, 360, 360 - REGION_HEIGHT);
        cleared.assert_canvas(0);

        client
            .close_player_terminal(pid)
            .await
            .expect("the window closes");
        client.shutdown();
    });
}

#[test]
fn canvas_region_toggle() {
    run_game_capture_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let client = TestClient::connect(TestClientOptions {
            request_timeout: REQUEST_TIME,
            ..TestClientOptions::with_port(port)
        })
        .await
        .expect("the test-support client connects");
        let pid = client
            .run_in_player_terminal(&WindowProgram::build(COLLAPSE_SOURCE), PROGRAM_NAME)
            .await
            .expect("the program runs in a Terminal window")
            .pid;

        let initial = WindowStep::capture_step(&client, pid, "expanded", "expanded", false).await;

        initial.assert_sizes(640, 360, 360 - REGION_HEIGHT);
        initial.assert_canvas(0);
        initial.assert_bar(REGION_HEIGHT);

        let initial_rows = initial.measure_text_rows(0, REGION_HEIGHT + 16, 360);

        client
            .toggle_player_terminal_canvas(pid)
            .await
            .expect("the region collapses");

        let after_collapse =
            WindowStep::capture_step(&client, pid, "expanded", "collapsed", false).await;

        assert_eq!(
            after_collapse.size, initial.size,
            "{}",
            after_collapse.title
        );
        assert_eq!(
            after_collapse.text_size, initial.text_size,
            "{}",
            after_collapse.title
        );
        after_collapse.assert_bar(0);
        after_collapse.assert_no_canvas(0);

        let after_collapse_rows = after_collapse.measure_text_rows(0, 16, 360);

        assert_eq!(after_collapse_rows.len(), initial_rows.len());
        assert!(
            after_collapse_rows
                .first()
                .zip(initial_rows.first())
                .is_some_and(|(collapse_row, initial_row)| collapse_row.top == initial_row.top),
            "the text moves up by the region height: {after_collapse_rows:?} versus {initial_rows:?}"
        );

        client
            .press_player_terminal_key(pid, "n")
            .await
            .expect("the program shows a frame while collapsed");

        let marker = WindowStep::capture_step(&client, pid, "shown", "show-dot", false).await;

        marker.assert_no_canvas(0);
        assert_eq!(
            marker.read_content_pixel(marker.content.width - 9, 8),
            [255, 0, 0, 255],
            "the collapsed bar has a red show marker"
        );

        client
            .toggle_player_terminal_canvas(pid)
            .await
            .expect("the region expands");

        let after_expand = WindowStep::capture_step(&client, pid, "shown", "restored", false).await;

        after_expand.assert_canvas_color(0, PALETTE[1]);
        after_expand.assert_bar(REGION_HEIGHT);
        assert_ne!(
            after_expand.read_content_pixel(after_expand.content.width - 9, REGION_HEIGHT + 8),
            [255, 0, 0, 255],
            "expansion clears the show marker"
        );
        assert_eq!(
            after_expand.text_size, initial.text_size,
            "{}",
            after_expand.title
        );

        client
            .press_player_terminal_key(pid, "n")
            .await
            .expect("the region docks at the bottom");

        let bottom =
            WindowStep::capture_step(&client, pid, "bottom-collapse", "bottom-expanded", false)
                .await;

        bottom.assert_canvas_color(360 - REGION_HEIGHT, PALETTE[1]);
        bottom.assert_bar(360 - REGION_HEIGHT - 16);
        client
            .toggle_player_terminal_canvas(pid)
            .await
            .expect("the bottom region collapses");

        let bottom_after_collapse =
            WindowStep::capture_step(&client, pid, "bottom-collapse", "bottom-collapsed", false)
                .await;

        bottom_after_collapse.assert_no_canvas(360 - REGION_HEIGHT);
        bottom_after_collapse.assert_bar(360 - 16);
        assert_eq!(bottom_after_collapse.text_size, bottom.text_size);

        client
            .close_player_terminal(pid)
            .await
            .expect("the window closes");
        client.shutdown();
    });
}

#[test]
fn should_report_maximize_and_restore_sizes_in_a_player_terminal_window() {
    run_game_capture_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let client = TestClient::connect(TestClientOptions {
            request_timeout: REQUEST_TIME,
            ..TestClientOptions::with_port(port)
        })
        .await
        .expect("the test-support client connects");
        let pid = client
            .run_in_player_terminal(&WindowProgram::build(MAXIMIZE_SOURCE), PROGRAM_NAME)
            .await
            .expect("the program runs in a Terminal window")
            .pid;

        let initial = WindowStep::capture(&client, pid, "initial").await;

        initial.assert_sizes(640, 360, 360);

        let maximize_step = WindowStep::capture(&client, pid, "maximize").await;

        maximize_step.assert_image_size();
        assert!(
            maximize_step.content.width > 640 && maximize_step.content.height > 360,
            "maximize grows the content area: {}",
            maximize_step.title
        );

        let restore_step = WindowStep::capture(&client, pid, "restore").await;

        restore_step.assert_sizes(640, 360, 360);

        client
            .close_player_terminal(pid)
            .await
            .expect("the window closes");
        client.shutdown();
    });
}

pub(super) struct WindowProgram;

impl WindowProgram {
    pub(super) fn build(source: &str) -> String {
        let mut provider = MemoryProvider::new();

        provider.insert(PROGRAM, source);

        let options = TranspileOptions {
            dialect: Dialect::GreyScript,
            obfuscation: false,
            ..TranspileOptions::default()
        };
        let mut outputs = Transpiler::new(&options)
            .transpile_project(&MemoryProvider::create_uri(PROGRAM), &provider)
            .expect("the program transpiles")
            .into_iter();
        let main = outputs.next().expect("the program's code");
        let imports: Vec<Import> = outputs
            .map(|output| Import {
                path: output.target.slash_label(),
                code: output.code,
                source_map: output.source_map,
            })
            .collect();

        inline_imports(main.code, main.source_map, &imports, None)
            .expect("code without a limit fits")
            .0
    }
}

struct WindowStep {
    title: String,
    available: String,
    size: String,
    text_size: String,
    image: RgbaImage,
    content: ImageArea,
}

impl WindowStep {
    async fn capture(client: &TestClient, pid: i32, name: &str) -> Self {
        Self::capture_step(client, pid, name, name, true).await
    }

    async fn capture_step(
        client: &TestClient,
        pid: i32,
        title_prefix: &str,
        image_name: &str,
        advance: bool,
    ) -> Self {
        let WindowImageReply {
            png,
            title,
            content,
        } = client
            .capture_player_terminal(pid, &format!("{title_prefix};"))
            .await
            .unwrap_or_else(|error| panic!("the {title_prefix} window image: {error}"));

        Self::write_png(image_name, &png.0);
        if advance {
            client
                .press_player_terminal_key(pid, "n")
                .await
                .expect("the key is pressed");
        }

        let mut parts = title.split(';').skip(1).map(str::to_owned);
        let (Some(available), Some(size), Some(text_size)) =
            (parts.next(), parts.next(), parts.next())
        else {
            panic!("the {title_prefix} title has no sizes: {title}");
        };

        Self {
            available,
            size,
            text_size,
            image: decode_png(&png.0),
            content,
            title,
        }
    }

    fn assert_sizes(&self, width: u32, height: u32, text_height: u32) {
        assert_eq!(self.available, "1", "greybel.init: {}", self.title);
        assert_eq!(
            self.size,
            format!("{width}x{height}"),
            "term.size: {}",
            self.title
        );
        assert_eq!(
            (self.content.width, self.content.height),
            (width, height),
            "{}: the content area is term.size",
            self.title
        );
        assert_eq!(
            self.text_size,
            format!("{width}x{text_height}"),
            "term.text_size is the text area minus the region: {}",
            self.title
        );
    }

    fn assert_image_size(&self) {
        assert_eq!(self.available, "1", "greybel.init: {}", self.title);
        assert_eq!(
            self.size,
            format!("{}x{}", self.content.width, self.content.height),
            "term.size matches the maximized content area: {}",
            self.title
        );
        assert_eq!(
            self.text_size, self.size,
            "term.text_size matches term.size without a canvas region: {}",
            self.title
        );
    }

    fn read_content_pixel(&self, x: u32, y: u32) -> [u8; 4] {
        pixel(&self.image, self.content.x + x, self.content.y + y)
    }

    fn assert_canvas(&self, region_top: u32) {
        for (index, digit) in FRAME.bytes().enumerate() {
            let index = u32::try_from(index).expect("a small frame");
            let (column, row) = (index % CANVAS_SIZE, index / CANVAS_SIZE);
            let color = PALETTE[usize::from(digit - b'A')];

            for (x, y) in [(1, 1), (CANVAS_SCALE - 2, CANVAS_SCALE - 2)] {
                let (x, y) = (
                    column * CANVAS_SCALE + x,
                    region_top + row * CANVAS_SCALE + y,
                );

                Self::assert_color(self.read_content_pixel(x, y), color);
            }
        }

        let beside = self.measure_text_rows(REGION_HEIGHT, region_top, region_top + REGION_HEIGHT);

        assert!(
            beside.is_empty(),
            "{}: nothing but the canvas is in the docked region: {beside:?}",
            self.title
        );
    }

    fn assert_canvas_color(&self, region_top: u32, color: [u8; 4]) {
        for (x, y) in [(1, 1), (CANVAS_SCALE - 2, CANVAS_SCALE - 2)] {
            Self::assert_color(self.read_content_pixel(x, region_top + y), color);
        }
    }

    fn assert_color(actual: [u8; 4], target: [u8; 4]) {
        assert!(
            (0..4).all(|channel| actual[channel].abs_diff(target[channel]) <= 1),
            "pixel {actual:?} differs from {target:?}"
        );
    }

    fn assert_no_canvas(&self, region_top: u32) {
        for (index, _) in FRAME.bytes().enumerate() {
            let index = u32::try_from(index).expect("a small frame");
            let (column, row) = (index % CANVAS_SIZE, index / CANVAS_SIZE);
            let color = self.read_content_pixel(
                column * CANVAS_SCALE + 1,
                region_top + row * CANVAS_SCALE + 1,
            );

            assert!(
                PALETTE.iter().all(|target| {
                    (0..3).any(|channel| color[channel].abs_diff(target[channel]) > 1)
                }),
                "a canvas pixel remains visible"
            );
        }
    }

    fn assert_bar(&self, top: u32) {
        let center = self.content.width / 2;
        let rows = self.measure_text_rows(center - 10, top, top + 16);

        assert!(
            !rows.is_empty(),
            "{}: no toggle icon at y={top}",
            self.title
        );
    }

    fn find_top(&self, row: &InkRow, is_match: impl Fn([u8; 4]) -> bool) -> Option<u32> {
        (row.top..row.top + row.height).find(|y| {
            (row.left..=row.right)
                .any(|x| is_match(pixel(&self.image, self.content.x + x, self.content.y + y)))
        })
    }

    fn measure_text_rows(&self, left: u32, top: u32, bottom: u32) -> Vec<InkRow> {
        let width = self.content.width - left;
        let rgba = (top..bottom)
            .flat_map(|y| (left..self.content.width).map(move |x| (x, y)))
            .flat_map(|(x, y)| pixel(&self.image, self.content.x + x, self.content.y + y))
            .collect();

        measure_rows(&RgbaImage {
            width,
            height: bottom - top,
            rgba,
        })
    }

    fn write_png(name: &str, png: &[u8]) {
        let folder: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../..")
            .join("target/game-player-window");

        std::fs::create_dir_all(&folder).expect("the window image folder");
        std::fs::write(folder.join(format!("{name}.png")), png).expect("a window image writes");
    }
}
