//! The path field in the toolbar: how it opens, the folders it suggests and completes, and that
//! it opens only a folder that exists.

use std::path::PathBuf;

use crowntest::{Query, Role, role};

use super::window::{Window, window};
use crate::app::{
    fixtures::LAUNCH,
    path_suggestions::{PathSuggestions, adopt_suggestions},
};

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
    window.serve_folder_suggestions();
}

fn press(window: &mut Window, key: &str) {
    window.app.press_key(key).settle();
    window.serve_folder_suggestions();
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
    press(&mut window, "Tab");
    assert_eq!(
        window.app.find(location()).value,
        Some(in_home(&window, "Documents/"))
    );
}

#[test]
fn tab_completes_a_folder_typed_in_another_case_with_its_own_spelling() {
    let mut window = window();
    type_path(&mut window, "doc");
    window.app.press_key("Tab").type_text("La").settle();
    window.serve_folder_suggestions();
    assert_eq!(
        window.app.find(location()).value,
        Some(in_home(&window, "Documents/La"))
    );
}

#[test]
fn tab_uses_the_folder_spelling_before_enter() {
    let mut window = window();
    type_path(&mut window, "doc");
    press(&mut window, "Tab");
    assert_eq!(
        window.app.find(location()).value,
        Some(in_home(&window, "Documents/"))
    );
    window.app.type_text("La").settle();
    window.serve_folder_suggestions();
    assert_eq!(
        window.app.find(location()).value,
        Some(in_home(&window, "Documents/La"))
    );
}

#[test]
fn suggestions_found_for_older_text_are_dropped() {
    let mut window = window();
    type_path(&mut window, "Mu");
    let late = PathSuggestions {
        typed: in_home(&window, "Do"),
        cwd: Some(window.dir(LAUNCH)),
        folders: vec![in_home(&window, "Documents/")],
        names_folder: false,
    };
    window.answer(|cx, store| adopt_suggestions(cx, store, late));
    window.app.settle();
    let documents = role(Role::ListItem).name(in_home(&window, "Documents/"));
    let music = role(Role::ListItem).name(in_home(&window, "Music/"));
    assert!(!window.app.exists(documents));
    assert!(window.app.exists(music));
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

#[test]
fn changing_the_path_hides_rows_before_the_worker_replies() {
    let mut window = window();
    type_path(&mut window, "Doc");
    let documents = in_home(&window, "Documents/");
    assert!(
        window
            .app
            .exists(role(Role::ListItem).name(documents.clone()))
    );
    let music = in_home(&window, "Mu");
    window.app.press_key("Ctrl+A").type_text(&music).settle();
    assert!(!window.app.exists(role(Role::ListItem).name(documents)));
}
