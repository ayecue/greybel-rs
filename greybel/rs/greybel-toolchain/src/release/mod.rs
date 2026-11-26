use std::cmp::Ordering;
use std::fs::File;
use std::io;
use std::path::Path;

mod types;

use greyhack_setup::{Downloader, SetupError, SetupResult};
use typecast_core::{Codec, ValidatedDecode};
use typecast_json::{Json, JsonReader};
use typedef_core::Validation;
pub use types::{ReleaseAsset, ReleaseManifest};

/// Where releases of `greybel` are published: `<url>/latest.json` describes the newest one, `<url>/<version>/` has
/// its archives and `release.json`, which describes it the same way.
#[derive(Debug, Clone)]
pub struct ReleaseFeed {
    url: String,
}

/// Compares `major.minor.patch` versions; a version with a `-` suffix comes before the same version without.
pub struct ReleaseVersion;

/// Reads the `greybel` program from a release archive, a `.tar.gz` or `.zip`.
pub struct ReleaseArchive;

impl ReleaseFeed {
    /// The Rust target this build is for, such as `aarch64-apple-darwin`, which names its archive in a release.
    pub const TARGET: &'static str = env!("GREYBEL_TARGET");
    const URL: &'static str = "https://greybel-assets.fra1.digitaloceanspaces.com/releases/greybel";
    /// The environment variable naming another feed, for tests and mirrors.
    pub const URL_VARIABLE: &'static str = "GREYBEL_UPDATE_URL";

    /// `GREYBEL_UPDATE_URL`, else the release folder on DigitalOcean Spaces.
    #[must_use]
    pub fn new() -> Self {
        let url = std::env::var(Self::URL_VARIABLE)
            .ok()
            .filter(|url| !url.is_empty())
            .unwrap_or_else(|| Self::URL.to_owned());

        Self::at(&url)
    }

    /// The feed at `url`.
    #[must_use]
    pub fn at(url: &str) -> Self {
        Self {
            url: url.trim_end_matches('/').to_owned(),
        }
    }

    /// The newest release.
    ///
    /// # Errors
    ///
    /// Returns download failures and a response that isn't a release description.
    pub fn latest(&self, downloader: &Downloader) -> SetupResult<ReleaseManifest> {
        Self::manifest(downloader, &format!("{}/latest.json", self.url))
    }

    /// The release of `version`: its `release.json`, else `latest.json` when that is `version`, as for releases
    /// published before versions had a `release.json`.
    ///
    /// # Errors
    ///
    /// Returns download failures, a response that isn't a release description, and a version the feed doesn't have.
    pub fn release(&self, downloader: &Downloader, version: &str) -> SetupResult<ReleaseManifest> {
        let url = format!("{}/{version}/release.json", self.url);

        match Self::manifest(downloader, &url) {
            Err(SetupError::DownloadStatus {
                status: 403 | 404, ..
            }) => {
                let latest = self.latest(downloader)?;

                if latest.version == version {
                    Ok(latest)
                } else {
                    Err(SetupError::DownloadStatus { url, status: 404 })
                }
            }
            result => result,
        }
    }

    fn manifest(downloader: &Downloader, url: &str) -> SetupResult<ReleaseManifest> {
        let text = downloader.read_text(url)?;

        ReleaseManifest::read(&text).map_err(|error| SetupError::Download {
            url: url.to_owned(),
            message: format!("it isn't a release description: {error}"),
        })
    }
}

impl Default for ReleaseFeed {
    fn default() -> Self {
        Self::new()
    }
}

impl ReleaseManifest {
    /// The manifest of `text`, checked against the schema's requirements.
    ///
    /// # Errors
    ///
    /// Returns the path, line and column of the first value that isn't part of a release description.
    pub fn read(text: &str) -> Result<Self, typecast_json::Error> {
        let mut reader = JsonReader::new(text.as_bytes()).with_validation(true);
        let manifest = Self::decode_with_validation(&mut reader, &Validation::Any)?;

        reader.verify_end()?;

        Ok(manifest)
    }

    /// The manifest as the release feed's JSON.
    #[must_use]
    pub fn to_json(&self) -> String {
        String::from_utf8(Json::to_bytes(self).expect("a release manifest encodes"))
            .expect("JSON is UTF-8")
    }

    #[must_use]
    pub fn is_newer_than(&self, version: &str) -> bool {
        ReleaseVersion::compare(&self.version, version) == Ordering::Greater
    }

