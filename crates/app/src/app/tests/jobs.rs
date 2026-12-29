//! File jobs: trash and delete with confirmation, undo, conflicts, the
//! jobs popover and the retry with privileges.

use std::{io, path::PathBuf};

use crowntest::{Role, role, text};
use tokio::sync::oneshot;

use super::window::{Window, window};
use crate::{
    app::{
        file_jobs::{JobCommand, JobUpdate, finish_jobs},
        fixtures::LAUNCH,
        listing::apply_ops,
        tasks::{TaskDone, finish_tasks},
    },
    jobs::{
        ConflictPolicy, ConflictReply, Job, JobError, JobEvent, JobId, JobKind, Outcome, Priority,
        Reversible,
    },
    model::trash::{TrashInfo, TrashedItem},
};
use crownos_files_core::model::{files_op::FilesOp, ticket::Ticket};
use crownos_files_devices::privileged::{ListedEntry, PrivilegedRequest};
use rustix::io::Errno;

fn events(window: &mut Window, updates: Vec<JobUpdate>) {
    window.answer(|cx, store| finish_jobs(cx, store, updates));
}

fn finished(id: JobId, undo: Option<Reversible>) -> JobUpdate {
    JobUpdate::Event(JobEvent::Finished {
        id,
        outcome: Outcome::Completed,
        undo,
    })
}

#[test]
fn delete_moves_to_the_trash_and_undo_restores_it() {
    let mut window = window();
    let keynote = window.dir(LAUNCH).join("keynote.pdf");
    window.click("keynote.pdf").key("Delete");
    assert!(matches!(
        window.job_commands().as_slice(),
        [JobCommand::Submit { job: Job::Trash(paths), .. }] if *paths == [keynote.clone()]
    ));
    let id = JobId::next();
    let trashed = TrashedItem {
        trash: window.home.path().join("Trash").into(),
        name: "keynote.pdf".into(),
        info: TrashInfo {
            original: keynote,
            deleted_at: None,
        },
        is_dir: false,
        size: None,
    };
    events(
        &mut window,
        vec![
            JobUpdate::Submitted(id),
            finished(id, Some(Reversible::Trash(vec![trashed.clone()]))),
        ],
    );
    assert!(window.shows(text("Moved 1 item to the Trash")));
    window.key("Ctrl+Z");
    assert!(matches!(
        window.job_commands().as_slice(),
        [JobCommand::Submit { job: Job::Restore(restored), priority: Priority::High }]
            if *restored == [trashed.clone()]
    ));
    let undo = JobId::next();
    events(
        &mut window,
        vec![
            JobUpdate::Submitted(undo),
            finished(undo, Some(Reversible::Trash(vec![trashed]))),
        ],
    );
    window.key("Ctrl+Z");
    assert!(
        window.job_commands().is_empty(),
        "an undo is not undone again"
    );
}

#[test]
fn shift_delete_asks_first_and_deletes_on_confirmation() {
    let mut window = window();
    let keynote = window.dir(LAUNCH).join("keynote.pdf");
    window
        .click("keynote.pdf")
        .click_with("benchmarks.csv", super::window::CTRL)
        .key("Shift+Delete");
    assert!(window.shows(text("Delete 2 items permanently?")));
    assert!(window.job_commands().is_empty());
    window.app.click(role(Role::Button).name("Delete")).settle();
    assert!(matches!(
        window.job_commands().as_slice(),
        [JobCommand::Submit { job: Job::Delete(paths), .. }] if paths.contains(&keynote)
    ));
    assert!(!window.shows(text("Delete 2 items permanently?")));
}

#[test]
fn without_confirmation_shift_delete_deletes_at_once() {
    let mut window = window();
    window.answer(|cx, store| store.confirm_permanent_delete.set(cx, false));
    window.click("keynote.pdf").key("Shift+Delete");
    assert!(matches!(
        window.job_commands().as_slice(),
        [JobCommand::Submit {
            job: Job::Delete(_),
            ..
        }]
    ));
}

