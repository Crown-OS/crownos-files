//! A job failed for lack of permission: the window offers to run it again
//! through the pkexec helper, which asks for the password first.

use std::path::{Path, PathBuf};

use crownui::prelude::{Cx, Runtime};

use crate::{
    app::file_jobs::submit_elevated,
    jobs::{ConflictPolicy, Job, Transfer},
    state::Store,
};
use crownos_files_devices::privileged::{PrivilegedRequest, RestoredItem};

/// The callout's message and what "Authenticate" runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElevationPrompt {
    pub message: String,
    /// One request for each folder a job was writing to; polkit keeps the
    /// authorization, so only the first asks for the password.
    pub requests: Vec<PrivilegedRequest>,
}

/// The helper's requests doing what `job` did, for the jobs it can run: one for each
/// destination folder of a copy or a move, and a permanent delete for the trash, which cannot
/// be done as root without putting root-owned files in the user's trash. Empty when the helper
/// cannot run the job.
pub fn privileged_requests(job: &Job) -> Vec<PrivilegedRequest> {
    match job {
        Job::Copy(transfers) => {
            per_destination(transfers, |sources, destination| PrivilegedRequest::Copy {
                sources,
                destination,
                on_conflict: ConflictPolicy::KeepBoth,
            })
        }
        Job::Move(transfers) => {
            per_destination(transfers, |sources, destination| PrivilegedRequest::Move {
                sources,
                destination,
                on_conflict: ConflictPolicy::KeepBoth,
            })
        }
        Job::Delete(paths) | Job::Trash(paths) => vec![PrivilegedRequest::Delete {
            paths: paths.clone(),
        }],
        Job::Restore(items) if !items.is_empty() => {
            let items = items
                .iter()
                .map(|item| RestoredItem {
                    trashed: item.file_path(),
                    info: item.info_path(),
                    original: item.info.original.clone(),
                })
                .collect();
            vec![PrivilegedRequest::Restore { items }]
        }
        Job::Restore(_) | Job::DeleteFromTrash(_) | Job::EmptyTrash => Vec::new(),
    }
}

/// Splits `transfers` by the folder they go to, keeping their names; empty when one of them
/// is renamed on the way, which the helper cannot do.
fn per_destination(
    transfers: &[Transfer],
    request: impl Fn(Vec<PathBuf>, PathBuf) -> PrivilegedRequest,
) -> Vec<PrivilegedRequest> {
    let mut groups: Vec<(PathBuf, Vec<PathBuf>)> = Vec::new();
    for transfer in transfers {
        let Some(destination) = transfer.to.parent() else {
            return Vec::new();
        };
        if transfer.to.file_name() != transfer.from.file_name() {
            return Vec::new();
        }
        match groups.iter_mut().find(|(dir, _)| dir == destination) {
            Some((_, sources)) => sources.push(transfer.from.clone()),
            None => groups.push((destination.to_path_buf(), vec![transfer.from.clone()])),
        }
    }
    groups
        .into_iter()
        .map(|(destination, sources)| request(sources, destination))
        .collect()
}

/// Shows the "Authenticate" callout for `job`, or just the error when the
/// helper cannot run it.
pub fn offer_privileges(cx: &mut Cx, store: Store, job: Job, error: String) {
    let requests = privileged_requests(&job);
    if requests.is_empty() {
        store.toasts.show(cx, error);
        return;
    }
    let message = match job {
        Job::Trash(_) => format!(
            "{error}. Authenticating deletes the items permanently, as administrator, instead of moving them to the Trash."
        ),
        _ => error,
    };
    store
        .elevation
        .set(cx, Some(ElevationPrompt { message, requests }));
}

/// Offers to open an unreadable folder as administrator; the helper lists it
/// read-only once the user authenticates.
pub fn offer_elevated_listing(runtime: &mut Runtime, store: Store, dir: &Path) {
    let prompt = ElevationPrompt {
        message: "Open the folder as administrator?".to_string(),
        requests: vec![PrivilegedRequest::List {
            dir: dir.to_path_buf(),
        }],
    };
    store.elevation.set(runtime, Some(prompt));
}

/// Shows the "Authenticate" callout for an instant `request` (rename, new folder) that was
/// refused for lack of permission.
pub fn offer_request(cx: &mut Cx, store: Store, request: PrivilegedRequest, error: String) {
    let prompt = ElevationPrompt {
        message: error,
        requests: vec![request],
    };
    store.elevation.set(cx, Some(prompt));
}

