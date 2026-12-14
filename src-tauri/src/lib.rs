mod added;
mod cli_tool;
mod compare;
mod downloads;
mod feeds;
mod fetch;
#[cfg(target_os = "macos")]
mod focus;
mod hotkey;
mod identifier;
mod input;
mod library;
mod main_window;
#[cfg(target_os = "macos")]
mod menu;
#[cfg(test)]
mod properties;
mod recent;
mod search;
mod selection;
mod settings;
mod styles;
mod text_size;
mod toggle;
mod update;
mod writer;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{
    Arc, Mutex, MutexGuard, PoisonError, RwLock, RwLockReadGuard,
    RwLockWriteGuard,
};

use added::{Dated, DatesAdded};
use main_window::{Layout, MAIN};
use papers_core::{BibWatch, Cite, Found, Incoming, Item, Library, Matching, Row, TagCount};
use recent::Recent;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use settings::{OpenPdf, SavedSearch, Settings, TextSize};
use styles::Style;
use tauri::image::Image;
use tauri::ipc::Response;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, State, WebviewUrl,
    WebviewWindowBuilder, WindowEvent, Wry,
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_window_state::StateFlags;
use update::{Available, Installed, Updates};
use writer::Writers;

pub(crate) const PANEL: &str = "panel";
const SETTINGS: &str = "settings";
const WELCOME: &str = "welcome";
const MAX_RESULTS: usize = 200;
/// panel size in logical pixels, as in tauri.conf.json; the preview widens it
const PANEL_WIDTH: f64 = 720.0;
const PANEL_HEIGHT: f64 = 460.0;
const PREVIEW_WIDTH: f64 = 500.0;
/// settings window size in logical pixels, before the zoom of the text size
const SETTINGS_WIDTH: f64 = 560.0;
const SETTINGS_HEIGHT: f64 = 760.0;
/// welcome window size in logical pixels, before the zoom of the text size
const WELCOME_WIDTH: f64 = 560.0;
const WELCOME_HEIGHT: f64 = 600.0;
const REPO: &str = "https://github.com/mathesislab/papers-desktop";

/// The library as the panel sees it, sent with the "status" event.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
enum Status {
    Loading,
    /// `libraries`: the .bib files of the settings, in their order, each with why it could not be
    /// read, if it could not (left out of the library)
    Ready { count: usize, libraries: Vec<LibraryFile> },
    /// no .bib file in the settings: the welcome window sets up a library
    NoLibrary,
    Failed { error: String },
}

/// A .bib file of the library, and why it could not be read, if it could not.
#[derive(Debug, Clone, Serialize)]
struct LibraryFile {
    bib: PathBuf,
    error: Option<String>,
}

/// What the copy action puts on the clipboard.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Format {
    Key,
    Pandoc,
    Latex,
    Bibtex,
}

struct AppState {
    settings_path: PathBuf,
    matching: RwLock<Matching>,
    citation_style: RwLock<String>,
    library: RwLock<Library>,
    status: RwLock<Status>,
    /// the .bib files of the library, replaced when the files change
    watches: Mutex<Vec<BibWatch>>,
    /// counts the reloads: one that ends after a newer one started is dropped
    reloads: AtomicU64,
    /// the tray's items that show a hotkey: the panel's, the library's
    hotkey_items: Mutex<Vec<(hotkey::Hotkey, MenuItem<Wry>)>>,
    /// the menu item that tells about an update
    update_item: Mutex<Option<MenuItem<Wry>>>,
    recent: Recent,
    /// when the papers came into the library
    added: DatesAdded,
    layout: Layout,
    writers: Writers,
    /// the text size, the zoom of every window
    text_size: RwLock<TextSize>,
    /// whether the panel shows the preview, which widens it
    preview: AtomicBool,
    /// the folder of the Downloads panel, watched while the panel is shown
    downloads: downloads::Downloads,
    /// the settings window was made over the main window: it closes with it
    settings_on_main: AtomicBool,
    /// the settings tell of the update just installed once the main window,
    /// reopened at start, shows
    settings_after_main: AtomicBool,
    /// the feeds of the Feeds tab, opened at its first command
    feeds: feeds::FeedsState,
    /// the works found in the Search tab, opened at its first command
    search: feeds::Folder,
    /// the Search tab's last query, its journals and works looked up
    resolved: search::LastResolved,
    /// the requests of the feeds and the Search tab, made at the first ask
    requests: Mutex<Option<Arc<feeds::Requests>>>,
}

impl AppState {
    fn item(&self, id: &str) -> Result<Item, String> {
        let library = self.library.reading();
        library
            .get(id)
            .cloned()
            .ok_or_else(|| format!("{id}: not in the library"))
    }
}

/// The matches of a query; without one, the recent papers.
/// The panics of the start, before any page listened, for the page in view
/// to say (papers_guard::untold).
#[papers_guard::command]
fn untold_errors() -> Vec<String> {
    papers_guard::untold()
}

#[papers_guard::command]
fn search(state: State<AppState>, query: String) -> Found {
    let library = state.library.reading();
    if query.trim().is_empty() {
        let hits = state.recent.hits(&library);
        return Found {
            total: hits.len(),
            hits,
            years: Vec::new(),
        };
    }
    let matching = *state.matching.reading();
    library.search(&query, matching, MAX_RESULTS)
}

/// The rows of the table of the main window: all the items. Async: the
/// linked files are looked for.
#[papers_guard::command]
async fn rows(app: AppHandle) -> Vec<Row> {
    app.state::<AppState>().library.reading().rows()
}

/// The ids of the items that match a query, newest first: all the items
/// without one.
#[papers_guard::command]
fn matching(state: State<AppState>, query: String) -> Vec<String> {
    let matching = *state.matching.reading();
    state.library.reading().matching(&query, matching)
}

#[papers_guard::command]
fn tags(state: State<AppState>) -> Vec<TagCount> {
    state.library.reading().tags()
}

/// The groups of items that may be the same paper.
#[papers_guard::command]
fn duplicates(state: State<AppState>) -> Vec<Vec<String>> {
    state.library.reading().duplicates()
}

/// The entries of a BibTeX text to add, and the items that are the same paper.
#[papers_guard::command]
fn incoming(state: State<AppState>, text: String) -> Result<Vec<Incoming>, String> {
    let library = state.library.reading();
    library.incoming(&text).map_err(|e| e.to_string())
}

/// The ids of the items of a .bib file with these keys; the keys not there
/// are left out.
#[papers_guard::command]
fn ids_of(state: State<AppState>, bib: PathBuf, keys: Vec<String>) -> Vec<String> {
    let library = state.library.reading();
    let item = |key: &String| library.find(&bib, key).map(|it| it.id.clone());
    keys.iter().filter_map(item).collect()
}