fn conflict(window: &mut Window, id: JobId, name: &str) -> oneshot::Receiver<ConflictReply> {
    let (reply, answer) = oneshot::channel();
    let target = window.dir(LAUNCH).join(name);
    events(
        window,
        vec![JobUpdate::Event(JobEvent::Conflict {
            id,
            source: PathBuf::from("/elsewhere").join(name),
            target,
            reply,
        })],
    );
    answer
}

#[test]
fn the_conflict_dialog_answers_each_conflict_in_turn() {
    let mut window = window();
    let id = JobId::next();
    let mut first = conflict(&mut window, id, "keynote.pdf");
    let mut second = conflict(&mut window, id, "compositor.rs");
    assert!(window.shows(text("“keynote.pdf” already exists")));
    window
        .app
        .click(role(Role::Button).name("Keep Both"))
        .settle();
    assert_eq!(
        first.try_recv(),
        Ok(ConflictReply {
            policy: ConflictPolicy::KeepBoth,
            apply_to_all: false
        })
    );
    assert!(window.shows(text("“compositor.rs” already exists")));
    window
        .app
        .click(role(Role::Switch).name("Do this for every conflict"))
        .click(role(Role::Button).name("Replace"))
        .settle();
    assert_eq!(
        second.try_recv(),
        Ok(ConflictReply {
            policy: ConflictPolicy::Replace,
            apply_to_all: true
        })
    );
    assert!(!window.shows(text("“compositor.rs” already exists")));
}

#[test]
fn closing_the_conflict_dialog_cancels_the_job() {
    let mut window = window();
    let mut answer = conflict(&mut window, JobId::next(), "keynote.pdf");
    window.app.press_key("Escape").settle();
    assert!(!window.shows(text("“keynote.pdf” already exists")));
    assert_eq!(answer.try_recv(), Err(oneshot::error::TryRecvError::Closed));
}

#[test]
fn running_jobs_show_in_the_toolbar_and_can_be_cancelled() {
    let mut window = window();
    assert!(
        !window
            .app
            .exists(role(Role::Button).name("File operations"))
    );
    window.click("keynote.pdf").key("Delete");
    window.job_commands();
    let id = JobId::next();
    events(
        &mut window,
        vec![
            JobUpdate::Submitted(id),
            JobUpdate::Event(JobEvent::Started {
                id,
                kind: JobKind::Trash,
                total_bytes: 0,
                total_items: 4,
            }),
            JobUpdate::Event(JobEvent::Progress {
                id,
                done_bytes: 0,
                done_items: 1,
                current: PathBuf::from("/x"),
            }),
        ],
    );
    window
        .app
        .click(role(Role::Button).name("File operations"))
        .settle();
    assert!(window.shows(text("Moving 1 item to the Trash")));
    window.app.click(role(Role::Button).name("Cancel")).settle();
    assert!(matches!(
        window.job_commands().as_slice(),
        [JobCommand::Cancel(cancelled)] if *cancelled == id
    ));
    events(
        &mut window,
        vec![JobUpdate::Event(JobEvent::Finished {
            id,
            outcome: Outcome::Cancelled,
            undo: None,
        })],
    );
    assert!(
        !window
            .app
            .exists(role(Role::Button).name("File operations"))
    );
}

#[test]
fn a_refused_copy_offers_to_run_again_as_root() {
    let mut window = window();
    let photo = window.dir("Downloads").join("photo.jpg");
    window.answer(|cx, store| {
        crate::app::file_jobs::submit(
            cx,
            store,
            Job::copy_into([photo.clone()], std::path::Path::new("/opt")),
            crate::app::file_jobs::Purpose::Plain,
        );
    });
    window.job_commands();
    let id = JobId::next();
    events(
        &mut window,
        vec![
            JobUpdate::Submitted(id),
            JobUpdate::Event(JobEvent::Failed {
                id,
                error: JobError::Io {
                    path: "/opt/photo.jpg".into(),
                    source: io::Error::from_raw_os_error(13),
                },
                needs_privilege: true,
            }),
            JobUpdate::Event(JobEvent::Finished {
                id,
                outcome: Outcome::Failed,
                undo: None,
            }),
        ],
    );
    assert!(window.shows(text("You don't have permission for this")));
    window
        .app
        .click(role(Role::Button).name("Authenticate"))
        .settle();
    assert!(matches!(
        window.job_commands().as_slice(),
        [JobCommand::Elevate(PrivilegedRequest::Copy { sources, destination, .. })]
            if *sources == [photo.clone()] && destination == std::path::Path::new("/opt")
    ));
    assert!(!window.shows(text("You don't have permission for this")));
}

