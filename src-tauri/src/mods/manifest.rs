//! `mod.json`: what a mod is and what it wants to do.

use std::{fs, io::Read, path::Path};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::files;
use crate::{
    brand,
    errors::{AppError, AppResult, Cause, ErrorCode},
};

pub const FILE: &str = "mod.json";
/// Raised only if old mods would no longer work.
pub const API_VERSION: u64 = 1;
const MAX_FILE: u64 = 64 * 1024;
const MAX_ID: usize = 40;
const MAX_LANGUAGES: usize = 20;

/// Shown to the user before a mod is switched on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Permission {
    /// Names, playtimes and favorites of all games.
    Games,
    /// When a game starts and ends.
    Events,
    /// Own areas in the interface.
    Panels,
    Notifications,
    /// A few notes of its own.
    Storage,
}

impl Permission {
    pub fn name(self) -> &'static str {
        match self {
            Self::Games => "games",
            Self::Events => "events",
            Self::Panels => "panels",
            Self::Notifications => "notifications",
            Self::Storage => "storage",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    #[serde(rename = "$schema", default)]
    _schema: Option<String>,
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(rename = "apiVersion")]
    _api_version: u64,
    #[serde(default)]
    pub permissions: Vec<Permission>,
    /// A CSS file.
    #[serde(default)]
    pub theme: Option<String>,
    /// JSON files, each named after its language: `languages/fr.json`.
    #[serde(default)]
    pub languages: Vec<String>,
    /// A JavaScript file.
    #[serde(default)]
    pub script: Option<String>,
}

fn invalid(details: impl ToString) -> AppError {
    AppError::new(ErrorCode::ModRead, Cause::ManifestInvalid).details(details)
}

pub fn read(folder: &Path) -> AppResult<Manifest> {
    let file = folder.join(FILE);
    if !file.is_file() {
        return Err(AppError::new(ErrorCode::ModRead, Cause::ManifestMissing));
    }
    parse(&read_text(&file, MAX_FILE)?)
}

/// Mods come from anywhere, so nothing is read without a limit.
pub fn read_text(path: &Path, limit: u64) -> AppResult<String> {
    let bytes = read_bytes(path, limit)?;
    let text = String::from_utf8(bytes).map_err(|_| {
        AppError::new(ErrorCode::ModRead, Cause::ModFileInvalid)
            .details(format!("{} is not UTF-8 text", files::name(path)))
    })?;
    // Some editors on Windows put an invisible mark at the start.
    Ok(text.strip_prefix('\u{feff}').unwrap_or(&text).to_owned())
}

pub fn read_bytes(path: &Path, limit: u64) -> AppResult<Vec<u8>> {
    let failed = |error: std::io::Error| {
        AppError::from_io(ErrorCode::ModRead, &error)
            .details(format!("{}: {error}", files::name(path)))
    };
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(failed)?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(failed)?;
    if bytes.len() as u64 > limit {
        return Err(
            AppError::new(ErrorCode::ModRead, Cause::ModTooLarge).details(format!(
                "{} is larger than {} KB",
                files::name(path),
                limit / 1024
            )),
        );
    }
    Ok(bytes)
}

fn parse(text: &str) -> AppResult<Manifest> {
    let value: Value = serde_json::from_str(text).map_err(invalid)?;
    // First of all, because a newer mod may contain things unknown here.
    let wanted = value.get("apiVersion").and_then(Value::as_u64);
    if let Some(wanted) = wanted.filter(|wanted| *wanted > API_VERSION) {
        return Err(
            AppError::new(ErrorCode::ModRead, Cause::ModNeedsUpdate).details(format!(
                "mod.json asks for apiVersion {wanted}, this version has {API_VERSION}"
            )),
        );
    }
    if wanted == Some(0) {
        return Err(invalid("apiVersion starts at 1"));
    }
    let mut manifest: Manifest = serde_json::from_value(value).map_err(invalid)?;
    if !is_id(&manifest.id) {
        return Err(invalid(format!(
            "id: only a-z, 0-9 and -, at most {MAX_ID} characters"
        )));
    }
    for (field, text, limit) in [
        ("name", &mut manifest.name, 60),
        ("version", &mut manifest.version, 20),
        ("author", &mut manifest.author, 60),
        ("description", &mut manifest.description, 300),
    ] {
        *text = one_line(text);
        if text.is_empty() && field != "description" {
            return Err(invalid(format!("{field} is empty")));
        }
        if text.chars().count() > limit {
            return Err(invalid(format!("{field}: at most {limit} characters")));
        }
    }
    // Otherwise nobody could tell who is speaking.
    if !manifest.name.chars().any(char::is_alphanumeric) {
        return Err(invalid("name: at least one letter or number"));
    }
    if manifest.name.to_lowercase() == brand::APP_NAME.to_lowercase() {
        return Err(invalid("name: this is the name of the launcher"));
    }
    manifest.languages.sort_unstable();
    manifest.languages.dedup();
    if manifest.languages.len() > MAX_LANGUAGES {
        return Err(invalid(format!("at most {MAX_LANGUAGES} languages")));
    }
    if manifest.theme.is_none() && manifest.script.is_none() && manifest.languages.is_empty() {
        return Err(invalid("one of theme, languages or script is needed"));
    }
    manifest.permissions.sort_unstable();
    manifest.permissions.dedup();
    if manifest.script.is_none() && !manifest.permissions.is_empty() {
        return Err(invalid("permissions are only for scripts"));
    }
    Ok(manifest)
}

