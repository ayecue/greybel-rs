use crate::support::dependency_tree::DependencyTree;

#[test]
fn should_contain_no_program_of_the_daemon() {
    let tree = DependencyTree::of("greybel-cli");

    for name in DependencyTree::PROGRAM_CRATES {
        assert!(!tree.has(name), "greybel depends on {name}");
    }
}

#[test]
fn should_use_only_the_protocols_of_the_daemon_programs() {
    let tree = DependencyTree::of("greybel-cli");

    for (name, allowed) in DependencyTree::PROTOCOL_CRATES {
        let features = tree.features_of(name);

        assert!(tree.has(name), "greybel doesn't depend on {name}");
        assert!(
            features.iter().all(|feature| allowed.contains(feature)),
            "greybel uses {name} with {features:?}"
        );
    }
}
