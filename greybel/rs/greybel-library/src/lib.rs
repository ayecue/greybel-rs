use vscode_uri::Uri;

/// GreyScript modules embedded in Greybel; `#import gfx from "greybel:canvas"` reads them like project files.
pub struct Library;

struct Module {
    name: &'static str,
    source: &'static str,
    availability: Availability,
    /// Only the other modules use it, such as the termbase codec behind `greybel:canvas`; references and symbol
    /// searches omit it.
    is_internal: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Availability {
    Everywhere,
    /// Only Greybel's simulator provides what the module uses; builds and runs in Grey Hack refuse it.
    Simulator,
}

impl Library {
    const MODULES: &[Module] = &[
        Module {
            name: "codec",
            source: include_str!("../modules/codec.src"),
            availability: Availability::Everywhere,
            is_internal: true,
        },
        Module {
            name: "util",
            source: include_str!("../modules/util.src"),
            availability: Availability::Everywhere,
            is_internal: false,
        },
        Module {
            name: "canvas",
            source: include_str!("../modules/canvas.src"),
            availability: Availability::Everywhere,
            is_internal: false,
        },
        Module {
            name: "terminal",
            source: include_str!("../modules/terminal.src"),
            availability: Availability::Everywhere,
            is_internal: false,
        },
        Module {
            name: "admin",
            source: include_str!("../modules/admin.src"),
            availability: Availability::Simulator,
            is_internal: false,
        },
    ];
    pub const SCHEME: &str = "greybel";

    /// The module an import target such as `greybel:canvas` names; other targets are files.
    #[must_use]
    pub fn resolve(target: &str) -> Option<Uri> {
        let name = target.strip_prefix(Self::SCHEME)?.strip_prefix(':')?;

        Self::find(name).and_then(|_| Uri::parse(target).ok())
    }

    #[must_use]
    pub fn read(uri: &Uri) -> Option<&'static str> {
        (uri.scheme() == Self::SCHEME)
            .then(|| Self::find(uri.path()))
            .flatten()
    }

    #[must_use]
    pub fn is_module(uri: &Uri) -> bool {
        uri.scheme() == Self::SCHEME
    }

    /// Whether the module exists only in Greybel's simulator, such as `greybel:admin`, so a build for Grey Hack or a
    /// run in the game can't include it.
    #[must_use]
    pub fn is_simulator_only(uri: &Uri) -> bool {
        Self::is_module(uri)
            && Self::MODULES.iter().any(|module| {
                module.name == uri.path() && module.availability == Availability::Simulator
            })
    }

    pub fn names() -> impl Iterator<Item = &'static str> {
        Self::MODULES.iter().map(|module| module.name)
    }

    /// The modules programs import themselves, without internal ones such as `codec`.
    pub fn public_names() -> impl Iterator<Item = &'static str> {
        Self::MODULES
            .iter()
            .filter(|module| !module.is_internal)
            .map(|module| module.name)
    }

    fn find(name: &str) -> Option<&'static str> {
        Self::MODULES
            .iter()
            .find(|module| module.name == name)
            .map(|module| module.source)
    }
}
