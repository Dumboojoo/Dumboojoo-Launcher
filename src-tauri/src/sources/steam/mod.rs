//! Installed Steam games, read from Steam's own files. Nothing is ever written
//! there, and no connection to Steam or a key is needed.

mod accounts;
mod achievements;
mod artwork;
mod binary;
mod vdf;

use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Component, Path, PathBuf},
};

use self::vdf::Value;
use super::{
    Account, Achievements, FoundGame, GameSource, LaunchPlan, Request, Scan, SourceId, Stats,
    not_installed,
};
use crate::{
    errors::{AppError, AppResult, Cause, ErrorCode},
    library::{Game, Pictures},
    platform,
};

const NAME: &str = SourceId::Steam.launcher();
/// Set in `StateFlags` when a game can be played, even if an update is waiting.
const FULLY_INSTALLED: u32 = 4;
/// Steamworks Common Redistributables
const REDISTRIBUTABLES: &str = "228980";

pub struct SteamSource;

impl GameSource for SteamSource {
    fn discover(&self, request: &Request) -> AppResult<Scan> {
        scan(&platform::steam_folders(), request.account)
    }

    fn launch_plan(&self, game: &Game) -> AppResult<LaunchPlan> {
        // Steam would offer to install the game instead of starting it.
        if !is_app_id(&game.source_id) || !self.is_present(game) {
            return Err(not_installed(game, NAME));
        }
        Ok(LaunchPlan::Link(format!(
            "steam://rungameid/{}",
            game.source_id
        )))
    }

    /// The page of the game. There is also a link that uninstalls at once, but that
    /// is up to the user in Steam.
    fn manage_link(&self, game: &Game) -> Option<String> {
        is_app_id(&game.source_id).then(|| format!("steam://nav/games/details/{}", game.source_id))
    }

    fn is_present(&self, game: &Game) -> bool {
        is_unchanged(game) || self.folder_now(game).is_some()
    }

    /// Reads all libraries, so it only looks if the game is no longer where it was.
    fn folder_now(&self, game: &Game) -> Option<PathBuf> {
        if is_unchanged(game) {
            return None;
        }
        moved_to(&platform::steam_folders(), &game.source_id)
    }

    fn stats(&self, account: Option<&str>) -> AppResult<Option<HashMap<String, Stats>>> {
        match current_account(&platform::steam_folders(), account) {
            Some((root, id)) => accounts::stats(&root, &id),
            None => Ok(None),
        }
    }

    fn achievements(
        &self,
        game: &Game,
        account: Option<&str>,
        language: &str,
    ) -> AppResult<Option<Achievements>> {
        match current_account(&platform::steam_folders(), account) {
            Some((root, id)) => achievements::read(&root, &id, &game.source_id, language),
            None => Ok(None),
        }
    }
}

/// Whether the game is where the last import has found it.
fn is_unchanged(game: &Game) -> bool {
    let Some(folder) = &game.install_dir else {
        return false;
    };
    // Uninstalling can leave the folder behind, but never the manifest.
    let manifest = folder
        .ancestors()
        .find(|parent| {
            parent
                .file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case("steamapps"))
        })
        .map(|steamapps| steamapps.join(manifest_name(&game.source_id)));
    folder.is_dir() && manifest.is_none_or(|file| file.is_file())
}

/// Steam can move a game to another library, and nobody tells this launcher.
fn moved_to(roots: &[PathBuf], app: &str) -> Option<PathBuf> {
    let mut ignored = Vec::new();
    roots
        .iter()
        .flat_map(|root| libraries(root, &mut ignored))
        .find_map(|steamapps| {
            read_manifest(&steamapps.join(manifest_name(app)), &steamapps)
                .ok()
                .flatten()?
                .install_dir
        })
}

fn manifest_name(app: &str) -> String {
    format!("appmanifest_{app}.acf")
}

/// Reads one of Steam's text files.
fn read(file: &Path) -> AppResult<Value> {
    let failed = |cause| {
        AppError::new(ErrorCode::SourceFile, cause)
            .with("launcher", NAME)
            .path(file)
    };
    let bytes = fs::read(file).map_err(|error| failed(Cause::from_io(&error)).details(&error))?;
    vdf::parse(&String::from_utf8_lossy(&bytes))
        .map_err(|error| failed(Cause::DataUnreadable).details(error))
}

