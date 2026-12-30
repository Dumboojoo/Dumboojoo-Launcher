//! Installed Epic Games, read from the files of the old and the new launcher.
//! Nothing is ever written there. Epic keeps no usable playtime on the computer.

mod current;
mod legacy;

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

use super::{FoundGame, GameSource, LaunchPlan, Request, Scan, SourceId, not_installed};
use crate::{
    errors::{AppError, AppResult, Cause, ErrorCode},
    library::{Game, Pictures},
    platform::{self, EpicFolders},
};

const NAME: &str = SourceId::Epic.launcher();

/// What both launchers know about an installed game.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Installation {
    /// Epic's own short name for the game. Both launchers use the same one.
    app: String,
    namespace: String,
    item: String,
    title: Option<String>,
    folder: PathBuf,
}

impl Installation {
    fn link(&self) -> String {
        let parts = [&self.namespace, &self.item, &self.app];
        let id: Vec<String> = if parts.iter().any(|part| part.is_empty()) {
            vec![encode(&self.app)]
        } else {
            parts.into_iter().map(|part| encode(part)).collect()
        };
        format!(
            "com.epicgames.launcher://apps/{}?action=launch&silent=true",
            id.join("%3A")
        )
    }

    fn title(&self) -> Option<&str> {
        self.title
            .as_deref()
            .map(str::trim)
            .filter(|title| !title.is_empty())
    }

    fn name(&self) -> String {
        self.title()
            .map(str::to_owned)
            .or_else(|| Some(self.folder.file_name()?.to_string_lossy().into_owned()))
            .unwrap_or_else(|| self.app.clone())
    }
}

/// Percent-encodes everything that has a meaning in a link.
fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                char::from(byte).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

pub struct EpicSource;

impl GameSource for EpicSource {
    fn discover(&self, _request: &Request) -> AppResult<Scan> {
        scan(&platform::epic_folders())
    }

    fn launch_plan(&self, game: &Game) -> AppResult<LaunchPlan> {
        // Epic would install a missing game instead of saying that it is gone.
        let mut problems = Vec::new();
        installations(&platform::epic_folders(), &mut problems)
            .into_iter()
            .find(|one| one.app == game.source_id && one.folder.is_dir())
            .map(|one| LaunchPlan::Link(one.link()))
            .ok_or_else(|| {
                let mut error = not_installed(game, NAME);
                // The folder is there, so an unreadable list is the real reason.
                if let Some(problem) = problems.pop()
                    && game.install_dir.as_deref().is_some_and(Path::is_dir)
                {
                    error.cause = problem.cause;
                    error.details = problem.details;
                }
                error
            })
    }

    /// Epic has no known link to a single installed game, so this only opens it.
    fn manage_link(&self, _game: &Game) -> Option<String> {
        Some("com.epicgames.launcher://".into())
    }

    fn is_present(&self, game: &Game) -> bool {
        with_known(|found, complete| is_installed(game, found, complete))
    }

    fn folder_now(&self, game: &Game) -> Option<PathBuf> {
        with_known(|found, _| listed_folder(game, found).map(Path::to_owned))
    }
}

/// The list is the same for all games that are checked in one go. Also says whether all
/// of it could be read.
fn with_known<T>(work: impl FnOnce(&[Installation], bool) -> T) -> T {
    static KNOWN: Mutex<Option<(Instant, Vec<Installation>, bool)>> = Mutex::new(None);
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let (_, found, complete) = match known.take() {
        Some(list) if list.0.elapsed() < Duration::from_secs(5) => known.insert(list),
        _ => {
            let mut problems = Vec::new();
            let found = installations(&platform::epic_folders(), &mut problems);
            known.insert((Instant::now(), found, problems.is_empty()))
        }
    };
    work(found, *complete)
}

/// Installing a game again can put it into another folder.
fn listed_folder<'a>(game: &Game, found: &'a [Installation]) -> Option<&'a Path> {
    found
        .iter()
        .find(|one| one.app == game.source_id && one.folder.is_dir())
        .map(|one| one.folder.as_path())
}

/// Uninstalling can leave the folder behind. Only a list that can be read proves it.
fn is_installed(game: &Game, found: &[Installation], complete: bool) -> bool {
    listed_folder(game, found).is_some()
        || (!complete && game.install_dir.as_deref().is_some_and(Path::is_dir))
}

fn file_error(file: &Path, cause: Cause, details: impl ToString) -> AppError {
    AppError::new(ErrorCode::SourceFile, cause)
        .with("launcher", NAME)
        .path(file)
        .details(details)
}

