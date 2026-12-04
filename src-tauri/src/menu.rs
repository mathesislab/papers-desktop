//! The menu bar of the app (macOS), shown while the main window is open. Its
//! items are the commands of the main window, which reach its page also
//! while the PDF view has the keys; ⌘W closes the paper in front, as the page
//! decides, not the window. Undo and Redo are the library's in the main window (the page decides:
//! in a field they are the field's); in another window, the field's. The zoom items are the text size of the other
//! windows; in the main window, the page decides: the PDF in front zooms,
//! else the text size.

use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSEventModifierFlags};
use objc2_foundation::NSString;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Emitter, Manager, Webview, Wry};

use crate::PANEL;
use crate::main_window::MAIN;
use crate::settings::{Settings, Toggle, Toggles};

/// the commands that lead to the fields and lists of the page, which take
/// the keys back from the PDF view
const ZOOM_IN: &str = "Zoom In";
const NEXT_VIEW: &str = "Show Next View";
const PREVIOUS_VIEW: &str = "Show Previous View";
const TO_PAGE: &[&str] = &[
    "add",
    "find",
    "papers",
    "library",
    "feeds",
    "search",
    "next-tab",
    "previous-tab",
    "show-next-tab",
    "show-previous-tab",
    "show-next-view",
    "show-previous-view",
    "back",
    "forward",
];

/// The item of the app menu of the command line tool: *Install Command Line
/// Tool…*, else, once installed, *Command Line Tool…*, which shows it in the
/// settings (`cli_tool`).
struct CliItem(MenuItem<Wry>);

const CLI: &str = "cli";

fn cli_text(installed: bool) -> &'static str {
    if installed { "Command Line Tool…" } else { "Install Command Line Tool…" }
}

/// The item of the command line tool as it is.
pub fn sync_cli(app: &AppHandle, installed: bool) {
    if let Some(item) = app.try_state::<CliItem>() {
        let _ = item.0.set_text(cli_text(installed));
    }
}

/// The item of the command line tool chosen: installs it, else shows it in the settings.
fn cli(app: &AppHandle) {
    if crate::cli_tool::current_status().installed() {
        crate::settings_window(app, Some("advanced"));
    } else {
        crate::cli_tool::install_from_menu(app);
    }
}

/// The items of the Window menu that follow the switches (`Toggle`): Window → Feeds and Search, there
/// only while their tab is shown; Show Feeds Tab, Show Search Tab, Feeds Side View and Library Side
/// View, ticked as their switch is (the Feeds one there while the
/// Feeds tab is shown). The id of a ticked item
/// is its switch's name.
struct ToggleItems {
    feeds: MenuItem<Wry>,
    search: MenuItem<Wry>,
    feeds_tab: CheckMenuItem<Wry>,
    search_tab: CheckMenuItem<Wry>,
    feeds_beside: CheckMenuItem<Wry>,
    library_beside: CheckMenuItem<Wry>,
}

