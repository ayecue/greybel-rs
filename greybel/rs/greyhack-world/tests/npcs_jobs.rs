use greyhack_behaviour::{JobRole, NetworkKind};
use greyhack_world_npcs::{FireFailure, HireFailure};

use crate::support::npcs_jobs::{create_world_with_network, public_ip};

#[tokio::test]
async fn should_give_a_police_networks_npcs_police_roles_an_admin_and_the_camera_credentials() {
    let (world, network) = create_world_with_network(NetworkKind::Police).await;

    let npcs = world.modules.npcs.npcs.npcs_in(network).await.unwrap();
    let admin = world
        .modules
        .npcs
        .npcs
        .network_admin_person(network)
        .await
        .unwrap();
    let credentials = world
        .modules
        .smart_devices
        .traffic
        .traffic_credentials(network)
        .await
        .unwrap()
        .unwrap();

    assert!(!npcs.is_empty());
    for npc in &npcs {
        if Some(npc.person) == admin {
            assert_eq!(npc.job_role, JobRole::Admin);
        } else {
            assert!(
                JobRole::list_available(true).contains(&npc.job_role),
                "{npc:?}"
            );
        }

        if let Some(plate) = &npc.license_plate {
            let address = public_ip(&world, network).await;

            assert_eq!(
                Some(plate),
                greyhack_behaviour::generate_license_plate(
                    world.handle.world().world_seed(),
                    &address,
                    &npc.user
                )
                .as_ref()
            );
            assert_eq!(
                greyhack_behaviour::decode_license_plate_address(
                    world.handle.world().world_seed(),
                    plate
                ),
                address
            );
        }
    }

    assert!(
        JobRole::POLICE.contains(&credentials.job_role) || Some(credentials.person) == admin,
        "{credentials:?}"
    );
}

#[tokio::test]
async fn should_log_a_fired_npc_out_for_good() {
    let (world, network) = create_world_with_network(NetworkKind::Supermarket).await;
    let address = public_ip(&world, network).await;
    let npc = world
        .modules
        .npcs
        .npcs
        .npcs_in(network)
        .await
        .unwrap()
        .remove(0);
    let at_work_time = (world.handle.time_seconds()..world.handle.time_seconds() + 7 * 86_400)
        .step_by(60)
        .find(|at| npc.schedule.is_in_work_block(*at))
        .expect("the NPC works this week");

    world
        .tick(at_work_time - world.handle.time_seconds())
        .await
        .unwrap();

    let online_at_work = world
        .modules
        .npcs
        .npcs
        .npc(npc.person)
        .await
        .unwrap()
        .unwrap()
        .online;

    world
        .modules
        .npcs
        .jobs
        .fire_npc(&address, &npc.user)
        .await
        .unwrap();
    world.tick(60).await.unwrap();

    let online_after_fire = world
        .modules
        .npcs
        .npcs
        .npc(npc.person)
        .await
        .unwrap()
        .unwrap()
        .online;

    world.tick(7 * 86_400).await.unwrap();

    let online_after_week = world
        .modules
        .npcs
        .npcs
        .npc(npc.person)
        .await
        .unwrap()
        .unwrap()
        .online;

    assert!(online_at_work);
    assert!(!online_after_fire);
    assert!(!online_after_week);
}