/// How many top-level items `request` works on, as its toasts count them.
fn request_items(request: &PrivilegedRequest) -> usize {
    match request {
        PrivilegedRequest::Copy { sources, .. } | PrivilegedRequest::Move { sources, .. } => {
            sources.len()
        }
        PrivilegedRequest::Delete { paths } => paths.len(),
        PrivilegedRequest::Restore { items } => items.len(),
        _ => 0,
    }
}

/// "Authenticate": runs the failed job again as root.
pub fn authenticate(runtime: &mut Runtime, store: Store) {
    if let Some(prompt) = store.elevation.get(runtime) {
        store.elevation.set(runtime, None);
        for request in prompt.requests {
            let (kind, items) = (request.job_kind(), request_items(&request));
            submit_elevated(runtime, store, request, kind, items);
        }
    }
}

pub fn dismiss_privileges(runtime: &mut Runtime, store: Store) {
    if store.elevation.with(runtime, Option::is_some) {
        store.elevation.set(runtime, None);
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn copy(sources: &[&str], destination: &str) -> PrivilegedRequest {
        PrivilegedRequest::Copy {
            sources: sources.iter().map(PathBuf::from).collect(),
            destination: destination.into(),
            on_conflict: ConflictPolicy::KeepBoth,
        }
    }

    #[test]
    fn copies_and_moves_into_one_folder_run_as_root() {
        let job = Job::copy_into(
            [PathBuf::from("/home/u/a"), PathBuf::from("/home/u/b")],
            Path::new("/opt"),
        );
        assert_eq!(
            privileged_requests(&job),
            [copy(&["/home/u/a", "/home/u/b"], "/opt")]
        );
        let duplicate = Job::duplicate([PathBuf::from("/opt/x")]);
        assert_eq!(privileged_requests(&duplicate), [copy(&["/opt/x"], "/opt")]);
        let moved = Job::move_into([PathBuf::from("/home/u/a")], Path::new("/opt"));
        assert!(matches!(
            privileged_requests(&moved).as_slice(),
            [PrivilegedRequest::Move { destination, .. }] if destination == Path::new("/opt")
        ));
    }

    #[test]
    fn a_job_for_several_folders_gets_one_request_for_each() {
        let transfer = |from: &str, to: &str| Transfer {
            from: from.into(),
            to: to.into(),
        };
        let job = Job::Copy(vec![
            transfer("/home/u/a", "/opt/a"),
            transfer("/home/u/b", "/srv/b"),
            transfer("/home/u/c", "/opt/c"),
        ]);
        assert_eq!(
            privileged_requests(&job),
            [
                copy(&["/home/u/a", "/home/u/c"], "/opt"),
                copy(&["/home/u/b"], "/srv"),
            ]
        );
    }

    #[test]
    fn a_renamed_transfer_is_not_offered() {
        let job = Job::Copy(vec![Transfer {
            from: "/home/u/a".into(),
            to: "/opt/a (2)".into(),
        }]);
        assert!(privileged_requests(&job).is_empty());
    }

    #[test]
    fn delete_and_trash_run_as_a_permanent_delete_and_the_rest_of_the_trash_does_not() {
        let delete = PrivilegedRequest::Delete {
            paths: vec!["/opt/x".into()],
        };
        assert_eq!(
            privileged_requests(&Job::Delete(vec!["/opt/x".into()])),
            std::slice::from_ref(&delete)
        );
        assert_eq!(
            privileged_requests(&Job::Trash(vec!["/opt/x".into()])),
            [delete]
        );
        assert!(privileged_requests(&Job::EmptyTrash).is_empty());
        assert!(privileged_requests(&Job::DeleteFromTrash(Vec::new())).is_empty());
        assert!(privileged_requests(&Job::Restore(Vec::new())).is_empty());
    }

    #[test]
    fn request_items_count_what_the_toast_counts() {
        assert_eq!(request_items(&copy(&["/a", "/b"], "/opt")), 2);
        assert_eq!(
            request_items(&PrivilegedRequest::Delete {
                paths: vec!["/a".into()]
            }),
            1
        );
        assert_eq!(
            request_items(&PrivilegedRequest::Rename {
                path: "/a".into(),
                new_name: "b".into()
            }),
            0
        );
    }
}
