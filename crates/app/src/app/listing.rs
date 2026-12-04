//! Keeping the current [`Folder`] in step with the engine and the view
//! options, and telling the views when to redraw.

use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::sync::Arc;

use compact_str::CompactString;
use crownos_files_devices::{privileged::ListedEntry, tags::SearchQuery};
use crownui::prelude::Runtime;
use rustix::io::Errno;

use crate::{
    app::{editing::start_rename, privilege::offer_elevated_listing, tagging::tagged_names},
    model::{
        dir_stamp::DirStamp,
        entry::{Entry, EntryExtra},
        files_op::FilesOp,
        filter::Filter,
        stat::{Stat, StatFlags},
        timestamp::Timestamp,
        view_options::ViewOptions,
    },
    state::Store,
};

/// What to do with an entry the moment it is listed: one just renamed or created.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AfterChange {
    Select(CompactString),
    Rename(CompactString),
}

/// Applies a burst of engine changes to the current folder and the cached ones.
pub fn apply_ops(runtime: &mut Runtime, store: Store, ops: Vec<FilesOp>) {
    let current = store.dir(runtime);
    let mut changed = false;
    let mut relisted = false;
    for op in FilesOp::merge(ops) {
        let denied = matches!(
            &op,
            FilesOp::Fail {
                error: Errno::ACCESS | Errno::PERM,
                ..
            }
        );
        if *op.dir() == current {
            let sized = matches!(op, FilesOp::Size { .. });
            let applied = store.folder.update(runtime, |folder| {
                let before = folder.revision();
                folder.apply(op);
                folder.revision() != before
            });
            changed |= applied;
            relisted |= applied && !sized;
            if denied && applied {
                offer_elevated_listing(runtime, store, &current);
            }
        } else {
            store.history.update(runtime, |history| {
                if let Some(folder) = history.get_mut(op.dir()) {
                    folder.apply(op);
                }
            });
        }
    }
    if relisted {
        store.tagging.forget(runtime);
    }
    if changed {
        publish(runtime, store);
        resolve_after_change(runtime, store);
    }
}

/// The view options the toolbar and config ask for, with the search box's filter.
pub fn view_options(runtime: &mut Runtime, store: Store) -> ViewOptions {
    let query = store.query.get(runtime);
    let search = SearchQuery::parse(&query);
    let filter = if search.has_tags() {
        Some(Filter::among(
            &search.text,
            tagged_names(runtime, store, &search),
        ))
    } else {
        Filter::new(&query)
    };
    ViewOptions {
        sort: store.sort.get(runtime),
        show_hidden: store.show_hidden.get(runtime),
        filter,
    }
}

/// Re-sorts and re-filters the current folder after a view option changed.
pub fn reorder(runtime: &mut Runtime, store: Store) {
    let view = view_options(runtime, store);
    store.folder.update(runtime, |folder| {
        folder.set_sort(view.sort);
        folder.set_show_hidden(view.show_hidden);
        folder.set_filter(view.filter);
        folder.refresh_order();
    });
    publish(runtime, store);
}

/// Tells every view the listing changed.
pub fn publish(runtime: &mut Runtime, store: Store) {
    let count = store.folder.with(runtime, |folder| folder.len());
    if store.count.with_untracked(runtime, |known| *known != count) {
        store.count.set(runtime, count);
    }
    store.revision.update(runtime, |revision| *revision += 1);
    store
        .selection_rev
        .update(runtime, |revision| *revision += 1);
}

/// Selects (or starts renaming) the entry an earlier action is waiting for, once it is listed.
pub fn resolve_after_change(runtime: &mut Runtime, store: Store) {
    let Some(pending) = store.after_change.with(runtime, Clone::clone) else {
        return;
    };
    let (AfterChange::Select(name) | AfterChange::Rename(name)) = &pending;
    let Some(position) = store
        .folder
        .with(runtime, |folder| folder.position_of(name))
    else {
        return;
    };
    store.after_change.update(runtime, |slot| *slot = None);
    store.folder.update(runtime, |folder| {
        folder.select_only(position);
        folder.set_cursor(position);
    });
    store
        .selection_rev
        .update(runtime, |revision| *revision += 1);
    store.scroll.ensure_visible(runtime, position);
    if matches!(pending, AfterChange::Rename(_)) {
        start_rename(runtime, store, position);
    }
}

/// Adopts the listing the privileged helper read in `dir`, read-only: the
/// user may look, through the helper, but not change the folder.
pub fn adopt_elevated_listing(
    runtime: &mut Runtime,
    store: Store,
    dir: Arc<Path>,
    entries: Vec<ListedEntry>,
) {
    let adopted = store.folder.update(runtime, |folder| {
        if *folder.dir() == dir {
            folder.adopt_elevated(
                entries.into_iter().map(listed_entry).collect(),
                stamp_of(&dir),
            );
            true
        } else {
            false
        }
    });
    if adopted {
        publish(runtime, store);
        resolve_after_change(runtime, store);
    }
}

/// The [`Entry`] a privileged [`ListedEntry`] stands for, with read-only
/// permissions: the helper owns any change from here.
fn listed_entry(entry: ListedEntry) -> Entry {
    let ListedEntry {
        name,
        is_dir,
        is_symlink,
        size,
        modified,
    } = entry;
    let mut flags = StatFlags::empty();
    flags.set(StatFlags::SYMLINK, is_symlink);
    flags.set(StatFlags::HIDDEN, name.as_bytes().first() == Some(&b'.'));
    let stat = Stat {
        len: if is_dir { 0 } else { size },
        modified: modified
            .map(|seconds| Timestamp::from_parts(seconds, 0))
            .unwrap_or_default(),
        mode: if is_dir { 0o040555 } else { 0o100444 },
        flags,
        ..Stat::default()
    };
    let raw_name = if name.to_str().is_none() {
        Some(name.clone().into_boxed_os_str())
    } else {
        None
    };
    Entry::new(
        CompactString::from(name.to_string_lossy().as_ref()),
        stat,
        EntryExtra::new(None, raw_name),
    )
}

/// The stamp of `dir`, best-effort: an unreadable folder may not even stat.
fn stamp_of(dir: &Path) -> DirStamp {
    let Ok(metadata) = fs::metadata(dir) else {
        return DirStamp {
            modified: Timestamp::default(),
            changed: Timestamp::default(),
            len: 0,
            inode: 0,
            device: 0,
        };
    };
    DirStamp {
        modified: Timestamp::from_parts(metadata.mtime(), metadata.mtime_nsec() as u32),
        changed: Timestamp::from_parts(metadata.ctime(), metadata.ctime_nsec() as u32),
        len: metadata.len(),
        inode: metadata.ino(),
        device: metadata.dev(),
    }
}
