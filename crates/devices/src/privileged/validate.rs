use std::{
    ffi::OsStr,
    fs,
    path::{Component, Path, PathBuf},
};

use crate::{
    jobs::validate_name,
    model::trash::{TRASH_FILES_DIR, TRASH_INFO_DIR, TRASH_INFO_SUFFIX},
    privileged::{
        error::ValidationError,
        request::{PrivilegedRequest, RestoredItem},
    },
};

/// Trees the helper never reads or writes in.
const FORBIDDEN_TREES: [&str; 4] = ["/proc", "/sys", "/dev", "/boot/efi"];
const PERMISSION_BITS: u32 = 0o7777;

/// A request whose paths are absolute, canonical and outside protected
/// locations, as only [`validate`] makes them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidRequest(PrivilegedRequest);

impl ValidRequest {
    pub fn request(&self) -> &PrivilegedRequest {
        &self.0
    }

    pub fn into_inner(self) -> PrivilegedRequest {
        self.0
    }
}

/// Resolves every path of `request` and refuses `..`, relative paths, `/`
/// and the top-level folders, and anything in [`FORBIDDEN_TREES`], also when
/// a symlink leads there.
pub fn validate(request: PrivilegedRequest) -> Result<ValidRequest, ValidationError> {
    let valid = match request {
        PrivilegedRequest::Copy {
            sources,
            destination,
            on_conflict,
        } => PrivilegedRequest::Copy {
            sources: entries(&sources)?,
            destination: folder(&destination)?,
            on_conflict,
        },
        PrivilegedRequest::Move {
            sources,
            destination,
            on_conflict,
        } => PrivilegedRequest::Move {
            sources: entries(&sources)?,
            destination: folder(&destination)?,
            on_conflict,
        },
        PrivilegedRequest::Delete { paths } => PrivilegedRequest::Delete {
            paths: entries(&paths)?,
        },
        PrivilegedRequest::CreateFolder { parent, name } => {
            validate_name(&name)?;
            PrivilegedRequest::CreateFolder {
                parent: folder(&parent)?,
                name,
            }
        }
        PrivilegedRequest::Rename { path, new_name } => {
            validate_name(&new_name)?;
            PrivilegedRequest::Rename {
                path: entry(&path)?,
                new_name,
            }
        }
        PrivilegedRequest::Restore { items } => {
            non_empty_paths(items.iter().map(|item| &item.trashed))?;
            PrivilegedRequest::Restore {
                items: items
                    .iter()
                    .map(|item| {
                        let (trashed, info) = trashed_entry(item)?;
                        Ok(RestoredItem {
                            trashed,
                            info,
                            original: original(&item.original)?,
                        })
                    })
                    .collect::<Result<_, ValidationError>>()?,
            }
        }
        PrivilegedRequest::List { dir } => PrivilegedRequest::List { dir: folder(&dir)? },
        PrivilegedRequest::Tag { paths, tag, add } => {
            validate_name(OsStr::new(&tag))?;
            PrivilegedRequest::Tag {
                paths: entries(&paths)?,
                tag,
                add,
            }
        }
        PrivilegedRequest::Chmod { paths, mode } => {
            non_empty(&paths)?;
            PrivilegedRequest::Chmod {
                paths: paths
                    .iter()
                    .map(|path| target(path))
                    .collect::<Result<_, _>>()?,
                mode: mode & PERMISSION_BITS,
            }
        }
    };
    Ok(ValidRequest(valid))
}

fn entries(paths: &[PathBuf]) -> Result<Vec<PathBuf>, ValidationError> {
    non_empty(paths)?;
    paths.iter().map(|path| entry(path)).collect()
}

fn non_empty(paths: &[PathBuf]) -> Result<(), ValidationError> {
    if paths.is_empty() {
        return Err(ValidationError::Empty);
    }
    Ok(())
}

fn non_empty_paths<'a>(
    mut paths: impl Iterator<Item = &'a PathBuf>,
) -> Result<(), ValidationError> {
    if paths.next().is_none() {
        return Err(ValidationError::Empty);
    }
    Ok(())
}

/// A trashed entry and its info file, laid out as the trash specification says:
/// `<trash>/files/<name>` and `<trash>/info/<name>.trashinfo`. A restore cannot move or
/// delete anything else.
fn trashed_entry(item: &RestoredItem) -> Result<(PathBuf, PathBuf), ValidationError> {
    let trashed = entry(&item.trashed)?;
    let info = entry(&item.info)?;
    let trash_folder = trashed
        .parent()
        .filter(|files| files.file_name() == Some(OsStr::new(TRASH_FILES_DIR)))
        .and_then(Path::parent);
    let expected_info = trash_folder
        .zip(trashed.file_name())
        .map(|(trash_folder, name)| {
            let mut info_name = name.to_os_string();
            info_name.push(TRASH_INFO_SUFFIX);
            trash_folder.join(TRASH_INFO_DIR).join(info_name)
        });
    if expected_info.as_ref() != Some(&info) {
        return Err(ValidationError::NotInTrash(trashed));
    }
    Ok((trashed, info))
}

