use greyhack_behaviour::{PASSWD_PATH, PermissionSet};

use crate::support::system_log::{FIRST, world_at};

/// Creating `/etc/passwd` gives `/` and `/etc` the permissions `drwxr-xr-x`, whatever they had
/// (`Computer.GeneratePasswdFile` since Grey Hack 0.9.7398).
#[tokio::test]
async fn should_set_root_and_etc_permissions_on_passwd_file_creation() {
    // Arrange
    let world = world_at(FIRST).await;
    let player = world.handle.player();
    let files = &world.modules.core.files;
    let passwd = files
        .lookup
        .file(player, PASSWD_PATH, false)
        .await
        .unwrap()
        .unwrap();
    let root = files.lookup.root(player).await.unwrap().unwrap();
    let etc = files
        .lookup
        .folder(player, "/etc", false)
        .await
        .unwrap()
        .unwrap();
    let owner_only = PermissionSet::parse("drwx------").unwrap();

    files.changes.remove_node(&passwd).await.unwrap();
    files
        .changes
        .set_permissions(&[&root, &etc], owner_only)
        .await
        .unwrap();

    // Act
    world
        .modules
        .core
        .computers
        .users
        .write_passwd(player, false)
        .await
        .unwrap();

    // Assert
    let root = files.lookup.root(player).await.unwrap().unwrap();
    let etc = files
        .lookup
        .folder(player, "/etc", false)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(root.permissions.as_str(), "drwxr-xr-x");
    assert_eq!(etc.permissions.as_str(), "drwxr-xr-x");
}

#[tokio::test]
async fn should_preserve_folder_permissions_when_passwd_file_exists() {
    // Arrange
    let world = world_at(FIRST).await;
    let player = world.handle.player();
    let files = &world.modules.core.files;
    let etc = files
        .lookup
        .folder(player, "/etc", false)
        .await
        .unwrap()
        .unwrap();
    let owner_only = PermissionSet::parse("drwx------").unwrap();

    files
        .changes
        .set_permissions(&[&etc], owner_only)
        .await
        .unwrap();

    // Act
    world
        .modules
        .core
        .computers
        .users
        .write_passwd(player, false)
        .await
        .unwrap();

    // Assert
    let etc = files
        .lookup
        .folder(player, "/etc", false)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(etc.permissions.as_str(), "drwx------");
}