/// The ids of the recent papers, the last first.
#[papers_guard::command]
fn recent(state: State<AppState>) -> Vec<String> {
    let library = state.library.reading();
    let hits = state.recent.hits(&library);
    hits.into_iter().map(|h| h.item.id).collect()
}

/// The papers with the date they came into the library, the newest first.
#[papers_guard::command]
fn added(state: State<AppState>) -> Vec<Dated> {
    state.added.dated(&state.library.reading())
}

/// A paper opened in the main window: one of the recent papers.
#[papers_guard::command]
fn opened(state: State<AppState>, id: String) -> Result<(), String> {
    state.recent.add(&state.item(&id)?);
    Ok(())
}

/// Write the BibTeX of papers to a .bib file of their own, e.g. the
/// references of a manuscript; returns how many.
#[papers_guard::command]
fn export_bib(state: State<AppState>, ids: Vec<String>, path: PathBuf) -> Result<usize, String> {
    let text = state.library.reading().export(&ids);
    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(ids.len())
}

/// An item, for the details of the main window.
#[papers_guard::command]
fn item(state: State<AppState>, id: String) -> Result<Item, String> {
    state.item(&id)
}

/// The entries closest to a reference, pasted.
#[papers_guard::command]
fn closest(state: State<AppState>, reference: String) -> Found {
    let library = state.library.reading();
    library.closest(&reference, MAX_RESULTS)
}

#[papers_guard::command]
fn status(state: State<AppState>) -> Status {
    state.status.reading().clone()
}

#[papers_guard::command]
fn hide_panel(app: AppHandle) {
    hide(&app);
}

/// The panel's Enter: the PDF of an item where the settings say (`open_pdf`),
/// else its web page.
#[papers_guard::command]
fn open(app: AppHandle, state: State<AppState>, id: String) -> Result<(), String> {
    let item = state.item(&id)?;
    match (item.files.first(), item.link()) {
        (Some(file), _) => open_pdf(&app, &state, &item, file, Settings::load(&state.settings_path)?.open_pdf),
        (None, Some(link)) => {
            app.opener().open_url(link, None::<&str>).map_err(|e| e.to_string())?;
            state.recent.add(&item);
            hide_window(&app);
            Ok(())
        }
        (None, None) => Err(format!("{id}: no file, DOI or URL")),
    }
}

/// The panel's ⌥Enter: the PDF of an item opened the other way than Enter's.
#[papers_guard::command]
fn open_other_way(app: AppHandle, state: State<AppState>, id: String) -> Result<(), String> {
    let item = state.item(&id)?;
    let file = item.files.first().ok_or_else(|| format!("{id}: no file"))?;
    open_pdf(&app, &state, &item, file, Settings::load(&state.settings_path)?.open_pdf.other())
}

/// Where the panel's Enter opens a PDF, which its ⌥Enter says the other way of.
#[papers_guard::command]
fn open_pdf_setting(state: State<AppState>) -> Result<OpenPdf, String> {
    Ok(Settings::load(&state.settings_path)?.open_pdf)
}

/// A PDF of an item from the panel: in a tab of the main window (whose page
/// adds it to the recent papers), else outside the app.
fn open_pdf(app: &AppHandle, state: &AppState, item: &Item, file: &Path, with: OpenPdf) -> Result<(), String> {
    if with == OpenPdf::App {
        main_window::open_paper(app, &item.id);
        return Ok(());
    }
    app.opener()
        .open_path(file.to_string_lossy(), with.program())
        .map_err(|e| e.to_string())?;
    state.recent.add(item);
    hide_window(app);
    Ok(())
}

#[papers_guard::command]
fn open_link(app: AppHandle, state: State<AppState>, id: String) -> Result<(), String> {
    let item = state.item(&id)?;
    let link = item.link().ok_or(format!("{id}: no DOI or URL"))?;
    app.opener()
        .open_url(link, None::<&str>)
        .map_err(|e| e.to_string())?;
    state.recent.add(&item);
    hide_window(&app);
    Ok(())
}

#[papers_guard::command]
fn reveal(app: AppHandle, state: State<AppState>, id: String) -> Result<(), String> {
    let item = state.item(&id)?;
    let file = item.files.first().ok_or(format!("{id}: no file"))?;
    app.opener()
        .reveal_item_in_dir(file)
        .map_err(|e| e.to_string())?;
    state.recent.add(&item);
    hide_window(&app);
    Ok(())
}

/// Copy a citation or the bibtex of an item; returns the text copied.
#[papers_guard::command]
fn copy(
    app: AppHandle,
    state: State<AppState>,
    id: String,
    format: Format,
) -> Result<String, String> {
    let item = state.item(&id)?;
    let text = match format {
        Format::Key => item.cite(Cite::Key),
        Format::Pandoc => item.cite(Cite::Pandoc),
        Format::Latex => item.cite(Cite::Latex),
        Format::Bibtex => state
            .library
            .reading()
            .bibtex(&id)
            .ok_or_else(|| format!("{id}: not in the library"))?,
    };
    app.clipboard()
        .write_text(text.clone())
        .map_err(|e| e.to_string())?;
    state.recent.add(&item);
    Ok(text)
}

/// The PDF of an item that is there: the first of its files that is one.
fn pdf_of(item: &Item) -> Option<&PathBuf> {
    item.files.iter().find(|f| {
        f.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) && f.is_file()
    })
}

/// What `open_pdfs` did: how many PDFs were opened, and how many papers had none.
#[derive(Debug, Serialize)]
struct Opened {
    opened: usize,
    skipped: usize,
}

/// Open the PDFs of papers outside the app: in Preview (`preview`, macOS only), else in the
/// default app of the system. A paper without a PDF is skipped, and counted.
#[papers_guard::command]
fn open_pdfs(app: AppHandle, state: State<AppState>, ids: Vec<String>, preview: bool) -> Result<Opened, String> {
    let with = (preview && cfg!(target_os = "macos")).then_some("Preview");
    let mut done = Opened { opened: 0, skipped: 0 };
    for id in &ids {
        let item = state.item(id)?;
        let Some(pdf) = pdf_of(&item) else {
            done.skipped += 1;
            continue;
        };
        app.opener()
            .open_path(pdf.to_string_lossy(), with)
            .map_err(|e| e.to_string())?;
        state.recent.add(&item);
        done.opened += 1;
    }
    Ok(done)
}

