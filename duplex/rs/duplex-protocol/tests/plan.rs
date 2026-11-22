use duplex_protocol::{MigrationPlan, MigrationPlanError, Plan, Role};
use typecast_binary_layout::{FieldValue, Presence};
use typedef_schema::{NumberKind, Range, StringRequirementContainer, TypeShape};

use crate::support::plan::{OLDER, bit};
use crate::support::{SHOP, plan, version_history};

#[test]
fn should_lay_out_booleans_and_presences_in_the_flags() {
    let versions = version_history(&[(1, 0, SHOP)]).expect("the shop version is accepted");

    let plan = plan(&versions);

    let order = &plan
        .protocol
        .as_ref()
        .expect("the shop plan has a protocol")
        .messages[0]
        .body;
    let fields: Vec<_> = order
        .fields()
        .map(|field| (field.presence, field.value.clone()))
        .collect();

    assert_eq!(
        fields,
        [
            (
                Presence::default(),
                FieldValue::Value(TypeShape::String(&StringRequirementContainer::default()))
            ),
            (
                Presence::default(),
                FieldValue::Value(TypeShape::Number(NumberKind::U32, &Range::default()))
            ),
            (
                Presence {
                    present: Some(bit(0, 1)),
                    non_null: None
                },
                FieldValue::Flag(bit(0, 2))
            ),
            (
                Presence {
                    present: None,
                    non_null: Some(bit(0, 4))
                },
                FieldValue::Value(TypeShape::String(&StringRequirementContainer::default()))
            ),
        ]
    );
    assert_eq!(order.blocks[0].flags, [0b111]);
}

#[test]
fn should_plan_the_messages_a_role_handles() {
    let versions = version_history(&[(1, 0, SHOP)]).expect("the shop version is accepted");
    let plan = plan(&versions)
        .protocol
        .expect("the shop plan has a protocol");

    let handled = [Role::Client, Role::Provider].map(|role| {
        let plan = plan.select_role(role);

        (
            plan.local().name.clone(),
            plan.collect_inbound_messages()
                .map(|message| message.message.name.clone())
                .collect::<Vec<_>>(),
        )
    });

    assert_eq!(
        handled,
        [
            ("Customer".to_owned(), vec!["Confirm".to_owned()]),
            (
                "Counter".to_owned(),
                vec!["Order".to_owned(), "Cancel".to_owned()]
            ),
        ]
    );
}

#[test]
fn should_plan_no_protocol_for_a_definition_of_types() {
    let versions = version_history(&[(1, 0, "struct S {}")]).expect("the test version is accepted");

    let plan = plan(&versions);

    assert!(plan.protocol.is_none());
}

#[test]
fn should_pair_a_message_by_the_name_it_renames() {
    let versions = version_history(&[
        (1, 0, OLDER),
        (
            2,
            0,
            "use core 1.0; protocol P = \"p\" { open Login; client C {} provider D { message Total renames Sum { a: u8 } -> u8 } } struct Login { user: string }",
        ),
    ])
    .expect("the test versions are accepted");
    let (older, newer) = (
        Plan::of(versions.find_major(1).expect("the versions have major 1")),
        Plan::of(versions.find_major(2).expect("the versions have major 2")),
    );

    let migration =
        MigrationPlan::of(&older, &newer).expect("the matching handshakes allow a migration plan");

    let paired: Vec<_> = migration
        .messages
        .iter()
        .map(|message| {
            (
                message.older.message.name.as_str(),
                message.newer.message.name.as_str(),
            )
        })
        .collect();

    assert_eq!(paired, [("Sum", "Total")]);
    assert!(migration.messages[0].message.automatic);
}

#[test]
fn should_refuse_to_migrate_between_majors_whose_handshakes_differ() {
    let versions = version_history(&[
        (1, 0, OLDER),
        (
            2,
            0,
            "use core 1.0; protocol P = \"p\" { open Login; client C {} provider D { message Sum { a: u8 } -> u8 } } struct Login { user: string, token?: string }",
        ),
    ])
    .expect("the test versions are accepted");
    let (older, newer) = (
        Plan::of(versions.find_major(1).expect("the versions have major 1")),
        Plan::of(versions.find_major(2).expect("the versions have major 2")),
    );

    let migration = MigrationPlan::of(&older, &newer);

    assert_eq!(
        migration.err(),
        Some(MigrationPlanError::HandshakeMismatch("open"))
    );
}
