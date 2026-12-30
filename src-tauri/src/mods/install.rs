//! Copies a mod from a folder or a zip file into the folder of the app.

use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
};

use uuid::Uuid;
use zip::ZipArchive;

use super::{
    files,
    manifest::{self, Manifest},
};
use crate::errors::{AppError, AppResult, Cause, ErrorCode};

const MAX_FILES: usize = 500;
const MAX_BYTES: u64 = 50 * 1024 * 1024;
const MAX_DEPTH: usize = 8;
/// Everything else is left out, above all programs.
const KINDS: [&str; 15] = [
    "json", "css", "js", "jpg", "jpeg", "png", "webp", "woff2", "woff", "ttf", "otf", "md", "txt",
    "license", "ofl",
];
/// Folders that start like this are never seen as mods.
pub const TEMPORARY: &str = ".";

fn failed(cause: Cause, details: impl ToString) -> AppError {
    AppError::new(ErrorCode::ModInstall, cause).details(details)
}

fn io_failed(error: &io::Error) -> AppError {
    AppError::from_io(ErrorCode::ModInstall, error)
}

/// A mod that was copied and checked, but is not in use yet. Removed if it is not kept.
pub struct Prepared {
    folder: PathBuf,
    pub manifest: Manifest,
}

impl Drop for Prepared {
    fn drop(&mut self) {
        // Nothing is left there after `keep`.
        let _ = fs::remove_dir_all(&self.folder);
    }
}

pub fn prepare(mods: &Path, from: &Path) -> AppResult<Prepared> {
    fs::create_dir_all(mods).map_err(|error| io_failed(&error))?;
    let folder = mods.join(format!("{TEMPORARY}new-{}", Uuid::new_v4()));
    fs::create_dir(&folder).map_err(|error| io_failed(&error))?;
    let result = copy(mods, from, &folder).and_then(|()| {
        manifest::read(&folder).map_err(|error| AppError {
            code: ErrorCode::ModInstall,
            ..error
        })
    });
    match result {
        Ok(manifest) => Ok(Prepared { folder, manifest }),
        Err(error) => {
            let _ = fs::remove_dir_all(&folder);
            Err(error)
        }
    }
}

impl Prepared {
    /// Takes the place of `old`, or everything stays as it was. Without `old` it never
    /// touches a folder that is there, because someone may be working in it.
    pub fn keep(self, mods: &Path, old: Option<&Path>) -> AppResult<()> {
        let target = old.map_or_else(|| free_folder(mods, &self.manifest.id), Path::to_path_buf);
        let aside = mods.join(format!("{TEMPORARY}old-{}", Uuid::new_v4()));
        let replaces = target.exists();
        if let Some(file) = own_file(&target, 0) {
            return Err(failed(Cause::ModHasOwnFiles, file));
        }
        if replaces {
            fs::rename(&target, &aside).map_err(|error| io_failed(&error))?;
        }
        if let Err(error) = fs::rename(&self.folder, &target) {
            if replaces {
                let _ = fs::rename(&aside, &target);
            }
            return Err(io_failed(&error));
        }
        if replaces && let Err(error) = fs::remove_dir_all(&aside) {
            log::warn!("An old version of a mod could not be removed: {error}");
        }
        Ok(())
    }
}

/// Something in the folder that an installation would have left out, for example `.git`.
/// Then someone works in it, and replacing it would lose that for good.
fn own_file(folder: &Path, depth: usize) -> Option<String> {
    /// The system makes these on its own.
    const SYSTEM: [&str; 3] = [".ds_store", "thumbs.db", "desktop.ini"];
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .find_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            if SYSTEM.contains(&name.to_lowercase().as_str()) {
                return None;
            }
            match entry.file_type() {
                Ok(kind) if kind.is_dir() && !left_out(&name) && depth < MAX_DEPTH => {
                    own_file(&entry.path(), depth + 1)
                }
                Ok(kind) if kind.is_file() && is_wanted(Path::new(&name)) => None,
                _ => Some(name),
            }
        })
}

fn left_out(folder: &str) -> bool {
    folder.starts_with('.') || folder == "node_modules"
}

