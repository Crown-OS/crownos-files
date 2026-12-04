use crownui::{
    kit::use_theme,
    prelude::{Cx, Runtime, Styled, View, hstack, keyed, text},
};

use crate::{
    state::Store,
    util::theme::tint,
    views::{location_bar::location_bar, metrics::STATUS_HEIGHT},
};

/// The path of the open folder on the left, "16 items, 1 selected" on the right.
pub fn status_bar(cx: &mut Cx, store: Store) -> impl View + use<> {
    let theme = use_theme(cx);
    let summary = move |runtime: &mut Runtime| {
        store.selection_rev.get(runtime);
        let count = store.count.get(runtime);
        let selected = store
            .folder
            .with(runtime, |folder| folder.selection().len());
        let items = if count == 1 { "item" } else { "items" };
        match selected {
            0 => format!("{count} {items}"),
            selected => format!("{count} {items}, {selected} selected"),
        }
    };
    // The summary mounts again for each new string: its frame snaps to the new layout instead
    // of springing from the old one, so a longer string grows left from the right edge and never
    // goes past it. The change itself is the enter slide and the exit fade.
    let item_summary = keyed(summary, move |_, summary: String| {
        text(summary)
            .shrink(0.0)
            .text_size(13.0)
            .text_color(tint(theme, |theme| theme.text.muted))
            .enter(|style| style.translate_x(-8.0).opacity(0.0))
            .exit(|style| style.opacity(0.0))
    });
    hstack((location_bar(cx, store), item_summary))
        .items_center()
        .gap(12.0)
        .h(STATUS_HEIGHT)
        .shrink(0.0)
        .px(10.0)
        .overflow_hidden()
}
