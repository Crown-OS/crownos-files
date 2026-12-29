//! The toolbar's two sidebar toggles: the Details inspector and the compact left sidebar,
//! and the window controls that follow the inspector.

use crownconfig::Files;
use crowntest::{Role, role};

use super::window::window;
use crate::app::config_sync::{apply, sync_config};

#[test]
fn the_details_toggle_hides_and_shows_the_inspector() {
    let mut window = window();
    assert!(window.store.details_visible.get(window.app.ui().cx()));
    assert!(window.app.exists(role(Role::Button).name("Hide details")));
    window
        .app
        .click(role(Role::Button).name("Hide details"))
        .settle();
    assert!(!window.store.details_visible.get(window.app.ui().cx()));
    assert!(window.app.exists(role(Role::Button).name("Show details")));
    window
        .app
        .click(role(Role::Button).name("Show details"))
        .settle();
    assert!(window.store.details_visible.get(window.app.ui().cx()));
}

#[test]
fn the_sidebar_toggle_flips_compact_mode() {
    let mut window = window();
    assert!(!window.store.sidebar_compact.get(window.app.ui().cx()));
    window
        .app
        .click(role(Role::Button).name("Collapse sidebar"))
        .settle();
    assert!(window.store.sidebar_compact.get(window.app.ui().cx()));
    assert!(window.app.exists(role(Role::Button).name("Expand sidebar")));
    window
        .app
        .click(role(Role::Button).name("Expand sidebar"))
        .settle();
    assert!(!window.store.sidebar_compact.get(window.app.ui().cx()));
}

#[test]
fn the_window_controls_move_into_the_toolbar_while_the_details_are_hidden() {
    let mut window = window();
    let open = window.app.find(role(Role::Button).name("Close")).bounds;
    let toolbar_right = window
        .app
        .find(role(Role::Button).name("Hide details"))
        .bounds;
    assert!(
        open.min_x() > toolbar_right.min_x(),
        "beside the inspector's title bar"
    );
    window
        .app
        .click(role(Role::Button).name("Hide details"))
        .settle();
    let closed = window.app.find(role(Role::Button).name("Close")).bounds;
    let toggle = window
        .app
        .find(role(Role::Button).name("Show details"))
        .bounds;
    assert!(
        closed.min_x() > toggle.min_x(),
        "after the toggle, in the toolbar"
    );
    assert!((closed.min_y() - toggle.min_y()).abs() < 20.0);
    assert!(closed.max_x() <= 1100.0, "on screen");
}

#[test]
fn both_states_are_read_from_the_config_without_a_click() {
    let mut window = window();
    let files = Files {
        details_visible: false,
        sidebar_compact: true,
        ..Files::default()
    };
    window.answer(|cx, store| apply(cx, store, &files));
    assert!(!window.store.details_visible.get(window.app.ui().cx()));
    assert!(window.store.sidebar_compact.get(window.app.ui().cx()));
    window.answer(|cx, store| apply(cx, store, &Files::default()));
    assert!(window.store.details_visible.get(window.app.ui().cx()));
    assert!(!window.store.sidebar_compact.get(window.app.ui().cx()));
}

#[test]
fn both_states_are_saved_when_they_change() {
    let dir = tempfile::tempdir().unwrap();
    // SAFETY: no other test reads the config directory.
    unsafe { std::env::set_var("CROWN_CONFIG_DIR", dir.path()) };
    let mut window = window();
    window.answer(|cx, store| sync_config(cx, store, Files::default()));
    window
        .app
        .click(role(Role::Button).name("Hide details"))
        .settle();
    window
        .app
        .click(role(Role::Button).name("Collapse sidebar"))
        .settle();
    let saved = crownconfig::load_files();
    assert!(!saved.details_visible);
    assert!(saved.sidebar_compact);
}