/// `name` is relative to the folder of the mod.
fn is_wanted(name: &Path) -> bool {
    let hidden = name
        .components()
        .any(|part| part.as_os_str().to_string_lossy().starts_with('.'));
    let kind = name
        .extension()
        .or_else(|| name.file_name())
        .map(|kind| kind.to_string_lossy().to_lowercase());
    !hidden && kind.is_some_and(|kind| KINDS.contains(&kind.as_str()))
}

fn free_folder(mods: &Path, id: &str) -> PathBuf {
    let mut folder = mods.join(id);
    let mut number = 2;
    while folder.exists() {
        folder = mods.join(format!("{id}-{number}"));
        number += 1;
    }
    folder
}

/// What an interrupted installation left behind.
pub fn clean(mods: &Path) {
    for entry in fs::read_dir(mods).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(".new-") || name.starts_with(".old-") {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

fn copy(mods: &Path, from: &Path, to: &Path) -> AppResult<()> {
    let mut target = Target {
        folder: to,
        files: 0,
        bytes: 0,
    };
    if from.is_dir() {
        // Otherwise the copy would be copied again and again.
        let real = |path: &Path| path.canonicalize().map_err(|error| io_failed(&error));
        let (all, one) = (real(mods)?, real(from)?);
        if all.starts_with(&one) {
            return Err(failed(Cause::ManifestMissing, "this folder holds all mods"));
        }
        // Replacing it with a copy would lose everything the copy leaves out.
        if one.starts_with(&all) {
            return Err(failed(Cause::ModAlreadyThere, files::name(&one)));
        }
        if !from.join(manifest::FILE).is_file() {
            return Err(failed(Cause::ManifestMissing, "no mod.json in the folder"));
        }
        return copy_folder(from, Path::new(""), &mut target);
    }
    let file = File::open(from).map_err(|error| io_failed(&error))?;
    let archive = ZipArchive::new(file).map_err(|error| failed(Cause::ArchiveInvalid, error))?;
    copy_archive(archive, &mut target)
}

struct Target<'a> {
    folder: &'a Path,
    files: usize,
    bytes: u64,
}

impl Target<'_> {
    /// `name` is relative and was checked before.
    fn write(&mut self, name: &Path, from: impl Read) -> AppResult<()> {
        if !is_wanted(name) {
            return Ok(());
        }
        self.files += 1;
        if self.files > MAX_FILES || name.components().count() > MAX_DEPTH {
            return Err(failed(
                Cause::ModTooLarge,
                format!("more than {MAX_FILES} files or {MAX_DEPTH} folders deep"),
            ));
        }
        let target = self.folder.join(name);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|error| io_failed(&error))?;
        }
        let mut file = File::create(&target).map_err(|error| io_failed(&error))?;
        // The size an archive promises can be a lie, so the real bytes are counted.
        let left = MAX_BYTES - self.bytes;
        let written = io::copy(&mut from.take(left + 1), &mut file)
            .and_then(|written| file.flush().map(|()| written))
            .map_err(|error| match error.kind() {
                io::ErrorKind::InvalidData
                | io::ErrorKind::InvalidInput
                | io::ErrorKind::UnexpectedEof => failed(Cause::ArchiveInvalid, error),
                _ => io_failed(&error),
            })?;
        if written > left {
            return Err(failed(
                Cause::ModTooLarge,
                format!("more than {} MB", MAX_BYTES / 1024 / 1024),
            ));
        }
        self.bytes += written;
        Ok(())
    }
}

fn copy_folder(from: &Path, inner: &Path, target: &mut Target) -> AppResult<()> {
    if inner.components().count() > MAX_DEPTH {
        return Ok(());
    }
    for entry in fs::read_dir(from.join(inner)).map_err(|error| io_failed(&error))? {
        let entry = entry.map_err(|error| io_failed(&error))?;
        // Does not follow links, so they are neither a file nor a folder here.
        let kind = entry.file_type().map_err(|error| io_failed(&error))?;
        let name = inner.join(entry.file_name());
        if left_out(&entry.file_name().to_string_lossy()) {
            continue;
        }
        if kind.is_dir() {
            copy_folder(from, &name, target)?;
        } else if kind.is_file() {
            let file = File::open(entry.path()).map_err(|error| io_failed(&error))?;
            target.write(&name, file)?;
        }
    }
    Ok(())
}