fn scan(roots: &[PathBuf], account: Option<&str>) -> AppResult<Scan> {
    if roots.is_empty() {
        return Err(
            AppError::new(ErrorCode::SourceScan, Cause::LauncherMissing).with("launcher", NAME)
        );
    }
    let mut result = Scan::default();

    let (accounts, owners) = accounts_in(roots);
    result.account = choose_account(&accounts, account);
    result.accounts = accounts;
    let stats = result.account.as_ref().and_then(|id| {
        accounts::stats(owners.get(id)?, id)
            .map_err(|error| result.problems.push(error))
            .ok()
            .flatten()
    });

    let mut seen = HashSet::new();
    for root in roots {
        for steamapps in libraries(root, &mut result.problems) {
            for game in games_in(&steamapps, &mut result.problems) {
                // The same library can belong to two installations of Steam.
                if !seen.insert(game.source_id.clone()) {
                    continue;
                }
                let id = &game.source_id;
                result.games.push(FoundGame {
                    pictures: artwork::find_all(roots, id),
                    // A game without an entry was never played with this account.
                    stats: stats
                        .as_ref()
                        .map(|stats| stats.get(id).copied().unwrap_or_default()),
                    ..game
                });
            }
        }
    }
    Ok(result)
}

/// All accounts, and the installation each one is used in.
fn accounts_in(roots: &[PathBuf]) -> (Vec<Account>, HashMap<String, &Path>) {
    let mut accounts = Vec::new();
    let mut owners: HashMap<String, &Path> = HashMap::new();
    for root in roots {
        for found in accounts::list(root) {
            // An old installation can be left behind. The one in use is right.
            match owners.get(&found.id) {
                None => {
                    owners.insert(found.id.clone(), root);
                    accounts.push(found);
                }
                Some(other)
                    if accounts::last_change(root, &found.id)
                        > accounts::last_change(other, &found.id) =>
                {
                    owners.insert(found.id, root);
                }
                Some(_) => {}
            }
        }
    }
    (accounts, owners)
}

fn current_account(roots: &[PathBuf], wanted: Option<&str>) -> Option<(PathBuf, String)> {
    let (accounts, owners) = accounts_in(roots);
    let id = choose_account(&accounts, wanted)?;
    let root = owners.get(&id)?.to_path_buf();
    Some((root, id))
}

/// With several accounts the user has to decide.
fn choose_account(accounts: &[Account], wanted: Option<&str>) -> Option<String> {
    let chosen = match accounts {
        [only] => Some(only),
        _ => accounts
            .iter()
            .find(|account| Some(account.id.as_str()) == wanted),
    };
    chosen.map(|account| account.id.clone())
}

/// The `steamapps` folder of every library, on all drives.
fn libraries(root: &Path, problems: &mut Vec<AppError>) -> Vec<PathBuf> {
    let main = steamapps_in(root);
    let list = main.join("libraryfolders.vdf");
    let mut folders = vec![root.to_path_buf()];
    // A fresh installation has no list yet.
    if list.exists() {
        match read(&list) {
            Ok(file) => folders.extend(
                file.get("libraryfolders")
                    .map_or(&[][..], Value::entries)
                    .iter()
                    .filter(|(key, _)| key.parse::<u32>().is_ok())
                    // Old versions store the path directly, newer ones in a block.
                    .filter_map(|(_, entry)| entry.as_text().or_else(|| entry.text("path")))
                    .map(|path| platform::steam_library(root, path.into())),
            ),
            Err(error) => problems.push(error),
        }
    }

    let mut seen = HashSet::new();
    folders.retain(|folder| seen.insert(platform::path_key(folder)));
    folders
        .into_iter()
        .filter_map(|folder| {
            let steamapps = steamapps_in(&folder);
            if steamapps.is_dir() {
                return Some(steamapps);
            }
            problems.push(missing_folder(&steamapps));
            None
        })
        .collect()
}

fn missing_folder(folder: &Path) -> AppError {
    AppError::new(ErrorCode::SourceFolder, Cause::for_missing_folder(folder))
        .with("launcher", NAME)
        .path(folder)
}