fn installations(folders: &EpicFolders, problems: &mut Vec<AppError>) -> Vec<Installation> {
    let new = folders
        .data
        .iter()
        .flat_map(|folder| current::read(folder, problems))
        .collect::<Vec<_>>();
    let old = folders
        .manifests
        .iter()
        .flat_map(|folder| legacy::read(folder, problems))
        .collect::<Vec<_>>();
    // After switching launchers a game can be in both. The new one is right then.
    let mut seen = HashSet::new();
    new.into_iter()
        .chain(old)
        .filter(|one| seen.insert(one.app.clone()))
        .collect()
}

fn scan(folders: &EpicFolders) -> AppResult<Scan> {
    if folders.data.is_empty() && folders.manifests.is_empty() {
        return Err(
            AppError::new(ErrorCode::SourceScan, platform::EPIC_MISSING).with("launcher", NAME)
        );
    }
    let mut problems = Vec::new();
    let mut games = Vec::new();
    for one in installations(folders, &mut problems) {
        if !one.folder.is_dir() {
            problems.push(
                AppError::new(
                    ErrorCode::SourceFolder,
                    Cause::for_missing_folder(&one.folder),
                )
                .with("launcher", NAME)
                .path(&one.folder),
            );
            continue;
        }
        games.push(FoundGame {
            source: SourceId::Epic,
            name: one.name(),
            name_is_guess: one.title().is_none(),
            source_id: one.app,
            exec_path: None,
            install_dir: Some(one.folder),
            stats: None,
            pictures: Pictures::default(),
        });
    }
    Ok(Scan {
        games,
        problems,
        ..Scan::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;

    #[test]
    fn a_folder_left_behind_is_no_installed_game() {
        let fake = Fake::new();
        let folder = fake.folder("a");
        fake.item("a", json!({ "InstallLocation": folder }));
        let library = crate::db::open_in_memory();
        let library = crate::library::Library::new(&library);
        let mut game = library
            .game(crate::library::test_game(&library, "a"))
            .unwrap();
        game.install_dir = Some(folder.clone().into());
        let found = installations(&fake.folders(), &mut Vec::new());
        assert!(is_installed(&game, &found, true));
        assert!(!is_installed(&game, &[], true));
        // The list could not be read, so nobody knows.
        assert!(is_installed(&game, &[], false));
        // Installed again somewhere else.
        game.install_dir = Some(fake.0.path().join("old"));
        assert!(is_installed(&game, &found, true));
        assert_eq!(listed_folder(&game, &found), Some(Path::new(&folder)));
        fs::remove_dir_all(folder).unwrap();
        assert!(!is_installed(&game, &found, true));
    }

    struct Fake(tempfile::TempDir);

    impl Fake {
        fn new() -> Self {
            let fake = Self(tempfile::tempdir().unwrap());
            for folder in ["data/cache/prod", "manifests", "games"] {
                fs::create_dir_all(fake.0.path().join(folder)).unwrap();
            }
            fake
        }

        fn folder(&self, name: &str) -> String {
            let path = self.0.path().join("games").join(name);
            fs::create_dir_all(&path).unwrap();
            path.to_string_lossy().into_owned()
        }

        fn write(&self, file: &str, text: impl ToString) {
            fs::write(self.0.path().join(file), text.to_string()).unwrap();
        }

        fn folders(&self) -> EpicFolders {
            EpicFolders {
                data: vec![self.0.path().join("data")],
                manifests: vec![self.0.path().join("manifests")],
            }
        }

        fn scan(&self) -> Scan {
            scan(&self.folders()).unwrap()
        }

        fn item(&self, app: &str, extra: serde_json::Value) {
            let mut item = json!({
                "FormatVersion": 0,
                "AppName": app,
                "DisplayName": format!("Game {app}"),
                "CatalogNamespace": "space",
                "CatalogItemId": "item",
                "MainGameAppName": app,
                "AppCategories": ["public", "games", "applications"],
                "InstallLocation": self.folder(app),
                "bIsIncompleteInstall": false,
            });
            for (key, value) in extra.as_object().unwrap() {
                item[key] = value.clone();
            }
            self.write(&format!("manifests/{app}.item"), item);
        }

        fn log(&self, records: &[serde_json::Value]) -> String {
            let mut text = json!({"version": 1, "entries": records.len()}).to_string();
            for (index, extra) in records.iter().enumerate() {
                let mut record = json!({
                    "installationId": format!("id-{index}"),
                    "complete": true,
                    "platform": "Windows",
                    "namespace": "space",
                    "itemId": format!("item-{index}"),
                    "artifactId": format!("App{index}"),
                    "dir": self.folder(&format!("Folder {index}")),
                    "launchExecutable": "Game.exe",
                    "sidecar": {"revision": 0},
                });
                for (key, value) in extra.as_object().unwrap() {
                    record[key] = value.clone();
                }
                text = format!("{text}\n{record}");
            }
            text
        }
    }

    fn names(scan: &Scan) -> Vec<&str> {
        scan.games.iter().map(|game| game.name.as_str()).collect()
    }

    #[test]
    fn old_launcher_without_add_ons_and_engine() {
        let fake = Fake::new();
        fake.item("Alpha", json!({}));
        fake.item(
            "Dlc",
            json!({"AppCategories": ["addons"], "MainGameAppName": "Alpha"}),
        );
        fake.item("Dlc2", json!({"MainGameAppName": "Alpha"}));
        fake.item(
            "Standalone",
            json!({"AppCategories": ["addons", "addons/launchable"], "MainGameAppName": "Alpha"}),
        );
        fake.item("UE_5.8", json!({"AppCategories": ["engines"]}));
        fake.item("Plugin", json!({"CompatibleApps": ["UE_5.8"]}));
        fake.item("Loading", json!({"bIsIncompleteInstall": true}));
        let scan = fake.scan();
        assert_eq!(names(&scan), ["Game Alpha", "Game Standalone"]);
        assert!(scan.problems.is_empty());
    }

    #[test]
    fn broken_and_incomplete_manifests_are_reported() {
        let fake = Fake::new();
        fake.item("Alpha", json!({}));
        fake.write("manifests/broken.item", "{ \"AppName\": ");
        fake.write("manifests/empty.item", "{}");
        fake.write("manifests/notes.txt", "ignored");
        fake.item("Gone", json!({"InstallLocation": "/this/folder/is/gone"}));
        let scan = fake.scan();
        assert_eq!(names(&scan), ["Game Alpha"]);
        assert_eq!(scan.problems.len(), 3, "{:?}", scan.problems);
    }

    #[test]
    fn new_launcher_uses_the_last_entry() {
        let fake = Fake::new();
        let log = fake.log(&[
            json!({}),
            json!({"parentInstallationId": "id-0"}),
            json!({"complete": false}),
            json!({"isFab": true}),
            json!({"artifactId": "UE_5.8"}),
            json!({}),
            json!({"installationId": "id-5", "deleted": true, "dir": ""}),
            json!({}),
            json!({}),
            json!({}),
        ]);
        // The last line is cut off, as if the launcher was still writing it.
        fake.write("data/installations.jsonl", &log[..log.len() - 20]);
        fake.write(
            "data/cache/prod/catalog-cache.json",
            json!({"items": {
                "item-0": {"item": {"title": "Tiny Farm", "categories": [{"path": "games"}]}},
                "item-7": {"item": {"title": "  "}},
                "item-8": {"item": {"title": "Editor", "categories": [{"path": "software"}]}},
            }}),
        );
        let scan = fake.scan();
        assert_eq!(names(&scan), ["Tiny Farm", "Folder 7"]);
        assert!(scan.problems.is_empty(), "{:?}", scan.problems);
    }

    #[test]
    fn a_damaged_line_costs_only_itself() {
        let fake = Fake::new();
        let log = fake.log(&[json!({}), json!({})]);
        fake.write(
            "data/installations.jsonl",
            log.replacen('\n', "\n{oops\n", 1),
        );
        fake.write("data/cache/prod/catalog-cache.json", "not json");
        let scan = fake.scan();
        assert_eq!(names(&scan), ["Folder 0", "Folder 1"]);
        assert!(scan.games[0].name_is_guess);
        // The line and the list of titles.
        assert_eq!(scan.problems.len(), 2);
    }

    #[test]
    fn a_game_known_to_both_launchers_appears_once() {
        let fake = Fake::new();
        fake.item("App0", json!({}));
        fake.write("data/installations.jsonl", fake.log(&[json!({})]));
        assert_eq!(names(&fake.scan()), ["Folder 0"]);
    }

    #[test]
    fn links_are_encoded() {
        let mut one = Installation {
            app: "My App&x".into(),
            namespace: "space".into(),
            item: "item".into(),
            title: None,
            folder: PathBuf::new(),
        };
        assert_eq!(
            one.link(),
            "com.epicgames.launcher://apps/space%3Aitem%3AMy%20App%26x?action=launch&silent=true"
        );
        one.item.clear();
        assert!(one.link().contains("apps/My%20App%26x?"));
        assert_eq!(one.name(), "My App&x");
    }

    #[test]
    fn explains_that_epic_is_missing() {
        let error = scan(&EpicFolders::default()).unwrap_err();
        assert_eq!(error.code, ErrorCode::SourceScan);
        assert_eq!(error.cause, platform::EPIC_MISSING);
    }
}
