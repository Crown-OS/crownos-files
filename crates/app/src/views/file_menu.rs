//! The right-click menu: entry actions over a selection, folder actions
//! over the empty area, the trash's own actions, and the "Open With", "Tags"
//! and "Send to" pages.

use crownconfig::ViewMode;
use crownui::{
    kit::{
        MenuRowOptions, context_menu_at, icons, menu_header, menu_item, menu_item_disabled,
        menu_separator, menu_submenu,
    },
    prelude::{AnyView, Cx, Listeners, Runtime, Semantic, Styled, View, keyed, vstack},
};

use crate::{
    app::{
        actions::{new_folder, rename_cursor, set_view_mode, toggle_hidden},
        clipboard::{copy_selection, cut_selection, duplicate_selection, paste},
        deleting::{delete_selection, empty_trash, restore_selection, trash_selection},
        opening::{MenuApp, choose_app, open_selection, open_with, request_menu_apps},
        peers::Peer,
        properties::show_properties,
        quick_look::toggle_quick_look,
        selection::select_all,
        tagging::selection_tags,
        virtual_folder::VirtualFolder,
    },
    state::Store,
    views::{send_menu_page::send_items, tag_menu_page::tag_items},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuPage {
    Main,
    OpenWith,
    Tags,
    SendTo,
}

/// What can be done in the open folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FolderAbilities {
    /// What is in it can be renamed, moved or deleted.
    changes_entries: bool,
    /// New files and folders can go into it.
    takes_files: bool,
    has_entries: bool,
    has_trash: bool,
}

/// What the menu shows, rebuilt whenever it changes.
#[derive(Debug, Clone, PartialEq, Eq)]
struct MenuContent {
    has_selection: bool,
    page: MenuPage,
    in_trash: bool,
    abilities: FolderAbilities,
    apps: Option<Vec<MenuApp>>,
    tags: Vec<(String, bool)>,
    peers: Vec<Peer>,
}

/// Opens the menu where the pointer last went down.
pub fn open_menu(cx: &mut Cx, store: Store) {
    let at = store.pointer.with(cx, |pointer| *pointer);
    store.menu_page.set(cx, MenuPage::Main);
    store.menu.set(cx, Some(at));
    request_menu_apps(cx, store);
}

pub fn file_menu(store: Store) -> impl View {
    context_menu_at(store.menu, move || {
        keyed(
            move |runtime: &mut Runtime| content(runtime, store),
            move |_, content: MenuContent| {
                let items = match (content.page, content.has_selection, content.in_trash) {
                    (MenuPage::OpenWith, _, _) => open_with_items(store, content.apps),
                    (MenuPage::Tags, _, _) => tag_items(store, content.tags),
                    (MenuPage::SendTo, _, _) => send_items(store, content.peers),
                    (MenuPage::Main, true, true) => trash_items(store),
                    (MenuPage::Main, true, false) => entry_items(store, content.abilities),
                    (MenuPage::Main, false, in_trash) => {
                        folder_items(store, in_trash, content.abilities)
                    }
                };
                vstack(items).items_stretch()
            },
        )
        .flex_col()
        .items_stretch()
    })
}

fn content(runtime: &mut Runtime, store: Store) -> MenuContent {
    store.selection_rev.get(runtime);
    let page = store.menu_page.get(runtime);
    let virtual_folder = store.cwd.with(runtime, |dir| VirtualFolder::of(dir));
    let changes_entries = !store.folder.with(runtime, |folder| folder.read_only());
    MenuContent {
        has_selection: store
            .folder
            .with(runtime, |folder| !folder.selection().is_empty()),
        page,
        in_trash: virtual_folder == Some(VirtualFolder::Trash),
        abilities: FolderAbilities {
            changes_entries,
            takes_files: changes_entries && virtual_folder.is_none(),
            has_entries: store.count.get(runtime) > 0,
            has_trash: store.trash_items.with(runtime, |items| !items.is_empty()),
        },
        apps: match page {
            MenuPage::OpenWith => store.opening.menu_apps.get(runtime),
            _ => None,
        },
        tags: match page {
            MenuPage::Tags => {
                store.tagging.revision.get(runtime);
                selection_tags(runtime, store)
            }
            _ => Vec::new(),
        },
        peers: match page {
            MenuPage::SendTo => store.peers.reachable(runtime),
            _ => Vec::new(),
        },
    }
}

