//! Restoring trashed entries as root: the helper half of a refused restore from the Trash.

use std::{
    fs,
    path::{Path, PathBuf},
};

use tokio_util::sync::CancellationToken;

use crate::{
    jobs::{Claim, error::AtPath, unique_name},
    privileged::{
        error::ValidationError,
        frame::HelperFailure,
        helper::{Caller, adopt},
        request::RestoredItem,
    },
};

/// Moves each entry back to where it came from and removes its `.trashinfo` file. A name that
/// is taken again at the original place keeps both, as the other requests do.
pub fn restore(
    items: Vec<RestoredItem>,
    caller: Caller,
    cancel: &CancellationToken,
) -> Result<Vec<PathBuf>, HelperFailure> {
    items
        .into_iter()
        .map(|item| restore_item(item, caller, cancel))
        .collect()
}

fn restore_item(
    item: RestoredItem,
    caller: Caller,
    cancel: &CancellationToken,
) -> Result<PathBuf, HelperFailure> {
    let RestoredItem {
        trashed,
        info,
        original,
    } = item;
    let (Some(parent), Some(name)) = (original.parent(), original.file_name()) else {
        return Err(ValidationError::Forbidden(original).into());
    };
    create_missing_folders(parent, caller, cancel)?;
    let is_folder = fs::symlink_metadata(&trashed).is_ok_and(|metadata| metadata.is_dir());
    let claim = if is_folder { Claim::Dir } else { Claim::File };
    let restored = unique_name(parent, name, claim).at(parent)?;
    fs::rename(&trashed, &restored).at(&trashed)?;
    // The entry is back; an info file left behind only lists nothing in the Trash.
    let _ = fs::remove_file(&info);
    Ok(restored)
}

/// Creates the folders missing on the way to `dir`. They belong to the caller when the
/// folder that holds them does.
fn create_missing_folders(
    dir: &Path,
    caller: Caller,
    cancel: &CancellationToken,
) -> Result<(), HelperFailure> {
    let Some(first_missing) = dir
        .ancestors()
        .take_while(|ancestor| fs::symlink_metadata(ancestor).is_err())
        .last()
    else {
        return Ok(());
    };
    fs::create_dir_all(dir).at(dir)?;
    adopt(caller, first_missing, cancel)?;
    Ok(())
}
