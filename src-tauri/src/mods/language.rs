//! Language packs. Whether the texts fit is checked in the interface, which knows all of
//! them (`pack.ts`).

use std::path::Path;

use serde::Serialize;
use serde_json::{Map, Value};

use super::{
    files,
    manifest::{one_line, read_text, turns_text},
};
use crate::errors::{AppError, AppResult, Cause, ErrorCode};

const MAX_FILE: u64 = 256 * 1024;
const MAX_TEXT: usize = 2000;
/// These come with the app and cannot be replaced.
const BUILT_IN: [&str; 2] = ["de", "en"];

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Language {
    /// For example `fr` or `pt-BR`.
    pub code: String,
    pub name: String,
    messages: Value,
}

fn wrong(file: &str, details: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::ModRead, Cause::LanguageInvalid).details(format!("{file}: {details}"))
}

pub fn read(folder: &Path, file: &str) -> AppResult<Language> {
    let path = files::inside(folder, file)?;
    let code = path
        .file_stem()
        .filter(|_| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .and_then(|stem| stem.to_str())
        .filter(|stem| is_code(stem))
        .ok_or_else(|| {
            wrong(
                file,
                "the name has to be a language such as fr.json or pt-BR.json",
            )
        })?
        .to_owned();
    if BUILT_IN.contains(&code.as_str()) {
        return Err(wrong(file, "this language is already part of the app"));
    }
    let messages: Value =
        serde_json::from_str(&read_text(&path, MAX_FILE)?).map_err(|error| wrong(file, error))?;
    check(&messages, 0).map_err(|details| wrong(file, details))?;
    let name = messages["language"]["name"]
        .as_str()
        .map(one_line)
        .filter(|name| (1..=40).contains(&name.chars().count()))
        .ok_or_else(|| wrong(file, "language.name is missing"))?;
    Ok(Language {
        code,
        name,
        messages,
    })
}

/// Two or three letters, then parts such as `-BR` or `-Hant`.
fn is_code(code: &str) -> bool {
    let mut parts = code.split('-');
    let first = parts.next().unwrap_or_default();
    (2..=3).contains(&first.len())
        && first.bytes().all(|letter| letter.is_ascii_lowercase())
        && code.len() <= 35
        && parts.all(|part| {
            (2..=8).contains(&part.len())
                && part.bytes().all(|letter| letter.is_ascii_alphanumeric())
        })
}

fn check(value: &Value, depth: usize) -> Result<(), String> {
    let Value::Object(entries) = value else {
        return Err("only texts in groups".to_owned());
    };
    if depth > 6 {
        return Err("too many groups inside each other".to_owned());
    }
    check_entries(entries, depth)
}

fn check_entries(entries: &Map<String, Value>, depth: usize) -> Result<(), String> {
    for (key, value) in entries {
        match value {
            Value::String(text) if text.len() > MAX_TEXT => {
                return Err(format!("{key} is too long"));
            }
            // They could show the name of the app backwards.
            Value::String(text) if text.contains(turns_text) => {
                return Err(format!("{key} contains a mark that turns text around"));
            }
            Value::String(_) => {}
            Value::Object(_) => check(value, depth + 1)?,
            _ => return Err(format!("{key} is no text")),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn reads_a_pack() {
        let dir = tempfile::tempdir().unwrap();
        let read = |name: &str, text: &str| {
            fs::write(dir.path().join(name), text).unwrap();
            read(dir.path(), name)
        };
        let good = r#"{ "language": { "name": "Français" }, "nav": { "home": "Accueil" } }"#;
        let found = read("fr.json", good).unwrap();
        assert_eq!(
            (found.code.as_str(), found.name.as_str()),
            ("fr", "Français")
        );
        assert!(read("pt-BR.json", good).is_ok());
        for (name, text) in [
            ("de.json", good),
            ("french.json", good),
            ("fr.txt", good),
            ("fr.json", "{}"),
            ("fr.json", "[1]"),
            ("fr.json", r#"{ "language": { "name": "F" }, "nav": 3 }"#),
            (
                "fr.json",
                r#"{ "language": { "name": "F" }, "nav": "\u202e{app}" }"#,
            ),
            (
                "fr.json",
                r#"{ "language": { "name": "F" }, "nav": ["a"] }"#,
            ),
        ] {
            assert_eq!(
                read(name, text).unwrap_err().cause,
                Cause::LanguageInvalid,
                "{name} {text}"
            );
        }
    }
}
