//! The status bar summary stays inside the bar while the selection changes.

use super::window::{WIDTH, Window, window};

/// The x the last frame drew `summary` at.
fn summary_x(window: &mut Window, summary: &str) -> Option<f32> {
    let quoted = format!("text {summary:?} at ");
    window.app.frame_snapshot().lines().find_map(|line| {
        let rest = line.trim().strip_prefix(&quoted)?;
        rest.split(',').next()?.parse().ok()
    })
}

/// The summary mounts at its final frame and slides in from the left, so it never starts
/// right of where it settles (past the window edge) nor further left than the enter slide.
fn settles_from_the_left(window: &mut Window, summary: &str) {
    let during = summary_x(window, summary).expect("the summary is drawn");
    window.app.settle();
    let after = summary_x(window, summary).expect("the summary settles");
    assert!(
        during <= after,
        "{summary:?} started at {during}, right of where it settles at {after}"
    );
    assert!(
        after - during <= 8.0,
        "{summary:?} started at {during}, more than the enter slide left of {after}"
    );
    let width = summary.chars().count() as f32 * 13.0 * 0.6;
    assert!(
        during + width <= WIDTH,
        "{summary:?} at {during} reaches past the window edge at {WIDTH}"
    );
}

#[test]
fn a_longer_summary_never_goes_past_the_right_edge() {
    let mut window = window();
    window.focus_files();
    let entry = window.entry("keynote.pdf");
    window.app.click(entry).advance_ms(16);
    settles_from_the_left(&mut window, "16 items, 1 selected");
    assert_eq!(window.status(), "16 items, 1 selected");
}

#[test]
fn a_shorter_summary_appears_at_its_place() {
    let mut window = window();
    window.click("keynote.pdf");
    window.app.press_key("Escape").advance_ms(16);
    settles_from_the_left(&mut window, "16 items");
    assert_eq!(window.status(), "16 items");
}
