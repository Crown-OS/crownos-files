use crownui::prelude::{LazyListOptions, ScrollOptions, Styled, View, lazy_grid};

use crate::{
    state::Store,
    util::zoom::Zoom,
    views::{
        file_tile::file_tile,
        metrics::{GRID_PADDING, TILE_GAP, tile},
    },
};

/// The icon view: only the rows in view are mounted.
pub fn file_grid(store: Store, zoom: Zoom) -> impl View {
    lazy_grid(
        store.count,
        store.revision,
        tile(zoom),
        TILE_GAP,
        move |cx, position| file_tile(cx, store, position, zoom),
    )
    .content_padding(GRID_PADDING)
    .scroll_handle(store.scroll)
    .flex_1()
}
