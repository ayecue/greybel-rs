use std::collections::HashMap;

use meta_utils::Container;

use crate::protocol::{Entry, Link};

/// Resolves description links to type or member anchors, page anchors, or external pages. Type anchors use uppercase
/// names (`#SHELL`); member anchors use `#SHELL_HOST_COMPUTER`.
pub(crate) struct LinkTable {
    links: HashMap<String, Link>,
}

impl LinkTable {
    pub(crate) fn from_container(container: &Container) -> Self {
        let mut links = HashMap::new();

        for signature in container.signatures() {
            let owner = signature.type_name();

            links.insert(
                owner.to_uppercase(),
                Link::Type {
                    name: owner.to_owned(),
                },
            );
            for name in signature.definitions().keys() {
                links.insert(
                    format!("{}_{}", owner.to_uppercase(), name.to_uppercase()),
                    Link::Member {
                        owner: owner.to_owned(),
                        name: name.clone(),
                    },
                );
            }
        }

        Self { links }
    }

    /// Adds the libraries tab's sections: `#GREYBEL:CANVAS`, `#GREYBEL:CANVAS_BLIT` and `#CANVASCOLUMN`.
    pub(crate) fn with_entries(mut self, entries: &[Entry]) -> Self {
        for entry in entries {
            self.links.insert(
                entry.name.to_uppercase(),
                Link::Type {
                    name: entry.name.clone(),
                },
            );
            for name in &entry.members {
                self.links.insert(
                    format!("{}_{}", entry.name.to_uppercase(), name.to_uppercase()),
                    Link::Member {
                        owner: entry.name.clone(),
                        name: name.clone(),
                    },
                );
            }
        }

        self
    }

    pub(crate) fn resolve(&self, url: &str) -> Option<Link> {
        if let Some(anchor) = url.strip_prefix('#') {
            return Some(
                self.links
                    .get(anchor)
                    .cloned()
                    .unwrap_or_else(|| Link::Page {
                        anchor: anchor.to_owned(),
                    }),
            );
        }

        (url.starts_with("https://") || url.starts_with("http://")).then(|| Link::Web {
            url: url.to_owned(),
        })
    }
}
