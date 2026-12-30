//! The window: the root that starts the workers, the pure shell tests drive,
//! and the handlers that turn input into navigation, selection and edits.

pub mod actions;
pub mod clipboard;
pub mod config_sync;
pub mod conflicts;
pub mod deleting;
pub mod drag_drop;
pub mod drive_worker;
pub mod drives;
pub mod editing;
pub mod file_jobs;
#[cfg(test)]
mod fixtures;
pub mod keys;
pub mod listing;
pub mod navigation;
pub mod open_plan;
pub mod opener;
pub mod opening;
pub mod path_suggestions;
#[cfg(feature = "connect")]
pub mod peer_worker;
pub mod peers;
pub mod pinning;
pub mod privilege;
pub mod properties;
pub mod quick_look;
pub mod read_only;
pub mod root;
pub mod search;
pub mod selection;
pub mod shell;
pub mod spring_load;
pub mod storage;
pub mod tagging;
pub mod tasks;
#[cfg(test)]
mod tests;
pub mod thumbnails;
pub mod type_ahead;
pub mod unlock;
pub mod virtual_folder;
pub mod zoom;

pub use root::root;
pub use shell::shell;