fn denied(window: &mut Window, request: PrivilegedRequest) {
    let error = JobError::Io {
        path: "/opt/x".into(),
        source: io::Error::from_raw_os_error(13),
    };
    window.answer(|cx, store| {
        finish_tasks(cx, store, vec![TaskDone::Denied { request, error }]);
    });
}

fn authenticate(window: &mut Window) {
    assert!(window.shows(text("You don't have permission for this")));
    window
        .app
        .click(role(Role::Button).name("Authenticate"))
        .settle();
    assert!(!window.shows(text("You don't have permission for this")));
}

#[test]
fn a_denied_rename_offers_to_authenticate_and_runs_as_root() {
    let mut window = window();
    window.job_commands();
    let request = PrivilegedRequest::Rename {
        path: "/opt/x".into(),
        new_name: "y".into(),
    };
    denied(&mut window, request.clone());
    assert!(
        window.job_commands().is_empty(),
        "nothing runs before the click"
    );
    authenticate(&mut window);
    assert_eq!(window.job_commands().len(), 1);
    // The instant request shows no progress row and ends with its own toast.
    let id = JobId::next();
    events(
        &mut window,
        vec![JobUpdate::Submitted(id), finished(id, None)],
    );
    assert!(window.shows(text("Renamed")));
}

#[test]
fn a_denied_new_folder_offers_to_authenticate_and_runs_as_root() {
    let mut window = window();
    window.job_commands();
    let request = PrivilegedRequest::CreateFolder {
        parent: "/opt".into(),
        name: "New Folder".into(),
    };
    denied(&mut window, request);
    authenticate(&mut window);
    assert!(matches!(
        window.job_commands().as_slice(),
        [JobCommand::Elevate(PrivilegedRequest::CreateFolder { parent, name })]
            if parent == std::path::Path::new("/opt") && name == "New Folder"
    ));
    let id = JobId::next();
    events(
        &mut window,
        vec![JobUpdate::Submitted(id), finished(id, None)],
    );
    assert!(window.shows(text("Created the folder")));
}

#[test]
fn cancelling_the_password_closes_the_callout_without_a_toast() {
    let mut window = window();
    denied(
        &mut window,
        PrivilegedRequest::Rename {
            path: "/opt/x".into(),
            new_name: "y".into(),
        },
    );
    authenticate(&mut window);
    let id = JobId::next();
    events(
        &mut window,
        vec![
            JobUpdate::Submitted(id),
            JobUpdate::Event(JobEvent::Finished {
                id,
                outcome: Outcome::Cancelled,
                undo: None,
            }),
        ],
    );
    assert!(!window.shows(text("Renamed")));
    assert!(!window.shows(text("You don't have permission for this")));
}

#[test]
fn dismissing_the_callout_runs_nothing() {
    let mut window = window();
    window.job_commands();
    denied(
        &mut window,
        PrivilegedRequest::Rename {
            path: "/opt/x".into(),
            new_name: "y".into(),
        },
    );
    window
        .app
        .click(role(Role::Button).name("Dismiss"))
        .settle();
    assert!(!window.shows(text("You don't have permission for this")));
    assert!(window.job_commands().is_empty());
}

/// Submits `job` and has the scheduler refuse it for lack of permission.
fn refuse(window: &mut Window, job: Job) {
    window.answer(|cx, store| {
        crate::app::file_jobs::submit(cx, store, job, crate::app::file_jobs::Purpose::Plain);
    });
    window.job_commands();
    let id = JobId::next();
    events(
        window,
        vec![
            JobUpdate::Submitted(id),
            JobUpdate::Event(JobEvent::Failed {
                id,
                error: JobError::Io {
                    path: "/opt/photo.jpg".into(),
                    source: io::Error::from_raw_os_error(13),
                },
                needs_privilege: true,
            }),
            JobUpdate::Event(JobEvent::Finished {
                id,
                outcome: Outcome::Failed,
                undo: None,
            }),
        ],
    );
}

