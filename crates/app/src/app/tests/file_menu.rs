//! The right-click menu: which rows it offers and which of them it dims where they can do
//! nothing.

use std::ffi::OsString;

use crownos_files_devices::privileged::ListedEntry;
use crowntest::{Role, TestApp, role};

use super::window::{Window, window};
use crate::app::{
    listing::adopt_elevated_listing,
    virtual_folder::{VirtualFolder, VirtualListing, apply_listing},
};

fn open_place(window: &mut Window, place: &str) {
    window.app.click(role(Role::MenuItem).name(place)).settle();
}

fn show_empty(window: &mut Window, folder: VirtualFolder) {
    open_place(window, folder.label());
    let listing = VirtualListing {
        folder,
        entries: Vec::new(),
        trashed: Vec::new(),
    };
    window.answer(|cx, store| apply_listing(cx, store, listing));
    window.app.settle();
}

/// Opens the menu from the keyboard and returns the names of `rows` that are dimmed.
fn dimmed(window: &mut Window, rows: &[&'static str]) -> Vec<&'static str> {
    window.focus_files();
    window.key("Shift+F10");
    let is_dimmed =
        |app: &mut TestApp, row: &str| app.find(role(Role::MenuItem).name(row)).states.disabled;
    rows.iter()
        .copied()
        .filter(|row| is_dimmed(&mut window.app, row))
        .collect()
}

const ENTRY_ROWS: [&str; 7] = [
    "Cut",
    "Copy",
    "Paste",
    "Rename…",
    "Duplicate",
    "Compress",
    "Move to Trash",
];
const FOLDER_ROWS: [&str; 4] = ["New Folder", "Paste", "Select All", "Properties"];

#[test]
fn a_folder_of_the_user_allows_everything_but_compress() {
    let mut window = window();
    window.click("keynote.pdf");
    assert_eq!(dimmed(&mut window, &ENTRY_ROWS), ["Compress"]);
    window.app.press_key("Escape").settle();
    window.key("Escape");
    assert!(dimmed(&mut window, &FOLDER_ROWS).is_empty());
}

#[test]
fn a_read_only_folder_lets_files_out_but_changes_none() {
    let mut window = window();
    let secret = ListedEntry {
        name: OsString::from("secret.txt"),
        is_dir: false,
        is_symlink: false,
        size: 42,
        modified: None,
    };
    window.answer(|cx, store| {
        let dir = store.dir(cx);
        adopt_elevated_listing(cx, store, dir, vec![secret]);
    });
    window.app.settle();
    window.click("secret.txt");
    assert_eq!(
        dimmed(&mut window, &ENTRY_ROWS),
        [
            "Cut",
            "Paste",
            "Rename…",
            "Duplicate",
            "Compress",
            "Move to Trash"
        ]
    );
}

#[test]
fn an_empty_virtual_folder_takes_no_files_and_has_none_to_select() {
    let mut window = window();
    show_empty(&mut window, VirtualFolder::Recents);
    assert_eq!(
        dimmed(&mut window, &FOLDER_ROWS),
        ["New Folder", "Paste", "Select All"]
    );
}

#[test]
fn an_empty_trash_cannot_be_emptied() {
    let mut window = window();
    show_empty(&mut window, VirtualFolder::Trash);
    let rows = ["Empty Trash", "Select All"];
    assert_eq!(dimmed(&mut window, &rows), rows);
}

#[test]
fn a_filter_that_hides_every_item_still_allows_emptying_trash() {
    let mut window = window();
    super::trash::show_trash(&mut window);
    window.answer(|cx, store| store.count.set(cx, 0));
    window.app.settle();
    assert_eq!(
        dimmed(&mut window, &["Empty Trash", "Select All"]),
        ["Select All"]
    );
}
