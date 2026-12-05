use std::time::Duration;

use greybel_deploy::DeploySession;
use greybel_test_support::game::headless::RUN_TIME;
use greyhack_message_hook_client::{ContextOptions, DeployEvent};

use crate::support::hook_desktop::{
    BASE_THEME, CLOSE_TIME, PROGRAM_NAME, THEME, TICKER, TITLE, TITLE_PIXEL, VIEWPORT_PIXEL,
    connect_test_client, create_plan, find_window, run_game_desktop_test, run_to_end,
    run_until_prompt, wait_for_disposal, wait_for_hook,
};
use crate::support::window_image::WindowImage;

#[test]
fn should_show_the_tray_icon_its_menu_and_the_about_window() {
    run_game_desktop_test(env!("CARGO_TARGET_TMPDIR"), |hook, test_port| async move {
        let client = connect_test_client(test_port).await;
        let idle = client.query_hook().await.expect("a state");

        WindowImage::save(
            "tray-icon",
            &client.capture_desktop("tray").await.expect("an image"),
        );

        let menu = client.open_hook_menu().await.expect("a state");

        WindowImage::save(
            "tray-menu",
            &client.capture_desktop("tray").await.expect("an image"),
        );

        let after_open = client
            .press_hook_menu_entry("About")
            .await
            .expect("a state");

        WindowImage::save(
            "about",
            &client.capture_desktop("about").await.expect("an image"),
        );

        let after_close = client
            .press_hook_button("about", "Close")
            .await
            .expect("a state");

        hook.shutdown().await;

        assert!(idle.has_tray && idle.badge.is_empty(), "{idle:?}");
        assert_eq!(menu.menu, ["About Greybel"]);
        assert!(after_open.menu.is_empty(), "{after_open:?}");

        let about = find_window(&after_open, "about");

        assert!(
            about.lines[0].starts_with("Greybel message hook ")
                && about.lines[0].contains("\nConnections: 1\n")
                && about.lines[0].contains("single-player")
                && about.lines[0].contains("\nOngoing: 0 deploys · 0 runs"),
            "{about:?}"
        );
        assert_eq!(about.buttons, ["Close"]);
        assert!(after_close.windows.is_empty(), "{after_close:?}");
    });
}

#[test]
fn should_show_a_deploy_in_its_installer_and_hide_the_deploy_windows() {
    run_game_desktop_test(env!("CARGO_TARGET_TMPDIR"), |hook, test_port| async move {
        let client = connect_test_client(test_port).await;
        let mut session = DeploySession::new(create_plan("/root/hookui"));
        let mut deployment = hook
            .start_deployment(&session.script(), Some(TITLE))
            .await
            .expect("a deployment");
        let window = format!("installer:{}", deployment.id());
        let prompt = run_until_prompt(&mut deployment, &mut session, 2).await;
        let during_deploy = client.query_hook().await.expect("a state");

        WindowImage::save(
            "installer-during",
            &client.capture_desktop(&window).await.expect("an image"),
        );
        WindowImage::save(
            "tray-badge",
            &client.capture_desktop("tray").await.expect("an image"),
        );
        WindowImage::save(
            "desktop-during-deploy",
            &client.capture_desktop("").await.expect("an image"),
        );

        let menu = client.open_hook_menu().await.expect("a state");
        let after_focus = client.press_hook_menu_entry(TITLE).await.expect("a state");
        let end = run_to_end(&mut deployment, &mut session, prompt).await;
        let after_deploy = wait_for_hook(&client, |state| {
            state
                .windows
                .iter()
                .any(|entry| entry.id == window && entry.buttons == ["Close"])
        })
        .await;

        WindowImage::save(
            "installer-done",
            &client.capture_desktop(&window).await.expect("an image"),
        );
        tokio::time::sleep(CLOSE_TIME).await;

        let after_close = client.query_hook().await.expect("a state");

        hook.shutdown().await;

        let installer = find_window(&during_deploy, &window);

        assert_eq!(installer.title, "Greybel installer · doom");
        assert!(
            installer
                .lines
                .iter()
                .any(|line| line.ends_with(" of 30 written")),
            "{installer:?}"
        );
        assert_eq!(installer.buttons, ["Cancel"]);
        assert_eq!(during_deploy.badge, "1");
        assert!(during_deploy.taskbar.is_empty(), "{during_deploy:?}");
        assert_eq!(menu.menu.len(), 2, "{menu:?}");
        assert!(menu.menu[1].starts_with("doom · "), "{menu:?}");
        assert!(after_focus.menu.is_empty(), "{after_focus:?}");
        assert_eq!(end.error_message, "");

        let installer = find_window(&after_deploy, &window);

        assert_eq!(
            installer.lines,
            [
                "Done",
                "30 of 30 written",
                "Written 30 · Unchanged 0 · Deleted 0 · Compiled 0"
            ]
        );
        assert_eq!(installer.buttons, ["Close"]);
        assert!(after_close.windows.is_empty(), "{after_close:?}");
        assert!(after_close.badge.is_empty(), "{after_close:?}");
    });
}