fn item(label: &str, icon: &'static str, store: Store, run: fn(&mut Cx, Store)) -> AnyView {
    item_if(true, label, icon, None, store, run)
}

/// A row that runs `run`, dimmed and inert unless `enabled`.
fn item_if(
    enabled: bool,
    label: &str,
    icon: &'static str,
    shortcut: Option<&str>,
    store: Store,
    run: fn(&mut Cx, Store),
) -> AnyView {
    let row = menu_item(label).leading_icon(icon);
    match shortcut {
        Some(shortcut) => row.shortcut_hint(shortcut),
        None => row,
    }
    .disabled(!enabled)
    .on_click(move |cx, _| run(cx, store))
    .boxed()
}

/// A row that turns the menu to `page`, keeping it open.
fn page_item(label: &str, icon: &'static str, store: Store, page: MenuPage) -> AnyView {
    menu_submenu(label)
        .leading_icon(icon)
        .on_click(move |cx, event| {
            event.stop_propagation();
            store.menu_page.set(cx, page);
        })
        .boxed()
}

/// The first row of every page, back to the main one.
pub fn back_item(store: Store) -> AnyView {
    menu_item("Back")
        .leading_icon(icons::CHEVRON_LEFT)
        .on_click(move |cx, event| {
            event.stop_propagation();
            store.menu_page.set(cx, MenuPage::Main);
        })
        .boxed()
}

fn open_items(store: Store) -> [AnyView; 2] {
    [
        menu_item("Open")
            .leading_icon(icons::EXTERNAL_LINK)
            .shortcut_hint("Enter")
            .on_click(move |cx, _| open_selection(cx, store))
            .boxed(),
        menu_item("Quick Look")
            .leading_icon(icons::EYE)
            .shortcut_hint("Space")
            .on_click(move |cx, _| toggle_quick_look(cx, store))
            .boxed(),
    ]
}

fn entry_items(store: Store, abilities: FolderAbilities) -> Vec<AnyView> {
    let FolderAbilities {
        changes_entries,
        takes_files,
        ..
    } = abilities;
    let [open, quick_look] = open_items(store);
    vec![
        open,
        page_item("Open With", icons::APP_WINDOW, store, MenuPage::OpenWith),
        quick_look,
        menu_separator().boxed(),
        item_if(
            changes_entries,
            "Cut",
            icons::SCISSORS,
            Some("Ctrl+X"),
            store,
            cut_selection,
        ),
        item_if(
            true,
            "Copy",
            icons::COPY,
            Some("Ctrl+C"),
            store,
            copy_selection,
        ),
        paste_item(store, takes_files),
        menu_separator().boxed(),
        item_if(
            changes_entries,
            "Rename…",
            icons::PENCIL,
            Some("F2"),
            store,
            |cx, store| rename_cursor(cx, store),
        ),
        item_if(
            changes_entries,
            "Duplicate",
            icons::COPY_PLUS,
            None,
            store,
            duplicate_selection,
        ),
        menu_item_disabled("Compress")
            .leading_icon(icons::ARCHIVE)
            .boxed(),
        menu_separator().boxed(),
        page_item("Tags", icons::TAG, store, MenuPage::Tags),
        page_item("Send to", icons::SMARTPHONE, store, MenuPage::SendTo),
        menu_separator().boxed(),
        item_if(
            changes_entries,
            "Move to Trash",
            icons::TRASH_2,
            Some("Delete"),
            store,
            trash_selection,
        ),
        item("Properties", icons::INFO, store, show_properties),
    ]
}

