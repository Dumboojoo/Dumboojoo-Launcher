use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

use crate::errors::{AppError, AppResult, Cause, ErrorCode};

const LANGUAGE: &str = "language";
const STEAM_ACCOUNT: &str = "steam_account";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// `None` until the user has chosen one on the first start.
    pub language: Option<String>,
}

pub fn load(connection: &Connection) -> AppResult<Settings> {
    let language = read(connection, LANGUAGE)?;
    Ok(Settings { language })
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
