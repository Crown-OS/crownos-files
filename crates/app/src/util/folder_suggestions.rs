//! The folders that the path field suggests for the text typed so far.

use std::{fs, path::Path};

use crate::util::typed_path::resolve_typed_path;

const MOST_SUGGESTIONS: usize = 8;

/// Folders that continue `typed`, each written with the same start as `typed` and a trailing
/// `/`, so that each one can complete the text.
///
/// The name after the deepest folder of `typed` that exists is compared with the folders in it.
/// Names that start with it are suggested. When there are none, names near enough to be a
/// typing mistake are suggested instead, so that a wrong path still leads to a folder. Hidden
/// folders show only for a name that starts with `.`.
pub fn folder_suggestions(typed: &str, cwd: &Path, home: Option<&Path>) -> Vec<String> {
    if typed == "~" {
        return vec!["~/".to_owned()];
    }
    let (base, partial) = split_at_existing_folder(typed, cwd, home);
    let Ok(entries) = fs::read_dir(resolve_typed_path(base, home, cwd)) else {
        return Vec::new();
    };
    let shows_hidden = partial.starts_with('.');
    let names = entries
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| shows_hidden || !name.starts_with('.'));
    ranked(names, partial)
        .into_iter()
        .take(MOST_SUGGESTIONS)
        .map(|name| format!("{base}{name}/"))
        .collect()
}

/// `typed` followed by the rest of `folder`, when `folder` starts with `typed` in any case. The
/// typed text stays as it is, so that the rest can show after it.
pub fn completion_of(typed: &str, folder: &str) -> Option<String> {
    let mut folder_chars = folder.char_indices();
    for typed_char in typed.chars() {
        let (_, folder_char) = folder_chars.next()?;
        if !typed_char.to_lowercase().eq(folder_char.to_lowercase()) {
            return None;
        }
    }
    let rest = folder_chars
        .next()
        .map_or("", |(start, _)| &folder[start..]);
    Some(format!("{typed}{rest}"))
}

/// The start of `typed` up to the deepest folder that exists, and the name after it.
fn split_at_existing_folder<'a>(
    typed: &'a str,
    cwd: &Path,
    home: Option<&Path>,
) -> (&'a str, &'a str) {
    let base_end = typed
        .match_indices('/')
        .map(|(slash, _)| slash + 1)
        .take_while(|&end| resolve_typed_path(&typed[..end], home, cwd).is_dir())
        .last()
        .unwrap_or(0);
    let partial = typed[base_end..].split('/').next().unwrap_or_default();
    (&typed[..base_end], partial)
}

fn ranked(names: impl Iterator<Item = String>, partial: &str) -> Vec<String> {
    let partial = partial.to_lowercase();
    let mut scored: Vec<(usize, String, String)> = names
        .filter_map(|name| {
            let folded = name.to_lowercase();
            closeness(&folded, &partial).map(|score| (score, folded, name))
        })
        .collect();
    scored.sort();
    let completes_typed_name = scored.first().is_some_and(|(score, ..)| *score == 0);
    scored
        .into_iter()
        .take_while(|(score, ..)| !completes_typed_name || *score == 0)
        .map(|(_, _, name)| name)
        .collect()
}

/// 0 for a name that starts with `partial`, or a larger number for a name that is only a few
/// edits away from it. Both texts are lowercase. Names shorter than three characters are too
/// short to guess a mistake from.
fn closeness(name: &str, partial: &str) -> Option<usize> {
    if name.starts_with(partial) {
        return Some(0);
    }
    let length = partial.chars().count();
    if length < 3 {
        return None;
    }
    let start: String = name.chars().take(length).collect();
    let distance = edit_distance(&start, partial).min(edit_distance(name, partial));
    (distance <= length / 3).then_some(1 + distance)
}

