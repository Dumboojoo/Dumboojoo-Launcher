//! Achievements, read from the files Steam keeps on this computer.
//!
//! `UserGameStatsSchema_<app>.bin` describes the achievements of a game,
//! `UserGameStats_<account>_<app>.bin` says which ones the user has. If either is
//! missing, nothing is guessed.

use std::{collections::HashMap, fs, io, path::Path};

use super::{
    NAME,
    binary::{self, Value},
};
use crate::{
    errors::{AppError, AppResult, Cause, ErrorCode},
    sources::{Achievement, Achievements},
};

/// Steam's own names for the languages of the interface.
const LANGUAGES: &[(&str, &str)] = &[
    ("de", "german"),
    ("en", "english"),
    ("es", "spanish"),
    ("fr", "french"),
    ("it", "italian"),
    ("ja", "japanese"),
    ("ko", "koreana"),
    ("nl", "dutch"),
    ("pl", "polish"),
    ("pt", "portuguese"),
    ("pt-BR", "brazilian"),
    ("ru", "russian"),
    ("tr", "turkish"),
    ("uk", "ukrainian"),
    ("zh", "schinese"),
];

pub fn read(
    root: &Path,
    account: &str,
    app: &str,
    language: &str,
) -> AppResult<Option<Achievements>> {
    let folder = root.join("appcache").join("stats");
    let schema = read_file(&folder.join(format!("UserGameStatsSchema_{app}.bin")))?;
    let progress = read_file(&folder.join(format!("UserGameStats_{account}_{app}.bin")))?;
    let (Some(schema), Some(progress)) = (schema, progress) else {
        return Ok(None);
    };
    let (Some(stats), Some(progress)) = (
        schema.get(app).and_then(|game| game.get("stats")),
        progress.get("cache"),
    ) else {
        return Ok(None);
    };
    let language = LANGUAGES
        .iter()
        .find(|(code, _)| *code == language)
        .map_or("english", |(_, name)| name);
    let rarities = rarities(
        &root
            .join("userdata")
            .join(account)
            .join("config/librarycache")
            .join(format!("{app}.json")),
    );

    let mut list = Vec::new();
    for (stat, definition) in stats.entries() {
        let Some(bits) = definition.get("bits") else {
            continue;
        };
        let own = progress.get(stat);
        // Steam stores 32 switches in one number, which can look negative.
        let switches = own.and_then(|own| own.number("data")).unwrap_or(0) as u32;
        let times = own.and_then(|own| own.get("AchievementTimes"));
        for (bit, achievement) in bits.entries() {
            let Some(position) = bit.parse::<u32>().ok().filter(|bit| *bit < 32) else {
                continue;
            };
            let unlocked = switches >> position & 1 == 1;
            let time = times
                .and_then(|times| times.number(bit))
                .filter(|time| unlocked && *time > 0);
            list.push(describe(achievement, unlocked, time, language, &rarities));
        }
    }
    if list.is_empty() {
        return Ok(None);
    }
    // The newest ones first, then those that are still open in the game's order.
    list.sort_by_key(|one| {
        (
            !one.unlocked,
            std::cmp::Reverse(one.unlocked_at),
            one.name.is_none(),
        )
    });
    Ok(Some(Achievements {
        unlocked: list.iter().filter(|one| one.unlocked).count(),
        total: list.len(),
        list,
    }))
}

/// `None` if the file does not exist. That is normal for many games.
fn read_file(file: &Path) -> AppResult<Option<Value>> {
    let failed = |cause| {
        AppError::new(ErrorCode::SourceFile, cause)
            .with("launcher", NAME)
            .path(file)
    };
    let bytes = match fs::read(file) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(failed(Cause::from_io(&error)).details(&error)),
    };
    binary::parse(&bytes)
        .map(Some)
        .map_err(|error| failed(Cause::DataUnreadable).details(error))
}

fn describe(
    achievement: &Value,
    unlocked: bool,
    unlocked_at: Option<i64>,
    language: &str,
    rarities: &HashMap<String, f64>,
) -> Achievement {
    let id = achievement.text("name").unwrap_or_default();
    let display = achievement.get("display");
    let hidden = display.and_then(|display| display.number("hidden")) == Some(1);
    let secret = hidden && !unlocked;
    let text = |key: &str| {
        let texts = display?.get(key)?;
        // Some games have one text for all languages.
        let text = match texts {
            Value::Text(text) => text,
            _ => [language, "english"]
                .iter()
                .find_map(|language| texts.text(language).filter(|text| !text.trim().is_empty()))?,
        };
        Some(text.trim().to_owned()).filter(|text| !text.is_empty())
    };
    Achievement {
        name: (!secret).then(|| text("name").unwrap_or_else(|| id.to_owned())),
        description: text("desc").filter(|_| !secret),
        unlocked,
        unlocked_at,
        rarity: rarities.get(id).copied(),
    }
}

/// How many players have each achievement. Steam stores this only for some games
/// and often not for every achievement, so a missing value is normal.
fn rarities(file: &Path) -> HashMap<String, f64> {
    let mut found = HashMap::new();
    if let Some(json) = fs::read(file)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
    {
        collect_rarities(&json, 0, &mut found);
    }
    found
}

