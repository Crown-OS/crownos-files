//! The header row: back, forward and up, search centered, the view switch,
//! with the empty space between them moving the window.

use crownconfig::ViewMode;
use crownui::{
    kit::{
        ButtonOptions, ButtonShape, ButtonVariant, TextInputOptions, ToggleItem, icon_button,
        icons, search, title_bar_spacer, toggle_group, tooltip, window_controls,
    },
    prelude::{
        Cx, Listeners, Runtime, Semantic, Signal, Spring, Styled, View, ViewSeq, bind, hstack,
        show, vstack,
    },
};

use crate::{
    app::{
        navigation::{go_back, go_forward, go_up},
        search::submit_query,
    },
    state::{NavigationState, Store},
    views::{focus_slot::focus_slot, jobs_indicator::jobs_indicator},
};

/// The search field's height, which the history buttons share.
const FIELD_HEIGHT: f32 = 34.0;
const SEARCH_WIDTH: f32 = 240.0;
const SEARCH_FOCUSED_WIDTH: f32 = 440.0;
const SEARCH_MIN_WIDTH: f32 = 160.0;
const VIEW_MODES: [ViewMode; 2] = [ViewMode::Grid, ViewMode::List];

pub fn toolbar(cx: &mut Cx, store: Store) -> impl ViewSeq + use<> {
    let history = hstack((
        sidebar_toggle(
            store,
            icons::PANEL_LEFT,
            |store| store.sidebar_compact,
            ("Expand sidebar", "Collapse sidebar"),
        ),
        history_button(
            store,
            icons::ARROW_LEFT,
            "Back",
            |state| state.can_go_back,
            go_back,
        ),
        history_button(
            store,
            icons::ARROW_RIGHT,
            "Forward",
            |state| state.can_go_forward,
            go_forward,
        ),
        history_button(store, icons::ARROW_UP, "Up", |state| state.can_go_up, go_up),
        title_bar_spacer(),
    ))
    .items_center()
    .gap(6.0);
    let options = hstack((
        title_bar_spacer(),
        jobs_indicator(cx, store),
        view_switch(cx, store),
        sidebar_toggle(
            store,
            icons::PANEL_RIGHT,
            |store| store.details_visible,
            ("Hide details", "Show details"),
        ),
        // The inspector's title bar carries them while it is open.
        show(
            bind(move |runtime: &mut Runtime| !store.details_visible.get(runtime)),
            window_controls,
            || vstack(()),
        )
        .flex_row(),
    ))
    .items_center()
    .gap(6.0);
    (history.flex_1(), search_box(store), options.flex_1())
}

/// A round history button, enabled while `leads_somewhere` holds for the navigation state.
fn history_button(
    store: Store,
    glyph: &'static str,
    label: &'static str,
    leads_somewhere: fn(NavigationState) -> bool,
    navigate: fn(&mut Runtime, Store),
) -> impl View {
    icon_button(glyph, label)
        .variant(ButtonVariant::Secondary)
        .shape(ButtonShape::Pill)
        .size(FIELD_HEIGHT)
        .disabled(bind(move |runtime: &mut Runtime| {
            !leads_somewhere(store.navigation.get(runtime))
        }))
        .on_click(move |cx, _| navigate(cx, store))
}

/// A round button that flips one of the window's two sidebars. `state` picks the signal; the
/// tooltip and the accessible name say what a click does now: `while_on` when the signal holds,
/// `while_off` when it does not.
fn sidebar_toggle(
    store: Store,
    glyph: &'static str,
    state: fn(Store) -> Signal<bool>,
    (while_on, while_off): (&'static str, &'static str),
) -> impl View {
    let label = move |runtime: &mut Runtime| {
        if state(store).get(runtime) {
            while_on
        } else {
            while_off
        }
        .to_owned()
    };
    tooltip(
        bind(label),
        icon_button(glyph, bind(label))
            .variant(ButtonVariant::Ghost)
            .shape(ButtonShape::Pill)
            .size(FIELD_HEIGHT)
            .on_click(move |cx, _| state(store).update(cx, |on| *on = !*on)),
    )
}

/// The icons/list switch, kept in step with the store's view mode.
fn view_switch(cx: &mut Cx, store: Store) -> impl View + use<> {
    let index_of = |mode| {
        VIEW_MODES
            .iter()
            .position(|known| *known == mode)
            .unwrap_or(0)
    };
    let initial = index_of(store.view_mode.get(cx));
    let selected = cx.signal(initial);
    cx.effect(move |runtime| {
        let index = index_of(store.view_mode.get(runtime));
        if selected.with_untracked(runtime, |current| *current != index) {
            selected.set(runtime, index);
        }
    });
    cx.effect(move |runtime| {
        let mode = VIEW_MODES[selected.get(runtime).min(VIEW_MODES.len() - 1)];
        if store
            .view_mode
            .with_untracked(runtime, |current| *current != mode)
        {
            store.view_mode.set(runtime, mode);
        }
    });
    toggle_group(
        [
            ToggleItem::icon(icons::LAYOUT_GRID, "Icons"),
            ToggleItem::icon(icons::LIST, "List"),
        ],
        selected,
    )
    .label("View")
}

/// Search: an instant filter of this folder. It grows to both sides while in use, and goes back
/// to its short width when it loses focus with nothing typed. It narrows with the header.
fn search_box(store: Store) -> impl View {
    focus_slot(
        search(store.query)
            .placeholder("Search")
            .stretch()
            .on_submit(move |cx, _| submit_query(cx, store)),
        store.search,
    )
    .flex_1()
    .grow(4.0)
    .max_w(bind(move |runtime: &mut Runtime| {
        let active = store.search.is_focused(runtime)
            || store.query.with(runtime, |query| !query.is_empty());
        if active {
            SEARCH_FOCUSED_WIDTH
        } else {
            SEARCH_WIDTH
        }
    }))
    .min_w(SEARCH_MIN_WIDTH)
    .shrink(1.0)
    .transition(Spring::snappy())
}
