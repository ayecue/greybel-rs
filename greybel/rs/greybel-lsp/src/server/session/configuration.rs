use gen_lsp_types as lsp;
use serde_json::Value;

use crate::server::Server;
use crate::server::state::Expectation;
use crate::settings::LanguageServerSettings;

impl Server {
    pub(in crate::server) fn request_configuration(&mut self) {
        self.outbound.request::<lsp::ConfigurationRequest>(
            lsp::ConfigurationParams {
                items: vec![lsp::ConfigurationItem {
                    scope_uri: None,
                    section: Some(LanguageServerSettings::SECTION.to_owned()),
                }],
            },
            Expectation::Configuration,
        );
    }

    /// Applies the settings of `value`, the defaults without a value; returns whether the files to analyze change. The
    /// server reports settings it can't read to the user and retains those it has.
    pub(in crate::server) fn apply_settings(&mut self, value: Option<&Value>) -> bool {
        let settings = match value.map(LanguageServerSettings::read) {
            None => LanguageServerSettings::default(),
            Some(Ok(settings)) => settings,
            Some(Err(error)) => {
                self.outbound
                    .notify::<lsp::ShowMessageNotification>(lsp::ShowMessageParams {
                        kind: lsp::MessageType::Warning,
                        message: format!(
                            "greybel-lsp ignores the `{}` settings: {error}",
                            LanguageServerSettings::SECTION
                        ),
                    });

                return false;
            }
        };
        let rescan = settings.source.extensions != self.settings.source.extensions
            || settings.source.exclude != self.settings.source.exclude;

        self.settings = settings;
        self.access
            .set_resolution(self.settings.resolution(&self.folders));
        self.workspace
            .set_options(self.settings.document_options(self.dialect));

        rescan
    }

    #[expect(
        clippy::needless_pass_by_value,
        reason = "Notification handlers share the dispatch table's signature"
    )]
    pub(in crate::server) fn did_change_configuration(
        &mut self,
        params: lsp::DidChangeConfigurationParams,
    ) {
        let section = params.settings.get(LanguageServerSettings::SECTION);

        match section {
            Some(section) => {
                if self.apply_settings(Some(section)) {
                    self.find_files();
                }
            }
            None if self.client.configuration => self.request_configuration(),
            None => {}
        }
    }
}
