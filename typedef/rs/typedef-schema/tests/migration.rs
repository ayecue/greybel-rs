use typedef_schema::{Direction, Schema, TypeMigration, TypeShape};

use crate::support::error_message;
use crate::support::migration::parse_pair;

#[test]
fn should_pair_types_by_name_or_renames() {
    let (older, newer) = parse_pair();
    let migration = TypeMigration::new(&older, &newer).unwrap();
    let counterpart = |direction, name| {
        migration
            .find_counterpart(direction, name)
            .map(|declaration| declaration.name.as_str())
    };

    assert_eq!(
        [
            counterpart(Direction::Up, "World"),
            counterpart(Direction::Down, "Daemon"),
            counterpart(Direction::Up, "Limits"),
            counterpart(Direction::Down, "World"),
        ],
        [Some("Daemon"), Some("World"), Some("Limits"), None]
    );
}

#[test]
fn should_convert_automatically_when_every_item_pairs_up() {
    let (older, newer) = parse_pair();
    let migration = TypeMigration::new(&older, &newer).unwrap();
    let automatic = |direction| {
        migration
            .resolve_all_conversions(direction)
            .into_iter()
            .map(|conversion| (conversion.newer().name.as_str(), conversion.automatic))
            .collect::<Vec<_>>()
    };

    assert_eq!(
        automatic(Direction::Up),
        [
            ("Channel", true),
            ("Daemon", true),
            ("Limits", true),
            ("Sum", false)
        ]
    );
    assert_eq!(
        automatic(Direction::Down),
        [
            ("Channel", false),
            ("Daemon", true),
            ("Limits", true),
            ("Sum", false)
        ]
    );
}

#[test]
fn should_resolve_only_the_conversions_a_value_uses() {
    let (older, newer) = parse_pair();
    let migration = TypeMigration::new(&older, &newer).unwrap();
    let names = migration
        .resolve_conversions(
            Direction::Up,
            [(&TypeShape::Struct("World"), &TypeShape::Struct("Daemon"))],
        )
        .into_iter()
        .map(|conversion| conversion.newer().name.as_str())
        .collect::<Vec<_>>();

    assert_eq!(names, ["Channel", "Daemon", "Limits"]);
}

#[test]
fn should_not_convert_fields_that_change_being_optional_or_lack_a_default() {
    let older = Schema::parse("struct A { b: u8, c: u8 }").unwrap();
    let newer = Schema::parse("struct A { b?: u8, c: u8, d: u8 }").unwrap();
    let migration = TypeMigration::new(&older, &newer).unwrap();

    assert!(
        migration
            .resolve_all_conversions(Direction::Up)
            .iter()
            .all(|conversion| !conversion.automatic)
    );
}

#[test]
fn should_reject_a_renames_the_older_major_lacks() {
    let older = Schema::parse("struct A { b: u8 }\nenum E { X }").unwrap();
    let messages = [
        "struct B renames Missing { b: u8 }\nenum E { X }",
        "struct A { c: u8 renames missing }\nenum E { X }",
        "struct A { b: u8 }\nenum E { Y renames Missing }",
    ]
    .map(|source| {
        let newer = Schema::parse(source).unwrap();

        error_message(TypeMigration::new(&older, &newer).map(|_| ()))
    });

    assert_eq!(
        messages,
        [
            "1:1: `B` renames the type `Missing`, which the previous major doesn't declare",
            "1:12: `c` renames the field `missing`, which the previous major doesn't declare",
            "2:10: `Y` renames the member `Missing`, which the previous major doesn't declare",
        ]
    );
}

#[test]
fn should_reject_ambiguous_renames() {
    let messages = [
        "struct A renames A {}",
        "struct A renames C {}\nstruct B renames C {}",
        "struct A renames B {}\nstruct B {}",
        "struct A { b: u8 renames Wrong }",
    ]
    .map(|source| error_message(Schema::parse(source)));

    assert_eq!(
        messages,
        [
            "1:1: `A` renames itself; remove `renames A`",
            "2:1: `A` and `B` both rename `C`",
            "1:1: `A` renames `B`, which is declared here too, so the previous major's `B` would convert to both; rename the other `B`",
            "1:12: the name `Wrong` that `b` renames must be snake_case",
        ]
    );
}

#[test]
fn should_compare_handshake_types_exactly() {
    let (older, newer) = parse_pair();
    let migration = TypeMigration::new(&older, &newer).unwrap();

    assert!(migration.is_identical(&TypeShape::Struct("Limits"), &TypeShape::Struct("Limits")));
    assert!(!migration.is_identical(
        &TypeShape::Enumeration("Channel"),
        &TypeShape::Enumeration("Channel")
    ));
}