/// What several items are cited by: `[@a; @b]` (Pandoc), `a, b`, `\cite{a,b}`, or their BibTeX
/// one after the other.
fn cited(items: &[Item], format: Format, bibtex: impl Fn(&str) -> Option<String>) -> Result<String, String> {
    let keys: Vec<&str> = items.iter().map(|it| it.key.as_str()).collect();
    Ok(match format {
        Format::Key => keys.join(", "),
        Format::Pandoc => format!("[{}]", keys.iter().map(|k| format!("@{k}")).collect::<Vec<_>>().join("; ")),
        Format::Latex => format!("\\cite{{{}}}", keys.join(",")),
        Format::Bibtex => items
            .iter()
            .map(|it| bibtex(&it.id).ok_or_else(|| format!("{}: not in the library", it.id)))
            .collect::<Result<Vec<_>, _>>()?
            .join("\n\n"),
    })
}

/// Copy the citations or the BibTeX of several items in one text; returns the text copied.
#[papers_guard::command]
fn copy_many(app: AppHandle, state: State<AppState>, ids: Vec<String>, format: Format) -> Result<String, String> {
    let items = ids.iter().map(|id| state.item(id)).collect::<Result<Vec<_>, _>>()?;
    let text = {
        let library = state.library.reading();
        cited(&items, format, |id| library.bibtex(id))?
    };
    app.clipboard()
        .write_text(text.clone())
        .map_err(|e| e.to_string())?;
    for item in &items {
        state.recent.add(item);
    }
    Ok(text)
}

/// What the settings window shows.
#[derive(Serialize)]
struct SettingsView {
    settings: Settings,
    /// the bundled citation styles
    styles: Vec<&'static str>,
    /// the services of *Search online* built in, in the order of the menu
    services: Vec<&'static str>,
    start_at_login: bool,
    /// to write paths with ~
    home: Option<PathBuf>,
}

#[papers_guard::command]
fn get_settings(app: AppHandle, state: State<AppState>) -> Result<SettingsView, String> {
    Ok(SettingsView {
        settings: Settings::load(&state.settings_path)?,
        styles: styles::names(),
        services: papers_feeds::Service::built_in().collect(),
        start_at_login: app.autolaunch().is_enabled().unwrap_or(false),
        home: std::env::home_dir(),
    })
}

/// Save the settings of the settings window, and apply them at once; refused,
/// nothing saved, for a service of the Search tab that cannot be asked.
#[papers_guard::command]
fn save_settings(app: AppHandle, state: State<AppState>, settings: Settings) -> Result<(), String> {
    papers_feeds::check_services(&settings.search_services)?;
    let old = Settings::load(&state.settings_path)?;
    // what is set elsewhere stays as it is: what the window loaded may be stale
    let settings = Settings {
        elsewhere: old.elsewhere.clone(),
        ..settings
    };
    hotkey::apply(&app, &old, &settings)?;
    settings.save(&state.settings_path)?;
    state.saved_settings(&old, &settings);
    if settings.text_size != old.text_size {
        text_size::apply(&app, settings.text_size);
    }
    if (settings.downloads_panel, settings.downloads_dir())
        != (old.downloads_panel, old.downloads_dir())
    {
        state.downloads.apply(&app, &settings);
    }
    settings_changed(&app);
    reload(&app);
    Ok(())
}

/// A .bib file of the library put in the place of another (`to`: Locate…, one that could not be read), or
/// taken out of the library (none: Remove); the other settings stay.
#[papers_guard::command]
fn replace_bib(app: AppHandle, state: State<AppState>, from: PathBuf, to: Option<PathBuf>) -> Result<(), String> {
    let mut settings = Settings::load(&state.settings_path)?;
    settings.bibtex = replaced(&settings.bibtex, &from, to.as_ref());
    // in place of a .bib left out of the likeness, the one located is left out too; one removed, added
    // again later, counts, as any .bib added
    settings.similar_skip = replaced(&settings.similar_skip, &from, to.as_ref());
    settings.save(&state.settings_path)?;
    settings_changed(&app);
    reload(&app);
    Ok(())
}

/// The paths of the settings (~ for the home folder) with `from` replaced by `to`, or taken out
/// (none); one the list has already is there once.
fn replaced(paths: &[PathBuf], from: &Path, to: Option<&PathBuf>) -> Vec<PathBuf> {
    let expanded = |p: &PathBuf| settings::expand(&p.to_string_lossy());
    let mut seen = std::collections::HashSet::new();
    (paths.iter())
        .filter_map(|p| if expanded(p) == from { to.cloned() } else { Some(p.clone()) })
        .filter(|p| seen.insert(expanded(p)))
        .collect()
}

/// Pin tags to the keys 1–9 of the main window; the other settings stay.
#[papers_guard::command]
fn set_pinned_tags(state: State<AppState>, tags: Vec<Option<String>>) -> Result<(), String> {
    let mut settings = Settings::load(&state.settings_path)?;
    settings.elsewhere.pinned_tags = tags;
    settings.save(&state.settings_path)
}

/// The saved searches of the library tab, in the order of the sidebar; the
/// other settings stay.
#[papers_guard::command]
fn set_saved_searches(state: State<AppState>, searches: Vec<SavedSearch>) -> Result<(), String> {
    let mut settings = Settings::load(&state.settings_path)?;
    settings.elsewhere.saved_searches = searches;
    settings.save(&state.settings_path)
}

/// Start the app at login, or not; returns whether it does.
#[papers_guard::command]
fn set_start_at_login(app: AppHandle, on: bool) -> Result<bool, String> {
    let launch = app.autolaunch();
    if on {
        launch.enable()
    } else {
        launch.disable()
    }
    .map_err(|e| e.to_string())?;
    launch.is_enabled().map_err(|e| e.to_string())
}

/// Look for an update now.
#[papers_guard::command]
async fn check_update(app: AppHandle) -> Result<Option<Available>, String> {
    update::check(&app).await
}

/// The update found by the last look, if any.
#[papers_guard::command]
fn found_update(updates: State<Updates>) -> Option<Available> {
    updates.available()
}

/// The update installed just before this start, if any.
#[papers_guard::command]
fn installed_update(updates: State<Updates>) -> Option<Installed> {
    updates.installed()
}

/// The notes of a release, on GitHub.
#[papers_guard::command]
fn release_notes(app: AppHandle, version: String) -> Result<(), String> {
    app.opener()
        .open_url(format!("{REPO}/releases/tag/v{version}"), None::<&str>)
        .map_err(|e| e.to_string())
}

/// Install the update found, and restart.
#[papers_guard::command]
async fn install_update(app: AppHandle) -> Result<(), String> {
    update::install(&app).await
}

