use std::process::Command;

/// The resolved dependency tree of a package of the apps workspace, read with `cargo tree`, as the package alone
/// builds it.
pub struct DependencyTree {
    /// Each crate's name and enabled features.
    entries: Vec<(String, Vec<String>)>,
}

impl DependencyTree {
    /// Crates that run programs, build them or simulate the world; the daemon's programs contain them, not `greybel`.
    pub const PROGRAM_CRATES: &[&str] = &[
        "greybel-interpreter",
        "greyscript-intrinsics",
        "greybel-ms-intrinsics",
        "greyhack-world",
        "greyhack-world-operations",
        "turso",
    ];

    /// Crates whose protocol `greybel` speaks with the daemon and the programs it starts, with the features it may
    /// use: the protocol, and for the daemon's crate starting the daemon process.
    pub const PROTOCOL_CRATES: &[(&str, &[&str])] = &[
        ("greybel-daemon-server", &["protocol", "launch"]),
        ("greybel-runtime", &["protocol"]),
        ("greybel-builder", &["protocol"]),
        ("greyhack-world-host", &["protocol"]),
    ];

    /// The normal (not development or build) dependencies of `package`.
    pub fn of(package: &str) -> Self {
        let output = Command::new(env!("CARGO"))
            .args(["tree", "--quiet", "--package", package, "--edges", "normal"])
            .args(["--prefix", "none", "--format", "{p}|{f}"])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output()
            .expect("cargo tree runs");

        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );

        let entries = String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| {
                let (package, features) = line.split_once('|')?;
                let name = package.split(' ').next()?.to_owned();
                let features = features
                    .split(" (*)")
                    .next()
                    .unwrap_or_default()
                    .split(',')
                    .filter(|feature| !feature.is_empty())
                    .map(str::to_owned)
                    .collect();

                Some((name, features))
            })
            .collect();

        Self { entries }
    }

    /// Whether the tree has crate `name`.
    pub fn has(&self, name: &str) -> bool {
        self.entries.iter().any(|(entry, _)| entry == name)
    }

    /// The features the tree enables of crate `name`.
    pub fn features_of(&self, name: &str) -> Vec<&str> {
        self.entries
            .iter()
            .filter(|(entry, _)| entry == name)
            .flat_map(|(_, features)| features.iter().map(String::as_str))
            .collect()
    }
}
