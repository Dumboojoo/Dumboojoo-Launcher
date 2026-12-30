use rusqlite::{Connection, OptionalExtension};
use serde::{Serialize, de::DeserializeOwned};

use crate::{
    errors::{AppError, AppResult, Cause, ErrorCode},
    mods::Approved,
    platform,
};

const LANGUAGE: &str = "language";
const STEAM_ACCOUNT: &str = "steam_account";
const COVER_COLORS: &str = "cover_colors";
const STEAM_GRID_DB: &str = "steam_grid_db";
const KEEP_RUNNING: &str = "keep_running";
const QUICK_SHORTCUT: &str = "quick_shortcut";
const MODS: &str = "mods";
const CHECK_UPDATES: &str = "check_updates";
const UPDATING_TO: &str = "updating_to";
const WELCOME_OPEN: &str = "welcome_open";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// `None` until the user has chosen one on the first start.
    pub language: Option<String>,
    /// Colours the interface like the cover of the selected game.
    pub cover_colors: bool,
    /// Looks for missing pictures on the web. Off until the user wants it.
    pub steam_grid_db: bool,
    /// Closing the window only hides it.
    pub keep_running: bool,
    /// Asks GitHub for a new version after every start.
    pub check_updates: bool,
    /// The first steps were begun, but not finished yet.
    pub welcome_open: bool,
}

pub fn load(connection: &Connection) -> AppResult<Settings> {
    Ok(Settings {
        language: read(connection, LANGUAGE)?,
        cover_colors: read(connection, COVER_COLORS)?.as_deref() != Some(OFF),
        steam_grid_db: read(connection, STEAM_GRID_DB)?.as_deref() == Some(ON),
        keep_running: read(connection, KEEP_RUNNING)?.as_deref() == Some(ON),
        check_updates: read(connection, CHECK_UPDATES)?.as_deref() != Some(OFF),
        welcome_open: read(connection, WELCOME_OPEN)?.as_deref() == Some(ON),
    })
}

pub fn set_cover_colors(connection: &Connection, enabled: bool) -> AppResult<()> {
    write(connection, COVER_COLORS, switch(enabled))
}

pub fn set_steam_grid_db(connection: &Connection, enabled: bool) -> AppResult<()> {
    write(connection, STEAM_GRID_DB, switch(enabled))
}

pub fn set_keep_running(connection: &Connection, enabled: bool) -> AppResult<()> {
    write(connection, KEEP_RUNNING, switch(enabled))
}

pub fn set_check_updates(connection: &Connection, enabled: bool) -> AppResult<()> {
    write(connection, CHECK_UPDATES, switch(enabled))
}

pub fn set_welcome_open(connection: &Connection, open: bool) -> AppResult<()> {
    write(connection, WELCOME_OPEN, switch(open))
}

/// The version that is being installed, to see after the restart whether it worked.
pub fn updating_to(connection: &Connection) -> AppResult<Option<String>> {
    read(connection, UPDATING_TO)
}

pub fn set_updating_to(connection: &Connection, version: Option<&str>) -> AppResult<()> {
    match version {
        Some(version) => write(connection, UPDATING_TO, version),
        None => {
            connection.execute("DELETE FROM settings WHERE key = ?1", [UPDATING_TO])?;
            Ok(())
        }
    }
}

/// `None` if the user has switched it off.
pub fn quick_shortcut(connection: &Connection) -> AppResult<Option<String>> {
    let saved = read(connection, QUICK_SHORTCUT)?;
    let keys = saved.unwrap_or_else(|| platform::QUICK_SHORTCUT.to_owned());
    Ok(Some(keys).filter(|keys| keys != OFF))
}

pub fn set_quick_shortcut(connection: &Connection, keys: Option<&str>) -> AppResult<()> {
    write(connection, QUICK_SHORTCUT, keys.unwrap_or(OFF))
}

const ON: &str = "on";
const OFF: &str = "off";

fn switch(enabled: bool) -> &'static str {
    if enabled { ON } else { OFF }
}

/// The mods that are switched on, and what each of them may do.
pub fn mods(connection: &Connection) -> AppResult<Approved> {
    read_json(connection, MODS)
}

pub fn set_mods(connection: &Connection, approved: &Approved) -> AppResult<()> {
    write_json(connection, MODS, approved)
}

fn mod_data_key(id: &str) -> String {
    format!("mod_data:{id}")
}

/// What a script has stored for itself.
pub fn mod_data<T: DeserializeOwned + Default>(connection: &Connection, id: &str) -> AppResult<T> {
    read_json(connection, &mod_data_key(id))
}

pub fn set_mod_data(connection: &Connection, id: &str, data: &impl Serialize) -> AppResult<()> {
    write_json(connection, &mod_data_key(id), data)
}