fn copy_archive(mut archive: ZipArchive<File>, target: &mut Target) -> AppResult<()> {
    let broken = |error: zip::result::ZipError| failed(Cause::ArchiveInvalid, error);
    if archive.len() > MAX_FILES * 4 {
        return Err(failed(Cause::ModTooLarge, "too many files"));
    }
    // Most archives hold a folder with the mod in it.
    let mut root: Option<PathBuf> = None;
    for index in 0..archive.len() {
        let file = archive.by_index(index).map_err(broken)?;
        let Some(name) = file.enclosed_name() else {
            return Err(failed(
                Cause::ArchiveInvalid,
                "a file leads out of the archive",
            ));
        };
        if name.file_name().is_some_and(|file| file == manifest::FILE) {
            let folder = name.parent().unwrap_or(Path::new("")).to_path_buf();
            let shorter = root
                .as_ref()
                .is_none_or(|root| folder.components().count() < root.components().count());
            if shorter {
                root = Some(folder);
            }
        }
    }
    let Some(root) = root.filter(|root| root.components().count() <= 1) else {
        return Err(failed(Cause::ManifestMissing, "no mod.json in the archive"));
    };
    for index in 0..archive.len() {
        let file = archive.by_index(index).map_err(broken)?;
        if !file.is_file() || file.is_symlink() {
            continue;
        }
        let Some(name) = file.enclosed_name() else {
            continue;
        };
        let Ok(name) = name.strip_prefix(&root) else {
            continue;
        };
        let harmless = name.components().all(
            |part| matches!(part, Component::Normal(part) if !part.to_string_lossy().contains(':')),
        );
        if harmless {
            target.write(name, file)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use zip::{ZipWriter, write::SimpleFileOptions};

    use super::*;

    const MANIFEST: &str = r#"{ "id": "night", "name": "Night", "version": "1", "author": "A",
        "apiVersion": 1, "theme": "theme.css" }"#;

    fn archive(path: &Path, files: &[(&str, &[u8])]) {
        let mut zip = ZipWriter::new(File::create(path).unwrap());
        for (name, bytes) in files {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn installs_a_folder_without_foreign_files() {
        let dir = tempfile::tempdir().unwrap();
        let (mods, from) = (dir.path().join("mods"), dir.path().join("from"));
        fs::create_dir_all(from.join("img")).unwrap();
        fs::create_dir_all(from.join(".git")).unwrap();
        for file in [
            "theme.css",
            "img/a.png",
            "setup.exe",
            ".git/x.json",
            "LICENSE",
        ] {
            fs::write(from.join(file), "x").unwrap();
        }
        assert_eq!(
            prepare(&mods, &from).err().unwrap().cause,
            Cause::ManifestMissing
        );
        fs::write(from.join("mod.json"), MANIFEST).unwrap();
        prepare(&mods, &from).unwrap().keep(&mods, None).unwrap();
        let there = |file: &str| mods.join("night").join(file).exists();
        assert!(there("img/a.png") && there("mod.json") && there("LICENSE"));
        assert!(!there("setup.exe") && !there(".git"));

        // A new version leaves nothing of the old one behind.
        fs::remove_file(from.join("img/a.png")).unwrap();
        prepare(&mods, &from)
            .unwrap()
            .keep(&mods, Some(&mods.join("night")))
            .unwrap();
        assert!(!there("img/a.png"));
        assert_eq!(fs::read_dir(&mods).unwrap().count(), 1);
    }

    #[test]
    fn installs_an_archive() {
        let dir = tempfile::tempdir().unwrap();
        let (mods, zip) = (dir.path().join("mods"), dir.path().join("a.zip"));
        archive(
            &zip,
            &[
                ("night-1.0/mod.json", MANIFEST.as_bytes()),
                ("night-1.0/theme.css", b"x"),
                ("night-1.0/run.bat", b"x"),
                ("other/theme.css", b"y"),
            ],
        );
        prepare(&mods, &zip).unwrap().keep(&mods, None).unwrap();
        assert_eq!(fs::read(mods.join("night/theme.css")).unwrap(), b"x");
        assert_eq!(fs::read_dir(mods.join("night")).unwrap().count(), 2);
    }

    #[test]
    fn a_bad_archive_leaves_nothing_behind() {
        let dir = tempfile::tempdir().unwrap();
        let (mods, zip) = (dir.path().join("mods"), dir.path().join("a.zip"));
        let install = || prepare(&mods, &zip).err().map(|error| error.cause);

        fs::write(&zip, "no archive").unwrap();
        assert_eq!(install(), Some(Cause::ArchiveInvalid));
        archive(&zip, &[("a/b/mod.json", MANIFEST.as_bytes())]);
        assert_eq!(install(), Some(Cause::ManifestMissing));
        archive(&zip, &[("mod.json", b"{")]);
        assert_eq!(install(), Some(Cause::ManifestInvalid));
        archive(
            &zip,
            &[("mod.json", MANIFEST.as_bytes()), ("../../evil.js", b"x")],
        );
        assert_eq!(install(), Some(Cause::ArchiveInvalid));
        // Small as an archive, far too large on the drive.
        let zeros = vec![0; MAX_BYTES as usize + 1];
        archive(
            &zip,
            &[("mod.json", MANIFEST.as_bytes()), ("a.png", &zeros)],
        );
        assert_eq!(install(), Some(Cause::ModTooLarge));

        assert_eq!(fs::read_dir(&mods).unwrap().count(), 0);
        assert!(!dir.path().join("evil.js").exists());
    }

    /// The guide says to copy an example and to change it.
    #[test]
    fn never_replaces_the_work_of_someone() {
        let dir = tempfile::tempdir().unwrap();
        let (mods, from) = (dir.path().join("mods"), dir.path().join("from"));
        let mine = mods.join("night");
        fs::create_dir_all(&mine).unwrap();
        fs::create_dir_all(&from).unwrap();
        fs::write(mine.join("mod.json"), MANIFEST.replace("night", "mine")).unwrap();
        fs::write(mine.join("picture.psd"), "work").unwrap();
        fs::write(from.join("mod.json"), MANIFEST).unwrap();
        prepare(&mods, &from).unwrap().keep(&mods, None).unwrap();
        assert!(mine.join("picture.psd").exists());
        assert!(mods.join("night-2").join("mod.json").exists());

        assert_eq!(
            prepare(&mods, &mine).err().unwrap().cause,
            Cause::ModAlreadyThere
        );
        assert!(mine.join("picture.psd").exists());
        assert_eq!(fs::read_dir(&mods).unwrap().count(), 2);
    }

    #[test]
    fn a_folder_someone_works_in_is_not_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let (mods, from) = (dir.path().join("mods"), dir.path().join("from"));
        let mine = mods.join("night");
        fs::create_dir_all(mine.join("img")).unwrap();
        fs::create_dir_all(&from).unwrap();
        fs::write(from.join("mod.json"), MANIFEST).unwrap();
        let replace = || prepare(&mods, &from).unwrap().keep(&mods, Some(&mine));
        for own in [".git", "img/a.psd", "node_modules"] {
            let own = mine.join(own);
            fs::create_dir_all(own.parent().unwrap()).unwrap();
            fs::write(&own, "work").unwrap();
            assert_eq!(replace().unwrap_err().cause, Cause::ModHasOwnFiles);
            assert!(own.exists());
            fs::remove_file(own).unwrap();
        }
        fs::write(mine.join("Thumbs.db"), "").unwrap();
        fs::write(mine.join("img/a.png"), "").unwrap();
        replace().unwrap();
        assert_eq!(fs::read_dir(&mine).unwrap().count(), 1);
        assert_eq!(fs::read_dir(&mods).unwrap().count(), 1);
    }

    #[test]
    fn the_folder_of_all_mods_is_no_mod() {
        let dir = tempfile::tempdir().unwrap();
        let mods = dir.path().join("mods");
        fs::write(dir.path().join("mod.json"), MANIFEST).unwrap();
        assert!(prepare(&mods, dir.path()).is_err());
    }
}