pub fn setup(app: &AppHandle, settings: &Settings) -> tauri::Result<()> {
    let separator = || PredefinedMenuItem::separator(app);
    // a command of the main window: its id is the name the page knows
    let item = |id: &str, text: &str, keys: &str| -> tauri::Result<MenuItem<Wry>> {
        MenuItem::with_id(app, id, text, true, Some(keys))
    };
    // a command whose key no accelerator gives: set once the menu is made (`set_keys`)
    let unkeyed = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    let check = |toggle: Toggle, text: &str| {
        CheckMenuItem::with_id(app, toggle.as_str(), text, true, false, None::<&str>)
    };
    let toggles = ToggleItems {
        feeds: item("feeds", "Feeds", "CmdOrCtrl+3")?,
        search: item("search", "Search", "CmdOrCtrl+4")?,
        feeds_tab: check(Toggle::FeedsTab, "Show Feeds Tab")?,
        search_tab: check(Toggle::SearchTab, "Show Search Tab")?,
        feeds_beside: check(Toggle::FeedsBeside, "Feeds Side View")?,
        library_beside: check(Toggle::LibraryBeside, "Library Side View")?,
    };
    let cli_item = CliItem(MenuItem::with_id(
        app,
        CLI,
        cli_text(crate::cli_tool::current_status().installed()),
        true,
        None::<&str>,
    )?);
    let menu = Menu::with_items(
        app,
        &[
            &Submenu::with_items(
                app,
                "Papers",
                true,
                &[
                    &PredefinedMenuItem::about(app, None, None)?,
                    &separator()?,
                    &MenuItem::with_id(app, "settings", "Settings…", true, Some("CmdOrCtrl+,"))?,
                    &cli_item.0,
                    &separator()?,
                    &PredefinedMenuItem::services(app, None)?,
                    &separator()?,
                    &PredefinedMenuItem::hide(app, None)?,
                    &PredefinedMenuItem::hide_others(app, None)?,
                    &PredefinedMenuItem::show_all(app, None)?,
                    &separator()?,
                    &PredefinedMenuItem::quit(app, None)?,
                ],
            )?,
            &Submenu::with_items(
                app,
                "File",
                true,
                &[
                    &item("add", "Add…", "CmdOrCtrl+N")?,
                    &separator()?,
                    &MenuItem::with_id(app, "new-bib", "New .bib…", true, None::<&str>)?,
                    &MenuItem::with_id(app, "import", "Import into Library…", true, None::<&str>)?,
                    &item("export", "Export…", "CmdOrCtrl+Shift+E")?,
                    &separator()?,
                    &MenuItem::with_id(app, "close", "Close", true, Some("CmdOrCtrl+W"))?,
                ],
            )?,
            &Submenu::with_items(
                app,
                "Edit",
                true,
                &[
                    &item("undo", "Undo", "CmdOrCtrl+Z")?,
                    &item("redo", "Redo", "CmdOrCtrl+Shift+Z")?,
                    &separator()?,
                    &PredefinedMenuItem::cut(app, None)?,
                    &PredefinedMenuItem::copy(app, None)?,
                    &PredefinedMenuItem::paste(app, None)?,
                    &PredefinedMenuItem::select_all(app, None)?,
                    &separator()?,
                    &item("find", "Find", "CmdOrCtrl+F")?,
                ],
            )?,
            &Submenu::with_items(
                app,
                "View",
                true,
                &[
                    &item("sidebar", "Show or Hide the Sidebar", "CmdOrCtrl+Alt+S")?,
                    &item("details", "Show or Hide the Side View", "CmdOrCtrl+Alt+I")?,
                    &separator()?,
                    &item("zoom-in", ZOOM_IN, "CmdOrCtrl+=")?,
                    &item("zoom-out", "Zoom Out", "CmdOrCtrl+-")?,
                    &item("zoom-fit", "Actual Size", "CmdOrCtrl+0")?,
                    &separator()?,
                    &item("back", "Back", "CmdOrCtrl+[")?,
                    &item("forward", "Forward", "CmdOrCtrl+]")?,
                ],
            )?,
            &Submenu::with_items(
                app,
                "Window",
                true,
                &[
                    &PredefinedMenuItem::minimize(app, None)?,
                    &PredefinedMenuItem::maximize(app, None)?,
                    &separator()?,
                    &item("papers", "Open Papers", "CmdOrCtrl+1")?,
                    &item("library", "Library", "CmdOrCtrl+2")?,
                    &toggles.feeds,
                    &toggles.search,
                    &item("next-tab", "Next Tab", "Ctrl+Tab")?,
                    &item("previous-tab", "Previous Tab", "Ctrl+Shift+Tab")?,
                    &separator()?,
                    &item("show-next-tab", "Show Next Tab", "CmdOrCtrl+Shift+]")?,
                    &item(
                        "show-previous-tab",
                        "Show Previous Tab",
                        "CmdOrCtrl+Shift+[",
                    )?,
                    &unkeyed("show-next-view", NEXT_VIEW)?,
                    &unkeyed("show-previous-view", PREVIOUS_VIEW)?,
                    &separator()?,
                    &toggles.library_beside,
                    &toggles.feeds_tab,
                    &toggles.feeds_beside,
                    &toggles.search_tab,
                ],
            )?,
        ],
    )?;
    app.set_menu(menu)?;
    app.manage(toggles);
    app.manage(cli_item);
    sync(app, &settings.elsewhere.toggles);
    set_keys(app);
    app.on_menu_event(|app, event| match event.id().as_ref() {
        "close" => close(app),
        "settings" => crate::settings_window(app, None),
        "new-bib" => crate::welcome_window(app, Some("new")),
        // the Library tab, whose Import… chooses the file and the .bib
        "import" => crate::settings_window(app, Some("library")),
        CLI => cli(app),
        id => match id.parse::<Toggle>() {
            Ok(toggle) => flip(app, toggle),
            Err(()) => command(app, id),
        },
    });
    Ok(())
}

