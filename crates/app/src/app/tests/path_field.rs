//! The path field in the toolbar: how it opens, the folders it suggests and completes, and that
//! it opens only a folder that exists.

use std::path::PathBuf;

use crowntest::{Query, Role, role};

use super::window::{Window, window};
use crate::app::fixtures::LAUNCH;

fn location() -> Query {
    role(Role::SearchField).name("Location")
}

fn current_folder(window: &mut Window) -> PathBuf {
    window.answer(|cx, store| store.dir(cx).to_path_buf())
}

fn in_home(window: &Window, relative: &str) -> String {
    format!("{}/{relative}", window.home.path().display())
}

/// Opens the path field with Ctrl+L and replaces its text with `relative`, under the home folder.
fn type_path(window: &mut Window, relative: &str) {
    let typed = in_home(window, relative);
    window.key("Ctrl+L");
    window.app.press_key("Ctrl+A").type_text(&typed).settle();
}

#[test]
fn double_clicking_the_current_folder_opens_the_path_field_with_its_path() {
    let mut window = window();
    window
        .app
        .double_click(role(Role::Button).name("Launch"))
        .settle();
    let typed = window.app.find(location()).value.unwrap_or_default();
    assert!(typed.ends_with(LAUNCH), "{typed}");
}

#[test]
fn a_double_click_on_a_parent_folder_only_opens_that_folder() {
    let mut window = window();
    window
        .app
        .double_click(role(Role::Button).name("Documents"))
        .settle();
    assert!(!window.app.exists(location()));
    assert_eq!(
        current_folder(&mut window),
        window.dir("Documents").to_path_buf()
    );
}

#[test]
fn enter_opens_the_typed_folder_and_puts_the_path_bar_back() {
    let mut window = window();
    type_path(&mut window, "Music");
    window.key("Enter");
    assert_eq!(
        current_folder(&mut window),
        window.dir("Music").to_path_buf()
    );
    assert!(!window.app.exists(location()));
}

#[test]
fn tab_completes_the_first_folder_that_continues_the_path() {
    let mut window = window();
    type_path(&mut window, "Doc");
    window.app.press_key("Tab").settle();
    assert_eq!(
        window.app.find(location()).value,
        Some(in_home(&window, "Documents/"))
    );
}

#[test]
fn clicking_a_suggested_folder_opens_it() {
    let mut window = window();
    type_path(&mut window, "Dow");
    let row = role(Role::ListItem).name(in_home(&window, "Downloads/"));
    window.app.click(row).settle();
    assert_eq!(
        current_folder(&mut window),
        window.dir("Downloads").to_path_buf()
    );
}

#[test]
fn a_mistyped_folder_cannot_be_opened_and_enter_goes_to_the_close_one() {
    let mut window = window();
    type_path(&mut window, "Muisc");
    let suggested = role(Role::ListItem).name(in_home(&window, "Music/"));
    assert!(window.app.exists(suggested));
    window.key("Enter");
    assert!(
        window.app.exists(location()),
        "the wrong path stays to be fixed"
    );
    assert_eq!(
        current_folder(&mut window),
        window.dir(LAUNCH).to_path_buf()
    );
    window.key("Enter");
    assert_eq!(
        current_folder(&mut window),
        window.dir("Music").to_path_buf()
    );
}

#[test]
fn a_path_with_nothing_close_opens_nothing() {
    let mut window = window();
    type_path(&mut window, "Nowhere/at/all");
    window.key("Enter");
    assert!(window.app.exists(location()));
    assert_eq!(
        current_folder(&mut window),
        window.dir(LAUNCH).to_path_buf()
    );
}