fn paste_item(store: Store, takes_files: bool) -> AnyView {
    item_if(
        takes_files,
        "Paste",
        icons::CLIPBOARD_PASTE,
        Some("Ctrl+V"),
        store,
        paste,
    )
}

fn trash_items(store: Store) -> Vec<AnyView> {
    let [open, quick_look] = open_items(store);
    vec![
        open,
        quick_look,
        menu_separator().boxed(),
        item("Restore", icons::ARCHIVE_RESTORE, store, restore_selection),
        menu_item("Delete Permanently…")
            .leading_icon(icons::TRASH_2)
            .shortcut_hint("Delete")
            .on_click(move |cx, _| delete_selection(cx, store))
            .boxed(),
    ]
}

fn open_with_items(store: Store, apps: Option<Vec<MenuApp>>) -> Vec<AnyView> {
    let mut items = vec![back_item(store), menu_header("Open With").boxed()];
    match apps {
        None => items.push(menu_item_disabled("Looking for applications…").boxed()),
        Some(apps) if apps.is_empty() => {
            items.push(menu_item_disabled("No applications for this type").boxed());
        }
        Some(apps) => items.extend(apps.into_iter().map(|app| {
            let id = app.id;
            menu_item(app.name)
                .leading_icon(icons::APP_WINDOW)
                .on_click(move |cx, _| open_with(cx, store, id.clone()))
                .boxed()
        })),
    }
    items.push(menu_separator().boxed());
    items.push(item(
        "Other Application…",
        icons::LAYOUT_GRID,
        store,
        choose_app,
    ));
    items
}

fn folder_items(store: Store, in_trash: bool, abilities: FolderAbilities) -> Vec<AnyView> {
    let FolderAbilities {
        takes_files,
        has_entries,
        ..
    } = abilities;
    let hidden_label = move |runtime: &mut Runtime| {
        if store.show_hidden.get(runtime) {
            "Hide Hidden Files"
        } else {
            "Show Hidden Files"
        }
    };
    let view_label = move |runtime: &mut Runtime| match store.view_mode.get(runtime) {
        ViewMode::Grid => "View as List",
        ViewMode::List => "View as Icons",
    };
    let mut items = if in_trash {
        vec![item_if(
            abilities.has_trash,
            "Empty Trash",
            icons::TRASH_2,
            None,
            store,
            empty_trash,
        )]
    } else {
        vec![
            item_if(
                takes_files,
                "New Folder",
                icons::FOLDER_PLUS,
                Some("Shift+Ctrl+N"),
                store,
                new_folder,
            ),
            paste_item(store, takes_files),
        ]
    };
    items.extend([
        menu_item("Select All")
            .shortcut_hint("Ctrl+A")
            .disabled(!has_entries)
            .on_click(move |cx, _| select_all(cx, store))
            .boxed(),
        menu_separator().boxed(),
        toggled_item(store, hidden_label, icons::EYE, |cx, store| {
            toggle_hidden(cx, store)
        }),
        toggled_item(store, view_label, icons::LAYOUT_GRID, |cx, store| {
            let next = match store.view_mode.get(cx) {
                ViewMode::Grid => ViewMode::List,
                ViewMode::List => ViewMode::Grid,
            };
            set_view_mode(cx, store, next);
        }),
    ]);
    if !in_trash {
        items.extend([
            menu_separator().boxed(),
            item("Properties", icons::INFO, store, show_properties),
        ]);
    }
    items
}

/// A row whose label follows a setting, e.g. "Show Hidden Files" / "Hide Hidden Files".
fn toggled_item(
    store: Store,
    label: impl Fn(&mut Runtime) -> &'static str + Copy + 'static,
    icon: &'static str,
    run: fn(&mut Cx, Store),
) -> AnyView {
    keyed(label, move |_, label: &'static str| {
        menu_item(label)
            .leading_icon(icon)
            .on_click(move |cx, _| run(cx, store))
    })
    .flex_col()
    .boxed()
}
