use greybel_documents::{PathResolution, Uri};
use greybel_project::{Project, SourceSettings};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::settings::LanguageServerSettings;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::server) struct ProjectSettings {
    pub(in crate::server) folder: Uri,
    pub(in crate::server) settings: LanguageServerSettings,
    resolution: PathResolution,
}

impl ProjectSettings {
    fn new(location: &Uri, source: SourceSettings) -> Self {
        let folder = location.dirname().unwrap_or_else(|_| location.clone());
        let settings = LanguageServerSettings {
            source,
            ..LanguageServerSettings::default()
        };
        let resolution = settings.create_resolution(std::slice::from_ref(&folder));

        Self {
            folder,
            settings,
            resolution,
        }
    }
}

#[derive(Debug, Default)]
pub(in crate::server) struct ProjectTable {
    entries: FxHashMap<Uri, ProjectSettings>,
    reads: FxHashSet<Uri>,
    pub(in crate::server) has_discovery_response: bool,
    pub(in crate::server) has_search_started: bool,
}

impl ProjectTable {
    pub(in crate::server) fn is_manifest(uri: &Uri) -> bool {
        uri.path()
            .rsplit('/')
            .next()
            .is_some_and(|name| name == Project::FILE_NAME)
    }

    pub(in crate::server) fn select(&self, uri: &Uri) -> Option<&ProjectSettings> {
        Project::find_manifest_locations(uri)
            .iter()
            .find_map(|location| self.entries.get(location))
    }

    pub(in crate::server) fn settings<'a>(
        &'a self,
        uri: &Uri,
        fallback: &'a LanguageServerSettings,
    ) -> &'a LanguageServerSettings {
        self.select(uri)
            .map_or(fallback, |project| &project.settings)
    }

    pub(in crate::server) fn resolution(&self, uri: &Uri) -> Option<&PathResolution> {
        self.select(uri).map(|project| &project.resolution)
    }

    pub(in crate::server) fn entries(&self) -> impl Iterator<Item = &ProjectSettings> {
        self.entries.values()
    }

    pub(in crate::server) fn start_discovery(&mut self, locations: Vec<Uri>) {
        self.has_discovery_response = true;
        self.reads = locations.into_iter().collect();
    }

    pub(in crate::server) fn finish_read(&mut self, location: &Uri) -> bool {
        self.reads.remove(location)
    }

    pub(in crate::server) fn is_discovery_complete(&self) -> bool {
        self.reads.is_empty()
    }

    pub(in crate::server) fn update(&mut self, location: Uri, source: SourceSettings) -> bool {
        let project = ProjectSettings::new(&location, source);

        if self.entries.get(&location) == Some(&project) {
            return false;
        }

        self.entries.insert(location, project);

        true
    }

    pub(in crate::server) fn remove(&mut self, location: &Uri) -> bool {
        self.entries.remove(location).is_some()
    }
}
