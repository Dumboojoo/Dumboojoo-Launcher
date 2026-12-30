//! Notices changes in the folder of the mods, so that a theme can be edited live.

use std::{
    path::Path,
    sync::mpsc::{self, RecvTimeoutError},
    thread,
    time::Duration,
};

use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher as _};
use tauri::{AppHandle, Manager};

use crate::state::AppState;

/// Editors write a file in several steps.
const QUIET: Duration = Duration::from_millis(300);

/// Watches as long as it exists.
pub struct Watcher(#[allow(dead_code, reason = "only kept alive")] RecommendedWatcher);

pub fn start(app: &AppHandle, folder: &Path) -> notify::Result<Watcher> {
    let (sender, changes) = mpsc::channel();
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
        // Reading the mods must not count as a change, or it would never end.
        if event.is_ok_and(|event| !event.kind.is_access()) {
            let _ = sender.send(());
        }
    })?;
    watcher.watch(folder, RecursiveMode::Recursive)?;
    let app = app.clone();
    thread::Builder::new()
        .name("mods".into())
        .spawn(move || {
            while changes.recv().is_ok() {
                // Goes on when nothing has happened for a moment.
                loop {
                    match changes.recv_timeout(QUIET) {
                        Ok(()) => {}
                        Err(RecvTimeoutError::Timeout) => break,
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
                if let Err(error) = app.state::<AppState>().mods.refresh(&app) {
                    error.log();
                }
            }
        })
        .map_err(notify::Error::io)?;
    Ok(Watcher(watcher))
}
