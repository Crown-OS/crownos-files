//! The path field that takes the place of the path bar while a path is typed. It suggests the
//! folders that continue the path, shows the rest of the first one muted for Tab to accept,
//! and opens only a folder that exists: for a wrong path, Enter goes to the suggestions.

use crownui::{
    kit::{ClearButton, SearchOptions, Suggestion, TextInputOptions, icons, search, suggestion},
    prelude::{Cx, Listeners, Runtime, Styled, View},
};

use crate::{
    app::editing::{cancel, commit, typed_folder},
    state::Store,
    util::folder_suggestions::folder_suggestions,
    views::focus_slot::{FocusSlotOptions, autofocused},
};

pub fn path_field(cx: &mut Cx, store: Store) -> impl View + use<> {
    let folders = cx.signal(Vec::<String>::new());
    let rows = cx.signal(Vec::<Suggestion>::new());
    let completion = cx.signal(String::new());
    let names_no_folder = cx.signal(false);
    cx.effect(move |runtime| {
        let typed = store.edit_text.get(runtime);
        let suggested = suggestions_for(runtime, store, &typed);
        let first_continuing = suggested
            .iter()
            .find(|folder| folder.starts_with(typed.as_str()))
            .cloned()
            .unwrap_or_default();
        let missing = typed_folder(runtime, store, &typed).is_none();
        completion.set(runtime, first_continuing);
        names_no_folder.set(runtime, missing);
        rows.set(
            runtime,
            suggested
                .iter()
                .map(|folder| suggestion(folder.as_str()).icon(icons::FOLDER))
                .collect(),
        );
        folders.set(runtime, suggested);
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
                if let Some(folder) = folders.with(cx, |folders| folders.get(index).cloned()) {
                    store.edit_text.set(cx, folder);
                    commit(cx, store);
                }
            })
            .on_submit(move |cx, _| commit(cx, store)),
    )
    .on_focus_out(move |cx| cancel(cx, store))
    .flex_1()
}

fn suggestions_for(runtime: &mut Runtime, store: Store, typed: &str) -> Vec<String> {
    let home = store.places.with(runtime, |places| places.home.clone());
    let cwd = store.cwd.get(runtime);
    folder_suggestions(typed, &cwd, home.as_deref())
}