    /// The archive for [`ReleaseFeed::TARGET`].
    #[must_use]
    pub fn asset(&self) -> Option<&ReleaseAsset> {
        self.assets.get(ReleaseFeed::TARGET)
    }
}

impl ReleaseAsset {
    /// The archive's file name, the end of its URL.
    #[must_use]
    pub fn file_name(&self) -> &str {
        self.url.rsplit('/').next().unwrap_or("greybel-archive")
    }
}

impl ReleaseVersion {
    #[must_use]
    pub fn compare(left: &str, right: &str) -> Ordering {
        let parse = |version: &str| {
            let (numbers, suffix) = version.trim_start_matches('v').split_once('-').map_or(
                (version.trim_start_matches('v'), None),
                |(numbers, suffix)| (numbers, Some(suffix.to_owned())),
            );
            let numbers: Vec<u64> = numbers
                .split('.')
                .map(|number| number.parse().unwrap_or(0))
                .collect();

            (numbers, suffix)
        };
        let (left_numbers, left_suffix) = parse(left);
        let (right_numbers, right_suffix) = parse(right);

        left_numbers
            .cmp(&right_numbers)
            .then_with(|| match (left_suffix, right_suffix) {
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (left, right) => left.cmp(&right),
            })
    }
}

impl ReleaseArchive {
    /// File name of the program in archives, with the platform's executable suffix.
    pub const PROGRAM: &'static str = if cfg!(windows) {
        "greybel.exe"
    } else {
        "greybel"
    };
    /// The programs of a toolchain, without the platform's executable suffix: the CLI and what the daemon starts for
    /// it and for editors.
    pub const PROGRAMS: [&'static str; 6] = [
        "greybel",
        "greybel-daemon",
        "greybel-runtime",
        "greybel-builder",
        "greyhack-world-server",
        "greybel-lsp",
    ];

    /// Extracts the programs in [`Self::PROGRAMS`] from `archive` into `folder` and marks them executable.
    /// The archive is ZIP when its extension is `zip`, otherwise tar.gz.
    ///
    /// # Errors
    ///
    /// Returns read and write failures, and an archive without [`Self::PROGRAM`].
    pub fn extract_programs(archive: &Path, folder: &Path) -> io::Result<()> {
        std::fs::create_dir_all(folder)?;

        let write = |name: &std::ffi::OsStr, entry: &mut dyn io::Read| -> io::Result<()> {
            if Self::is_program(name) {
                let program = folder.join(name);

                io::copy(entry, &mut File::create(&program)?)?;
                Self::make_executable(&program)?;
            }

            Ok(())
        };

        if archive
            .extension()
            .is_some_and(|extension| extension == "zip")
        {
            let mut zip = zip::ZipArchive::new(File::open(archive)?).map_err(io::Error::other)?;

            for index in 0..zip.len() {
                let mut entry = zip.by_index(index).map_err(io::Error::other)?;

                if let Some(name) = entry
                    .enclosed_name()
                    .and_then(|path| path.file_name().map(ToOwned::to_owned))
                {
                    write(&name, &mut entry)?;
                }
            }
        } else {
            let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(File::open(archive)?));

            for entry in tar.entries()? {
                let mut entry = entry?;
                let name = entry.path()?.file_name().map(ToOwned::to_owned);

                if let Some(name) = name {
                    write(&name, &mut entry)?;
                }
            }
        }

        if folder.join(Self::PROGRAM).is_file() {
            Ok(())
        } else {
            Err(Self::absent_program_error())
        }
    }

    /// Whether `name` is the file name of one of [`Self::PROGRAMS`].
    fn is_program(name: &std::ffi::OsStr) -> bool {
        Self::PROGRAMS.iter().any(|program| {
            name.to_str() == Some(&format!("{program}{}", std::env::consts::EXE_SUFFIX))
        })
    }

    fn absent_program_error() -> io::Error {
        io::Error::new(
            io::ErrorKind::NotFound,
            format!("the archive has no {}", Self::PROGRAM),
        )
    }

    #[cfg(unix)]
    fn make_executable(program: &Path) -> io::Result<()> {
        use std::os::unix::fs::PermissionsExt;

        std::fs::set_permissions(program, std::fs::Permissions::from_mode(0o755))
    }

    #[cfg(not(unix))]
    #[expect(clippy::unnecessary_wraps, reason = "matches the Unix version")]
    fn make_executable(_program: &Path) -> io::Result<()> {
        Ok(())
    }
}
