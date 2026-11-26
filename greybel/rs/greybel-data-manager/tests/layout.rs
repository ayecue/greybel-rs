use std::path::PathBuf;

use greybel_data_manager::DataManager;

#[test]
fn should_place_the_daemon_toolchains_and_worlds_in_the_root() {
    let manager = DataManager::new("/data/greybel");

    assert_eq!(
        (manager.toolchains_folder(), manager.worlds_folder()),
        (
            PathBuf::from("/data/greybel/toolchains"),
            PathBuf::from("/data/greybel/worlds")
        )
    );
    assert!(
        std::env::var_os(DataManager::DAEMON_FOLDER_VARIABLE).is_some()
            || manager.daemon_folder() == *"/data/greybel/daemon"
    );
}

#[test]
fn should_name_greybel_in_the_user_data_folder() {
    let manager = DataManager::locate().expect("the tests run with a home folder");

    assert!(manager.root().ends_with("greybel"));
}
