//! What a typed path means: `~` is the home folder, a relative path starts at the open folder,
//! and `.` and `..` are worked out from the text, the way a shell shows them.

use std::path::{Component, Path, PathBuf};

/// The path that `typed` names.
pub fn expand(typed: &str, cwd: &Path, home: Option<&Path>) -> PathBuf {
    let joined = match (typed.strip_prefix('~'), home) {
        (Some(rest), Some(home)) if rest.is_empty() || rest.starts_with('/') => {
            home.join(rest.trim_start_matches('/'))
        }
        _ => cwd.join(typed),
    };
    without_dots(&joined)
}

/// The folder that `typed` names, if there is one.
pub fn folder_at(typed: &str, cwd: &Path, home: Option<&Path>) -> Option<PathBuf> {
    let path = expand(typed, cwd, home);
    path.is_dir().then_some(path)
}

fn without_dots(path: &Path) -> PathBuf {
    let mut clean = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                clean.pop();
            }
            other => clean.push(other),
        }
    }
    clean
}

#[cfg(test)]
mod tests {
    use super::*;

    const CWD: &str = "/home/alex/Documents";
    const HOME: &str = "/home/alex";

    fn expanded(typed: &str) -> PathBuf {
        expand(typed, Path::new(CWD), Some(Path::new(HOME)))
    }

    #[test]
    fn a_tilde_starts_at_home() {
        assert_eq!(expanded("~"), Path::new(HOME));
        assert_eq!(expanded("~/Music"), Path::new("/home/alex/Music"));
    }

    #[test]
    fn a_relative_path_starts_at_the_open_folder() {
        assert_eq!(expanded("Launch"), Path::new("/home/alex/Documents/Launch"));
        assert_eq!(
            expanded("./Launch"),
            Path::new("/home/alex/Documents/Launch")
        );
        assert_eq!(expanded("../Music"), Path::new("/home/alex/Music"));
    }

    #[test]
    fn an_absolute_path_ignores_the_open_folder() {
        assert_eq!(expanded("/usr/share/../lib"), Path::new("/usr/lib"));
    }

    #[test]
    fn a_name_that_only_starts_with_a_tilde_is_relative() {
        assert_eq!(expanded("~notes"), Path::new("/home/alex/Documents/~notes"));
    }
}