/// A ticked item of the Window menu: its switch the other way.
fn flip(app: &AppHandle, toggle: Toggle) {
    let Ok(toggles) = crate::toggle::toggles(app) else {
        return;
    };
    if crate::toggle::set_toggle(app.clone(), toggle, !toggles.get(toggle)).is_err() {
        // not written: the tick back as the switch is
        sync(app, &toggles);
    }
}

/// The items of the switches as they are.
pub fn sync(app: &AppHandle, toggles: &Toggles) {
    if let Some(items) = app.try_state::<ToggleItems>() {
        let _ = items.feeds.set_enabled(toggles.feeds_tab);
        let _ = items.search.set_enabled(toggles.search_tab);
        let _ = items.feeds_tab.set_checked(toggles.feeds_tab);
        let _ = items.search_tab.set_checked(toggles.search_tab);
        let _ = items.feeds_beside.set_enabled(toggles.feeds_tab);
        let _ = items.feeds_beside.set_checked(toggles.feeds_beside);
        let _ = items.library_beside.set_checked(toggles.library_beside);
    }
}

/// The keys of the items that an accelerator cannot give, set once the menu is made: the accelerator
/// of a menu item here is a key, which cannot be `+` (it is `=`) nor `§`, the key left of 1 on a
/// keyboard of ISO.
/// - View → Zoom In shows ⌘+, as Safari's does. AppKit does not match ⌘= to it: that key reaches
///   the page, which zooms in as well (`onkeydown` of the library, `zoomStep`).
/// - Window → Show Next View and Show Previous View: ⌘§ and ⌘± (⌘⇧§), as ⌘` goes through the
///   windows of an app.
const KEYS: &[(&str, &str)] = &[(ZOOM_IN, "+"), (NEXT_VIEW, "§"), (PREVIOUS_VIEW, "±")];

fn set_keys(app: &AppHandle) {
    let _ = app.run_on_main_thread(|| {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let Some(menu) = NSApplication::sharedApplication(mtm).mainMenu() else {
            return;
        };
        for top in menu.itemArray() {
            let Some(submenu) = top.submenu() else {
                continue;
            };
            for item in submenu.itemArray() {
                let title = item.title().to_string();
                if let Some((_, key)) = KEYS.iter().find(|(t, _)| *t == title) {
                    item.setKeyEquivalent(&NSString::from_str(key));
                    item.setKeyEquivalentModifierMask(NSEventModifierFlags::Command);
                }
            }
        }
    });
}

/// ⌘W: the paper in front of the main window, else the window in front;
/// the panel hides.
fn close(app: &AppHandle) {
    let windows = app.webview_windows();
    let Some(window) = windows.values().find(|w| w.is_focused().unwrap_or(false)) else {
        return;
    };
    match window.label() {
        MAIN => {
            let _ = window.emit("command", "close");
        }
        PANEL => crate::hide(app),
        _ => {
            let _ = window.close();
        }
    }
}

/// Undo and Redo: the main window's page decides (the last change of the library, or the field's
/// own); in another window the field in focus does it.
fn undo_redo(app: &AppHandle, name: &str) {
    let windows = app.webview_windows();
    let Some(window) = windows.values().find(|w| w.is_focused().unwrap_or(false)) else {
        return;
    };
    if window.label() == MAIN {
        let _ = window.emit("command", name);
    } else {
        let _ = window.eval(format!("document.execCommand('{name}')"));
    }
}

/// A command for the main window, when it is in front.
fn command(app: &AppHandle, name: &str) {
    if matches!(name, "undo" | "redo") {
        return undo_redo(app, name);
    }
    if let Some(window) = app.get_webview_window(MAIN)
        && window.is_focused().unwrap_or(false)
    {
        if TO_PAGE.contains(&name) {
            let webview: &Webview = window.as_ref();
            let _ = webview.set_focus();
        }
        let _ = window.emit("command", name);
    } else if let Some(steps) = match name {
        "zoom-in" => Some(1),
        "zoom-out" => Some(-1),
        "zoom-fit" => Some(0),
        _ => None,
    } {
        let _ = crate::text_size::step(app, steps);
    }
}