/// The settings window, from the panel (⌘,) and the main window; at a
/// section (its id) if named.
#[papers_guard::command]
async fn open_settings(app: AppHandle, section: Option<String>) {
    settings_window(&app, section.as_deref());
}

/// The welcome window, from the File menu, the Library tab of the settings and the main window
/// without a library; at a step if named ("new").
#[papers_guard::command]
async fn open_welcome(app: AppHandle, step: Option<String>) {
    welcome_window(&app, step.as_deref());
}

/// The main window, from the panel (⌘O).
#[papers_guard::command]
async fn open_library(app: AppHandle) {
    main_window::show(&app);
}

/// The Search tab of the main window, searching OpenAlex, from the panel
/// (⌘⇧Enter).
#[papers_guard::command]
async fn search_openalex(app: AppHandle, query: String) {
    main_window::search_openalex(&app, &query);
}

/// The main window with a paper open in it, from the panel (⌘I).
#[papers_guard::command]
async fn open_paper(app: AppHandle, id: String) {
    main_window::open_paper(&app, &id);
}

/// The layout of the main window saved last.
#[papers_guard::command]
fn layout(state: State<AppState>) -> Option<Value> {
    state.layout.load()
}

#[papers_guard::command]
fn save_layout(state: State<AppState>, layout: Value) {
    state.layout.save(&layout);
}

/// The feedback form, from the settings.
#[papers_guard::command]
fn send_feedback(app: AppHandle) -> Result<(), String> {
    feedback(&app)
}

/// Put a text of item `id` on the clipboard, with its HTML for a formatted
/// paste: what the share menu of the preview copies, and the citations.
#[papers_guard::command]
fn copy_text(
    app: AppHandle,
    state: State<AppState>,
    id: String,
    text: String,
    html: Option<String>,
) -> Result<(), String> {
    let item = state.item(&id)?;
    let clipboard = app.clipboard();
    match html {
        Some(html) => clipboard.write_html(html, Some(text)),
        None => clipboard.write_text(text),
    }
    .map_err(|e| e.to_string())?;
    state.recent.add(&item);
    Ok(())
}

/// Forget the recent papers (from the settings).
#[papers_guard::command]
fn clear_recent(state: State<AppState>) {
    state.recent.clear();
}

/// The BibTeX of an item: formatted, or `raw` as written in its .bib file.
#[papers_guard::command]
fn bibtex(state: State<AppState>, id: String, raw: bool) -> Result<String, String> {
    let library = state.library.reading();
    let bibtex = if raw {
        library.raw(&id).map(String::from)
    } else {
        library.bibtex(&id)
    };
    bibtex.ok_or_else(|| format!("{id}: not in the library"))
}

/// The CSL-JSON of an item, for the citation processor of the panel.
#[papers_guard::command]
fn csl(state: State<AppState>, id: String) -> Result<Value, String> {
    let library = state.library.reading();
    let bibtex = library
        .raw(&id)
        .ok_or_else(|| format!("{id}: not in the library"))?;
    styles::item(bibtex)
}

/// The CSL style of the settings.
#[papers_guard::command]
fn citation_style(state: State<AppState>) -> Result<Style, String> {
    Style::load(&state.citation_style.reading())
}

/// A file of a paper, as the side view lists it: there or not, its size.
#[derive(Debug, Serialize)]
struct FileInfo {
    path: PathBuf,
    exists: bool,
    size: Option<u64>,
}

/// The files of a paper, in their order: the first is its PDF.
#[papers_guard::command]
fn files_of(state: State<AppState>, id: String) -> Result<Vec<FileInfo>, String> {
    let item = state.item(&id)?;
    Ok((item.files.into_iter())
        .map(|path| {
            let size = std::fs::metadata(&path).ok().filter(|m| m.is_file()).map(|m| m.len());
            FileInfo { exists: size.is_some(), size, path }
        })
        .collect())
}

/// The path of the first PDF of an item, for the PDFKit view (tauri-plugin-pdfkit); refused when it
/// has none, or it is gone.
#[papers_guard::command]
fn pdf_path(state: State<AppState>, id: String) -> Result<PathBuf, String> {
    let item = state.item(&id)?;
    let file = (item.files.into_iter())
        .find(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")))
        .ok_or(format!("{id}: no PDF"))?;
    match file.exists() {
        true => Ok(file),
        false => Err(format!("{}: not found", file.display())),
    }
}

/// The first PDF of an item, for the preview.
#[papers_guard::command]
async fn pdf(app: AppHandle, id: String) -> Result<Response, String> {
    let item = app.state::<AppState>().item(&id)?;
    let file = item
        .files
        .into_iter()
        .find(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")))
        .ok_or(format!("{id}: no PDF"))?;
    let bytes = tauri::async_runtime::spawn_blocking(move || std::fs::read(file))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    Ok(Response::new(bytes))
}

/// Widen the panel for the preview, or narrow it back, around its centre.
#[papers_guard::command]
fn set_preview(app: AppHandle, on: bool) -> Result<(), String> {
    app.state::<AppState>().preview.store(on, Ordering::SeqCst);
    resize_panel(&app)
}

/// The panel at its size: with or without the preview, at the zoom of the
/// text size; kept around its centre.
fn resize_panel(app: &AppHandle) -> Result<(), String> {
    let panel = app.get_webview_window(PANEL).ok_or("no panel")?;
    let width = if app.state::<AppState>().preview.load(Ordering::SeqCst) {
        PANEL_WIDTH + PREVIEW_WIDTH
    } else {
        PANEL_WIDTH
    };
    let size = text_size::scaled(
        text_size::monitor(&panel),
        width,
        PANEL_HEIGHT,
        text_size::factor(app),
    );
    let resize = || -> tauri::Result<()> {
        let (position, old) = (panel.outer_position()?, panel.outer_size()?);
        panel.set_size(size)?;
        let new = panel.outer_size()?;
        let x = position.x + (old.width as i32 - new.width as i32) / 2;
        panel.set_position(PhysicalPosition::new(x, position.y))
    };
    resize().map_err(|e| e.to_string())
}

/// Tell the windows that show the settings that the file changed (`settings`): the settings
/// window, the welcome window, each saving all the settings it loaded, read them again.
fn settings_changed(app: &AppHandle) {
    let _ = app.emit("settings", ());
}

/// Re-read the settings and the library, in the background.
fn reload(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || load(&app));
}

/// Re-read the settings and the library now: after a write, the next one
/// starts from the files as written. Then watch the .bib files, to reload
/// when one changes.
fn load(app: &AppHandle) {
    // a reading that fails (a panic, logged and told) said as failed, not
    // left loading
    if papers_guard::isolated("reading the library", || read_library(app)).is_none() {
        let error = "the library could not be read (an internal error)".to_string();
        set_status(app, Status::Failed { error });
    }
}

/// [`load`], a panic not caught.
fn read_library(app: &AppHandle) {
    let state = app.state::<AppState>();
    let reload = state.reloads.fetch_add(1, Ordering::SeqCst) + 1;
    set_status(app, Status::Loading);
    let loaded = Settings::load(&state.settings_path).map(|settings| {
        *state.matching.writing() = settings.matching;
        *state.citation_style.writing() = settings.citation_style.clone();
        state
            .writers
            .configure(settings.writer, settings.papers_command());
        let bibs = settings.bibs();
        // none: an empty library, until one is set up (`NoLibrary`); a .bib that cannot be read
        // is left out, said in the status (`LibraryFile`), and comes in once it can be read
        let library = Library::load_readable(&bibs);
        (bibs, library, settings.similar_skipped())
    });
    if state.reloads.load(Ordering::SeqCst) != reload {
        return;
    }
    let status = match loaded {
        Ok((bibs, library, skipped)) => {
            let count = library.len();
            eprintln!(
                "papers-desktop: loaded {count} entries from {} .bib files",
                bibs.len()
            );
            for dropped in library.dropped() {
                eprintln!("papers-desktop: {dropped}");
            }
            let libraries = (bibs.iter())
                .map(|bib| LibraryFile {
                    bib: bib.clone(),
                    error: (library.unread().iter())
                        .find(|u| &u.bib == bib)
                        .map(|u| u.error.clone()),
                })
                .collect();
            for unread in library.unread() {
                eprintln!("papers-desktop: cannot read {}: {}", unread.bib.display(), unread.error);
            }
            *state.library.writing() = library;
            watch(app, &bibs);
            date_added(app);
            feeds::index_library(app, skipped);
            if bibs.is_empty() {
                Status::NoLibrary
            } else {
                Status::Ready { count, libraries }
            }
        }
        Err(error) => {
            eprintln!("papers-desktop: {error}");
            Status::Failed { error }
        }
    };
    set_status(app, status);
}

/// Date the papers that came into the library since it was last read, on a thread of its own: the
/// history of a large library takes a moment to read the first time. The page is told (`added`)
/// when the dates change.
fn date_added(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        // a dating that fails (a panic) keeps the dates of before
        papers_guard::isolated("the dates added", || {
            let state = app.state::<AppState>();
            let current = || added::current(&state.library.reading());
            if state.added.update(current, added::from_history) {
                let _ = app.emit("added", ());
            }
        });
    });
}

