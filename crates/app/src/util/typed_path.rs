//! A path typed in the location bar or the search box: `~` and relative
//! paths resolve against the home folder and the current folder.

use std::path::{Path, PathBuf};

/// What `typed` points to: `~` expands to `home`, a relative path resolves
/// against `cwd`, an absolute path stands as it is.
pub fn resolve_typed_path(typed: &str, home: Option<&Path>, cwd: &Path) -> PathBuf {
    let path = match typed
        .strip_prefix('~')
        .filter(|rest| rest.is_empty() || rest.starts_with('/'))
    {
        Some(rest) => match home {
            Some(home) => home.join(rest.trim_start_matches('/')),
            None => PathBuf::from(typed),
        },
        None => {
            let path = PathBuf::from(typed);
            if path.is_absolute() {
                path
            } else {
                cwd.join(path)
            }
        }
    };
    path.canonicalize().unwrap_or(path)
}

pub fn folder_at(typed: &str, cwd: &Path, home: Option<&Path>) -> Option<PathBuf> {
    let path = resolve_typed_path(typed, home, cwd);
    path.is_dir().then_some(path)
}

/// Whether `typed` names a path rather than a search word.
pub fn looks_like_path(typed: &str) -> bool {
    typed.starts_with('/')
        || typed.starts_with('~')
        || typed.starts_with("./")
        || typed.starts_with("../")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tilde_expands_to_the_home_folder() {
        // Roots that must not exist on any host: `resolve_typed_path`
        // canonicalizes what exists, which would change these assertions.
        let home = Path::new("/nonexistent-crownui-test/home/aditya");
        let cwd = Path::new("/nonexistent-crownui-test/home/aditya/Documents");
        assert_eq!(
            resolve_typed_path("~/Downloads", Some(home), cwd),
            PathBuf::from("/nonexistent-crownui-test/home/aditya/Downloads")
        );
        assert_eq!(
            resolve_typed_path("~", Some(home), cwd),
            PathBuf::from("/nonexistent-crownui-test/home/aditya")
        );
    }

    #[test]
    fn a_relative_path_resolves_against_the_current_folder() {
        let cwd = Path::new("/nonexistent-crownui-test/home/aditya/Documents");
        assert_eq!(
            resolve_typed_path("../src", None, cwd),
            PathBuf::from("/nonexistent-crownui-test/home/aditya/Documents/../src")
        );
        assert_eq!(resolve_typed_path("/etc", None, cwd), PathBuf::from("/etc"));
    }

    #[test]
    fn only_paths_look_like_paths() {
        assert!(looks_like_path("/etc"));
        assert!(looks_like_path("~/Downloads"));
        assert!(looks_like_path("./src"));
        assert!(looks_like_path("../src"));
        assert!(!looks_like_path("report"));
        assert!(!looks_like_path(""));
    }
}