/// The number of single-character edits that turn `from` into `to`: an insertion, a deletion,
/// a change, or a swap of two characters next to each other.
fn edit_distance(from: &str, to: &str) -> usize {
    let (from, to): (Vec<char>, Vec<char>) = (from.chars().collect(), to.chars().collect());
    let mut table = vec![vec![0; to.len() + 1]; from.len() + 1];
    for (row, cells) in table.iter_mut().enumerate() {
        cells[0] = row;
    }
    for (column, cell) in table[0].iter_mut().enumerate() {
        *cell = column;
    }
    for row in 1..=from.len() {
        for column in 1..=to.len() {
            let changed = usize::from(from[row - 1] != to[column - 1]);
            let mut best = (table[row - 1][column] + 1)
                .min(table[row][column - 1] + 1)
                .min(table[row - 1][column - 1] + changed);
            let swapped = row > 1
                && column > 1
                && from[row - 1] == to[column - 2]
                && from[row - 2] == to[column - 1];
            if swapped {
                best = best.min(table[row - 2][column - 2] + 1);
            }
            table[row][column] = best;
        }
    }
    table[from.len()][to.len()]
}

#[cfg(test)]
mod tests {
    use std::fs::create_dir_all;

    use tempfile::TempDir;

    use super::*;

    fn home() -> std::io::Result<TempDir> {
        let home = tempfile::tempdir()?;
        for folder in [
            "Documents",
            "Downloads",
            "Desktop",
            "Music",
            ".config",
            "Documents/Launch",
        ] {
            create_dir_all(home.path().join(folder))?;
        }
        std::fs::write(home.path().join("Draft.txt"), "")?;
        Ok(home)
    }

    fn suggested(home: &TempDir, typed: &str) -> Vec<String> {
        folder_suggestions(typed, home.path(), Some(home.path()))
    }

    #[test]
    fn folders_that_start_with_the_typed_name_complete_it() -> std::io::Result<()> {
        let home = home()?;
        assert_eq!(suggested(&home, "~/Do"), ["~/Documents/", "~/Downloads/"]);
        assert_eq!(suggested(&home, "~/doc"), ["~/Documents/"]);
        Ok(())
    }

    #[test]
    fn a_trailing_slash_lists_every_visible_folder_inside() -> std::io::Result<()> {
        let home = home()?;
        assert_eq!(
            suggested(&home, "~/"),
            ["~/Desktop/", "~/Documents/", "~/Downloads/", "~/Music/"]
        );
        assert_eq!(suggested(&home, "~/Documents/"), ["~/Documents/Launch/"]);
        Ok(())
    }

    #[test]
    fn a_mistyped_name_suggests_the_folders_it_is_close_to() -> std::io::Result<()> {
        let home = home()?;
        assert_eq!(suggested(&home, "~/Dowloads"), ["~/Downloads/"]);
        assert_eq!(suggested(&home, "~/Muisc/Old"), ["~/Music/"]);
        Ok(())
    }

    #[test]
    fn a_path_that_names_nothing_close_suggests_nothing() -> std::io::Result<()> {
        let home = home()?;
        assert!(suggested(&home, "~/Videos").is_empty());
        Ok(())
    }

    #[test]
    fn hidden_folders_show_only_for_a_dot() -> std::io::Result<()> {
        let home = home()?;
        assert_eq!(suggested(&home, "~/.c"), ["~/.config/"]);
        Ok(())
    }

    #[test]
    fn a_relative_name_completes_from_the_open_folder() -> std::io::Result<()> {
        let home = home()?;
        assert_eq!(suggested(&home, "Mu"), ["Music/"]);
        Ok(())
    }

    #[test]
    fn a_completion_keeps_the_typed_case_and_adds_the_rest_of_the_folder() {
        assert_eq!(
            completion_of("~/doc", "~/Documents/").as_deref(),
            Some("~/documents/")
        );
        assert_eq!(
            completion_of("~/Doc", "~/Documents/").as_deref(),
            Some("~/Documents/")
        );
        assert_eq!(completion_of("~/Mu", "~/Documents/"), None);
    }

    #[test]
    fn edit_distance_counts_single_character_edits() {
        assert_eq!(edit_distance("downloads", "dowloads"), 1);
        assert_eq!(edit_distance("music", "muisc"), 1);
        assert_eq!(edit_distance("", "abc"), 3);
    }
}
