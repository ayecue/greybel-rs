use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use greybel_documents::{PathResolution, Uri};
use greybel_documents_fs_provider::FsProvider;
use greybel_io::{Io, NullIo};
use greybel_runtime::protocol::{
    Environment, Exit, HookVersionNotice, Launch, LogMessage, ProfileReport, StopNotice,
};
use greybel_runtime_client::{RuntimeClient, RuntimeReport, RuntimeWorld};
use greybel_test_support::daemon::programs::TestProgramFolder;
use tokio::task::LocalSet;

#[derive(Default)]
struct ProfileRecorder {
    reports: RefCell<Vec<Vec<String>>>,
}

impl RuntimeReport for ProfileRecorder {
    fn stop(&self, _notice: StopNotice) {}

    fn log(&self, _message: &LogMessage<'_>) {}

    fn report_hook_version(&self, _notice: &HookVersionNotice<'_>) {}

    fn report_profile(&self, report: &ProfileReport<'_>) {
        self.reports.borrow_mut().push(
            report
                .functions
                .iter()
                .map(|function| function.name.clone())
                .collect(),
        );
    }
}

#[test]
fn should_receive_a_profile_from_a_real_runtime() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()
        .expect("Tokio's runtime builds");

    LocalSet::new().block_on(&runtime, async {
        let entry = Uri::parse("file:///profile-main.src").expect("a source URI");
        let code = "inner = function\n  return 2\nend function\nouter = function\n  return inner() + inner()\nend function\nprint outer()";
        let documents = FsProvider::new(PathResolution::default()).with_memory(Arc::new(
            BTreeMap::from([(entry.clone(), code.to_owned())]),
        ));
        let report = Rc::new(ProfileRecorder::default());
        let client = RuntimeClient::start(
            &TestProgramFolder::instance().launcher(),
            &RuntimeWorld::Address(String::new()),
            None,
            Io {
                stdout: Rc::new(NullIo),
                stdin: Rc::new(NullIo),
            },
            documents,
            report.clone(),
        )
        .await
        .expect("a runtime client");
        let exit = client
            .launch(&Launch {
                entry: entry.to_string().into(),
                root: None,
                extensions: vec!["src".to_owned()].into(),
                environment: Environment::Mock {
                    seed: "profile-test".into(),
                    memory_limit: 1024,
                    user: None,
                },
                debug: false,
                stop_on_entry: false,
                params: Vec::new().into(),
                variables: BTreeMap::new(),
                strict_mode: false,
                program_name: "profile-test".into(),
                disabled_syntax: None,
                multiline_strings: None,
                profile: Some(greybel_runtime::protocol::PROFILE_FUNCTIONS),
                game_capture: None,
                pausable: None,
                assets: None,
                terminal_size: None,
                features: None,
                pack: None,
            })
            .await
            .expect("a launched program");

        assert_eq!(exit, Exit::Completion);

        let reports = report.reports.borrow();

        assert_eq!(reports.len(), 1, "{reports:?}");
        assert!(reports[0].iter().any(|name| name == "inner"), "{reports:?}");
        assert!(reports[0].iter().any(|name| name == "outer"), "{reports:?}");
        assert!(
            reports[0].iter().any(|name| name == "native print"),
            "{reports:?}"
        );
    });
}