/// Old installations on Linux spell the folder differently.
fn steamapps_in(folder: &Path) -> PathBuf {
    let old = folder.join("SteamApps");
    let new = folder.join("steamapps");
    if !new.is_dir() && old.is_dir() {
        old
    } else {
        new
    }
}

fn games_in(steamapps: &Path, problems: &mut Vec<AppError>) -> Vec<FoundGame> {
    let files = match fs::read_dir(steamapps) {
        Ok(files) => files,
        Err(error) => {
            problems.push(
                AppError::from_io(ErrorCode::SourceFolder, &error)
                    .with("launcher", NAME)
                    .path(steamapps),
            );
            return Vec::new();
        }
    };
    let mut manifests: Vec<PathBuf> = files
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("appmanifest_") && name.ends_with(".acf"))
        })
        .collect();
    manifests.sort();
    manifests
        .iter()
        .filter_map(|file| {
            read_manifest(file, steamapps).unwrap_or_else(|error| {
                problems.push(error);
                None
            })
        })
        .collect()
}

/// `None` for tools and for games that are not completely installed.
fn read_manifest(file: &Path, steamapps: &Path) -> AppResult<Option<FoundGame>> {
    let unreadable = |details: &str| {
        AppError::new(ErrorCode::SourceFile, Cause::DataUnreadable)
            .with("launcher", NAME)
            .path(file)
            .details(details)
    };
    let manifest = read(file)?;
    let app = manifest
        .get("AppState")
        .ok_or_else(|| unreadable("no AppState"))?;
    let id: u32 = app.number("appid").ok_or_else(|| unreadable("no appid"))?;
    let id = id.to_string();
    if app.number::<u32>("StateFlags").unwrap_or(0) & FULLY_INSTALLED == 0 {
        return Ok(None);
    }
    let folder_name = app
        .text("installdir")
        .map(Path::new)
        .filter(|path| {
            path.components().next().is_some()
                && path
                    .components()
                    .all(|part| matches!(part, Component::Normal(_)))
        })
        .ok_or_else(|| unreadable("no valid installdir"))?;
    let folder = steamapps.join("common").join(folder_name);
    let name = app
        .text("name")
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map_or_else(|| folder_name.display().to_string(), str::to_owned);

    if is_tool(&id, &name, &folder) {
        return Ok(None);
    }
    if !folder.is_dir() {
        return Err(missing_folder(&folder));
    }
    Ok(Some(FoundGame {
        source: SourceId::Steam,
        source_id: id,
        name,
        name_is_guess: false,
        exec_path: None,
        install_dir: Some(folder),
        stats: None,
        pictures: Pictures::default(),
    }))
}

/// Things Steam installs next to games: Proton, runtimes, redistributables.
fn is_tool(id: &str, name: &str, folder: &Path) -> bool {
    if id == REDISTRIBUTABLES || name.starts_with("Steam Linux Runtime") {
        return true;
    }
    // There are games called "Proton …" too, so the next word decides.
    let is_proton = name.strip_prefix("Proton ").is_some_and(|rest| {
        rest.starts_with(|letter: char| letter.is_ascii_digit())
            || [
                "Experimental",
                "Hotfix",
                "Next",
                "EasyAntiCheat",
                "BattlEye",
                "Voice Files",
            ]
            .iter()
            .any(|word| rest.starts_with(word))
    });
    is_proton || folder.join("toolmanifest.vdf").is_file()
}

