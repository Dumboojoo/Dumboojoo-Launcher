use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

use crate::errors::{AppError, AppResult, Cause, ErrorCode};

const LANGUAGE: &str = "language";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// `None` until the user has chosen one on the first start.
    pub language: Option<String>,
}

pub fn load(connection: &Connection) -> AppResult<Settings> {
    let language = connection
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            [LANGUAGE],
            |row| row.get(0),
        )
        .optional()?;
    Ok(Settings { language })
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
    connection.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        [LANGUAGE, language],
    )?;
    Ok(())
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
