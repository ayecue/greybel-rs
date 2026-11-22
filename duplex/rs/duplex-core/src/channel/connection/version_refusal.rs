use std::fmt;

use crate::definition::{CORE, ErrorCode, Version};

/// What a provider's refusal of a client's version says: the provider's version, the version the client requires,
/// and which side has to be updated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionRefusal {
    /// The provider's version: of its protocol, or of duplex's core when the cores don't match.
    pub provider: Version,
    /// The client's version, whose major version the provider has to accept.
    pub client: Version,
    /// The major versions the provider accepts, its own and those it migrates.
    pub provider_majors: Vec<u16>,
    /// Whether the versions are the protocol's or duplex core's.
    pub subject: VersionSubject,
    /// Which side is older.
    pub conflict: VersionConflict,
}

/// The version a refusal is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionSubject {
    /// The protocol of the channel.
    Protocol,
    /// duplex's core, which every protocol's frames use.
    Core,
}

/// How the provider's version differs from the client's requirement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionConflict {
    /// The provider is older than the client requires.
    OlderProvider,
    /// The provider is newer than the client requires, or no longer supports the client's version.
    NewerProvider,
    /// The provider accepts the client's version, but their definitions of it differ, as for unreleased builds.
    DefinitionDifference,
}

impl VersionRefusal {
    /// The refusal of a `Refuse` frame with `reason`, which a provider at protocol `provider` and core
    /// `provider_core` sent to a client at protocol `client`; none for reasons that aren't about versions.
    pub(crate) fn of(
        reason: ErrorCode,
        provider_core: Version,
        provider: Version,
        provider_majors: &[u16],
        client: Version,
    ) -> Option<Self> {
        if !matches!(
            reason,
            ErrorCode::VersionMismatch | ErrorCode::UnsupportedVersion
        ) {
            return None;
        }

        let (subject, provider, client) = if provider_core.major == CORE.major {
            (VersionSubject::Protocol, provider, client)
        } else {
            (VersionSubject::Core, provider_core, CORE)
        };
        let is_accepted = provider.major == client.major
            || (subject == VersionSubject::Protocol && provider_majors.contains(&client.major));
        let conflict = if reason == ErrorCode::UnsupportedVersion {
            VersionConflict::NewerProvider
        } else if is_accepted {
            VersionConflict::DefinitionDifference
        } else if provider.major < client.major {
            VersionConflict::OlderProvider
        } else {
            VersionConflict::NewerProvider
        };

        Some(Self {
            provider,
            client,
            provider_majors: provider_majors.to_vec(),
            subject,
            conflict,
        })
    }

    /// Whether the provider has to be updated, rather than the client.
    #[must_use]
    pub fn is_provider_update(&self) -> bool {
        self.conflict == VersionConflict::OlderProvider
    }
}

impl fmt::Display for VersionRefusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            provider, client, ..
        } = self;
        let core = match self.subject {
            VersionSubject::Protocol => "",
            VersionSubject::Core => "'s duplex core",
        };

        let requirement = if provider.major == client.major {
            format!("{}.{}", client.major, client.minor)
        } else {
            format!("{}.x", client.major)
        };

        match self.conflict {
            VersionConflict::OlderProvider | VersionConflict::NewerProvider => write!(
                formatter,
                "The provider{core} is at version {}.{} which does not satisfy the client requirement of \
                 {requirement}. Please update the {}.",
                provider.major,
                provider.minor,
                if self.is_provider_update() {
                    "provider"
                } else {
                    "client"
                }
            ),
            VersionConflict::DefinitionDifference if provider == client => write!(
                formatter,
                "The provider{core} and the client are both at version {}.{} but their definitions differ; rebuild \
                 one of them.",
                provider.major, provider.minor
            ),
            VersionConflict::DefinitionDifference => write!(
                formatter,
                "The provider{core} at version {}.{} accepts the client's version {}.{} but their definitions of it \
                 differ; rebuild one of them.",
                provider.major, provider.minor, client.major, client.minor
            ),
        }
    }
}