fn is_app_id(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|letter| letter.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::Stats;

    /// A made-up Steam installation.
    struct Fake(tempfile::TempDir);

    impl Fake {
        fn new() -> Self {
            let fake = Self(tempfile::tempdir().unwrap());
            fs::create_dir_all(fake.root().join("steamapps/common")).unwrap();
            fake
        }

        fn root(&self) -> PathBuf {
            self.0.path().join("Steam")
        }

        fn write(&self, file: &str, text: &str) -> PathBuf {
            let path = self.0.path().join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
            path
        }

        fn game(&self, library: &str, id: u32, name: &str, flags: u32) {
            self.write(
                &format!("{library}/steamapps/appmanifest_{id}.acf"),
                &format!(
                    "\"AppState\"\n{{\n\"appid\" \"{id}\"\n\"name\" \"{name}\"\n\"StateFlags\" \"{flags}\"\n\"installdir\" \"Folder {id}\"\n}}"
                ),
            );
            fs::create_dir_all(
                self.0
                    .path()
                    .join(format!("{library}/steamapps/common/Folder {id}")),
            )
            .unwrap();
        }

        fn account(&self, id: u32, name: &str, last_login: u32, apps: &str) {
            self.write(
                &format!("Steam/userdata/{id}/config/localconfig.vdf"),
                &format!(
                    "\"UserLocalConfigStore\" {{ \"Software\" {{ \"Valve\" {{ \"Steam\" {{ \"Apps\" {{ {apps} }} }} }} }} }}"
                ),
            );
            let users = self.root().join("config/loginusers.vdf");
            let old = fs::read_to_string(&users).unwrap_or_else(|_| "\"users\" {\n}".into());
            let entry = format!(
                "\"{}\" {{ \"PersonaName\" \"{name}\" \"Timestamp\" \"{last_login}\" }}\n}}",
                LONG + u64::from(id)
            );
            self.write(
                "Steam/config/loginusers.vdf",
                &format!("{}{entry}", old.trim_end_matches('}')),
            );
        }

        fn scan(&self, account: Option<&str>) -> Scan {
            scan(&[self.root()], account).unwrap()
        }
    }

    const LONG: u64 = 76_561_197_960_265_728;

    fn names(scan: &Scan) -> Vec<&str> {
        scan.games.iter().map(|game| game.name.as_str()).collect()
    }

    #[test]
    fn finds_games_on_all_drives_and_leaves_out_tools() {
        let fake = Fake::new();
        let second = fake.0.path().join("Second Drive");
        fake.write(
            "Steam/steamapps/libraryfolders.vdf",
            &format!(
                "\"libraryfolders\" {{ \"0\" {{ \"path\" \"{}\" }} \"1\" {{ \"path\" \"{}\" }} \"contentstatsid\" \"5\" }}",
                fake.root().display().to_string().replace('\\', "\\\\"),
                second.display().to_string().replace('\\', "\\\\"),
            ),
        );
        fake.game("Steam", 10, "Tiny Farm", 4);
        fake.game("Steam", 11, "Update Waiting", 6);
        fake.game("Steam", 12, "Still Downloading", 1026);
        fake.game("Steam", 228_980, "Steamworks Common Redistributables", 4);
        fake.game("Steam", 13, "Proton 11.0", 4);
        fake.game("Steam", 14, "Proton Experimental", 4);
        fake.game("Steam", 15, "Steam Linux Runtime 4.0", 4);
        fake.game("Steam", 16, "Some Compatibility Tool", 4);
        fake.write("Steam/steamapps/common/Folder 16/toolmanifest.vdf", "");
        fake.game("Second Drive", 20, "Proton Pulse", 4);
        fake.game("Second Drive", 10, "Tiny Farm", 4);

        let scan = fake.scan(None);
        assert_eq!(
            names(&scan),
            ["Tiny Farm", "Update Waiting", "Proton Pulse"]
        );
        assert!(scan.problems.is_empty(), "{:?}", scan.problems);
    }

    #[test]
    fn one_broken_file_does_not_stop_the_others() {
        let fake = Fake::new();
        fake.game("Steam", 10, "Tiny Farm", 4);
        fake.write(
            "Steam/steamapps/appmanifest_11.acf",
            "\"AppState\" { \"appid\"",
        );
        fake.write("Steam/steamapps/appmanifest_12.acf", "");
        fake.write(
            "Steam/steamapps/appmanifest_13.acf",
            "\"AppState\" { \"appid\" \"13\" \"StateFlags\" \"4\" \"installdir\" \"../../secret\" }",
        );
        fake.write(
            "Steam/steamapps/appmanifest_14.acf",
            "\"AppState\" { \"appid\" \"14\" \"StateFlags\" \"4\" \"installdir\" \"Gone\" }",
        );
        fake.write(
            "Steam/steamapps/libraryfolders.vdf",
            "\"libraryfolders\" { \"1\" \"/this/folder/is/gone\" }",
        );
        let scan = fake.scan(None);
        assert_eq!(names(&scan), ["Tiny Farm"]);
        let codes: Vec<_> = scan.problems.iter().map(|error| error.code).collect();
        assert_eq!(codes.len(), 5, "{:?}", scan.problems);
        let files = codes.iter().filter(|code| **code == ErrorCode::SourceFile);
        assert_eq!(files.count(), 3);
    }

    #[test]
    fn asks_only_if_there_are_several_accounts() {
        let fake = Fake::new();
        fake.game("Steam", 10, "Tiny Farm", 4);
        fake.game("Steam", 11, "Never Played", 4);
        fake.account(
            101,
            "First",
            50,
            "\"10\" { \"Playtime\" \"90\" \"LastPlayed\" \"1700000000\" }",
        );
        let scan = fake.scan(None);
        assert_eq!(scan.account.as_deref(), Some("101"));
        assert_eq!(
            scan.games[0].stats,
            Some(Stats {
                playtime_minutes: 90,
                last_played_at: Some(1_700_000_000)
            })
        );
        assert_eq!(scan.games[1].stats, Some(Stats::default()));

        fake.account(
            102,
            "Second",
            60,
            "\"10\" { \"Playtime\" \"5\" \"LastPlayed\" \"86400\" }",
        );
        let scan = fake.scan(None);
        assert_eq!(scan.account, None);
        assert_eq!(scan.games[0].stats, None);
        let accounts: Vec<_> = scan.accounts.iter().map(|one| one.name.as_str()).collect();
        assert_eq!(accounts, ["Second", "First"]);

        let stats = fake.scan(Some("102")).games[0].stats.unwrap();
        assert_eq!((stats.playtime_minutes, stats.last_played_at), (5, None));
        assert_eq!(fake.scan(Some("999")).account, None);
    }

    #[test]
    fn an_empty_configuration_is_not_the_same_as_never_played() {
        let fake = Fake::new();
        fake.game("Steam", 10, "Alpha", 4);
        let config = "Steam/userdata/101/config/localconfig.vdf";
        fake.write(config, "");
        let scan = fake.scan(None);
        assert_eq!((scan.games[0].stats, scan.problems.len()), (None, 1));
        fake.write(config, "\"UserLocalConfigStore\" { }");
        let scan = fake.scan(None);
        assert_eq!((scan.games[0].stats, scan.problems.len()), (None, 0));
    }

    #[test]
    fn finds_a_game_that_moved_to_another_library() {
        let fake = Fake::new();
        assert_eq!(moved_to(&[fake.root()], "10"), None);
        fake.game("Steam", 10, "Alpha", 4);
        let folder = moved_to(&[fake.root()], "10").unwrap();
        assert!(folder.ends_with("steamapps/common/Folder 10"));
    }

    #[test]
    fn a_broken_configuration_only_costs_the_playtime() {
        let fake = Fake::new();
        fake.game("Steam", 10, "Tiny Farm", 4);
        fake.write("Steam/userdata/101/config/localconfig.vdf", "\"x\" {");
        let scan = fake.scan(None);
        assert_eq!(names(&scan), ["Tiny Farm"]);
        assert_eq!(scan.games[0].stats, None);
        assert_eq!(scan.problems.len(), 1);
    }

    #[test]
    fn finds_pictures_in_every_layout() {
        let fake = Fake::new();
        let cache = "Steam/appcache/librarycache";
        let flat = fake.write(&format!("{cache}/10/library_600x900.jpg"), "");
        let deep = fake.write(&format!("{cache}/11/abc/library_capsule.jpg"), "");
        let old = fake.write(&format!("{cache}/12_library_hero.jpg"), "");
        assert_eq!(artwork::find_all(&[fake.root()], "10").cover, Some(flat));
        assert_eq!(artwork::find_all(&[fake.root()], "11").cover, Some(deep));
        assert_eq!(artwork::find_all(&[fake.root()], "12").hero, Some(old));
        assert_eq!(artwork::find_all(&[fake.root()], "10").hero, None);
    }

    #[test]
    fn explains_that_steam_is_missing() {
        let error = scan(&[], None).unwrap_err();
        assert_eq!(error.cause, Cause::LauncherMissing);
        assert_eq!(error.params["launcher"], "Steam");
    }
}
