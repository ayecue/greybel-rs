//! Runs the bridge on a real Ultralight SDK: set `ULTRALIGHT_SDK` to an extracted SDK folder.

use std::time::Duration;

use greyhack_browser_bridge::exports::{BrowserEventKind, BrowserKeyModifier, BrowserLoadStage};

use crate::support::{Browser, RequestCounter};

#[test]
fn should_block_every_network_request_of_a_page() {
    let counter = RequestCounter::start();
    let mut browser = Browser::start();
    let (view, _) = browser.create_view(400, 300);
    let html = include_str!("fixtures/requests.html").replace("SERVER", &counter.address);

    browser.show(view, &html);
    browser.idle(Duration::from_secs(2));
    browser.load_html(
        view,
        &format!(
            r#"<meta http-equiv="refresh" content="0; url={}">"#,
            counter.url("refresh")
        ),
    );
    browser.idle(Duration::from_secs(2));
    browser.evaluate_script(
        view,
        &format!(
            r#"document.open(); document.write("<img src='{}'>"); document.close();"#,
            counter.url("write")
        ),
    );
    browser.idle(Duration::from_secs(1));

    assert_eq!(counter.connections(), 0, "requests: {:?}", counter.lines());
    assert!(
        browser
            .events
            .iter()
            .any(|event| event.message.contains("blocked navigation")),
        "{:#?}",
        browser.events
    );
}

#[test]
fn should_reach_the_request_counter_without_the_browser() {
    let counter = RequestCounter::start();

    std::net::TcpStream::connect(&counter.address).expect("the counter accepts connections");
    std::thread::sleep(Duration::from_millis(200));

    assert_eq!(counter.connections(), 1);
}

#[test]
fn should_send_commands_only_with_the_view_token() {
    let mut browser = Browser::start();
    let (view, token) = browser.create_view(200, 100);

    browser.show(view, "<p>commands</p>");
    browser.evaluate_script(view, "__ulb_nc__('wrong', 'button', 'Main')");
    browser.evaluate_script(view, &format!("__ulb_nc__('{token}', 'button', 'Main')"));
    browser.await_event(|event| event.kind == BrowserEventKind::Command);
    browser.idle(Duration::from_millis(200));

    assert_eq!(
        browser.commands(),
        [(view, "button".to_owned(), "Main".to_owned())]
    );
}

#[test]
fn should_define_the_command_function_before_the_page_scripts() {
    let mut browser = Browser::start();
    let (view, token) = browser.create_view(200, 100);

    browser.show(
        view,
        "<script>
            window.__ulb_nc__ = function () { console.log('replaced'); };
            delete window.__ulb_nc__;
            console.log('type ' + typeof __ulb_nc__);
        </script>",
    );
    browser.evaluate_script(view, &format!("__ulb_nc__('{token}', 'selection', 'text')"));
    browser.await_event(|event| event.kind == BrowserEventKind::Command);

    assert_eq!(
        browser.commands(),
        [(view, "selection".to_owned(), "text".to_owned())]
    );
    assert!(
        browser
            .events
            .iter()
            .any(|event| event.message == "type function")
    );
}

#[test]
fn should_defer_scripts_until_dom_ready() {
    let mut browser = Browser::start();
    let (view, token) = browser.create_view(200, 100);

    browser.load_html(view, "<p id='text'>early</p>");
    browser.evaluate_script(
        view,
        &format!("__ulb_nc__('{token}', 'text', document.getElementById('text').textContent)"),
    );
    browser.await_event(|event| event.kind == BrowserEventKind::Command);

    assert_eq!(
        browser.commands(),
        [(view, "text".to_owned(), "early".to_owned())]
    );
}

#[test]
fn should_report_the_load_stages_of_the_main_frame() {
    let mut browser = Browser::start();
    let (view, _) = browser.create_view(200, 100);

    browser.load_html(view, "<p>stages</p>");
    browser.await_load(view, BrowserLoadStage::Finish);

    let stages = browser
        .events
        .iter()
        .filter(|event| event.kind == BrowserEventKind::Load)
        .map(|event| event.stage)
        .collect::<Vec<_>>();

    assert_eq!(
        stages,
        [
            BrowserLoadStage::Begin,
            BrowserLoadStage::DomReady,
            BrowserLoadStage::Finish
        ]
    );
}

#[test]
fn should_render_frames_from_the_bottom_row_up() {
    let mut browser = Browser::start();
    let (view, _) = browser.create_view(40, 20);

    browser.show(
        view,
        "<style>html, body { margin: 0; height: 100%; }</style>\
         <div style='height: 10px; background: #ff0000'></div>\
         <div style='height: 10px; background: #0000ff'></div>",
    );

    let frame = browser.await_frame(view);

    assert_eq!((frame.width, frame.height), (40, 20));
    assert_eq!(frame.pixel(5, 2), [0, 0, 255, 255], "red at the top");
    assert_eq!(frame.pixel(5, 17), [255, 0, 0, 255], "blue at the bottom");
}

