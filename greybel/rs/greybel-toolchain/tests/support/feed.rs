//! A release feed on a local HTTP server, with an archive for this build's target per version.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;

use greybel_toolchain::{
    ReleaseArchive, ReleaseAsset, ReleaseFeed, ReleaseManifest, ToolchainStore,
};
use sha2::{Digest, Sha256};

/// Serves `latest.json`, and for each release `<version>/release.json` and its archive, until the test ends.
pub struct FeedServer {
    pub url: String,
}

/// A release the feed serves.
pub struct FeedRelease<'a> {
    pub version: &'a str,
    /// Contents of the archive's `greybel` program.
    pub program: &'a str,
    /// Serves `<version>/release.json`; without it, only `latest.json` can describe the release.
    pub has_manifest: bool,
    /// SHA-256 written into the manifest instead of the archive's.
    pub sha256: Option<&'a str>,
}

impl FeedRelease<'static> {
    pub const NEW: Self = Self {
        version: "0.4.1",
        program: "greybel 0.4.1",
        has_manifest: true,
        sha256: None,
    };
    pub const OLD: Self = Self {
        version: "0.3.0",
        program: "greybel 0.3.0",
        has_manifest: true,
        sha256: None,
    };
}

impl FeedServer {
    /// A feed of `releases`, the last of which is the newest.
    pub fn start(releases: &[FeedRelease<'_>]) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let url = format!("http://{}", listener.local_addr().expect("its address"));
        let mut files: HashMap<String, Vec<u8>> = HashMap::new();

        for release in releases {
            let archive = Self::archive(release.program);
            let name = format!("greybel-{}-{}.tar.gz", release.version, ReleaseFeed::TARGET);
            let sha256 = release
                .sha256
                .map_or_else(|| Self::sha256(&archive), str::to_owned);
            let manifest = ReleaseManifest {
                version: release.version.to_owned(),
                tag: format!("greybel/v{}", release.version),
                assets: BTreeMap::from([(
                    ReleaseFeed::TARGET.to_owned(),
                    ReleaseAsset {
                        url: format!("{url}/{}/{name}", release.version),
                        sha256,
                        size: u32::try_from(archive.len()).expect("a small archive"),
                    },
                )]),
                daemons: BTreeMap::new(),
            }
            .to_json()
            .into_bytes();

            if release.has_manifest {
                files.insert(
                    format!("/{}/release.json", release.version),
                    manifest.clone(),
                );
            }

            files.insert("/latest.json".to_owned(), manifest);
            files.insert(format!("/{}/{name}", release.version), archive);
        }

        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else {
                    continue;
                };
                let mut request = String::new();
                let _ = BufReader::new(&stream).read_line(&mut request);
                let path = request.split_whitespace().nth(1).unwrap_or_default();
                let (status, body) = files.get(path).map_or(("404 Not Found", &[][..]), |body| {
                    ("200 OK", body.as_slice())
                });
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(body);
            }
        });

        Self { url }
    }

    /// A store in a new temporary folder named after `name` that installs from this feed.
    pub fn store(&self, name: &str) -> ToolchainStore {
        let folder =
            std::env::temp_dir().join(format!("greybel-toolchain-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);

        ToolchainStore::new(folder, ReleaseFeed::at(&self.url), "greybel-toolchain-test")
    }

    /// The installed program of `version` in `store`.
    pub fn program_path(store: &ToolchainStore, version: &str) -> PathBuf {
        store.folder().join(version).join(ReleaseArchive::PROGRAM)
    }

    fn archive(program: &str) -> Vec<u8> {
        let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(
            Vec::new(),
            flate2::Compression::fast(),
        ));
        let mut header = tar::Header::new_gnu();
        let path = format!("greybel/{}", ReleaseArchive::PROGRAM);

        header.set_size(program.len() as u64);
        header.set_mode(0o755);
        header.set_cksum();
        builder
            .append_data(&mut header, path, program.as_bytes())
            .expect("adds the program");

        builder
            .into_inner()
            .and_then(flate2::write::GzEncoder::finish)
            .expect("writes the archive")
    }

    fn sha256(bytes: &[u8]) -> String {
        Sha256::digest(bytes)
            .iter()
            .fold(String::new(), |mut text, byte| {
                let _ = write!(text, "{byte:02x}");

                text
            })
    }
}