/// Watch the .bib files of the library, unless they are watched already.
fn watch(app: &AppHandle, bibs: &[PathBuf]) {
    let state = app.state::<AppState>();
    let mut watches = state.watches.locked();
    if watches
        .iter()
        .map(BibWatch::path)
        .eq(bibs.iter().map(PathBuf::as_path))
    {
        return;
    }
    watches.clear();
    for bib in bibs {
        let handle = app.clone();
        match BibWatch::new(bib.clone(), move || reload(&handle)) {
            Ok(w) => watches.push(w),
            Err(e) => eprintln!("papers-desktop: cannot watch {}: {e}", bib.display()),
        }
    }
}

/// The menu item of a hotkey (the panel's, the library's), with its keys.
pub(crate) fn show_hotkey(app: &AppHandle, hotkey: hotkey::Hotkey, keys: &str) {
    let state = app.state::<AppState>();
    let items = state.hotkey_items.locked();
    if let Some((_, item)) = items.iter().find(|(h, _)| *h == hotkey) {
        let _ = item.set_accelerator(Some(keys));
    }
}

/// The menu item of updates: "Check for Updates…", or the version found.
pub(crate) fn show_update(app: &AppHandle, available: Option<&Available>) {
    let text = match available {
        Some(update) => format!("Update to {}…", update.version),
        None => "Check for Updates…".to_string(),
    };
    if let Some(item) = app.state::<AppState>().update_item.locked().as_ref() {
        let _ = item.set_text(text);
    }
}

/// Show the settings window, or a section of it ("updates"). The window is
/// made hidden the first time: its page shows it once drawn, at the section.
/// Made while the main window is open, it is a child of it: above it, moving
/// and closing with it; otherwise it stands alone.
fn settings_window(app: &AppHandle, section: Option<&str>) {
    hide_window(app);
    if let Some(window) = app.get_webview_window(SETTINGS) {
        let _ = window.show();
        let _ = window.set_focus();
        if let Some(section) = section {
            let _ = app.emit_to(SETTINGS, "section", section);
        }
        return;
    }
    let url = match section {
        Some(section) => format!("settings#{section}"),
        None => "settings".to_string(),
    };
    let main = app.get_webview_window(MAIN);
    let builder = WebviewWindowBuilder::new(app, SETTINGS, WebviewUrl::App(url.into()))
        .title("Papers Desktop Settings")
        .inner_size(SETTINGS_WIDTH, SETTINGS_HEIGHT)
        .resizable(false)
        .minimizable(false)
        .center()
        .visible(false);
    let window = match &main {
        Some(main) => builder.parent(main).and_then(|builder| builder.build()),
        None => builder.build(),
    };
    app.state::<AppState>()
        .settings_on_main
        .store(main.is_some() && window.is_ok(), Ordering::Relaxed);
    match window {
        Ok(window) => {
            text_size::prepare(app, &window);
            let size = text_size::scaled(
                text_size::monitor(&window),
                SETTINGS_WIDTH,
                SETTINGS_HEIGHT,
                text_size::factor(app),
            );
            let _ = window.set_size(size);
            let _ = window.center();
        }
        Err(e) => eprintln!("papers-desktop: cannot open the settings: {e}"),
    }
}

/// Show the welcome window, at a step: "start", the first start's (also when none is named), or
/// "new", a new .bib. Made hidden, as the settings window; it stands alone. Open already, it
/// shows the step named.
fn welcome_window(app: &AppHandle, step: Option<&str>) {
    hide_window(app);
    let step = step.unwrap_or("start");
    let title = match step {
        "new" => "New .bib",
        _ => "Welcome to Papers Desktop",
    };
    if let Some(window) = app.get_webview_window(WELCOME) {
        let _ = window.set_title(title);
        let _ = window.show();
        let _ = window.set_focus();
        let _ = app.emit_to(WELCOME, "step", step);
        return;
    }
    let url = WebviewUrl::App(format!("welcome#{step}").into());
    let window = WebviewWindowBuilder::new(app, WELCOME, url)
        .title(title)
        .inner_size(WELCOME_WIDTH, WELCOME_HEIGHT)
        .resizable(false)
        .minimizable(false)
        .center()
        .visible(false)
        .build();
    match window {
        Ok(window) => {
            text_size::prepare(app, &window);
            let size = text_size::scaled(
                text_size::monitor(&window),
                WELCOME_WIDTH,
                WELCOME_HEIGHT,
                text_size::factor(app),
            );
            let _ = window.set_size(size);
            let _ = window.center();
        }
        Err(e) => eprintln!("papers-desktop: cannot open the welcome window: {e}"),
    }
}