#[test]
fn should_show_registered_images() {
    let mut browser = Browser::start();
    let (view, _) = browser.create_view(20, 20);
    let green = [0_u8, 255, 0, 255].repeat(4);

    assert!(browser.register_image("green", 2, 2, &green));
    browser.show(
        view,
        "<style>html, body { margin: 0; }</style><img src='green.imgsrc' style='width: 20px; height: 20px; display: block'>",
    );
    browser.idle(Duration::from_millis(300));

    let frame = browser.await_frame(view);

    assert_eq!(frame.pixel(10, 10), [0, 255, 0, 255]);
}

#[test]
fn should_not_serve_files_outside_the_resources() {
    let mut browser = Browser::start();
    let (view, token) = browser.create_view(200, 100);
    let secret = browser.folder().join("secret.html");

    std::fs::write(&secret, "<p>secret</p>").expect("the file is written");
    browser.show(view, "<p>files</p>");
    browser.evaluate_script(
        view,
        &format!(
            "var image = new Image();
             image.onload = function () {{ __ulb_nc__('{token}', 'image', 'loaded'); }};
             image.onerror = function () {{ __ulb_nc__('{token}', 'image', 'failed'); }};
             image.src = 'file:///secret.html';"
        ),
    );
    browser.await_event(|event| event.kind == BrowserEventKind::Command);

    assert_eq!(
        browser.commands(),
        [(view, "image".to_owned(), "failed".to_owned())]
    );
}

#[test]
fn should_restart_after_stop() {
    let mut browser = Browser::start();
    let (first, _) = browser.create_view(20, 20);

    browser.show(first, "<p>first</p>");
    drop(browser);

    let mut browser = Browser::start();
    let (second, _) = browser.create_view(20, 20);

    browser.show(second, "<p>second</p>");

    assert_ne!(first, 0);
}

#[test]
fn should_offer_no_peer_connections() {
    let mut browser = Browser::start();
    let (view, _) = browser.create_view(20, 20);

    browser.show(
        view,
        "<script>console.log('peer ' + typeof RTCPeerConnection + ' ' + typeof webkitRTCPeerConnection + ' ' + typeof WebTransport);</script>",
    );

    assert!(
        browser
            .events
            .iter()
            .any(|event| event.message == "peer undefined undefined undefined"),
        "{:#?}",
        browser.events
    );
}

#[test]
fn should_scroll_with_arrow_keys() {
    let mut browser = Browser::start();
    let (view, token) = browser.create_view(200, 100);

    browser.show(
        view,
        &format!(
            "<div style='height: 5000px'>tall</div><script>
                document.addEventListener('keydown', function (event) {{ __ulb_nc__('{token}', 'key', event.key); }});
            </script>"
        ),
    );
    browser.press_key(view, 0x28, 0);
    browser.idle(Duration::from_millis(500));
    browser.evaluate_script(
        view,
        &format!("__ulb_nc__('{token}', 'scroll', String(window.scrollY))"),
    );
    browser.await_event(|event| event.kind == BrowserEventKind::Command && event.name == "scroll");

    assert_eq!(
        browser.commands(),
        [
            (view, "key".to_owned(), "ArrowDown".to_owned()),
            (view, "scroll".to_owned(), "40".to_owned())
        ]
    );
}

#[test]
fn should_type_into_inputs() {
    let mut browser = Browser::start();
    let (view, token) = browser.create_view(200, 100);

    browser.show(view, "<input id='field' autofocus>");
    browser.evaluate_script(view, "document.getElementById('field').focus()");

    for character in "Hi ü".chars() {
        browser.type_character(view, character);
    }

    browser.press_key(view, 0x08, 0);
    browser.idle(Duration::from_millis(300));
    browser.evaluate_script(
        view,
        &format!("__ulb_nc__('{token}', 'value', document.getElementById('field').value)"),
    );
    browser.await_event(|event| event.kind == BrowserEventKind::Command);

    assert_eq!(
        browser.commands(),
        [(view, "value".to_owned(), "Hi ".to_owned())]
    );
}

#[test]
fn should_select_all_with_the_shortcut() {
    let mut browser = Browser::start();
    let (view, token) = browser.create_view(200, 100);

    browser.show(view, "<p>select me</p>");
    browser.evaluate_script(view, "document.body.focus()");
    browser.press_key(view, 0x41, BrowserKeyModifier::Control as u32);
    browser.press_key(view, 0x41, BrowserKeyModifier::Meta as u32);
    browser.idle(Duration::from_millis(300));
    browser.evaluate_script(
        view,
        &format!("__ulb_nc__('{token}', 'selection', window.getSelection().toString().trim())"),
    );
    browser.await_event(|event| event.kind == BrowserEventKind::Command);

    assert_eq!(
        browser.commands(),
        [(view, "selection".to_owned(), "select me".to_owned())]
    );
}
