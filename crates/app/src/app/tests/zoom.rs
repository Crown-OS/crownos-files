//! Ctrl+Shift+Plus and Ctrl+Shift+Minus zoom the files and folders, nothing else.

use crownconfig::Files;
use crownui::ext::{Key, Modifiers};

use super::window::{CTRL, HEIGHT, SHIFT, Window, window};
use crate::{
    app::config_sync::apply,
    util::zoom::Zoom,
    views::metrics::{ROW_HEIGHT, layout_for},
};

const CTRL_SHIFT: Modifiers = Modifiers {
    ctrl_key: true,
    shift_key: true,
    ..Modifiers::NONE
};

/// Presses `character` with `modifiers` as the window's key map receives it.
fn press(window: &mut Window, character: char, modifiers: Modifiers) -> bool {
    let handled = window.answer(|cx, store| {
        crate::app::keys::shortcut(cx, store, Key::Character(character), modifiers)
    });
    window.app.settle();
    handled
}

fn grid(window: &mut Window) -> f32 {
    window.store.grid_zoom.get(window.app.ui().cx()).factor()
}

fn list(window: &mut Window) -> f32 {
    window.store.list_zoom.get(window.app.ui().cx()).factor()
}

/// The height of the tile: the columns stretch to fill the width, the height is the zoomed one.
fn tile_height(window: &mut Window, entry: &str) -> f32 {
    let query = window.entry(entry);
    window.app.find(query).bounds.size.height
}

fn columns(window: &mut Window) -> usize {
    window.store.scroll.columns().get(window.app.ui().cx())
}

#[test]
fn plus_and_equals_zoom_in_and_minus_and_underscore_zoom_out() {
    let mut window = window();
    assert!(press(&mut window, '+', CTRL_SHIFT));
    assert_eq!(grid(&mut window), 1.25);
    assert!(press(&mut window, '=', CTRL_SHIFT));
    assert_eq!(grid(&mut window), 1.5);
    assert!(press(&mut window, '_', CTRL_SHIFT));
    assert_eq!(grid(&mut window), 1.25);
    assert!(press(&mut window, '-', CTRL_SHIFT));
    assert_eq!(grid(&mut window), 1.0);
    // The keypad sends `+` and `-` without Shift.
    assert!(press(&mut window, '+', CTRL));
    assert_eq!(grid(&mut window), 1.25);
    assert!(press(&mut window, '-', CTRL));
    assert_eq!(grid(&mut window), 1.0);
}

#[test]
fn zero_goes_back_to_the_default() {
    let mut window = window();
    press(&mut window, '+', CTRL_SHIFT);
    press(&mut window, '+', CTRL_SHIFT);
    window.key("Ctrl+Shift+0");
    assert_eq!(grid(&mut window), 1.0);
}

#[test]
fn zoom_stops_at_the_smallest_and_largest_step() {
    let mut window = window();
    for _ in 0..8 {
        press(&mut window, '+', CTRL_SHIFT);
    }
    assert_eq!(grid(&mut window), 2.0);
    for _ in 0..8 {
        press(&mut window, '-', CTRL_SHIFT);
    }
    assert_eq!(grid(&mut window), 0.75);
}

#[test]
fn the_tiles_grow_with_the_zoom_and_the_columns_follow() {
    let mut window = window();
    window.focus_files();
    let before = (tile_height(&mut window, "Brand"), columns(&mut window));
    press(&mut window, '+', CTRL_SHIFT);
    press(&mut window, '+', CTRL_SHIFT);
    assert_eq!(tile_height(&mut window, "Brand"), before.0 * 1.5);
    assert!(columns(&mut window) < before.1);
    let zoomed = layout_for(crownconfig::ViewMode::Grid, Zoom::nearest(1.5));
    let normal = layout_for(crownconfig::ViewMode::Grid, Zoom::default());
    assert!(zoomed.stride() > normal.stride());
}

#[test]
fn the_list_rows_grow_with_their_own_zoom() {
    let mut window = window();
    window.focus_files();
    let unzoomed = tile_height(&mut window, "Brand");
    window.key("Ctrl+2");
    press(&mut window, '+', CTRL_SHIFT);
    assert_eq!(list(&mut window), 1.25);
    assert_eq!(grid(&mut window), 1.0);
    let query = window.entry("Brand");
    assert_eq!(window.app.find(query).bounds.size.height, ROW_HEIGHT * 1.25);
    window.key("Ctrl+1");
    assert_eq!(tile_height(&mut window, "Brand"), unzoomed);
}

#[test]
fn the_chrome_keeps_its_size() {
    let mut window = window();
    let status = window.status();
    let before = window.app.layout_snapshot();
    press(&mut window, '+', CTRL_SHIFT);
    let after = window.app.layout_snapshot();
    assert_eq!(window.status(), status);
    for line in before.lines().filter(|line| !line.contains("keyed")) {
        if line.contains("kit_sidebar") || line.contains("stack[2]") {
            assert!(
                after.lines().any(|candidate| candidate == line),
                "chrome moved: {line}"
            );
        }
    }
}

#[test]
fn the_cursor_stays_in_view_after_a_zoom_step() {
    let mut window = window();
    window.click("release-notes.md");
    for _ in 0..4 {
        press(&mut window, '+', CTRL_SHIFT);
    }
    window.app.settle();
    let query = window.entry("release-notes.md");
    let bounds = window.app.find(query).bounds;
    assert!(bounds.max_y() <= HEIGHT, "{bounds:?} is below the window");
    assert!(bounds.min_y() >= 0.0, "{bounds:?} is above the window");
}

#[test]
fn a_saved_zoom_is_read_and_a_stray_one_snaps_to_a_step() {
    let mut window = window();
    let files = Files {
        grid_zoom: 1.5,
        list_zoom: 0.7,
        ..Files::default()
    };
    window.answer(|cx, store| apply(cx, store, &files));
    assert_eq!((grid(&mut window), list(&mut window)), (1.5, 0.75));
}

#[test]
fn zoom_leaves_a_shifted_other_key_alone() {
    let mut window = window();
    assert!(!press(&mut window, 'q', CTRL_SHIFT));
    assert_eq!(grid(&mut window), 1.0);
    let _ = SHIFT;
}
