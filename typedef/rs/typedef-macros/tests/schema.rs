use typedef_core::Metadata;

use crate::support::migration::{v1, v2};

#[test]
fn should_declare_the_types_of_each_major() {
    let names = [
        <v1::World as Metadata>::FIELDS
            .iter()
            .map(|field| field.name)
            .collect::<Vec<_>>(),
        <v2::Daemon as Metadata>::FIELDS
            .iter()
            .map(|field| field.name)
            .collect(),
    ];

    assert_eq!(
        [&names[0][..2], &names[1][..2]],
        [["seed", "port"], ["seed", "daemon_port"]]
    );
    assert_eq!(
        [v1::Channel::Log as u32, v2::Channel::Journal as u32],
        [1, 1]
    );
}

#[test]
fn should_declare_the_variants_of_a_union() {
    let output = v2::Output::Append {
        path: "/var/log".to_owned(),
        append: true,
    };

    assert!(matches!(output, v2::Output::Append { append: true, .. }));
}
