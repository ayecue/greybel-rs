use std::path::PathBuf;

use greybel_scene_render::SceneRender;
use greybel_terminal_extension::{Area, CommandLine, Rgba, SceneLayer, SceneRectangle};

/// The scene a program's printed command lines make, drawn by the simulator's renderer, compared with the scene in a
/// game screenshot pixel by pixel.
pub struct SceneParity {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<Rgba>,
    /// Position in UI pixels and UI pixels per scene pixel.
    pub area: SceneRectangle,
    pub scale: f64,
}

/// Scene pixels whose game color differs from the simulator's by more than the tolerance in a channel.
pub struct SceneDifference {
    pub count: usize,
    pub outside_count: usize,
    pub total: usize,
    pub largest: u8,
}

impl SceneParity {
    /// Channel difference within which a game pixel matches.
    pub const TOLERANCE: u8 = 24;

    /// The last marker frame of the command lines in `lines`; their failures are ignored, as the terminal does.
    pub fn replay(lines: &[String]) -> Self {
        let mut layer = SceneLayer::default();

        for line in lines.iter().flat_map(|text| text.lines()) {
            for command in CommandLine::read_commands(line)
                .into_iter()
                .flatten()
                .flatten()
            {
                let _ = layer.apply(&command);
            }
        }

        let frame = layer
            .region_frame()
            .scene
            .expect("the program showed a scene");

        Self {
            width: frame.area.width,
            height: frame.area.height,
            pixels: SceneRender::render(&frame),
            area: frame.area,
            scale: f64::from(frame.scale),
        }
    }

    /// Compares the center of each scene pixel in `game` (RGBA rows of `game_width` pixels) with the simulator's
    /// pixel; `text_area` (scene pixels) is counted apart, for texts whose edges both draw anti-aliased.
    pub fn compare(&self, game: &[u8], game_width: u32, text_area: Area) -> SceneDifference {
        let mut difference = SceneDifference {
            count: 0,
            outside_count: 0,
            total: self.pixels.len(),
            largest: 0,
        };

        for y in 0..self.height {
            for x in 0..self.width {
                let simulator = self.pixels[(y * self.width + x) as usize];
                let game = self.read_game(game, game_width, x, y);
                let largest = [
                    simulator.r.abs_diff(game[0]),
                    simulator.g.abs_diff(game[1]),
                    simulator.b.abs_diff(game[2]),
                ]
                .into_iter()
                .max()
                .unwrap_or(0);

                if largest > Self::TOLERANCE {
                    difference.count += 1;

                    if !Self::contains(text_area, x, y) {
                        difference.outside_count += 1;
                        difference.largest = difference.largest.max(largest);
                    }
                }
            }
        }

        difference
    }

    /// Writes the simulator's scene and the game's scene area, both one pixel per scene pixel, and a map of the
    /// differing pixels into `target/scene-parity/<name>`, and returns the folder.
    pub fn save(&self, name: &str, game: &[u8], game_width: u32) -> PathBuf {
        let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../..")
            .join("target/scene-parity")
            .join(name);
        let mut simulator = Vec::with_capacity(self.pixels.len() * 4);
        let mut game_pixels = Vec::with_capacity(self.pixels.len() * 4);
        let mut map = Vec::with_capacity(self.pixels.len() * 4);

        std::fs::create_dir_all(&folder).expect("the scene parity folder");

        for y in 0..self.height {
            for x in 0..self.width {
                let color = self.pixels[(y * self.width + x) as usize];
                let game = self.read_game(game, game_width, x, y);
                let is_different = [
                    color.r.abs_diff(game[0]),
                    color.g.abs_diff(game[1]),
                    color.b.abs_diff(game[2]),
                ]
                .into_iter()
                .any(|channel| channel > Self::TOLERANCE);

                simulator.extend_from_slice(&[color.r, color.g, color.b, 255]);
                game_pixels.extend_from_slice(&[game[0], game[1], game[2], 255]);

                let marker = if is_different {
                    [255, 0, 255, 255]
                } else {
                    [game[0] / 3, game[1] / 3, game[2] / 3, 255]
                };

                map.extend_from_slice(&marker);
            }
        }

        for (file, pixels) in [
            ("simulator.png", &simulator),
            ("game.png", &game_pixels),
            ("difference.png", &map),
        ] {
            self.write_png(&folder.join(file), pixels);
        }

        folder
    }

    /// The game pixel under the center of scene pixel `x`, `y`.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a scene pixel's center is inside the screenshot"
    )]
    fn read_game(&self, game: &[u8], game_width: u32, x: u32, y: u32) -> [u8; 4] {
        let center = |position: f64, pixel: u32| {
            (position + (f64::from(pixel) + 0.5) * self.scale).floor() as u32
        };
        let game_x = center(self.area.x, x);
        let game_y = center(self.area.y, y);
        let index = ((game_y * game_width + game_x) * 4) as usize;

        [
            game[index],
            game[index + 1],
            game[index + 2],
            game[index + 3],
        ]
    }

    fn contains(area: Area, x: u32, y: u32) -> bool {
        let (x, y) = (i64::from(x), i64::from(y));

        x >= i64::from(area.x)
            && y >= i64::from(area.y)
            && x < i64::from(area.x) + i64::from(area.width)
            && y < i64::from(area.y) + i64::from(area.height)
    }

    fn write_png(&self, path: &std::path::Path, rgba: &[u8]) {
        let file = std::fs::File::create(path).expect("a scene parity PNG opens");
        let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), self.width, self.height);

        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .and_then(|mut writer| writer.write_image_data(rgba))
            .expect("a scene parity PNG writes");
    }
}
