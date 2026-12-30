//! Pictures Steam has already downloaded.

use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

use crate::library::Pictures;

const COVERS: &[&str] = &["library_600x900", "library_capsule"];
const HEROES: &[&str] = &["library_hero"];

const LOGOS: &[&str] = &["logo"];
/// Larger square pictures are something else.
const MAX_ICON_SIDE: u32 = 256;

pub fn find_all(roots: &[PathBuf], app: &str) -> Pictures<PathBuf> {
    let first = |names: &[&str], extension: &str| {
        roots
            .iter()
            .find_map(|root| find(root, app, names, extension))
    };
    Pictures {
        cover: first(COVERS, "jpg"),
        hero: first(HEROES, "jpg"),
        logo: first(LOGOS, "png"),
        icon: roots.iter().find_map(|root| icon(root, app)),
    }
}

/// The icon has no name, only a checksum: 40 letters and digits.
fn icon(root: &Path, app: &str) -> Option<PathBuf> {
    fs::read_dir(root.join("appcache").join("librarycache").join(app))
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .find(|path| {
            path.file_name()
                .and_then(|name| name.to_str()?.strip_suffix(".jpg"))
                .is_some_and(|name| {
                    name.len() == 40 && name.bytes().all(|letter| letter.is_ascii_hexdigit())
                })
                && image::image_dimensions(path)
                    .is_ok_and(|(width, height)| width == height && width <= MAX_ICON_SIDE)
        })
}

/// Pictures are directly in the folder of the game or one folder deeper. Older
/// versions of Steam put them all in one folder, with the app id in front.
fn find(root: &Path, app: &str, names: &[&str], extension: &str) -> Option<PathBuf> {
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
        newest(&files, extension, |file| file == *name)
            .or_else(|| {
                Some(cache.join(format!("{app}_{name}.{extension}"))).filter(|file| file.is_file())
            })
            // Some games only have a picture in the language Steam is set to.
            .or_else(|| {
                newest(&files, extension, |file| {
                    file.strip_prefix(name)
                        .and_then(|rest| rest.strip_prefix('_'))
                        .is_some_and(|language| language != "blur" && language != "2x")
                })
            })
    })
}

/// `wanted` gets the file name without its extension.
fn newest(files: &[PathBuf], extension: &str, wanted: impl Fn(&str) -> bool) -> Option<PathBuf> {
    files
        .iter()
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str()?.strip_suffix(extension)?.strip_suffix('.'))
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
        let roots = [dir.path().to_path_buf()];
        let cover = || find_all(&roots, "10").cover;
        assert_eq!(find_all(&roots, "10").hero, None);
        let name = |path: Option<PathBuf>| path.unwrap().file_name().unwrap().to_owned();
        assert_eq!(name(cover()), "library_600x900_german.jpg");
        write("abc/library_600x900.jpg");
        assert_eq!(name(cover()), "library_600x900.jpg");
    }

    #[test]
    fn finds_logo_and_icon() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("appcache/librarycache/10");
        fs::create_dir_all(&folder).unwrap();
        let picture = |name: &str, side: u32| {
            image::DynamicImage::new_rgb8(side, side)
                .save(folder.join(name))
                .unwrap();
        };
        let roots = [dir.path().to_path_buf()];
        picture(&format!("{}.jpg", "a".repeat(40)), 600);
        assert_eq!(find_all(&roots, "10"), Pictures::default());
        picture(&format!("{}.jpg", "b".repeat(40)), 32);
        picture("logo.png", 50);
        let found = find_all(&roots, "10");
        assert!(
            found
                .icon
                .unwrap()
                .ends_with(format!("{}.jpg", "b".repeat(40)))
        );
        assert!(found.logo.unwrap().ends_with("logo.png"));
        assert_eq!(find_all(&roots, "11"), Pictures::default());
    }
}
