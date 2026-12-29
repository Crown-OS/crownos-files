//! The `files` config section: read into the store at start, followed while
//! the window is open, and written back when the user changes a view option.

use crownconfig::{Files, SectionWatch, SortKey as ConfigSortKey, save_files, watch_files};
use crownui::prelude::Cx;

use crate::{
    app::{
        listing::reorder,
        pinning::{pinned_in, same_pins},
    },
    model::sort::{SortKey, SortOrder},
    state::Store,
    util::zoom::Zoom,
};

pub fn sort_order(files: &Files) -> SortOrder {
    SortOrder {
        key: match files.sort_by {
            ConfigSortKey::Name => SortKey::Name,
            ConfigSortKey::Modified => SortKey::Modified,
            ConfigSortKey::Created => SortKey::Created,
            ConfigSortKey::Size => SortKey::Size,
            ConfigSortKey::Kind => SortKey::Kind,
        },
        reverse: files.sort_reverse,
        dirs_first: files.dirs_first,
    }
}

/// Follows edits of the section made elsewhere and saves the view options
/// the user changes here, keeping every other key as it was.
pub fn sync_config(cx: &mut Cx, store: Store, files: Files) {
    let known = cx.store(files.clone());
    cx.effect(move |runtime| {
        let view_mode = store.view_mode.get(runtime);
        let grid_zoom = store.grid_zoom.get(runtime).factor();
        let list_zoom = store.list_zoom.get(runtime).factor();
        let details_visible = store.details_visible.get(runtime);
        let sidebar_compact = store.sidebar_compact.get(runtime);
        let show_hidden = store.show_hidden.get(runtime);
        let pinned = store.pinned.get(runtime);
        let edited = known.update(runtime, |known| {
            let repinned = !same_pins(&known.pinned, &pinned);
            let changed = repinned
                || known.view_mode != view_mode
                || known.show_hidden != show_hidden
                || Zoom::nearest(known.grid_zoom).factor() != grid_zoom
                || Zoom::nearest(known.list_zoom).factor() != list_zoom
                || known.details_visible != details_visible
                || known.sidebar_compact != sidebar_compact;
            known.view_mode = view_mode;
            known.grid_zoom = grid_zoom;
            known.list_zoom = list_zoom;
            known.details_visible = details_visible;
            known.sidebar_compact = sidebar_compact;
            known.show_hidden = show_hidden;
            if repinned {
                known.pinned = pinned.iter().map(|dir| dir.to_path_buf()).collect();
            }
            changed.then(|| known.clone())
        });
        if let Some(files) = edited
            && let Err(error) = save_files(&files)
        {
            eprintln!("crownos-files: saving the files section failed: {error}");
        }
    });
    follow(cx, store, known, watch_files(files));
}

fn follow(
    cx: &mut Cx,
    store: Store,
    known: crownui::prelude::Store<Files>,
    mut watch: SectionWatch<Files>,
) {
    let next_edit = async move {
        let files = watch.changed().await;
        (watch, files)
    };
    cx.spawn(next_edit, move |cx, (watch, files)| {
        known.update(cx, |known| known.clone_from(&files));
        apply(cx, store, &files);
        follow(cx, store, known, watch);
    });
}

pub(crate) fn apply(cx: &mut Cx, store: Store, files: &Files) {
    if store.confirm_permanent_delete.get(cx) != files.confirm_permanent_delete {
        store
            .confirm_permanent_delete
            .set(cx, files.confirm_permanent_delete);
    }
    if store.view_mode.get(cx) != files.view_mode {
        store.view_mode.set(cx, files.view_mode);
    }
    for (signal, saved) in [
        (store.grid_zoom, files.grid_zoom),
        (store.list_zoom, files.list_zoom),
    ] {
        let zoom = Zoom::nearest(saved);
        if signal.get(cx) != zoom {
            signal.set(cx, zoom);
        }
    }
    for (signal, saved) in [
        (store.details_visible, files.details_visible),
        (store.sidebar_compact, files.sidebar_compact),
    ] {
        if signal.get(cx) != saved {
            signal.set(cx, saved);
        }
    }
    if store.tags.with(cx, |tags| *tags != files.tags) {
        store.tags.set(cx, files.tags.clone());
    }
    if store
        .pinned
        .with(cx, |pinned| !same_pins(&files.pinned, pinned))
    {
        store.pinned.set(cx, pinned_in(files));
    }
    store.drives.configure(cx, files);
    let sort = sort_order(files);
    let reordered = store.show_hidden.get(cx) != files.show_hidden || store.sort.get(cx) != sort;
    store.show_hidden.set(cx, files.show_hidden);
    store.sort.set(cx, sort);
    if reordered {
        reorder(cx, store);
    }
}
