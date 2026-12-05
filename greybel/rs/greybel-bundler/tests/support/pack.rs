use greybel_bundler::{PackBundle, PackEntry, PackError, PackSelection};
use greybel_documents::Uri;
use greybel_documents_memory_provider::MemoryProvider;
use greybel_terminal_extension::{Command, CommandLine, Point};
use greybel_test_support::future::poll_ready_output;

/// A project at `/project` with PNG images and a palette for `build.pack`.
pub struct PackProject {
    pub provider: MemoryProvider,
}

impl PackProject {
    pub const NO_PIVOT: Point = Point { x: 0.0, y: 0.0 };
    pub const PALETTE: &str = "ff0000 00ff00\n0000ff 00000000 ffffff80";

    pub fn new() -> Self {
        let mut provider = MemoryProvider::new();

        provider.insert("/project/art/palette.txt", Self::PALETTE);

        Self { provider }
    }

    /// RGBA pixels, row by row.
    pub fn add_image(&mut self, path: &str, width: u32, height: u32, pixels: &[[u8; 4]]) {
        self.add_offset_image(path, width, height, pixels, None);
    }

    /// RGBA pixels, row by row, with a `grAb` chunk of `offset` (x, y) before them.
    pub fn add_offset_image(
        &mut self,
        path: &str,
        width: u32,
        height: u32,
        pixels: &[[u8; 4]],
        offset: Option<[i32; 2]>,
    ) {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, width, height);

        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);

        let mut writer = encoder.write_header().expect("a PNG header");

        if let Some([x, y]) = offset {
            writer
                .write_chunk(
                    png::chunk::ChunkType(*b"grAb"),
                    &[x.to_be_bytes(), y.to_be_bytes()].concat(),
                )
                .expect("the grAb chunk");
        }

        writer
            .write_image_data(&pixels.concat())
            .expect("the PNG pixels");
        writer.finish().expect("a PNG");
        self.provider
            .insert_bytes(&format!("/project/{path}"), bytes);
    }

    pub fn create_entry(level: u8) -> PackEntry {
        PackEntry {
            files: vec!["art/*.png".to_owned()],
            palette: "art/palette.txt".to_owned(),
            output: "art.pak".to_owned(),
            module: "src/art.src".to_owned(),
            first_image: 100,
            level,
        }
    }

    pub fn pack(&self, entry: PackEntry) -> Result<PackBundle, PackError> {
        self.pack_entries(vec![entry])
    }

    pub fn pack_entries(&self, entries: Vec<PackEntry>) -> Result<PackBundle, PackError> {
        let selection = PackSelection { entries };

        poll_ready_output(selection.collect(&Uri::memory("/project"), &self.provider, &[]))
    }

    /// The commands of every line of every upload file.
    pub fn read_commands(bundle: &PackBundle) -> Vec<Command> {
        bundle
            .parts
            .iter()
            .flat_map(|part| part.content.split('\n'))
            .flat_map(|line| CommandLine::read_commands(line).expect("a command line"))
            .map(|command| command.expect("a valid command"))
            .collect()
    }
}
