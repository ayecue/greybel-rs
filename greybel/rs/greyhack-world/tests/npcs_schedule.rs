use greyhack_behaviour::{NetworkKind, SECONDS_PER_DAY, day_of_year};
use greyhack_world::{World, WorldDatabase};
use greyhack_world_core::Database;

use crate::support::npcs_jobs::{create_world_with_network, public_ip};

#[tokio::test]
async fn should_count_late_npcs_as_logged_in_and_fire_on_the_third_strike() {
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

    for strike in 1..=3 {
        world
            .modules
            .npcs
            .schedules
            .set_phone_alarm(&address, &user, 0, 0, true)
            .await
            .unwrap()
            .unwrap()
            .unwrap();

        let npc = world.modules.npcs.npcs.npc(admin).await.unwrap().unwrap();
        let work_start = npc.schedule.work1_start();
        let midnight = world.handle.time_seconds() / SECONDS_PER_DAY * SECONDS_PER_DAY;
        let mut work = midnight + work_start;

        while work <= world.handle.time_seconds() || !npc.schedule.is_in_work_block(work) {
            work += SECONDS_PER_DAY;
        }

        world
            .tick(work - world.handle.time_seconds())
            .await
            .unwrap();

        let late = world.modules.npcs.npcs.npc(admin).await.unwrap().unwrap();

        assert!(late.is_late_to_work(world.handle.time_seconds()).late);
        assert!(late.online, "a late administrator is logged in");

        let wake = late.wake_up_time.unwrap();
        let mut alarm_day = world.handle.time_seconds() / SECONDS_PER_DAY * SECONDS_PER_DAY;

        if late.day_alarm != day_of_year(world.handle.time_seconds()) {
            alarm_day += SECONDS_PER_DAY;
        }

        world
            .tick(alarm_day + wake - world.handle.time_seconds())
            .await
            .unwrap();

        let npc_after_alarm = world.modules.npcs.npcs.npc(admin).await.unwrap().unwrap();

        assert_eq!(
            npc_after_alarm.late_strikes,
            strike,
            "{npc_after_alarm:?} at {}",
            world.handle.time_seconds()
        );
        assert_eq!(npc_after_alarm.is_fired, strike == 3);
        assert_eq!(npc_after_alarm.wake_up_time, None);
        assert!(!npc_after_alarm.alarm.is_modified);
    }

    let database = Database::open_in_memory().await.unwrap();

    world.save_into(&database).await.unwrap();

    let restored_world = World::load(&database).await.unwrap();
    let npc = restored_world
        .modules
        .npcs
        .npcs
        .npc(admin)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(npc.late_strikes, 3);
    assert!(npc.is_fired);
}
