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
// Each step shows its sizes in the window's title and waits for the key `n`.
const SOURCE: &str = r#"#import greybel from "greybel:util"
#import gfx from "greybel:canvas"
#import term from "greybel:terminal"

step = function(name)
	size = term.size
	text = term.text_size
	term.title(name + ";" + greybel.is_available + ";" + size.width + "x" + size.height + ";" + text.width + "x" + text.height)
	while greybel.poll_input != "n"
		wait(0.05)
	end while
end function

greybel.is_available
term.resize(640, 360)
gfx.palette(["ff0000", "00ff00", "0000ff", "ffff00"])
gfx.canvas(1, 0, 0, 4, 4, 8)
gfx.frame(1, gfx.encode([0, 1, 2, 3, 1, 2, 3, 0, 2, 3, 0, 1, 3, 0, 1, 2]))
gfx.present(1)
print("first")
print("second")
print("third")
step("top")
term.dock("bottom")
step("bottom")
term.replace_line(1, "<color=#ff00ff>SECOND</color>")
term.remove_lines(1)
step("edited")
term.resize(720, 400)
step("resized")
term.dock("top")
gfx.destroy(1)
step("destroyed")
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
            .run_in_player_terminal(&WindowProgram::build(), PROGRAM_NAME)
            .await
            .expect("the program runs in a Terminal window")
            .pid;

        let top = WindowStep::capture(&client, pid, "top").await;

        top.assert_sizes(640, 360, 360 - REGION_HEIGHT);
        top.assert_canvas(0);

        let top_rows = top.measure_text_rows(0, REGION_HEIGHT, 360);

        assert!(top_rows.len() >= 3, "printed rows: {top_rows:?}");

        let bottom = WindowStep::capture(&client, pid, "bottom").await;

        assert_eq!(bottom.text_size, top.text_size, "{}", bottom.title);
        bottom.assert_canvas(360 - REGION_HEIGHT);

        let bottom_rows = bottom.measure_text_rows(0, 0, 360 - REGION_HEIGHT);

        assert_eq!(
            bottom_rows.len(),
            top_rows.len(),
            "printed text moves above the region: {bottom_rows:?}"
        );

        let edited = WindowStep::capture(&client, pid, "edited").await;
        let edited_rows = edited.measure_text_rows(0, 0, 360 - REGION_HEIGHT);

        assert_eq!(
            edited_rows.len(),
            bottom_rows.len() - 1,
            "remove_lines removes the last line: {edited_rows:?}"
        );

        let replaced = edited_rows.last().expect("a replaced row");

        assert!(
            replaced.color[0] > 200 && replaced.color[1] < 80 && replaced.color[2] > 200,
            "replace_line(1) makes the second-to-last line the magenta last line: {edited_rows:?}"
        );
        // Capitals and the lowercase ascenders start a pixel apart.
        assert!(
            replaced
                .top
                .abs_diff(bottom_rows[bottom_rows.len() - 2].top)
                <= 2,
            "the replaced line keeps its place: {edited_rows:?}"
        );

        let resized = WindowStep::capture(&client, pid, "resized").await;

        resized.assert_sizes(720, 400, 400 - REGION_HEIGHT);
        assert_eq!(
            (
                resized.image.width - edited.image.width,
                resized.image.height - edited.image.height
            ),
            (80, 40),
            "the window grows with its text area"
        );
        resized.assert_canvas(400 - REGION_HEIGHT);

        let destroyed = WindowStep::capture(&client, pid, "destroyed").await;

        assert_eq!(
            destroyed.text_size, "720x400",
            "the text area gets its height back: {}",
            destroyed.title
        );
        assert_ne!(
            destroyed.read_content_pixel(4, 4),
            PALETTE[0],
            "gfx.destroy removes the canvas"
        );

        let destroyed_rows = destroyed.measure_text_rows(0, 0, 400);

        assert!(
            destroyed_rows
                .first()
                .is_some_and(|row| row.top < REGION_HEIGHT),
            "the text moves into the region's place: {destroyed_rows:?}"
        );

        client
            .close_player_terminal(pid)
            .await
            .expect("the window closes");
        client.shutdown();
    });
}

struct WindowProgram;

impl WindowProgram {
    /// The program with its `greybel:` modules inlined, as the runtime builds it for the game.
    fn build() -> String {
        let mut provider = MemoryProvider::new();

        provider.insert(PROGRAM, SOURCE);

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

/// One capture of the window: `title` is `name;available;size;text size` from the program.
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
        let WindowImageReply {
            png,
            title,
            content,
        } = client
            .capture_player_terminal(pid, &format!("{name};"))
            .await
            .unwrap_or_else(|error| panic!("the {name} window image: {error}"));

        Self::write_png(name, &png.0);
        client
            .press_player_terminal_key(pid, "n")
            .await
            .expect("the key is pressed");

        let mut parts = title.split(';').skip(1).map(str::to_owned);
        let (Some(available), Some(size), Some(text_size)) =
            (parts.next(), parts.next(), parts.next())
        else {
            panic!("the {name} title has no sizes: {title}");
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

    /// The program's `term.size` and `term.text_size` and the content area in the image.
    fn assert_sizes(&self, width: u32, height: u32, text_height: u32) {
        assert_eq!(self.available, "1", "greybel.is_available: {}", self.title);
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

    fn read_content_pixel(&self, x: u32, y: u32) -> [u8; 4] {
        pixel(&self.image, self.content.x + x, self.content.y + y)
    }

    /// Every canvas pixel is `CANVAS_SCALE` pixels from the region's top left, `region_top` pixels below the content
    /// area's top.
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

                assert_eq!(
                    self.read_content_pixel(x, y),
                    color,
                    "{}: canvas pixel {column},{row} at {x},{y}",
                    self.title
                );
            }
        }

        let beside = self.measure_text_rows(REGION_HEIGHT, region_top, region_top + REGION_HEIGHT);

        assert!(
            beside.is_empty(),
            "{}: nothing but the canvas is in the docked region: {beside:?}",
            self.title
        );
    }

    /// The ink rows of the content area from column `left` and between rows `top` and `bottom`, left of the scroll
    /// bar.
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
