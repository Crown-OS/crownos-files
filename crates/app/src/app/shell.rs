use crownui::{
    kit::{
        FRAME_GLASS, INTER_FAMILY, SidebarOptions, frame_glass_color, sidebar_with_header,
        title_bar_spacer, toast_host, use_theme, window_controls,
    },
    prelude::{Cx, Listeners, Runtime, Spring, Styled, View, bind, hstack, show, vstack, zstack},
};

use crate::{
    app::{
        conflicts::follow_dismissal,
        keys::handle_key,
        listing::reorder,
        pinning::{drag_entered_window, drag_left_window},
        properties::follow_properties_dismissal,
        quick_look::follow_selection,
        search::follow_query,
        tagging::follow_visible_tags,
        thumbnails::follow_visible,
        unlock::follow_unlock_dismissal,
        zoom::follow_zoom,
    },
    state::Store,
    util::theme::tint,
    views::{
        conflict_dialog::conflict_dialog,
        delete_dialog::delete_dialog,
        details::details,
        file_area::file_area,
        file_menu::file_menu,
        location_bar::location_bar,
        metrics::{LAYOUT_PADDING, SIDEBAR_WIDTH},
        open_with_dialog::open_with_dialog,
        passphrase_dialog::passphrase_dialog,
        properties_dialog::properties_dialog,
        sidebar::sidebar,
        status_bar::status_bar,
        toolbar::toolbar,
    },
};

/// Everything the window draws over `store`; starts no worker, so tests can
/// drive it with a store filled from fixtures.
pub fn shell(cx: &mut Cx, store: Store) -> impl View + use<> {
    cx.effect(move |runtime| reorder(runtime, store));
    follow_visible(cx, store);
    follow_zoom(cx, store);
    follow_selection(cx, store);
    follow_dismissal(cx, store);
    follow_visible_tags(cx, store);
    follow_unlock_dismissal(cx, store);
    follow_properties_dismissal(cx, store);
    follow_query(cx, store);
    let theme = use_theme(cx);
    let hairline = move || {
        vstack(())
            .shrink(0.0)
            .bg(tint(theme, |theme| theme.surface.hairline))
    };
    let content = vstack((
        location_bar(cx, store),
        hairline().h(1.0),
        file_area(cx, store),
        hairline().h(1.0),
        status_bar(cx, store),
    ))
    .flex_1()
    .min_h(0.0);
    // The window controls sit in the inspector's title bar while it is open and in the toolbar
    // while it is closed, so they are always on screen.
    let title_bar = hstack((
        title_bar_spacer(),
        show(
            bind(move |runtime: &mut Runtime| store.details_visible.get(runtime)),
            window_controls,
            || vstack(()),
        )
        .flex_row(),
    ))
    .shrink(0.0);
    // The column keeps its natural width while the frame around it springs to 0 and clips it,
    // so the Details do not reflow during the animation.
    let column = vstack((title_bar, vstack(details(store)).flex_1().min_h(0.0)))
        .w(SIDEBAR_WIDTH + LAYOUT_PADDING)
        .shrink(0.0)
        .flex_1()
        .py(LAYOUT_PADDING)
        .pr(LAYOUT_PADDING);
    let inspector = vstack(column)
        .w(bind(move |runtime: &mut Runtime| {
            if store.details_visible.get(runtime) {
                SIDEBAR_WIDTH + LAYOUT_PADDING
            } else {
                0.0
            }
        }))
        .opacity(bind(move |runtime: &mut Runtime| {
            if store.details_visible.get(runtime) {
                1.0
            } else {
                0.0
            }
        }))
        .shrink(0.0)
        .h_full()
        .overflow_hidden()
        .material(FRAME_GLASS)
        .bg(frame_glass_color(cx))
        .transition(Spring::smooth());
    let layout = sidebar_with_header(sidebar(cx, store), toolbar(cx, store), content)
        .compact(bind(move |runtime: &mut Runtime| {
            store.sidebar_compact.get(runtime)
        }))
        .flex_1()
        .min_w(0.0);
    let window = hstack((layout, inspector)).w_full().h_full();
    zstack((
        toast_host(window).w_full().h_full(),
        file_menu(store),
        conflict_dialog(store),
        delete_dialog(store),
        open_with_dialog(store),
        passphrase_dialog(store),
        properties_dialog(store),
    ))
    .font_family(INTER_FAMILY)
    .on_key_down(move |cx, event| handle_key(cx, store, event))
    .on_drag_over(move |cx, event| drag_entered_window(cx, store, event))
    .on_drag_leave(move |cx, _| drag_left_window(cx, store))
}