/// Text for the interface: no line breaks, and nothing that turns the direction of the
/// text around or hides in it.
pub fn one_line(text: &str) -> String {
    let clean: String = text
        .chars()
        .map(|letter| if letter.is_whitespace() { ' ' } else { letter })
        .filter(|letter| !letter.is_control() && !is_invisible(*letter))
        .collect();
    clean
        .split(' ')
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Shows everything after it in the other direction.
pub fn turns_text(letter: char) -> bool {
    matches!(letter, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

fn is_invisible(letter: char) -> bool {
    turns_text(letter)
        || matches!(letter, '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}'
            | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{2060}'..='\u{2065}'
            | '\u{206a}'..='\u{206f}' | '\u{2800}' | '\u{3164}' | '\u{feff}' | '\u{ffa0}'
            | '\u{e0000}'..='\u{e007f}')
}

/// The id is also the name of the folder.
pub fn is_id(id: &str) -> bool {
    /// Windows keeps these names for devices.
    const RESERVED: [&str; 4] = ["con", "prn", "aux", "nul"];
    let numbered = (id.starts_with("com") || id.starts_with("lpt"))
        && id.len() == 4
        && id.ends_with(|last: char| last.is_ascii_digit());
    (1..=MAX_ID).contains(&id.len())
        && id
            .bytes()
            .all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == b'-')
        && !id.starts_with('-')
        && !RESERVED.contains(&id)
        && !numbered
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = r#"{ "id": "night", "name": "Night", "version": "1.0", "author": "A",
        "apiVersion": 1, "theme": "theme.css" }"#;

    fn cause(text: &str) -> Cause {
        parse(text).unwrap_err().cause
    }

    #[test]
    fn reads_a_manifest() {
        let manifest = parse(GOOD).unwrap();
        assert_eq!(manifest.id, "night");
        assert!(manifest.permissions.is_empty());
        let script = GOOD.replace(
            r#""theme": "theme.css""#,
            r#""script": "main.js", "permissions": ["storage", "games", "games"]"#,
        );
        assert_eq!(
            parse(&script).unwrap().permissions,
            [Permission::Games, Permission::Storage]
        );
    }

    #[test]
    fn explains_what_is_wrong() {
        assert_eq!(cause("{"), Cause::ManifestInvalid);
        assert_eq!(cause("[]"), Cause::ManifestInvalid);
        let newer = GOOD.replace(r#""apiVersion": 1"#, r#""apiVersion": 2, "new": true"#);
        assert_eq!(cause(&newer), Cause::ModNeedsUpdate);
        for wrong in [
            GOOD.replace("night", "../x"),
            GOOD.replace("night", "Night"),
            GOOD.replace("night", "nul"),
            GOOD.replace(r#""name": "Night""#, r#""name": " \n ""#),
            GOOD.replace(r#""name": "Night""#, r#""name": "\u3164""#),
            GOOD.replace(r#""name": "Night""#, r#""name": "...""#),
            GOOD.replace(
                r#""name": "Night""#,
                r#""name": "DUMBOOJOO\u200b  launcher""#,
            ),
            GOOD.replace(r#""theme": "theme.css""#, r#""permissions": []"#),
            GOOD.replace(r#""theme""#, r#""them""#),
            GOOD.replace(
                r#""apiVersion": 1"#,
                r#""apiVersion": 1, "permissions": ["files"]"#,
            ),
            GOOD.replace(
                r#""apiVersion": 1"#,
                r#""apiVersion": 1, "permissions": ["games"]"#,
            ),
        ] {
            assert_eq!(cause(&wrong), Cause::ManifestInvalid, "{wrong}");
        }
    }

    #[test]
    fn a_language_counts_once_and_not_too_many_fit() {
        let with = |files: &[String]| {
            let files = serde_json::to_string(files).unwrap();
            GOOD.replace(
                r#""theme": "theme.css""#,
                &format!(r#""languages": {files}"#),
            )
        };
        let same = vec!["fr.json".to_owned(); 5000];
        assert_eq!(parse(&with(&same)).unwrap().languages, ["fr.json"]);
        let many: Vec<_> = (0..21).map(|number| format!("{number}/fr.json")).collect();
        assert_eq!(cause(&with(&many)), Cause::ManifestInvalid);
    }

    #[test]
    fn names_cannot_hide_anything() {
        assert_eq!(one_line("  A\n\u{202e}B\u{200b}  c\t"), "A B c");
        assert!(is_id("com10") && !is_id("com1") && !is_id("-a") && !is_id(""));
    }
}
