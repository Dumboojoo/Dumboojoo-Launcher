//! Guesses a game's name from the folder its program file is in.

use std::path::{Path, PathBuf};

/// Folders that only describe a build, never the game.
const TECHNICAL: &[&str] = &[
    "app",
    "bin",
    "bin32",
    "bin64",
    "binaries",
    "build",
    "debug",
    "dist",
    "exe",
    "game",
    "launcher",
    "linux",
    "linux32",
    "linux64",
    "linuxnoeditor",
    "mac",
    "macos",
    "out",
    "program",
    "release",
    "retail",
    "shipping",
    "system",
    "system32",
    "system64",
    "win",
    "win32",
    "win64",
    "windows",
    "windowsnoeditor",
    "wingdk",
    "x32",
    "x64",
    "x86",
    "x86_64",
];

/// Folders that hold many programs. Their name says nothing about one game.
const COLLECTIONS: &[&str] = &[
    ".local",
    "applications",
    "apps",
    "desktop",
    "documents",
    "dokumente",
    "downloads",
    "games",
    "opt",
    "program files",
    "program files (x86)",
    "programme",
    "programs",
    "schreibtisch",
    "spiele",
    "users",
    "home",
    "lib",
    "local",
    "share",
    "usr",
];

#[derive(Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub name: String,
    /// The folder that belongs to this game alone, if one was recognised.
    pub folder: Option<PathBuf>,
}

pub fn suggest(file: &Path) -> Suggestion {
    let stem = file
        .file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();

    // A macOS app is a folder with everything inside, and it carries the name.
    if file
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("app"))
    {
        return Suggestion {
            name: tidy(&stem),
            folder: Some(file.to_path_buf()),
        };
    }

    let home = std::env::home_dir();
    for folder in file.ancestors().skip(1) {
        // The root of a drive has no name.
        let Some(name) = folder.file_name() else {
            break;
        };
        let name = name.to_string_lossy();
        if contains(COLLECTIONS, &name) || home.as_deref() == Some(folder) {
            break;
        }
        if !contains(TECHNICAL, &name) {
            return Suggestion {
                name: tidy(&name),
                folder: Some(folder.to_path_buf()),
            };
        }
    }
    Suggestion {
        name: tidy(&stem),
        folder: None,
    }
}

fn contains(list: &[&str], name: &str) -> bool {
    list.iter().any(|entry| entry.eq_ignore_ascii_case(name))
}

/// Turns "Recurse-Demo-1.0-win" into "Recurse Demo".
fn tidy(name: &str) -> String {
    let spaced = name.replace("x86_64", "x64").replace('_', " ");
    let mut words: Vec<&str> = spaced.split_whitespace().collect();
    // Downloads are often named "<game>-<version>-<system>". Only then are the
    // dashes separators; "Half-Life" keeps its own.
    let dashed: Vec<&str> = spaced
        .split(|letter: char| letter == '-' || letter.is_whitespace())
        .filter(|part| !part.is_empty())
        .collect();
    let kept = dashed
        .iter()
        .rposition(|part| !is_download_suffix(part))
        .map_or(0, |last| last + 1);
    if spaced.contains('-') && kept > 0 && kept < dashed.len() {
        words = dashed[..kept].to_vec();
    }
    words.join(" ")
}

fn is_download_suffix(part: &str) -> bool {
    const SYSTEMS: &[&str] = &[
        "amd64",
        "arm64",
        "linux",
        "linux64",
        "mac",
        "macos",
        "osx",
        "pc",
        "universal",
        "win",
        "win32",
        "win64",
        "windows",
        "x64",
        "x86",
        "x86_64",
    ];
    let version = part.trim_start_matches(['v', 'V']);
    let is_version = version.contains('.')
        && version.starts_with(|letter: char| letter.is_ascii_digit())
        && version
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || letter == '.');
    is_version || contains(SYSTEMS, part)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name_of(parts: &[&str]) -> String {
        let root = if cfg!(windows) { r"D:\" } else { "/" };
        let file: PathBuf = std::iter::once(root).chain(parts.iter().copied()).collect();
        suggest(&file).name
    }

    #[test]
    fn uses_the_folder_name() {
        assert_eq!(name_of(&["Spiele", "Minecraft", "game.exe"]), "Minecraft");
        assert_eq!(
            name_of(&["Games", "Hollow_Knight", "hk.exe"]),
            "Hollow Knight"
        );
    }

    #[test]
    fn skips_technical_folders() {
        assert_eq!(
            name_of(&[
                "Games",
                "Sky Harbor",
                "Binaries",
                "Win64",
                "SH-Win64-Shipping.exe"
            ]),
            "Sky Harbor"
        );
        assert_eq!(
            name_of(&["Games", "Tiny Farm", "BIN", "x64", "farm.exe"]),
            "Tiny Farm"
        );
    }

    #[test]
    fn falls_back_to_the_file_name() {
        assert_eq!(name_of(&["Spiele", "Pixel_Quest.exe"]), "Pixel Quest");
        assert_eq!(name_of(&["pong.exe"]), "pong");
        assert_eq!(name_of(&["usr", "bin", "supertuxkart"]), "supertuxkart");
        assert_eq!(name_of(&["x", ".local", "bin", "racer"]), "racer");
        assert_eq!(name_of(&["Games", "bin", "racer.exe"]), "racer");
    }

    #[test]
    fn removes_version_and_system_from_download_names() {
        assert_eq!(tidy("Recurse-Demo-1.0-win"), "Recurse Demo");
        assert_eq!(tidy("Tiny_Farm-v2.3.1-linux"), "Tiny Farm");
        assert_eq!(tidy("Pixel-Quest-1.2-x86_64"), "Pixel Quest");
        assert_eq!(tidy("Half-Life"), "Half-Life");
        assert_eq!(tidy("Half-Life 2"), "Half-Life 2");
        assert_eq!(tidy("Portal 2"), "Portal 2");
        assert_eq!(tidy("1.0-win"), "1.0-win");
    }

    #[test]
    fn uses_the_name_of_a_mac_app() {
        let app = Path::new("/Applications/Tiny Farm.app");
        let suggestion = suggest(app);
        assert_eq!(suggestion.name, "Tiny Farm");
        assert_eq!(suggestion.folder.as_deref(), Some(app));
    }

    #[test]
    fn does_not_claim_a_shared_folder_as_the_game_folder() {
        let root = if cfg!(windows) { r"D:\" } else { "/" };
        let file: PathBuf = [root, "Games", "racer.exe"].iter().collect();
        assert_eq!(suggest(&file).folder, None);
    }
}
