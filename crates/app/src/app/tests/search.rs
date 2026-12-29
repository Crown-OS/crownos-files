//! The search box: Enter on a path opens it, Enter on a word searches.

use std::path::Path;
use std::sync::Arc;

use crowntest::text;

use super::window::{Window, window};
use crate::{
    app::{listing::apply_ops, search::submit_query, selection::selected_paths},
    model::{
        dir_stamp::DirStamp,
        entry::{Entry, EntryExtra},
        files_op::FilesOp,
        stat::Stat,
        ticket::Ticket,
        timestamp::Timestamp,
    },
};

fn submit(window: &mut Window, query: &str) {
    window.answer(|cx, store| {
        store.query.set(cx, query.to_string());
        submit_query(cx, store);
    });
}

/// Feeds the listing the engine would send after `dir` opened.
fn list(window: &mut Window, dir: &Path, names: &[&str]) {
    let dir: Arc<Path> = dir.into();
    let entries: Vec<Entry> = names
        .iter()
        .map(|name| Entry::new((*name).into(), Stat::default(), EntryExtra::new(None, None)))
        .collect();
    let stamp = DirStamp {
        modified: Timestamp::UNKNOWN,
        changed: Timestamp::UNKNOWN,
        len: 0,
        inode: 1,
        device: 1,
    };
    let ticket = Ticket::next();
    window.answer(|cx, store| {
        apply_ops(
            cx,
            store,
            vec![
                FilesOp::Part {
                    dir: dir.clone(),
                    ticket,
                    entries,
                },
                FilesOp::Done { dir, ticket, stamp },
            ],
        );
    });
}

#[test]
fn an_absolute_folder_path_opens_the_folder() {
    let mut window = window();
    let documents = window.dir("Documents");
    submit(&mut window, &documents.display().to_string());
    assert_eq!(window.answer(|cx, store| store.dir(cx)), documents);
    assert_eq!(window.answer(|cx, store| store.query.get(cx)), "");
}

#[test]
fn a_home_path_opens_the_folder() {
    let mut window = window();
    submit(&mut window, "~/Documents");
    assert_eq!(
        window.answer(|cx, store| store.dir(cx)),
        window.dir("Documents")
    );
}

#[test]
fn a_relative_path_opens_against_the_current_folder() {
    let mut window = window();
    // The fixture opens Documents/Launch.
    submit(&mut window, "../");
    assert_eq!(
        window.answer(|cx, store| store.dir(cx)),
        window.dir("Documents")
    );
}

#[test]
fn a_file_path_opens_its_parent_and_selects_the_file() {
    let mut window = window();
    std::fs::write(window.home.path().join("todo.md"), "todo").unwrap();
    submit(&mut window, "~/todo.md");
    let home = window.dir("");
    assert_eq!(window.answer(|cx, store| store.dir(cx)), home);
    list(&mut window, &home, &["todo.md"]);
    let selected = window.answer(|cx, store| selected_paths(cx, store));
    assert_eq!(selected, vec![home.join("todo.md")]);
}

#[test]
fn a_missing_path_shows_a_toast() {
    let mut window = window();
    submit(&mut window, "/definitely/not/here");
    assert!(window.shows(text("There is no folder at /definitely/not/here")));
    assert_eq!(
        window.answer(|cx, store| store.query.get(cx)),
        "/definitely/not/here"
    );
}

#[test]
fn a_plain_word_keeps_searching() {
    let mut window = window();
    submit(&mut window, "report");
    assert_eq!(window.answer(|cx, store| store.query.get(cx)), "report");
}
