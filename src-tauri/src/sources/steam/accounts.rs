//! Steam accounts that were used on this computer, and their playtimes.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

use super::{NAME, read};
use crate::{
    errors::{AppError, AppResult, Cause, ErrorCode},
    sources::{Account, Stats},
};

/// Folder names use the short account number, `loginusers.vdf` the long one.
const LONG_ID_OFFSET: u64 = 76_561_197_960_265_728;
/// Steam writes this day in 1970 for games it knows no date for.
const NO_DATE: i64 = 86_400;

/// Accounts with a local configuration, the one used last first.
pub fn list(root: &Path) -> Vec<Account> {
    // Without this file the accounts only lose their names.
    let users = read(&root.join("config").join("loginusers.vdf")).ok();
    let known = |id: u32| {
        let long = (LONG_ID_OFFSET + u64::from(id)).to_string();
        users.as_ref()?.at(&["users", &long]).cloned()
    };

    let mut accounts: Vec<(i64, Account)> = fs::read_dir(root.join("userdata"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|folder| folder.path().join("config/localconfig.vdf").is_file())
        .filter_map(|folder| folder.file_name().to_str()?.parse::<u32>().ok())
        .filter(|id| *id != 0)
        .map(|id| {
            let user = known(id);
            let name = user
                .as_ref()
                .and_then(|user| user.text("PersonaName").or(user.text("AccountName")))
                .map_or_else(|| id.to_string(), str::to_owned);
            let last_login = user.and_then(|user| user.number("Timestamp")).unwrap_or(0);
            let id = id.to_string();
            (last_login, Account { id, name })
        })
        .collect();
    accounts.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.id.cmp(&b.1.id)));
    accounts.into_iter().map(|(_, account)| account).collect()
}

fn config_file(root: &Path, account: &str) -> PathBuf {
    root.join("userdata")
        .join(account)
        .join("config")
        .join("localconfig.vdf")
}

/// When Steam last wrote this account's playtimes.
pub fn last_change(root: &Path, account: &str) -> Option<SystemTime> {
    config_file(root, account).metadata().ok()?.modified().ok()
}

/// Playtimes by app id, `None` if the file has no list of them.
pub fn stats(root: &Path, account: &str) -> AppResult<Option<HashMap<String, Stats>>> {
    let file = config_file(root, account);
    let config = read(&file)?;
    // An empty file must not look like "never played anything".
    let (_, store) = config.entries().first().ok_or_else(|| {
        AppError::new(ErrorCode::SourceFile, Cause::DataUnreadable)
            .with("launcher", NAME)
            .path(&file)
            .details("the file is empty")
    })?;
    let Some(apps) = store.at(&["Software", "Valve", "Steam", "apps"]) else {
        return Ok(None);
    };
    let stats = apps
        .entries()
        .iter()
        .map(|(id, app)| {
            let stats = Stats {
                playtime_minutes: app.number("Playtime").unwrap_or(0),
                last_played_at: app.number("LastPlayed").filter(|time| *time > NO_DATE),
            };
            (id.clone(), stats)
        })
        .collect();
    Ok(Some(stats))
}