/// Where a trashed entry goes back to: it does not exist yet (that is the
/// point), so only the lexical and forbidden checks apply.
fn original(path: &Path) -> Result<PathBuf, ValidationError> {
    ensure_lexically_safe(path)?;
    ensure_changeable(path)?;
    Ok(path.to_path_buf())
}

/// The entry itself, its folder resolved: a symlink stays the link.
fn entry(path: &Path) -> Result<PathBuf, ValidationError> {
    let (parent, name) = split(path)?;
    let entry = canonical(parent)?.join(name);
    fs::symlink_metadata(&entry).map_err(unreachable(&entry))?;
    ensure_changeable(&entry)?;
    Ok(entry)
}

/// What the path leads to, symlinks followed.
fn target(path: &Path) -> Result<PathBuf, ValidationError> {
    ensure_lexically_safe(path)?;
    let target = canonical(path)?;
    ensure_changeable(&target)?;
    Ok(target)
}

/// A folder to create things in.
fn folder(path: &Path) -> Result<PathBuf, ValidationError> {
    ensure_lexically_safe(path)?;
    let folder = canonical(path)?;
    if !folder.is_dir() {
        return Err(ValidationError::NotADirectory(folder));
    }
    ensure_outside_forbidden(&folder)?;
    Ok(folder)
}

fn split(path: &Path) -> Result<(&Path, &OsStr), ValidationError> {
    ensure_lexically_safe(path)?;
    match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) => Ok((parent, name)),
        _ => Err(ValidationError::Forbidden(path.to_path_buf())),
    }
}

fn ensure_lexically_safe(path: &Path) -> Result<(), ValidationError> {
    if !path.is_absolute() {
        return Err(ValidationError::NotAbsolute(path.to_path_buf()));
    }
    if path.components().any(|part| part == Component::ParentDir) {
        return Err(ValidationError::ParentComponent(path.to_path_buf()));
    }
    Ok(())
}

/// Refuses `/`, the folders right under it, and the forbidden trees.
fn ensure_changeable(path: &Path) -> Result<(), ValidationError> {
    if path.parent().is_none_or(|parent| parent == Path::new("/")) {
        return Err(ValidationError::Forbidden(path.to_path_buf()));
    }
    ensure_outside_forbidden(path)
}

fn ensure_outside_forbidden(path: &Path) -> Result<(), ValidationError> {
    if FORBIDDEN_TREES.iter().any(|tree| path.starts_with(tree)) {
        return Err(ValidationError::Forbidden(path.to_path_buf()));
    }
    Ok(())
}

fn canonical(path: &Path) -> Result<PathBuf, ValidationError> {
    fs::canonicalize(path).map_err(unreachable(path))
}