fn collect_rarities(json: &serde_json::Value, depth: usize, found: &mut HashMap<String, f64>) {
    use serde_json::Value as Json;
    match json {
        Json::Object(fields) => {
            if let (Some(id), Some(share)) = (
                fields.get("strID").and_then(Json::as_str),
                fields.get("flAchieved").and_then(Json::as_f64),
            ) && share > 0.0
                && share <= 100.0
            {
                found.insert(id.to_owned(), share);
            }
            for value in fields.values() {
                collect_rarities(value, depth, found);
            }
        }
        Json::Array(values) => {
            for value in values {
                collect_rarities(value, depth, found);
            }
        }
        // One part of the file is JSON again, packed into a text.
        Json::String(text)
            if depth == 0 && text.starts_with('[') && text.contains("flAchieved") =>
        {
            if let Ok(inner) = serde_json::from_str(text) {
                collect_rarities(&inner, 1, found);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::steam::binary::build::{map, number, text};

    /// Files of a made-up game and a made-up account.
    struct Fake(tempfile::TempDir);

    impl Fake {
        fn new() -> Self {
            Self(tempfile::tempdir().unwrap())
        }

        fn write(&self, file: &str, bytes: &[u8]) {
            let path = self.0.path().join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }

        fn schema(&self) {
            let one = |bit: &str, id: &str, english: &str, german: &str, hidden: i32| {
                map(
                    bit,
                    &[
                        text("name", id),
                        map(
                            "display",
                            &[
                                map("name", &[text("english", english), text("german", german)]),
                                map("desc", &[text("english", "Do it"), text("german", "")]),
                                number("hidden", hidden),
                            ],
                        ),
                    ],
                )
            };
            let stats = map(
                "stats",
                &[
                    map(
                        "1",
                        &[
                            text("type", "ACHIEVEMENTS"),
                            map(
                                "bits",
                                &[
                                    one("0", "FIRST", "First", "Erstes", 0),
                                    one("5", "SECRET", "Secret", "Geheim", 1),
                                    one("31", "LAST", "Last", "", 1),
                                ],
                            ),
                        ],
                    ),
                    map("2", &[text("type", "INT"), text("name", "steps")]),
                ],
            );
            self.write(
                "appcache/stats/UserGameStatsSchema_10.bin",
                &[map("10", &[stats, number("version", 3)]), vec![8]].concat(),
            );
        }

        fn progress(&self, data: i32) {
            let stat = map(
                "1",
                &[
                    number("data", data),
                    map("AchievementTimes", &[number("0", 1000), number("31", 2000)]),
                ],
            );
            self.write(
                "appcache/stats/UserGameStats_1_10.bin",
                &[map("cache", &[number("crc", 1), stat]), vec![8]].concat(),
            );
        }

        fn read(&self, language: &str) -> AppResult<Option<Achievements>> {
            read(self.0.path(), "1", "10", language)
        }
    }

    #[test]
    fn combines_description_and_progress() {
        let fake = Fake::new();
        fake.schema();
        // The first and the last of 32 switches.
        fake.progress(i32::MIN | 1);
        let inner = r#"[["FIRST",{"strID":"FIRST","flAchieved":41.5}]]"#;
        let json = serde_json::json!([
            ["achievementmap", { "data": inner }],
            ["achievements", { "data": { "vecHighlight": [{ "strID": "LAST", "flAchieved": 3.25 }] } }]
        ]);
        fake.write(
            "userdata/1/config/librarycache/10.json",
            json.to_string().as_bytes(),
        );

        let found = fake.read("de").unwrap().unwrap();
        assert_eq!((found.unlocked, found.total), (2, 3));
        let [last, first, secret] = &found.list[..] else {
            panic!("{found:?}");
        };
        // No German name, so the English one is used.
        assert_eq!(last.name.as_deref(), Some("Last"));
        assert_eq!(last.unlocked_at, Some(2000));
        assert_eq!(last.rarity, Some(3.25));
        assert_eq!(first.name.as_deref(), Some("Erstes"));
        assert_eq!(first.description.as_deref(), Some("Do it"));
        assert_eq!(first.rarity, Some(41.5));
        assert!(!secret.unlocked);
        assert_eq!((&secret.name, &secret.description), (&None, &None));
        assert_eq!(
            fake.read("xx").unwrap().unwrap().list[1].name.as_deref(),
            Some("First")
        );
    }

    #[test]
    fn missing_files_mean_unknown_and_not_zero() {
        let fake = Fake::new();
        assert_eq!(fake.read("de").unwrap(), None);
        fake.schema();
        assert_eq!(fake.read("de").unwrap(), None);
        fake.progress(0);
        let found = fake.read("de").unwrap().unwrap();
        assert_eq!((found.unlocked, found.total), (0, 3));
        // A stored time does not count while the switch is off.
        assert!(found.list.iter().all(|one| one.unlocked_at.is_none()));
    }

    #[test]
    fn broken_files_are_reported() {
        let fake = Fake::new();
        fake.schema();
        fake.write(
            "appcache/stats/UserGameStats_1_10.bin",
            b"\x00cache\x00\x02da",
        );
        let error = fake.read("de").unwrap_err();
        assert_eq!(error.cause, Cause::DataUnreadable);
        fake.write("appcache/stats/UserGameStats_1_10.bin", b"");
        assert_eq!(fake.read("de").unwrap(), None);
        // Broken extra data only costs the rarities.
        fake.progress(1);
        fake.write("userdata/1/config/librarycache/10.json", b"{\"half");
        assert_eq!(fake.read("de").unwrap().unwrap().list[0].rarity, None);
    }

    #[test]
    fn a_game_without_achievements_has_none() {
        let fake = Fake::new();
        fake.progress(1);
        fake.write(
            "appcache/stats/UserGameStatsSchema_10.bin",
            &[map("10", &[map("stats", &[])]), vec![8]].concat(),
        );
        assert_eq!(fake.read("de").unwrap(), None);
    }
}
