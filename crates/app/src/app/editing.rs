//! The two inline text edits: renaming an entry (F2) and typing a path (Ctrl+L, or a double
//! click on the current folder in the path bar).

use std::path::PathBuf;

use crownui::prelude::{Cx, Runtime};

use crate::{
    app::{
        listing::AfterChange, navigation::open_dir, path_suggestions::PathSuggestions, tasks::Task,
    },
    state::Store,
    util::typed_path::folder_at,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Editing {
    Nothing,
    Rename(usize),
    Path,
}

pub fn start_rename(runtime: &mut Runtime, store: Store, position: usize) {
    let Some(name) = store.folder.with(runtime, |folder| {
        folder.get(position).map(|entry| entry.name.to_string())
    }) else {
        return;
    };
    store.edit_text.set(runtime, name);
    store.editing.set(runtime, Editing::Rename(position));
}

pub fn start_path_edit(runtime: &mut Runtime, store: Store) {
    let path = store.cwd.with(runtime, |dir| dir.display().to_string());
    store.edit_text.set(runtime, path);
    store
        .path_suggestions
        .set(runtime, PathSuggestions::default());
    store.editing.set(runtime, Editing::Path);
}

/// Applies the edit in progress: renames the entry or opens the typed folder. A path that
/// names no folder keeps the edit open, because only a folder that exists can be opened.
pub fn commit(cx: &mut Cx, store: Store) {
    let editing = store.editing.get(cx);
    let typed = store.edit_text.get(cx);
    match editing {
        Editing::Nothing => return,
        Editing::Rename(position) => {
            store.editing.set(cx, Editing::Nothing);
            rename(cx, store, position, typed);
        }
        Editing::Path => {
            let Some(folder) = typed_folder(cx, store, &typed) else {
                return;
            };
            store.editing.set(cx, Editing::Nothing);
            open_dir(cx, store, folder.into());
        }
    }
    store.file_area.focus(cx);
}

/// The folder that `typed` names, read from the open folder.
fn typed_folder(runtime: &mut Runtime, store: Store, typed: &str) -> Option<PathBuf> {
    let home = store.places.with(runtime, |places| places.home.clone());
    let cwd = store.cwd.get(runtime);
    folder_at(typed, &cwd, home.as_deref())
}

pub fn cancel(cx: &mut Cx, store: Store) {
    if store.editing.get(cx) != Editing::Nothing {
        store.editing.set(cx, Editing::Nothing);
    }
    store.file_area.focus(cx);
}

fn rename(runtime: &mut Runtime, store: Store, position: usize, typed: String) {
    let Some(path) = store.folder.with(runtime, |folder| {
        folder
            .get(position)
            .filter(|entry| !typed.is_empty() && entry.name != typed)
            .map(|entry| entry.path_in(folder.dir()))
    }) else {
        return;
    };
    store.after_change.update(runtime, |slot| {
        *slot = Some(AfterChange::Select(typed.as_str().into()));
    });
    store.run(
        runtime,
        Task::Rename {
            path,
            name: typed.into(),
        },
    );
}
