//! The path field that takes the place of the path bar while a path is typed. It suggests the
//! folders that continue the path, shows the rest of the first one muted for Tab to accept,
//! and opens only a folder that exists: for a wrong path, Enter goes to the suggestions. The
//! task worker finds the folders, so typing never waits for the disk.

use crownui::{
    kit::{ClearButton, SearchOptions, Suggestion, TextInputOptions, icons, search, suggestion},
    prelude::{Cx, Listeners, Styled, View},
};

use crate::{
    app::{
        editing::{cancel, commit},
        path_suggestions::request_suggestions,
    },
    state::Store,
    util::folder_suggestions::completion_of,
    views::focus_slot::{FocusSlotOptions, autofocused},
};

pub fn path_field(cx: &mut Cx, store: Store) -> impl View + use<> {
    cx.effect(move |runtime| request_suggestions(runtime, store));
    let rows = cx.signal(Vec::<Suggestion>::new());
    let completion = cx.signal(String::new());
    let names_no_folder = cx.signal(false);
    cx.effect(move |runtime| {
        let typed = store.edit_text.get(runtime);
        let found = store.path_suggestions.get(runtime);
        let same_dir = found.cwd.as_ref() == Some(&store.dir(runtime));
        if same_dir && let Some(folder) = differently_cased(&found.folders, &typed) {
            store.edit_text.set(runtime, folder);
            return;
        }
        if !same_dir || found.typed != typed {
            rows.set(runtime, Vec::new());
            completion.set(runtime, String::new());
            names_no_folder.set(runtime, false);
            return;
        }
        let continuing = found
            .folders
            .iter()
            .find_map(|folder| completion_of(&typed, folder))
            .unwrap_or_default();
        completion.set(runtime, continuing);
        names_no_folder.set(runtime, !found.names_folder);
        rows.set(
            runtime,
            found
                .folders
                .iter()
                .map(|folder| suggestion(folder.as_str()).icon(icons::FOLDER))
                .collect(),
        );
    });
    autofocused(
        search(store.edit_text)
            .placeholder("Location")
            .leading_icon(icons::FOLDER)
            .clear_button(ClearButton::Hidden)
            .stretch()
            .completion(completion)
            .suggestions(rows)
            .requires_pick(names_no_folder)
            .on_select(move |cx, index| {
                let typed = store.edit_text.get(cx);
                let cwd = store.dir(cx);
                let picked = store.path_suggestions.with(cx, |found| {
                    if found.typed != typed || found.cwd.as_ref() != Some(&cwd) {
                        return None;
                    }
                    found.folders.get(index).cloned()
                });
                if let Some(folder) = picked {
                    store.edit_text.set(cx, folder);
                    commit(cx, store);
                }
            })
            .on_submit(move |cx, _| commit(cx, store)),
    )
    .on_focus_out(move |cx| cancel(cx, store))
    .flex_1()
}

/// The suggested folder that `typed` names in another case, as Tab leaves it after a lowercase
/// start. The path field takes the folder's own spelling, so that the path opens.
fn differently_cased(folders: &[String], typed: &str) -> Option<String> {
    let end = typed.rfind('/')? + 1;
    let (prefix, rest) = typed.split_at(end);
    if folders.iter().any(|folder| folder == prefix) {
        return None;
    }
    let folded = prefix.to_lowercase();
    folders
        .iter()
        .find(|folder| folder.to_lowercase() == folded)
        .map(|folder| format!("{folder}{rest}"))
}

#[cfg(test)]
mod tests {
    use super::differently_cased;

    #[test]
    fn an_exact_folder_stays_selected_when_names_differ_only_in_case() {
        let folders = ["~/Docs/".to_owned(), "~/docs/".to_owned()];
        assert_eq!(differently_cased(&folders, "~/Docs/"), None);
        assert_eq!(differently_cased(&folders, "~/docs/file"), None);
        assert_eq!(
            differently_cased(&folders, "~/DOCS/file").as_deref(),
            Some("~/Docs/file")
        );
    }
}
