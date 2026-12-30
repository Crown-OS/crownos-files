//! The folders that the path field suggests. The task worker reads the folders, so that a slow
//! or large folder does not stop the typing. A result that comes back after the text or the
//! open folder changed is not used.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use crownui::prelude::{Cx, Runtime};

use crate::{
    app::{editing::Editing, tasks::Task},
    state::Store,
    util::{folder_suggestions::folder_suggestions, typed_path::folder_at},
};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PathSuggestions {
    /// The text that the suggestions are for.
    pub typed: String,
    /// The open folder that a relative `typed` starts at.
    pub cwd: Option<Arc<Path>>,
    pub folders: Vec<String>,
    /// Whether `typed` names a folder that exists.
    pub names_folder: bool,
}

#[derive(Debug)]
pub struct SuggestionRequest {
    pub typed: String,
    pub cwd: Arc<Path>,
    pub home: Option<PathBuf>,
}

/// Asks the task worker for the folders that continue the text in the path field.
pub fn request_suggestions(runtime: &mut Runtime, store: Store) {
    let typed = store.edit_text.get(runtime);
    let cwd = store.dir(runtime);
    let home = store.places.with(runtime, |places| places.home.clone());
    store.run(
        runtime,
        Task::SuggestFolders(SuggestionRequest { typed, cwd, home }),
    );
}

/// Reads the folders for `request`. It can block on a slow folder, so the task worker runs it.
pub fn find_suggestions(request: SuggestionRequest) -> PathSuggestions {
    let SuggestionRequest { typed, cwd, home } = request;
    let folders = folder_suggestions(&typed, &cwd, home.as_deref());
    let names_folder = folder_at(&typed, &cwd, home.as_deref()).is_some();
    PathSuggestions {
        typed,
        cwd: Some(cwd),
        folders,
        names_folder,
    }
}

/// Shows `suggestions` if the path field still holds the text and folder they were found for.
pub fn adopt_suggestions(cx: &mut Cx, store: Store, suggestions: PathSuggestions) {
    let still_typed = store.editing.get(cx) == Editing::Path
        && store
            .edit_text
            .with(cx, |typed| *typed == suggestions.typed)
        && suggestions.cwd.as_ref() == Some(&store.dir(cx));
    if still_typed {
        store.path_suggestions.set(cx, suggestions);
    }
}
