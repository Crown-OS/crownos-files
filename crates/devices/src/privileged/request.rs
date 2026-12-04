use std::{ffi::OsString, path::PathBuf};

use serde::{Deserialize, Serialize};

use crate::{
    jobs::{ConflictPolicy, JobKind},
    util::path_bytes,
};

/// One operation for the privileged helper. Paths are absolute.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PrivilegedRequest {
    Copy {
        #[serde(with = "path_bytes::list")]
        sources: Vec<PathBuf>,
        #[serde(with = "path_bytes")]
        destination: PathBuf,
        on_conflict: ConflictPolicy,
    },
    Move {
        #[serde(with = "path_bytes::list")]
        sources: Vec<PathBuf>,
        #[serde(with = "path_bytes")]
        destination: PathBuf,
        on_conflict: ConflictPolicy,
    },
    Delete {
        #[serde(with = "path_bytes::list")]
        paths: Vec<PathBuf>,
    },
    CreateFolder {
        #[serde(with = "path_bytes")]
        parent: PathBuf,
        #[serde(with = "path_bytes")]
        name: OsString,
    },
    Rename {
        #[serde(with = "path_bytes")]
        path: PathBuf,
        #[serde(with = "path_bytes")]
        new_name: OsString,
    },
    Chmod {
        #[serde(with = "path_bytes::list")]
        paths: Vec<PathBuf>,
        mode: u32,
    },
    Restore {
        items: Vec<RestoredItem>,
    },
    /// Adds or removes `tag` on each of `paths`, writing their extended
    /// attributes as root.
    Tag {
        #[serde(with = "path_bytes::list")]
        paths: Vec<PathBuf>,
        tag: String,
        add: bool,
    },
    /// Reads the entries of `dir`, for a folder the caller may not open.
    List {
        #[serde(with = "path_bytes")]
        dir: PathBuf,
    },
}

/// One entry of a [`PrivilegedRequest::Restore`]: what to move back, and
/// the `.trashinfo` file to remove once it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestoredItem {
    /// The entry in the trash can's `files/`.
    #[serde(with = "path_bytes")]
    pub trashed: PathBuf,
    /// Its `.trashinfo` file in `info/`.
    #[serde(with = "path_bytes")]
    pub info: PathBuf,
    /// Where it came from, and goes back to.
    #[serde(with = "path_bytes")]
    pub original: PathBuf,
}

impl PrivilegedRequest {
    /// The kind of background job this is; `None` for instant operations.
    pub fn job_kind(&self) -> Option<JobKind> {
        match self {
            Self::Copy { .. } => Some(JobKind::Copy),
            Self::Move { .. } => Some(JobKind::Move),
            Self::Delete { .. } => Some(JobKind::Delete),
            Self::Restore { .. } => Some(JobKind::Restore),
            Self::CreateFolder { .. } | Self::Rename { .. } | Self::Chmod { .. } => None,
            Self::List { .. } | Self::Tag { .. } => None,
        }
    }

    /// The path errors are reported against when no other is known.
    pub fn primary_path(&self) -> Option<&PathBuf> {
        match self {
            Self::Copy { destination, .. } | Self::Move { destination, .. } => Some(destination),
            Self::Delete { paths } | Self::Chmod { paths, .. } | Self::Tag { paths, .. } => {
                paths.first()
            }
            Self::CreateFolder { parent, .. } => Some(parent),
            Self::Rename { path, .. } => Some(path),
            Self::Restore { items } => items.first().map(|item| &item.original),
            Self::List { dir } => Some(dir),
        }
    }
}
