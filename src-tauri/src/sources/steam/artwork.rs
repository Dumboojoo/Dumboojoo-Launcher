//! Pictures Steam has already downloaded.

use std::{fs, path::Path, path::PathBuf, time::SystemTime};

const COVERS: &[&str] = &["library_600x900", "library_capsule"];
const HEROES: &[&str] = &["library_hero"];

pub fn cover(root: &Path, app: &str) -> Option<PathBuf> {
    find(root, app, COVERS)
}

pub fn hero(root: &Path, app: &str) -> Option<PathBuf> {
    find(root, app, HEROES)
}

/// Pictures are directly in the folder of the game or one folder deeper. Older
/// versions of Steam put them all in one folder, with the app id in front.
fn find(root: &Path, app: &str, names: &[&str]) -> Option<PathBuf> {
    let cache = root.join("appcache").join("librarycache");
    let folder = cache.join(app);
    let mut folders = vec![folder.clone()];
    folders.extend(
        fs::read_dir(&folder)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_dir()),
    );
    let files: Vec<PathBuf> = folders
        .iter()
        .filter_map(|folder| fs::read_dir(folder).ok())
        .flat_map(|files| files.flatten().map(|entry| entry.path()))
        .filter(|path| path.is_file())
        .collect();
    names.iter().find_map(|name| {
        newest(&files, |file| file == *name)
            .or_else(|| Some(cache.join(format!("{app}_{name}.jpg"))).filter(|file| file.is_file()))
            // Some games only have a picture in the language Steam is set to.
            .or_else(|| {
                newest(&files, |file| {
                    file.strip_prefix(name)
                        .and_then(|rest| rest.strip_prefix('_'))
                        .is_some_and(|language| language != "blur" && language != "2x")
                })
            })
    })
}

/// `wanted` gets the file name without `.jpg`.
fn newest(files: &[PathBuf], wanted: impl Fn(&str) -> bool) -> Option<PathBuf> {
    files
        .iter()
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str()?.strip_suffix(".jpg"))
                .is_some_and(&wanted)
        })
        .max_by_key(|path| {
            path.metadata()
                .and_then(|info| info.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH)
        })
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_a_translated_picture_only_if_there_is_no_other() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("appcache/librarycache/10");
        fs::create_dir_all(folder.join("abc")).unwrap();
        let write = |name: &str| fs::write(folder.join(name), "").unwrap();
        write("library_hero_blur.jpg");
        write("library_600x900_german.jpg");
        assert_eq!(hero(dir.path(), "10"), None);
        let name = |path: Option<PathBuf>| path.unwrap().file_name().unwrap().to_owned();
        assert_eq!(name(cover(dir.path(), "10")), "library_600x900_german.jpg");
        write("abc/library_600x900.jpg");
        assert_eq!(name(cover(dir.path(), "10")), "library_600x900.jpg");
    }
}