fn unreachable(path: &Path) -> impl FnOnce(std::io::Error) -> ValidationError + '_ {
    move |source| ValidationError::Unreachable {
        path: path.to_path_buf(),
        source,
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;
    use crownos_files_core::jobs::ConflictPolicy;

    fn delete(path: impl Into<PathBuf>) -> Result<ValidRequest, ValidationError> {
        validate(PrivilegedRequest::Delete {
            paths: vec![path.into()],
        })
    }

    #[test]
    fn a_restore_validates_the_trash_paths_and_the_original() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        std::fs::create_dir_all(root.join("trash/files")).unwrap();
        std::fs::create_dir_all(root.join("trash/info")).unwrap();
        std::fs::write(root.join("trash/files/note.txt"), b"x").unwrap();
        std::fs::write(root.join("trash/info/note.txt.trashinfo"), b"x").unwrap();
        let item = |original: &std::path::Path| RestoredItem {
            trashed: root.join("trash/files/note.txt"),
            info: root.join("trash/info/note.txt.trashinfo"),
            original: original.to_path_buf(),
        };

        // A missing trash entry, an empty list and a protected original are refused.
        assert!(matches!(
            validate(PrivilegedRequest::Restore {
                items: vec![RestoredItem {
                    trashed: root.join("trash/files/gone.txt"),
                    ..item(&root.join("home/note.txt"))
                }],
            }),
            Err(ValidationError::Unreachable { .. })
        ));
        assert!(matches!(
            validate(PrivilegedRequest::Restore { items: vec![] }),
            Err(ValidationError::Empty)
        ));
        assert!(matches!(
            validate(PrivilegedRequest::Restore {
                items: vec![item(std::path::Path::new("/proc/note.txt"))],
            }),
            Err(ValidationError::Forbidden(_))
        ));

        // An info file that is not the entry's own is refused.
        std::fs::write(root.join("trash/info/other.txt.trashinfo"), b"x").unwrap();
        assert!(matches!(
            validate(PrivilegedRequest::Restore {
                items: vec![RestoredItem {
                    info: root.join("trash/info/other.txt.trashinfo"),
                    ..item(&root.join("home/note.txt"))
                }],
            }),
            Err(ValidationError::NotInTrash(_))
        ));

        // The original does not exist yet; its parent does not have to either.
        let original = root.join("home/later/note.txt");
        let valid = validate(PrivilegedRequest::Restore {
            items: vec![item(&original)],
        })
        .unwrap();
        assert_eq!(
            valid.request(),
            &PrivilegedRequest::Restore {
                items: vec![item(&original)],
            }
        );
    }

    #[test]
    fn refuses_relative_parent_and_protected_paths() {
        assert!(matches!(
            delete("etc/x"),
            Err(ValidationError::NotAbsolute(_))
        ));
        assert!(matches!(
            delete("/tmp/../etc"),
            Err(ValidationError::ParentComponent(_))
        ));
        assert!(matches!(delete("/"), Err(ValidationError::Forbidden(_))));
        assert!(matches!(delete("/usr"), Err(ValidationError::Forbidden(_))));
        assert!(matches!(
            delete("/proc/self"),
            Err(ValidationError::Forbidden(_))
        ));
        assert!(matches!(
            delete("/sys/kernel"),
            Err(ValidationError::Forbidden(_))
        ));
        assert!(matches!(
            delete("/dev/null"),
            Err(ValidationError::Forbidden(_))
        ));
        assert!(matches!(
            validate(PrivilegedRequest::Delete { paths: vec![] }),
            Err(ValidationError::Empty)
        ));
        let into_dev = validate(PrivilegedRequest::Copy {
            sources: vec!["/etc/hostname".into()],
            destination: "/dev".into(),
            on_conflict: ConflictPolicy::Skip,
        });
        assert!(matches!(into_dev, Err(ValidationError::Forbidden(_))));
    }

    #[test]
    fn symlinks_cannot_escape_into_protected_places() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        symlink("/proc", root.join("proc_link")).unwrap();
        symlink("/", root.join("root_link")).unwrap();
        symlink("/dev", root.join("dev_link")).unwrap();
        assert!(matches!(
            delete(root.join("proc_link/self")),
            Err(ValidationError::Forbidden(path)) if path == Path::new("/proc/self")
        ));
        let chmod_root = validate(PrivilegedRequest::Chmod {
            paths: vec![root.join("root_link")],
            mode: 0o777,
        });
        assert!(matches!(chmod_root, Err(ValidationError::Forbidden(_))));
        let into_dev = validate(PrivilegedRequest::CreateFolder {
            parent: root.join("dev_link"),
            name: "x".into(),
        });
        assert!(matches!(into_dev, Err(ValidationError::Forbidden(_))));
        let link_itself = delete(root.join("root_link")).unwrap();
        assert_eq!(
            link_itself.request(),
            &PrivilegedRequest::Delete {
                paths: vec![root.join("root_link")]
            }
        );
    }

    #[test]
    fn resolves_folders_and_checks_names_and_modes() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        std::fs::create_dir(root.join("real")).unwrap();
        std::fs::write(root.join("real/file"), b"x").unwrap();
        symlink(root.join("real"), root.join("alias")).unwrap();
        let moved = validate(PrivilegedRequest::Move {
            sources: vec![root.join("alias/file")],
            destination: root.join("alias"),
            on_conflict: ConflictPolicy::Replace,
        })
        .unwrap();
        assert_eq!(
            moved.into_inner(),
            PrivilegedRequest::Move {
                sources: vec![root.join("real/file")],
                destination: root.join("real"),
                on_conflict: ConflictPolicy::Replace,
            }
        );
        let bad_name = validate(PrivilegedRequest::Rename {
            path: root.join("real/file"),
            new_name: "a/b".into(),
        });
        assert!(matches!(bad_name, Err(ValidationError::InvalidName(_))));
        let not_dir = validate(PrivilegedRequest::CreateFolder {
            parent: root.join("real/file"),
            name: "x".into(),
        });
        assert!(matches!(not_dir, Err(ValidationError::NotADirectory(_))));
        assert!(matches!(
            delete(root.join("missing")),
            Err(ValidationError::Unreachable { .. })
        ));
        let chmod = validate(PrivilegedRequest::Chmod {
            paths: vec![root.join("alias")],
            mode: 0o170_755,
        })
        .unwrap();
        assert!(matches!(
            chmod.request(),
            PrivilegedRequest::Chmod { mode: 0o755, .. }
        ));
    }
}