pub fn delete_mod_data(connection: &Connection, id: &str) -> AppResult<()> {
    connection.execute("DELETE FROM settings WHERE key = ?1", [mod_data_key(id)])?;
    Ok(())
}

/// Something unreadable counts as empty, so that it can never lock the user out.
fn read_json<T: DeserializeOwned + Default>(connection: &Connection, key: &str) -> AppResult<T> {
    let text = read(connection, key)?;
    Ok(text
        .and_then(|text| {
            serde_json::from_str(&text)
                .inspect_err(|error| log::warn!("The setting {key} is unreadable: {error}"))
                .ok()
        })
        .unwrap_or_default())
}

fn write_json(connection: &Connection, key: &str, value: &impl Serialize) -> AppResult<()> {
    let text = serde_json::to_string(value)
        .map_err(|error| AppError::new(ErrorCode::Internal, Cause::Unknown).details(error))?;
    write(connection, key, &text)
}

/// The Steam account whose playtimes are imported.
pub fn steam_account(connection: &Connection) -> AppResult<Option<String>> {
    read(connection, STEAM_ACCOUNT)
}

pub fn set_steam_account(connection: &Connection, account: &str) -> AppResult<()> {
    write(connection, STEAM_ACCOUNT, account)
}

fn read(connection: &Connection, key: &str) -> AppResult<Option<String>> {
    Ok(connection
        .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
            row.get(0)
        })
        .optional()?)
}

fn write(connection: &Connection, key: &str, value: &str) -> AppResult<()> {
    connection.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        [key, value],
    )?;
    Ok(())
}

pub fn set_language(connection: &Connection, language: &str) -> AppResult<()> {
    let valid = (2..=35).contains(&language.len())
        && language
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || letter == '-');
    if !valid {
        return Err(AppError::new(
            ErrorCode::SettingInvalid,
            Cause::SelfExplanatory,
        ));
    }
    write(connection, LANGUAGE, language)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    #[test]
    fn switches_have_a_default() {
        let connection = db::open_in_memory();
        let settings = load(&connection).unwrap();
        assert!(settings.cover_colors && !settings.steam_grid_db && !settings.keep_running);
        assert!(settings.check_updates && !settings.welcome_open);
        set_check_updates(&connection, false).unwrap();
        assert!(!load(&connection).unwrap().check_updates);
        set_keep_running(&connection, true).unwrap();
        assert!(load(&connection).unwrap().keep_running);
        set_cover_colors(&connection, false).unwrap();
        set_steam_grid_db(&connection, true).unwrap();
        let settings = load(&connection).unwrap();
        assert!(!settings.cover_colors && settings.steam_grid_db);
    }

    #[test]
    fn the_shortcut_has_a_default_and_can_be_off() {
        let connection = db::open_in_memory();
        let keys = |connection| quick_shortcut(connection).unwrap();
        assert_eq!(keys(&connection).as_deref(), Some(platform::QUICK_SHORTCUT));
        set_quick_shortcut(&connection, Some("Alt+F9")).unwrap();
        assert_eq!(keys(&connection).as_deref(), Some("Alt+F9"));
        set_quick_shortcut(&connection, None).unwrap();
        assert_eq!(keys(&connection), None);
    }

    #[test]
    fn remembers_mods_and_their_data() {
        use crate::mods::{Approval, Permission};

        let connection = db::open_in_memory();
        assert!(mods(&connection).unwrap().is_empty());
        let approval = Approval {
            folder: "a".to_owned(),
            author: "A".to_owned(),
            permissions: vec![Permission::Games],
            script: true,
        };
        let approved = Approved::from([("a".to_owned(), approval)]);
        set_mods(&connection, &approved).unwrap();
        assert_eq!(mods(&connection).unwrap(), approved);
        set_mod_data(&connection, "a", &vec![1, 2]).unwrap();
        assert_eq!(mod_data::<Vec<i32>>(&connection, "a").unwrap(), [1, 2]);
        delete_mod_data(&connection, "a").unwrap();
        assert!(mod_data::<Vec<i32>>(&connection, "a").unwrap().is_empty());
        write(&connection, MODS, "{").unwrap();
        assert!(mods(&connection).unwrap().is_empty());
    }

    #[test]
    fn remembers_the_language() {
        let connection = db::open_in_memory();
        assert_eq!(load(&connection).unwrap().language, None);
        set_language(&connection, "de").unwrap();
        set_language(&connection, "pt-BR").unwrap();
        assert_eq!(
            load(&connection).unwrap().language.as_deref(),
            Some("pt-BR")
        );
        assert!(set_language(&connection, "../x").is_err());
    }
}