/// Open GitHub's form for a new issue, with the version and the system
/// below the text to write.
fn feedback(app: &AppHandle) -> Result<(), String> {
    let body = format!(
        "\n\n\nPapers Desktop {}, {} {}",
        app.package_info().version,
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    let form = tauri::Url::parse_with_params(&format!("{REPO}/issues/new"), [("body", body)])
        .map_err(|e| e.to_string())?;
    app.opener()
        .open_url(form.as_str(), None::<&str>)
        .map_err(|e| e.to_string())
}

fn set_status(app: &AppHandle, status: Status) {
    *app.state::<AppState>().status.writing() = status.clone();
    let _ = app.emit("status", status);
}

fn toggle(app: &AppHandle) {
    let Some(panel) = app.get_webview_window(PANEL) else {
        return;
    };
    if panel.is_visible().unwrap_or(false) && panel.is_focused().unwrap_or(false) {
        hide(app);
    } else {
        show(app);
    }
}

/// Show the panel finding a text selected in another app: as a reference,
/// or as a query when it is short.
fn find(app: &AppHandle, text: String) {
    show(app);
    let _ = app.emit_to(PANEL, "find", text);
}

/// Show the panel on the screen of the mouse, centred, a fifth from the top.
fn show(app: &AppHandle) {
    let Some(panel) = app.get_webview_window(PANEL) else {
        return;
    };
    let monitor = panel
        .cursor_position()
        .ok()
        .and_then(|p| panel.monitor_from_point(p.x, p.y).ok().flatten())
        .or_else(|| panel.primary_monitor().ok().flatten());
    if let (Some(monitor), Ok(size)) = (monitor, panel.outer_size()) {
        let (origin, screen) = (monitor.position(), monitor.size());
        let x = origin.x + (screen.width as i32 - size.width as i32) / 2;
        let y = origin.y + screen.height as i32 / 5;
        let _ = panel.set_position(PhysicalPosition::new(x, y));
    }
    #[cfg(target_os = "macos")]
    focus::remember();
    let _ = panel.show();
    let _ = panel.set_focus();
    let _ = panel.emit("shown", ());
}

/// Hide the panel and hand the focus back to the app that had it; when
/// Papers had it, its other window takes it.
fn hide(app: &AppHandle) {
    hide_window(app);
    #[cfg(target_os = "macos")]
    if !focus::give_back()
        && !app
            .webview_windows()
            .values()
            .any(|w| w.is_visible().unwrap_or(false))
    {
        let _ = app.hide();
    }
}

/// Hide the panel only: the app just opened takes the focus.
fn hide_window(app: &AppHandle) {
    if let Some(panel) = app.get_webview_window(PANEL) {
        let _ = panel.hide();
    }
}

/// A black template image in the menu bar of macOS, a white icon on the dark
/// panels of the other desktops.
#[cfg(target_os = "macos")]
const TRAY_ICON: &[u8] = include_bytes!("../icons/tray.png");
#[cfg(not(target_os = "macos"))]
const TRAY_ICON: &[u8] = include_bytes!("../icons/tray-light.png");

fn tray(app: &AppHandle, hotkey: &str, library_hotkey: &str) -> tauri::Result<()> {
    // ids of its own: the handlers of the menus are global, and the app's
    // menu has a Search, a Library and a Settings too
    let panel = MenuItem::with_id(app, "tray-search", "Search Papers", true, Some(hotkey))?;
    let library =
        MenuItem::with_id(app, "tray-library", "Open Library", true, Some(library_hotkey))?;
    let updates =
        MenuItem::with_id(app, "tray-updates", "Check for Updates…", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &panel,
            &library,
            &MenuItem::with_id(app, "tray-settings", "Settings…", true, Some("CmdOrCtrl+,"))?,
            &MenuItem::with_id(app, "tray-reload", "Reload Library", true, None::<&str>)?,
            &updates,
            &MenuItem::with_id(app, "tray-feedback", "Send Feedback…", true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "tray-quit", "Quit Papers", true, None::<&str>)?,
        ],
    )?;
    *app.state::<AppState>().hotkey_items.locked() =
        vec![(hotkey::Hotkey::Panel, panel), (hotkey::Hotkey::Library, library)];
    *app.state::<AppState>().update_item.locked() = Some(updates);
    TrayIconBuilder::with_id("tray")
        .icon(Image::from_bytes(TRAY_ICON)?)
        .icon_as_template(cfg!(target_os = "macos"))
        .tooltip("Papers")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "tray-search" => show(app),
            "tray-library" => main_window::show(app),
            "tray-settings" => settings_window(app, None),
            "tray-updates" => settings_window(app, Some("updates")),
            "tray-feedback" => {
                if let Err(e) = feedback(app) {
                    eprintln!("papers-desktop: cannot open the feedback form: {e}");
                }
            }
            "tray-reload" => reload(app),
            "tray-quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
/// A lock taken whether or not a panic poisoned it: a panic under one
/// (logged and told, papers-guard) ends what it was doing, not every later
/// use of what it guards.
pub(crate) trait Unpoisoned<T: ?Sized> {
    fn locked(&self) -> MutexGuard<'_, T>;
}

impl<T: ?Sized> Unpoisoned<T> for Mutex<T> {
    fn locked(&self) -> MutexGuard<'_, T> {
        self.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// `Unpoisoned` for a lock of readers and writers.
pub(crate) trait UnpoisonedRw<T: ?Sized> {
    fn reading(&self) -> RwLockReadGuard<'_, T>;
    fn writing(&self) -> RwLockWriteGuard<'_, T>;
}

impl<T: ?Sized> UnpoisonedRw<T> for RwLock<T> {
    fn reading(&self) -> RwLockReadGuard<'_, T> {
        self.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn writing(&self) -> RwLockWriteGuard<'_, T> {
        self.write().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The log of the panics: the system's place for the app's logs (where
/// Console finds them on macOS).
fn panic_log() -> std::path::PathBuf {
    let home = dirs::home_dir().unwrap_or_default();
    let logs = if cfg!(target_os = "macos") {
        home.join("Library/Logs")
    } else {
        dirs::state_dir().unwrap_or_else(|| home.join(".local/state"))
    };
    logs.join("papers-desktop").join("panics.log")
}

pub fn run() {
    // first: a panic of any thread from now on logged (and told to the
    // windows once there are some)
    papers_guard::install(panic_log());
    let context = tauri::generate_context!();
    // the folders of the identifier of before, before the plugins and the
    // webviews read them
    identifier::migrate(&context.config().identifier);
    tauri::Builder::default()
        // a second launch toggles the panel of the running app: under Wayland
        // a desktop shortcut that launches the app stands in for the hotkey
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if !selection::from_args(app, &args) {
                toggle(app);
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_denylist(&[PANEL, SETTINGS, WELCOME])
                .with_state_flags(StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED)
                .build(),
        )
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_drag::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        // the PDFs in a native PDFKit view (macOS), zoomed as the text of the windows
        .plugin(
            tauri_plugin_pdfkit::Builder::new()
                .zoom(text_size::factor)
                .build(),
        )
        .setup(|app| {
            // a panic told to the windows, whose page in view says it
            // (+layout.svelte), with where it is logged; those before any
            // page listened taken by the first in view (untold_errors)
            let handle = app.handle().clone();
            papers_guard::tell_with(move |what| {
                let _ = tauri::Emitter::emit(&handle, "internal-error", what);
            });
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let settings_path = app.path().app_config_dir()?.join("settings.json");
            let loaded = Settings::load(&settings_path);
            // no .bib, papers' default library none either: the welcome window, once the app is set up
            let welcome = loaded.as_ref().is_ok_and(|s| s.bibtex.is_empty());
            let settings = loaded.unwrap_or_default();
            app.manage(AppState {
                settings_path,
                matching: RwLock::new(settings.matching),
                citation_style: RwLock::new(settings.citation_style.clone()),
                library: RwLock::new(Library::default()),
                status: RwLock::new(Status::Loading),
                watches: Mutex::new(Vec::new()),
                reloads: AtomicU64::new(0),
                hotkey_items: Mutex::new(Vec::new()),
                update_item: Mutex::new(None),
                recent: Recent::load(app.path().app_data_dir()?.join("recent.json")),
                added: DatesAdded::load(app.path().app_data_dir()?.join("added.json")),
                layout: Layout::new(app.path().app_data_dir()?.join("window.json")),
                writers: Writers::default(),
                text_size: RwLock::new(settings.text_size),
                preview: AtomicBool::new(false),
                downloads: downloads::Downloads::default(),
                settings_on_main: AtomicBool::new(false),
                settings_after_main: AtomicBool::new(false),
                feeds: feeds::FeedsState::new(
                    app.path().app_data_dir()?.join("feeds"),
                    app.path().app_data_dir()?.join("feeds-fetched.json"),
                ),
                search: feeds::Folder::new(
                    app.path().app_data_dir()?.join("search"),
                    search::CHANGED,
                ),
                resolved: search::LastResolved::default(),
                requests: Mutex::new(None),
            });
            app.state::<AppState>()
                .downloads
                .apply(app.handle(), &settings);
            app.manage(Updates::new(app.handle()));
            text_size::apply(app.handle(), settings.text_size);
            hotkey::setup(app.handle(), &settings);
            tray(app.handle(), &settings.hotkey, &settings.library_hotkey)?;
            #[cfg(target_os = "macos")]
            menu::setup(app.handle(), &settings)?;
            selection::setup(app.handle());
            cli_tool::repair_at_start(app.handle());
            reload(app.handle());
            update::watch(app.handle());
            feeds::watch(app.handle());
            feeds::share_scoring_at_start(app.handle());
            main_window::reopen(app.handle());
            if welcome {
                welcome_window(app.handle(), None);
            }
            // after an update, the settings tell of it: over the main window
            // once it shows, when it opens again
            if app.state::<Updates>().installed().is_some() {
                if app.get_webview_window(MAIN).is_some() {
                    app.state::<AppState>()
                        .settings_after_main
                        .store(true, Ordering::Relaxed);
                } else {
                    settings_window(app.handle(), Some("updates"));
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == PANEL && matches!(event, WindowEvent::Focused(false)) {
                let _ = window.hide();
            }
            if window.label() == MAIN {
                let state = window.state::<AppState>();
                match event {
                    WindowEvent::Focused(true) => {
                        if state.settings_after_main.swap(false, Ordering::Relaxed) {
                            settings_window(window.app_handle(), Some("updates"));
                        }
                    }
                    WindowEvent::CloseRequested { .. } => main_window::closing(window.app_handle()),
                    WindowEvent::Destroyed => {
                        if state.settings_on_main.load(Ordering::Relaxed)
                            && let Some(settings) = window.get_webview_window(SETTINGS)
                        {
                            let _ = settings.destroy();
                        }
                        main_window::closed(window.app_handle());
                    }
                    _ => {}
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            untold_errors,
            search,
            closest,
            rows,
            matching,
            tags,
            duplicates,
            incoming,
            compare::compare_entry,
            compare::merge_entry,
            ids_of,
            fetch::fetch_doi,
            fetch::read_pdf_doi,
            fetch::journal_page,
            fetch::fetch_free_pdf,
            fetch::discard_download,
            fetch::download_pdf,
            input::classify_input,
            input::merge_fetched,
            recent,
            added,
            opened,
            export_bib,
            item,
            status,
            hide_panel,
            open,
            open_other_way,
            open_pdf_setting,
            open_link,
            reveal,
            copy,
            copy_many,
            open_pdfs,
            copy_text,
            clear_recent,
            bibtex,
            pdf,
            set_preview,
            text_size::text_size_step,
            csl,
            citation_style,
            get_settings,
            save_settings,
            set_pinned_tags,
            replace_bib,
            set_saved_searches,
            downloads::downloads_list,
            downloads::set_downloads_panel,
            downloads::set_downloads_folder,
            downloads::open_downloads,
            set_start_at_login,
            cli_tool::cli_status,
            cli_tool::install_cli,
            cli_tool::uninstall_cli,
            cli_tool::cli_path,
            cli_tool::add_cli_path,
            open_settings,
            open_welcome,
            open_library,
            search_openalex,
            open_paper,
            pdf_path,
            files_of,
            layout,
            save_layout,
            send_feedback,
            check_update,
            found_update,
            installed_update,
            release_notes,
            install_update,
            writer::writers,
            writer::set_tags,
            writer::rename_tag,
            writer::replace_entry,
            writer::add_bibtex,
            writer::attach_pdf,
            writer::attach_files,
            writer::set_files,
            writer::default_files_mode,
            writer::library_key,
            writer::remove_entries,
            writer::transfer_entries,
            writer::undo,
            writer::redo,
            library::library_create,
            library::library_open,
            library::library_import,
            library::library_defaults,
            feeds::feeds_fetch,
            feeds::feeds_last_fetch,
            feeds::feeds_view,
            feeds::feeds_item,
            feeds::feeds_triage,
            feeds::feeds_find_papers,
            feeds::feeds_look_up,
            feeds::feeds_remind,
            feeds::discover::feeds_guess_kind,
            feeds::feeds_pdf,
            feeds::feeds_subscriptions,
            feeds::feeds_subscribe,
            feeds::feeds_unsubscribe,
            feeds::feeds_update_subscription,
            feeds::discover::feeds_suggested,
            feeds::discover::feeds_library_suggested,
            feeds::discover::feeds_lookup_journal,
            feeds::discover::feeds_search_journals,
            feeds::discover::feeds_journal_feed,
            feeds::feeds_import_opml,
            feeds::feeds_export_opml,
            feeds::feeds_settings,
            feeds::feeds_set_settings,
            feeds::feeds_saved_views,
            feeds::feeds_set_saved_views,
            search::search_run,
            search::search_rows,
            search::search_starred,
            search::search_subscribe,
            search::search_online,
            search::search_services,
            toggle::toggle,
            toggle::set_toggle,
            toggle::window_colour,
            toggle::set_window_colour
        ])
        .build(context)
        .expect("error while building tauri application")
        .run(|_app, _event| {
            // the app chosen again while it runs (Finder, the Dock, Spotlight): the main window, as
            // the Library item of the menu bar shows it; with it closed the app has no window of
            // its own to bring back
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _event {
                main_window::show(_app);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bib_replaced_or_taken_out_of_the_settings() {
        let home = std::env::home_dir().unwrap();
        let path = |p: &str| PathBuf::from(p);
        let paths = [path("~/lit/papers.bib"), path("/x/gone.bib"), path("/x/b.bib")];
        let gone = Path::new("/x/gone.bib");
        let found = path("/y/found.bib");
        assert_eq!(
            replaced(&paths, gone, Some(&found)),
            [path("~/lit/papers.bib"), found.clone(), path("/x/b.bib")]
        );
        assert_eq!(replaced(&paths, gone, None), [path("~/lit/papers.bib"), path("/x/b.bib")]);
        // as the library has it, ~ expanded; located as one there already: once
        let papers = home.join("lit/papers.bib");
        assert_eq!(replaced(&paths, &papers, None), [path("/x/gone.bib"), path("/x/b.bib")]);
        assert_eq!(replaced(&paths, gone, Some(&papers)), [path("~/lit/papers.bib"), path("/x/b.bib")]);
    }

    /// Items a, b and c of a .bib file: `a` links a PDF that is there and a note, `b` a PDF that
    /// is not, `c` nothing.
    fn items(dir: &std::path::Path) -> Vec<Item> {
        std::fs::write(dir.join("a.PDF"), "%PDF").unwrap();
        std::fs::write(dir.join("a.txt"), "note").unwrap();
        let bib = dir.join("refs.bib");
        std::fs::write(
            &bib,
            "@article{a,\n title = {A},\n file = {:a.txt:TXT;:a.PDF:PDF}\n}\n\n\
             @article{b,\n title = {B},\n file = {:gone.pdf:PDF}\n}\n\n@article{c,\n title = {C}\n}\n",
        )
        .unwrap();
        let library = Library::load(&[bib]).unwrap();
        ["a", "b", "c"].map(|id| library.get(id).unwrap().clone()).to_vec()
    }

    #[test]
    fn the_pdf_of_an_item_is_one_that_is_there() {
        let dir = tempfile::tempdir().unwrap();
        let items = items(dir.path());
        let name = |it: &Item| pdf_of(it).map(|p| p.file_name().unwrap().to_string_lossy().into_owned());
        assert_eq!(name(&items[0]).as_deref(), Some("a.PDF"));
        assert_eq!(name(&items[1]), None);
        assert_eq!(name(&items[2]), None);
    }

    #[test]
    fn several_items_are_cited_together() {
        let dir = tempfile::tempdir().unwrap();
        let items = items(dir.path());
        let bibtex = |id: &str| Some(format!("@article{{{id}}}"));
        let cite = |format| cited(&items, format, bibtex).unwrap();
        assert_eq!(cite(Format::Pandoc), "[@a; @b; @c]");
        assert_eq!(cite(Format::Key), "a, b, c");
        assert_eq!(cite(Format::Latex), "\\cite{a,b,c}");
        assert_eq!(cite(Format::Bibtex), "@article{a}\n\n@article{b}\n\n@article{c}");
        assert_eq!(cited(&items[..1], Format::Pandoc, bibtex).unwrap(), "[@a]");
        assert!(cited(&items, Format::Bibtex, |_| None).is_err());
    }
}

#[cfg(test)]
mod guarded {
    use std::path::{Path, PathBuf};

    /// The source files of the app.
    fn sources() -> Vec<PathBuf> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let (mut dirs, mut files) = (vec![root.join("src")], Vec::new());
        while let Some(dir) = dirs.pop() {
            for path in std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()) {
                if path.is_dir() {
                    dirs.push(path);
                } else {
                    files.push(path);
                }
            }
        }
        files
    }

    /// Every command of the app is `papers_guard::command`: a panic in one is
    /// its error, not the page left waiting or the app ended.
    #[test]
    fn every_command_is_guarded() {
        let unguarded = ["#[tauri", "::command"].concat();
        for path in sources() {
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            assert!(
                !text.contains(&unguarded),
                "{}: a command not guarded: #[papers_guard::command]",
                path.display()
            );
        }
    }

    /// Every lock of the app is taken whether or not a panic poisoned it
    /// (`Unpoisoned`): one panic under it does not end every later use.
    #[test]
    fn every_lock_outlives_a_panic() {
        let poisoned = poisoning_takes();
        for path in sources() {
            let text: String = std::fs::read_to_string(&path)
                .unwrap_or_default()
                .split_whitespace()
                .collect();
            for unwrap in &poisoned {
                assert!(
                    !text.contains(unwrap.as_str()),
                    "{}: {unwrap}: take it with locked(), reading() or writing()",
                    path.display()
                );
            }
        }
    }

    /// What takes a lock and ends at a poisoned one (unwrap of lock, read or
    /// write), spaces taken out: one across lines found too.
    fn poisoning_takes() -> Vec<String> {
        ["lock", "read", "write"]
            .iter()
            .map(|take| format!(".{take}().{}()", "unwrap"))
            .collect()
    }
}