#[tokio::test]
async fn should_fire_an_npc_who_stays_alive_and_opens_their_position() {
    let (world, network) = create_world_with_network(NetworkKind::Supermarket).await;
    let address = public_ip(&world, network).await;
    let npc = world
        .modules
        .npcs
        .npcs
        .npcs_in(network)
        .await
        .unwrap()
        .remove(0);

    let unknown_fire_result = world
        .modules
        .npcs
        .jobs
        .fire_npc(&address, "nobody")
        .await
        .unwrap();
    let fire_result = world
        .modules
        .npcs
        .jobs
        .fire_npc(&address, &npc.user)
        .await
        .unwrap();
    let npc_row = world
        .modules
        .npcs
        .npcs
        .npc(npc.person)
        .await
        .unwrap()
        .unwrap();
    let is_alive = npc_row.dead_at.is_none();
    let second_fire = world
        .modules
        .npcs
        .jobs
        .fire_npc(&address, &npc.user)
        .await
        .unwrap();
    let hired_person = world
        .modules
        .npcs
        .jobs
        .hire_npc(&address, npc.job_role)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let vacancy_computer = world
        .modules
        .npcs
        .npcs
        .npc(hired_person)
        .await
        .unwrap()
        .unwrap()
        .computer;

    assert_eq!(unknown_fire_result, Some(Err(FireFailure::UnknownPerson)));
    assert_eq!(fire_result, Some(Ok(())));
    assert!(npc_row.is_fired);
    assert!(is_alive);
    assert_eq!(second_fire, Some(Err(FireFailure::Unavailable)));
    assert_eq!(vacancy_computer, npc.computer);
}

#[tokio::test]
async fn should_hire_an_npc_onto_an_open_position_who_cant_be_fired_for_a_month() {
    let (world, network) = create_world_with_network(NetworkKind::Supermarket).await;
    let address = public_ip(&world, network).await;
    let npc = world
        .modules
        .npcs
        .npcs
        .npcs_in(network)
        .await
        .unwrap()
        .remove(0);
    let role = npc.job_role;

    let police_hire_result = world
        .modules
        .npcs
        .jobs
        .hire_npc(&address, JobRole::Sergeant)
        .await
        .unwrap();
    let hire_without_vacancy = world
        .modules
        .npcs
        .jobs
        .hire_npc(&address, role)
        .await
        .unwrap();

    world
        .modules
        .npcs
        .jobs
        .fire_npc(&address, &npc.user)
        .await
        .unwrap();

    let hired_person = world
        .modules
        .npcs
        .jobs
        .hire_npc(&address, role)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let npc_row = world
        .modules
        .npcs
        .npcs
        .npc(hired_person)
        .await
        .unwrap()
        .unwrap();
    let account = world
        .modules
        .core
        .computers
        .find_user(npc.computer, &npc_row.user)
        .await
        .unwrap();
    let recent_fire_result = world
        .modules
        .npcs
        .jobs
        .fire_npc(&address, &npc_row.user)
        .await
        .unwrap();

    world.handle.world_mut().time_seconds += 31 * greyhack_behaviour::SECONDS_PER_DAY;

    let fire_after_month = world
        .modules
        .npcs
        .jobs
        .fire_npc(&address, &npc_row.user)
        .await
        .unwrap();

    assert_eq!(police_hire_result, Some(Err(HireFailure::InvalidJob)));
    assert_eq!(
        hire_without_vacancy,
        Some(Err(HireFailure::NoVacancy(role)))
    );
    assert_eq!(npc_row.computer, npc.computer);
    assert_eq!(npc_row.job_role, role);
    assert!(account.is_some());
    assert_eq!(recent_fire_result, Some(Err(FireFailure::HiredRecently)));
    assert_eq!(fire_after_month, Some(Ok(())));
}

#[tokio::test]
async fn should_make_a_hired_admin_the_networks_admin() {
    let (world, network) = create_world_with_network(NetworkKind::Supermarket).await;
    let address = public_ip(&world, network).await;
    let admin = world
        .modules
        .npcs
        .npcs
        .network_admin_person(network)
        .await
        .unwrap()
        .unwrap();
    let user = world
        .modules
        .npcs
        .npcs
        .npc(admin)
        .await
        .unwrap()
        .unwrap()
        .user;

    world
        .modules
        .npcs
        .jobs
        .fire_npc(&address, &user)
        .await
        .unwrap();

    let hired_person = world
        .modules
        .npcs
        .jobs
        .hire_npc(&address, JobRole::Admin)
        .await
        .unwrap()
        .unwrap()
        .unwrap();

    assert_eq!(
        world
            .modules
            .npcs
            .npcs
            .network_admin_person(network)
            .await
            .unwrap(),
        Some(hired_person)
    );
}
