//! A folder read as administrator can be browsed, but nothing in it changes.

use std::path::Path;

use crownui::prelude::Cx;

use crate::state::Store;

/// Shows why nothing changes when one of `dirs` is the folder read as administrator, and
/// returns whether it is.
pub fn refuse_changes(cx: &mut Cx, store: Store, dirs: &[&Path]) -> bool {
    let refused = store.folder.with(cx, |folder| {
        folder.read_only() && dirs.iter().any(|dir| *dir == &**folder.dir())
    });
    if refused {
        store.toasts.show(cx, "This folder is read-only");
    }
    refused
}
