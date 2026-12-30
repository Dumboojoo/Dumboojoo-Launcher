//! The shortcut for the quick start. It works in every program while the app runs.

use std::sync::{Mutex, PoisonError};

use serde::Serialize;
use tauri::AppHandle;
use tauri_plugin_global_shortcut::{
    Builder, Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState,
};

use crate::{
    errors::{AppError, AppResult, Cause, ErrorCode},
    platform, quick,
};

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// Some systems do not let programs have shortcuts of their own.
    supported: bool,
    /// What the user has chosen, `None` if it is switched off.
    keys: Option<String>,
    /// Chosen, but another program was faster.
    active: bool,
    /// For systems without support: the user can give this a shortcut there.
    command: Option<String>,
}

#[derive(Default)]
pub struct QuickShortcut(Mutex<Status>);

impl QuickShortcut {
    pub fn status(&self) -> Status {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn set(&self, status: Status) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = status;
    }

    /// Has to run on the main thread, because that is where shortcuts arrive.
    pub fn prepare(&self, app: &AppHandle) {
        let supported = platform::has_global_shortcuts()
            && app
                .plugin(Builder::new().build())
                .inspect_err(|error| log::warn!("No shortcuts on this system: {error}"))
                .is_ok();
        self.set(Status {
            supported,
            command: (!supported).then(command),
            ..Status::default()
        });
    }

    /// Uses the saved shortcut. One that is taken is no reason not to start the app.
    pub fn restore(&self, app: &AppHandle, keys: Option<String>) {
        let old = self.status();
        if !old.supported || old.keys.is_some() {
            return;
        }
        if self.change(app, keys.clone()).is_err_and(|error| {
            error.log();
            true
        }) {
            self.set(Status { keys, ..old });
        }
    }

    /// The old shortcut stays if the new one cannot be used.
    pub fn change(&self, app: &AppHandle, keys: Option<String>) -> AppResult<()> {
        let old = self.status();
        if !old.supported {
            return Err(AppError::new(ErrorCode::ShortcutSet, Cause::Unknown));
        }
        let next = keys.as_deref().map(parse).transpose()?;
        let current = old.keys.as_deref().and_then(|keys| parse(keys).ok());
        let same = old.active && next == current;
        if let Some(next) = next
            && !same
        {
            register(app, next)?;
        }
        if let Some(current) = current
            && old.active
            && !same
            && let Err(error) = app.global_shortcut().unregister(current)
        {
            log::warn!("The old shortcut is still in use: {error}");
        }
        self.set(Status {
            active: next.is_some(),
            keys,
            ..old
        });
        Ok(())
    }
}

/// Copying and the like must go on working everywhere.
const COMMAND: Modifiers = if cfg!(target_os = "macos") {
    Modifiers::SUPER
} else {
    Modifiers::CONTROL
};

/// A single letter must stay usable for typing.
pub fn parse(keys: &str) -> AppResult<Shortcut> {
    let invalid = || AppError::new(ErrorCode::ShortcutSet, Cause::ShortcutInvalid);
    let shortcut: Shortcut = keys.parse().map_err(|_| invalid())?;
    let strong = Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER;
    let edits = (shortcut.mods == Modifiers::CONTROL || shortcut.mods == COMMAND)
        && matches!(
            shortcut.key,
            Code::KeyA
                | Code::KeyC
                | Code::KeyQ
                | Code::KeyV
                | Code::KeyW
                | Code::KeyX
                | Code::KeyZ
        );
    if !shortcut.mods.intersects(strong) || edits {
        return Err(invalid());
    }
    Ok(shortcut)
}

fn register(app: &AppHandle, shortcut: Shortcut) -> AppResult<()> {
    app.global_shortcut()
        .on_shortcut(shortcut, |app, _, event| {
            if event.state == ShortcutState::Pressed {
                quick::toggle(app);
            }
        })
        .map_err(|error| {
            let error = error.to_string();
            let taken = error.to_lowercase().contains("already registered");
            let cause = if taken {
                Cause::ShortcutTaken
            } else {
                Cause::Unknown
            };
            AppError::new(ErrorCode::ShortcutSet, cause).details(error)
        })
}

/// An AppImage unpacks itself somewhere else each time, only its own file stays.
fn command() -> String {
    let program = std::env::var_os("APPIMAGE")
        .map(Into::into)
        .or_else(|| std::env::current_exe().ok())
        .unwrap_or_default();
    format!("\"{}\" {}", program.display(), quick::ARGUMENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_is_allowed() {
        assert!(parse(platform::QUICK_SHORTCUT).is_ok());
    }

    #[test]
    fn keeps_the_command_keys_of_the_system() {
        let command = if cfg!(target_os = "macos") {
            "Super"
        } else {
            "Control"
        };
        for key in ["KeyC", "KeyV", "KeyQ"] {
            assert!(parse(&format!("{command}+{key}")).is_err(), "{key}");
        }
    }

    #[test]
    fn refuses_keys_that_are_needed_for_typing() {
        for keys in [
            "KeyA",
            "Shift+KeyA",
            "Space",
            "Control+KeyC",
            "",
            "Control+",
            "Nope",
        ] {
            let error = parse(keys).unwrap_err();
            assert_eq!(error.cause, Cause::ShortcutInvalid, "{keys}");
        }
        for keys in [
            "Control+KeyG",
            "Alt+F9",
            "Control+Alt+KeyC",
            "Super+Shift+Digit1",
        ] {
            assert!(parse(keys).is_ok(), "{keys}");
        }
    }
}