#[test]
fn a_refused_copy_to_several_folders_runs_one_request_for_each() {
    let mut window = window();
    let (one, two) = (window.dir("Downloads/one"), window.dir("Downloads/two"));
    let transfer = |name: &str, to: &std::path::Path| crate::jobs::Transfer {
        from: window.dir("Downloads").join(name),
        to: to.join(name),
    };
    let job = Job::Copy(vec![
        transfer("a", &one),
        transfer("b", &two),
        transfer("c", &one),
    ]);
    refuse(&mut window, job);
    authenticate(&mut window);
    let commands = window.job_commands();
    let destinations: Vec<_> = commands
        .iter()
        .map(|command| match command {
            JobCommand::Elevate(PrivilegedRequest::Copy {
                sources,
                destination,
                ..
            }) => (sources.len(), destination.clone()),
            other => panic!("unexpected {other:?}"),
        })
        .collect();
    assert_eq!(
        destinations,
        [(2, one.to_path_buf()), (1, two.to_path_buf())]
    );
}

#[test]
fn a_refused_trash_offers_to_delete_permanently_as_administrator() {
    let mut window = window();
    let photo = window.dir("Downloads").join("photo.jpg");
    refuse(&mut window, Job::Trash(vec![photo.clone()]));
    assert!(window.shows(text("You don't have permission for this")));
    authenticate(&mut window);
    assert!(matches!(
        window.job_commands().as_slice(),
        [JobCommand::Elevate(PrivilegedRequest::Delete { paths })] if *paths == [photo.clone()]
    ));
}

#[test]
fn a_refused_restore_runs_as_root_and_moves_the_entry_back() {
    let mut window = window();
    let photo = window.dir("Downloads").join("photo.jpg");
    let trash = window.home.path().join("Trash");
    let item = TrashedItem {
        trash: trash.clone().into(),
        name: "photo.jpg".into(),
        info: TrashInfo {
            original: photo.clone(),
            deleted_at: None,
        },
        is_dir: false,
        size: None,
    };
    refuse(&mut window, Job::Restore(vec![item]));
    authenticate(&mut window);
    assert!(matches!(
        window.job_commands().as_slice(),
        [JobCommand::Elevate(PrivilegedRequest::Restore { items })]
            if items.len() == 1
                && items[0].trashed == trash.join("files/photo.jpg")
                && items[0].info == trash.join("info/photo.jpg.trashinfo")
                && items[0].original == photo
    ));
}

#[test]
fn a_refused_empty_trash_stays_a_plain_error() {
    let mut window = window();
    refuse(&mut window, Job::EmptyTrash);
    assert!(!window.shows(text("You don't have permission for this")));
}

#[test]
fn an_unreadable_folder_opens_as_administrator_and_stays_read_only() {
    let mut window = window();
    let home = window.answer(|cx, store| store.dir(cx));
    window.answer(|cx, store| {
        apply_ops(
            cx,
            store,
            vec![FilesOp::Fail {
                dir: home.clone(),
                ticket: Ticket::next(),
                error: Errno::ACCESS,
            }],
        );
    });
    assert!(window.shows(text("Open the folder as administrator?")));
    window
        .app
        .click(role(Role::Button).name("Authenticate"))
        .settle();
    assert!(matches!(
        window.job_commands().as_slice(),
        [JobCommand::Elevate(PrivilegedRequest::List { dir })] if dir.as_os_str() == home.as_os_str()
    ));
    let entry = ListedEntry {
        name: std::ffi::OsString::from("secret.txt"),
        is_dir: false,
        is_symlink: false,
        size: 42,
        modified: None,
    };
    events(
        &mut window,
        vec![JobUpdate::ElevatedListed {
            dir: home.clone(),
            result: Ok(vec![entry]),
        }],
    );
    assert!(window.app.exists(window.entry("secret.txt")));
    window.app.settle();
    let segments = window.answer(|cx, store| crate::views::location_bar::segment_labels(cx, store));
    assert!(segments.iter().any(|label| label == "administrator"));
    window.click("secret.txt").key("Delete");
    assert!(window.job_commands().is_empty());
}
