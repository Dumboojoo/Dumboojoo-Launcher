//! New versions from GitHub. Nothing is downloaded before the user agrees, and only
//! files signed with the key of this project are ever installed.

use std::{
    io,
    path::Path,
    sync::{
        Mutex, PoisonError, TryLockError,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use serde::Serialize;
use tauri::{AppHandle, Manager, Url};
use tauri_plugin_updater::{Error as UpdateError, Update, UpdaterExt};

use crate::{
    errors::{AppError, AppResult, Cause, ErrorCode},
    platform, settings,
    state::AppState,
};

const CHECK_LIMIT: Duration = Duration::from_secs(20);
/// A download may take long, but not stand still.
const SILENCE_LIMIT: Duration = Duration::from_secs(30);

type Stop = Box<dyn Fn() + Send>;

#[derive(Default)]
pub struct Updates {
    found: Mutex<Option<Update>>,
    /// Stops the download that is running.
    download: Mutex<Option<Stop>>,
    /// The files of the app are being exchanged. It must not end in the middle of it.
    installing: AtomicBool,
}

/// Why this copy of the app cannot replace itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
// Each one belongs to one system.
#[allow(dead_code)]
pub enum Obstacle {
    /// The package manager of the system is responsible, or it was built by hand.
    Package,
    /// Opened from the downloaded image instead of the folder for apps.
    WrongPlace,
    /// Its folder must not be changed.
    Locked,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewVersion {
    pub version: String,
    pub notes: String,
    pub obstacle: Option<Obstacle>,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Progress {
    pub done: u64,
    /// `None` if the server does not say it.
    pub total: Option<u64>,
}

/// Development builds can use another address and key, so that tests need no release.
fn test_source() -> Option<(Url, String)> {
    if !cfg!(debug_assertions) {
        return None;
    }
    let url = std::env::var("DUMBOOJOO_UPDATE_URL").ok()?;
    let key = std::env::var("DUMBOOJOO_UPDATE_KEY").ok()?;
    Some((Url::parse(&url).ok()?, key))
}

/// Without the public key no update could be trusted, so there are none.
pub fn are_possible(app: &AppHandle) -> bool {
    let key = || {
        let plugin = app.config().plugins.0.get("updater")?;
        plugin.get("pubkey")?.as_str().map(|key| !key.is_empty())
    };
    test_source().is_some() || key().unwrap_or(false)
}

fn failed(code: ErrorCode, error: &UpdateError) -> AppError {
    let cause = match error {
        UpdateError::Io(error) => match error.kind() {
            io::ErrorKind::ReadOnlyFilesystem => Cause::PermissionDenied,
            _ => Cause::from_io(error),
        },
        UpdateError::Reqwest(error) if error.is_connect() || error.is_timeout() => Cause::Offline,
        // It stopped in the middle.
        UpdateError::Reqwest(error) if error.is_body() => Cause::Offline,
        UpdateError::Reqwest(_)
        | UpdateError::Network(_)
        | UpdateError::ReleaseNotFound
        | UpdateError::Serialization(_)
        | UpdateError::TargetNotFound(_)
        | UpdateError::TargetsNotFound(_) => Cause::ServiceProblem,
        UpdateError::Minisign(_)
        | UpdateError::Base64(_)
        | UpdateError::SignatureUtf8(_)
        | UpdateError::SignedVersionMismatch { .. }
        | UpdateError::MissingSignedVersion => Cause::UpdateUntrusted,
        UpdateError::AuthenticationFailed => Cause::PermissionDenied,
        _ => Cause::Unknown,
    };
    AppError::new(code, cause).details(error)
}

fn unknown(code: ErrorCode, error: impl ToString) -> AppError {
    AppError::new(code, Cause::Unknown).details(error)
}

impl Updates {
    pub fn is_installing(&self) -> bool {
        self.installing.load(Ordering::Relaxed)
    }

    /// Only asks whether there is something new.
    pub async fn check(&self, app: &AppHandle) -> AppResult<Option<NewVersion>> {
        if !are_possible(app) {
            return Ok(None);
        }
        let failed = |error: UpdateError| failed(ErrorCode::UpdateCheck, &error);
        let handle = app.clone();
        let mut builder = app
            .updater_builder()
            // The plugin would give up more than that, even if the installer is blocked and
            // the old version has to go on.
            .on_before_exit(move || crate::commands::window::hide_tray(&handle))
            .timeout(CHECK_LIMIT)
            .configure_client(|client| client.read_timeout(SILENCE_LIMIT));
        if let Some((url, key)) = test_source() {
            builder = builder.endpoints(vec![url]).map_err(failed)?.pubkey(key);
        }
        let found = builder
            .build()
            .map_err(failed)?
            .check()
            .await
            .map_err(failed)?;
        let new = found.as_ref().map(|update| NewVersion {
            version: update.version.clone(),
            notes: update.body.clone().unwrap_or_default(),
            obstacle: platform::update_obstacle(),
        });
        *self.found.lock().unwrap_or_else(PoisonError::into_inner) = found;
        Ok(new)
    }

    /// Downloads and installs what the last check has found. Ends the app if it works.
    /// `false` if the user has stopped it.
    pub async fn install(
        &self,
        app: &AppHandle,
        progress: impl Fn(Progress) + Send + 'static,
    ) -> AppResult<bool> {
        let code = ErrorCode::UpdateInstall;
        let found = self
            .found
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let update = found.ok_or_else(|| unknown(code, "nothing was found before"))?;
        if platform::update_obstacle().is_some() {
            return Err(unknown(code, "this copy cannot replace itself"));
        }
        ensure_idle(app)?;

        let bytes = {
            let update = update.clone();
            let task = tauri::async_runtime::spawn(async move {
                let mut done = 0;
                let step = move |length: usize, total| {
                    done += length as u64;
                    progress(Progress { done, total });
                };
                update.download(step, || {}).await
            });
            let stop = task.inner().abort_handle();
            {
                let mut slot = self.download.lock().unwrap_or_else(PoisonError::into_inner);
                if slot.is_some() {
                    task.abort();
                    return Ok(false);
                }
                *slot = Some(Box::new(move || stop.abort()));
            }
            let result = task.await;
            self.download
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take();
            match result {
                Ok(bytes) => bytes.map_err(|error| failed(code, &error))?,
                Err(tauri::Error::JoinError(error)) if error.is_cancelled() => return Ok(false),
                Err(error) => return Err(unknown(code, error)),
            }
        };

        let app = app.clone();
        let task = tauri::async_runtime::spawn_blocking(move || replace(&app, &update, &bytes));
        task.await.map_err(|error| unknown(code, error))?
    }

    pub fn stop_download(&self) {
        if let Some(stop) = &*self.download.lock().unwrap_or_else(PoisonError::into_inner) {
            stop();
        }
    }
}

fn ensure_idle(app: &AppHandle) -> AppResult<()> {
    if app.state::<AppState>().tracker.is_idle() {
        Ok(())
    } else {
        Err(AppError::new(ErrorCode::UpdateInstall, Cause::GameRunning))
    }
}

/// On Windows the installer takes over from here and starts the new version. Elsewhere
/// the files are exchanged right away, and the app starts itself again.
fn replace(app: &AppHandle, update: &Update, bytes: &[u8]) -> AppResult<bool> {
    let state = app.state::<AppState>();
    // A game may have been started during the download, and none may start from now on.
    let launches = state.launches.try_write();
    if matches!(launches, Err(TryLockError::WouldBlock)) {
        return Err(AppError::new(ErrorCode::UpdateInstall, Cause::GameRunning));
    }
    ensure_idle(app)?;
    state.with_db(|db| settings::set_updating_to(db, Some(&update.version)))?;
    log::info!("Installing version {}", update.version);
    state.mods.closed();
    // Their processes would keep the file of the app in use.
    state.mods.stop_scripts();
    state.close_db();
    state.updates.installing.store(true, Ordering::Relaxed);
    let installed = update.install(bytes);
    state.updates.installing.store(false, Ordering::Relaxed);
    if let Err(error) = installed {
        let error = failed(ErrorCode::UpdateInstall, &error);
        if let Err(problem) = state.with_db(|db| settings::set_updating_to(db, None)) {
            problem.log();
        }
        // The old version goes on as before.
        crate::commands::window::show_again(app);
        if let Err(problem) = state.mods.refresh(app) {
            problem.log();
        }
        return Err(error);
    }
    app.restart();
}

/// Called once after a start. Tells which version was installed, or that it did not work.
pub fn result(state: &AppState, current: &str) -> AppResult<Option<String>> {
    let Some(wanted) = state.with_db(settings::updating_to)? else {
        return Ok(None);
    };
    state.with_db(|db| settings::set_updating_to(db, None))?;
    if wanted == current {
        return Ok(Some(wanted));
    }
    Err(unknown(
        ErrorCode::UpdateInstall,
        format!("still {current} instead of {wanted}"),
    ))
}

/// Whether files can be exchanged there. Tried out, because rights are hard to read.
#[allow(dead_code)]
pub fn is_writable(folder: &Path) -> bool {
    tempfile_in(folder).is_ok()
}

fn tempfile_in(folder: &Path) -> io::Result<()> {
    let file = folder.join(format!(".{}", uuid::Uuid::new_v4()));
    std::fs::File::create_new(&file)?;
    std::fs::remove_file(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_how_an_update_ended() {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::new(dir.path().to_owned(), dir.path().to_owned());
        assert_eq!(result(&state, "1.0.0").unwrap(), None);
        let set = |version| {
            state
                .with_db(|db| settings::set_updating_to(db, Some(version)))
                .unwrap();
        };
        set("1.1.0");
        state.close_db();
        assert_eq!(result(&state, "1.1.0").unwrap().as_deref(), Some("1.1.0"));
        assert_eq!(result(&state, "1.1.0").unwrap(), None);
        set("1.2.0");
        let error = result(&state, "1.1.0").unwrap_err();
        assert_eq!(error.code, ErrorCode::UpdateInstall);
        assert_eq!(result(&state, "1.1.0").unwrap(), None);
    }

    #[test]
    fn a_wrong_signature_is_named() {
        let error = failed(ErrorCode::UpdateInstall, &UpdateError::MissingSignedVersion);
        assert_eq!(error.cause, Cause::UpdateUntrusted);
        let error = failed(ErrorCode::UpdateCheck, &UpdateError::ReleaseNotFound);
        assert_eq!(error.cause, Cause::ServiceProblem);
    }

    #[test]
    fn knows_where_files_can_be_exchanged() {
        let dir = tempfile::tempdir().unwrap();
        assert!(is_writable(dir.path()));
        assert!(!is_writable(&dir.path().join("missing")));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}
