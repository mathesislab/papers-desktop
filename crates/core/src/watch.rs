//! Notice when the bibtex file changes, from papers or anything else.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, SystemTime};

use notify::event::ModifyKind;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};

/// Wait this long after the last event before reporting a change: one save
/// comes as several events (e.g. a temporary file renamed over the bibtex).
const QUIET: Duration = Duration::from_secs(1);
/// How often a bibtex file is looked at while its folder is not there (a drive not mounted yet).
const LOOK_AGAIN: Duration = Duration::from_secs(5);

/// Watches a bibtex file until dropped.
pub struct BibWatch {
    path: PathBuf,
    /// what ends the thread of the watch once dropped: the watcher of the folder, which has the sender of
    /// its events; while the folder is not there, the sender alone, the file looked at every `LOOK_AGAIN`
    _watching: Watching,
}

enum Watching {
    Folder(#[allow(dead_code)] RecommendedWatcher),
    Polled(#[allow(dead_code)] mpsc::Sender<()>),
}

impl BibWatch {
    /// Call `on_change` (on a thread of its own) whenever `bibtex` has
    /// changed, once the events have stopped for a second. The directory is
    /// watched, not the file, so a file replaced by a rename is still seen. A folder not there
    /// (a drive not mounted yet) cannot be watched: the file is looked at every `LOOK_AGAIN`
    /// instead, to see it come.
    pub fn new(bibtex: PathBuf, on_change: impl Fn() + Send + 'static) -> notify::Result<BibWatch> {
        let dir = bibtex.parent().unwrap_or(Path::new(".")).to_path_buf();
        if !dir.is_dir() {
            return Ok(BibWatch::polled(bibtex, on_change));
        }
        let name = bibtex.file_name().map(|n| n.to_os_string());
        let (tx, rx) = mpsc::channel();
        let mut watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
            let Ok(event) = event else { return };
            // reads and metadata changes (access time, extended attributes
            // set by a sync client) do not change the entries
            let content = match event.kind {
                EventKind::Modify(ModifyKind::Metadata(_)) => false,
                kind => kind.is_create() || kind.is_modify() || kind.is_remove(),
            };
            if content && event.paths.iter().any(|p| p.file_name() == name.as_deref()) {
                let _ = tx.send(());
            }
        })?;
        watcher.watch(&dir, RecursiveMode::NonRecursive)?;

        let path = bibtex.clone();
        std::thread::spawn(move || {
            let mut last = modified(&path);
            // ends when the watcher, and with it the sender, is dropped
            while rx.recv().is_ok() {
                while rx.recv_timeout(QUIET).is_ok() {}
                let now = modified(&path);
                if now != last {
                    last = now;
                    on_change();
                }
            }
        });
        Ok(BibWatch {
            path: bibtex,
            _watching: Watching::Folder(watcher),
        })
    }

    fn polled(bibtex: PathBuf, on_change: impl Fn() + Send + 'static) -> BibWatch {
        let (stop, stopped) = mpsc::channel::<()>();
        let path = bibtex.clone();
        std::thread::spawn(move || {
            let mut last = modified(&path);
            // ends when the watch, and with it the sender, is dropped
            while let Err(mpsc::RecvTimeoutError::Timeout) = stopped.recv_timeout(LOOK_AGAIN) {
                let now = modified(&path);
                if now != last {
                    last = now;
                    on_change();
                }
            }
        });
        BibWatch {
            path: bibtex,
            _watching: Watching::Polled(stop),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}
