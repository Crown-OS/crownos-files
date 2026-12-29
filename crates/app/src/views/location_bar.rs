//! The path of the open folder in a strip along the top of the file card, or the path field
//! while a path is typed: after Ctrl+L, or a double click on the current folder.

use std::{
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

use crownui::{
    kit::{PathBarOptions, PathSegment, icons, path_bar},
    prelude::{Cx, Runtime, Styled, View, bind, component, show},
};

use crate::{
    app::{
        drag_drop::{drag_over_folder, drop_on_folder},
        editing::{Editing, start_path_edit},
        navigation::open_dir,
        virtual_folder::VirtualFolder,
    },
    state::Store,
    util::breadcrumbs::breadcrumbs,
    views::{metrics::STATUS_HEIGHT, path_field::path_field},
};

/// A double click this soon after a crumb click opened another folder was aimed at that
/// crumb, not at the folder that is now current.
const DOUBLE_CLICK_INTERVAL: Duration = Duration::from_millis(500);

fn segments(runtime: &mut Runtime, store: Store) -> Vec<PathSegment> {
    let home = store.places.with(runtime, |places| places.home.clone());
    let read_only = store.folder.with(runtime, |folder| folder.read_only());
    store.cwd.with(runtime, |dir| {
        if let Some(folder) = VirtualFolder::of(dir) {
            return vec![PathSegment::new(folder.label()).icon(folder.icon())];
        }
        let mut segments: Vec<PathSegment> = breadcrumbs(dir, home.as_deref())
            .into_iter()
            .map(|crumb| {
                let segment = PathSegment::new(crumb.label);
                match (crumb.is_home, crumb.label.is_empty()) {
                    (true, _) => segment.icon(icons::HOUSE),
                    (false, true) => segment.icon(icons::HARD_DRIVE),
                    (false, false) => segment,
                }
            })
            .collect();
        if read_only {
            segments.push(PathSegment::new("administrator"));
        }
        segments
    })
}

pub fn location_bar(cx: &mut Cx, store: Store) -> impl View + use<> {
    let initial = segments(cx, store);
    let shown = cx.signal(initial);
    cx.effect(move |runtime| {
        let next = segments(runtime, store);
        if shown.with_untracked(runtime, |current| *current != next) {
            shown.set(runtime, next);
        }
    });
    let opened_by_click = cx.store(None::<Instant>);
    let crumbs = move || {
        path_bar(shown, move |cx, index| {
            if let Some(dir) = crumb_path(cx, store, index) {
                if store.dir(cx) != dir {
                    opened_by_click.update(cx, |at| *at = Some(Instant::now()));
                }
                open_dir(cx, store, dir);
            }
        })
        .on_segment_drag_over(move |cx, index, event| {
            if let Some(dir) = crumb_path(cx, store, index) {
                drag_over_folder(cx, store, &dir, false, event);
            }
        })
        .on_segment_drop(move |cx, index, event| {
            if let Some(dir) = crumb_path(cx, store, index) {
                drop_on_folder(cx, store, &dir, event);
            }
        })
        .on_segment_double_click(move |cx, index| {
            let just_opened = opened_by_click.with(cx, |at| {
                at.is_some_and(|at| at.elapsed() < DOUBLE_CLICK_INTERVAL)
            });
            if !just_opened && crumb_path(cx, store, index).is_some_and(|dir| dir == store.dir(cx))
            {
                start_path_edit(cx, store);
            }
        })
    };
    let editor = move || component(move |cx| path_field(cx, store));
    show(
        bind(move |runtime: &mut Runtime| store.editing.get(runtime) == Editing::Path),
        editor,
        crumbs,
    )
    .flex_row()
    .items_center()
    .h(STATUS_HEIGHT)
    .shrink(0.0)
    .px(10.0)
}

/// The folder the path bar's segment `index` stands for.
fn crumb_path(runtime: &mut Runtime, store: Store, index: usize) -> Option<Arc<Path>> {
    let home = store.places.with(runtime, |places| places.home.clone());
    store.cwd.with(runtime, |dir| {
        if VirtualFolder::of(dir).is_some() {
            return None;
        }
        breadcrumbs(dir, home.as_deref())
            .get(index)
            .map(|crumb| crumb.path.into())
    })
}

#[cfg(test)]
pub fn segment_labels(runtime: &mut Runtime, store: Store) -> Vec<String> {
    segments(runtime, store)
        .into_iter()
        .map(|segment| segment.label)
        .collect()
}