#[test]
fn should_stop_a_deploy_from_the_installer_cancel() {
    run_game_desktop_test(env!("CARGO_TARGET_TMPDIR"), |hook, test_port| async move {
        let client = connect_test_client(test_port).await;
        let mut session = DeploySession::new(create_plan("/root/hookui-cancel"));
        let mut deployment = hook
            .start_deployment(&session.script(), None)
            .await
            .expect("a deployment");
        let window = format!("installer:{}", deployment.id());
        let _prompt = run_until_prompt(&mut deployment, &mut session, 2).await;

        client
            .press_hook_button(&window, "Cancel")
            .await
            .expect("pressed");

        let end = loop {
            if let DeployEvent::Finish(end) =
                deployment.receive(Some(RUN_TIME)).await.expect("an event")
            {
                break end;
            }
        };
        let after_cancel = wait_for_hook(&client, |state| {
            state
                .windows
                .iter()
                .any(|entry| entry.id == window && entry.buttons == ["Close"])
        })
        .await;

        WindowImage::save(
            "installer-cancelled",
            &client.capture_desktop(&window).await.expect("an image"),
        );

        let after_close = client
            .press_hook_button(&window, "Close")
            .await
            .expect("pressed");

        hook.shutdown().await;

        let installer = find_window(&after_cancel, &window);

        assert_eq!(end.error_message, "The deploy session was stopped");
        assert_eq!(installer.title, "Greybel installer");
        assert_eq!(installer.lines[0], "The deploy session was stopped");
        assert_eq!(installer.buttons, ["Close"]);
        assert!(after_close.windows.is_empty(), "{after_close:?}");
    });
}

#[test]
fn should_open_a_run_monitor_from_the_tray_menu_and_stop_the_run() {
    run_game_desktop_test(env!("CARGO_TARGET_TMPDIR"), |hook, test_port| async move {
        let client = connect_test_client(test_port).await;
        let mut options = ContextOptions::new(TICKER, "/project/ticker.src", "/project");

        options.debug_mode = false;
        options.program_name = PROGRAM_NAME.to_owned();

        let context = hook.create_context(options).await.expect("a context");
        let mut events = context.events();
        let window = format!("run:{}", context.id());

        tokio::time::sleep(Duration::from_secs(2)).await;

        let menu = client.open_hook_menu().await.expect("a state");

        WindowImage::save(
            "tray-menu-run",
            &client.capture_desktop("tray").await.expect("an image"),
        );

        let after_open = client
            .press_hook_menu_entry(PROGRAM_NAME)
            .await
            .expect("a state");

        tokio::time::sleep(Duration::from_secs(1)).await;
        WindowImage::save(
            "run-monitor",
            &client.capture_desktop(&window).await.expect("an image"),
        );

        let during_run = client.query_hook().await.expect("a state");
        let after_collapse = client
            .press_hook_button(&window, "Collapse")
            .await
            .expect("pressed");

        WindowImage::save(
            "run-monitor-collapsed",
            &client.capture_desktop(&window).await.expect("an image"),
        );

        let after_expand = client
            .press_hook_button(&window, "Collapse")
            .await
            .expect("pressed");

        client
            .press_hook_button(&window, "Stop")
            .await
            .expect("pressed");

        let disposal = wait_for_disposal(&mut events).await;
        let after_stop = wait_for_hook(&client, |state| {
            state
                .windows
                .iter()
                .any(|entry| entry.id == window && entry.buttons == ["Close"])
        })
        .await;

        WindowImage::save(
            "run-monitor-stopped",
            &client.capture_desktop(&window).await.expect("an image"),
        );
        client
            .press_hook_button(&window, "Close")
            .await
            .expect("pressed");
        hook.shutdown().await;

        assert_eq!(menu.badge, "1");
        assert_eq!(menu.menu.len(), 2, "{menu:?}");
        assert!(menu.menu[1].starts_with("ticker · Running · "), "{menu:?}");
        assert!(after_open.menu.is_empty(), "{after_open:?}");

        let monitor = find_window(&during_run, &window);

        assert_eq!(monitor.title, "Greybel · ticker");
        assert!(monitor.lines[0].starts_with("Running · "), "{monitor:?}");
        assert_eq!(monitor.buttons, ["Stop"]);
        assert!(find_window(&after_collapse, &window).is_collapsed);
        assert!(!find_window(&after_expand, &window).is_collapsed);
        assert_eq!(disposal.context_id, context.id());

        let monitor = find_window(&after_stop, &window);

        assert!(monitor.lines[0].starts_with("Ended · "), "{monitor:?}");
        assert_eq!(monitor.buttons, ["Close"]);
        assert!(after_stop.badge.is_empty(), "{after_stop:?}");
    });
}

#[test]
fn should_color_greybel_windows_as_the_game_windows_in_the_applied_theme() {
    run_game_desktop_test(env!("CARGO_TARGET_TMPDIR"), |hook, test_port| async move {
        let client = connect_test_client(test_port).await;
        let pid = client
            .run_in_player_terminal("print(1)", "theme")
            .await
            .expect("a terminal")
            .pid;

        client.apply_theme(BASE_THEME).await.expect("applied");
        client.open_hook_menu().await.expect("a state");
        client
            .press_hook_menu_entry("About")
            .await
            .expect("a state");

        let before = client.capture_desktop("about").await.expect("an image");

        client.apply_theme(THEME).await.expect("applied");

        let about = client.capture_desktop("about").await.expect("an image");
        let terminal = client
            .capture_player_terminal(pid, "Terminal")
            .await
            .expect("an image");

        WindowImage::save("about-theme", &about);
        WindowImage::save("terminal-theme", &terminal);
        client
            .press_hook_button("about", "Close")
            .await
            .expect("pressed");
        client.close_player_terminal(pid).await.expect("closed");
        hook.shutdown().await;

        for (right, top) in [TITLE_PIXEL, VIEWPORT_PIXEL] {
            let pixel = WindowImage::read_edge_pixel(&about, right, top);

            assert_eq!(pixel, WindowImage::read_edge_pixel(&terminal, right, top));
            assert_ne!(pixel, WindowImage::read_edge_pixel(&before, right, top));
        }
    });
}
