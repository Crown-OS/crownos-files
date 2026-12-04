use crownui::prelude::{LazyListOptions, ScrollOptions, Styled, View, lazy_list};

use crate::{
    state::Store,
    util::zoom::Zoom,
    views::{
        list_row::list_row,
        metrics::{LIST_PADDING, row_height},
    },
};

/// The list view: rows 36px tall at the default zoom, only those in view mounted.
pub fn file_list(store: Store, zoom: Zoom) -> impl View {
    lazy_list(
        store.count,
        store.revision,
        row_height(zoom),
        move |cx, position| list_row(cx, store, position, zoom),
    )
    .content_padding(LIST_PADDING)
    .scroll_handle(store.scroll)
    .flex_1()
}
