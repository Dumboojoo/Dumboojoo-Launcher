//! How much space games take up. Only reads: nothing is ever deleted here.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

use serde::Serialize;
use sysinfo::Disks;

use crate::{
    errors::{AppError, AppResult, Cause, ErrorCode},
    platform,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub bytes: i64,
    /// Something could not be read, so the real size is larger.
    pub partial: bool,
}

/// Adds up a folder, or takes the size of a single file. Links are not followed,
/// so nothing outside is counted and there are no endless loops.
pub fn measure(path: &Path) -> io::Result<Size> {
    let start = fs::metadata(path)?;
    if !start.is_dir() {
        return Ok(Size {
            bytes: platform::size_on_disk(path, &start).cast_signed(),
            partial: false,
        });
    }
    let mut bytes = 0_u64;
    let mut partial = false;
    let mut waiting = Vec::new();
    // If the folder itself cannot be read, there is no size at all.
    let mut entries = Some(fs::read_dir(path)?);
    loop {
        for entry in entries.take().into_iter().flatten() {
            let Ok((entry, data)) = entry.and_then(|entry| {
                let data = entry.metadata()?;
                Ok((entry, data))
            }) else {
                partial = true;
                continue;
            };
            if data.is_dir() {
                waiting.push(entry.path());
            } else if data.is_file() {
                bytes = bytes.saturating_add(platform::size_on_disk(&entry.path(), &data));
            }
        }
        let Some(next) = waiting.pop() else {
            break;
        };
        entries = fs::read_dir(next).ok();
        partial |= entries.is_none();
    }
    Ok(Size {
        bytes: i64::try_from(bytes).unwrap_or(i64::MAX),
        partial,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Drive {
    pub path: PathBuf,
    /// Often empty.
    pub name: String,
    pub total: u64,
    pub free: u64,
    pub games: i64,
}

pub fn drives() -> Vec<Drive> {
    let disks = match Disks::new_with_refreshed_list() {
        Ok(disks) => disks,
        Err(error) => {
            log::warn!("The drives cannot be listed: {error}");
            return Vec::new();
        }
    };
    disks
        .iter()
        .filter(|disk| disk.total_space() > 0)
        .map(|disk| Drive {
            path: disk.mount_point().to_path_buf(),
            name: disk.name().to_string_lossy().into_owned(),
            total: disk.total_space(),
            free: disk.available_space(),
            games: 0,
        })
        .collect()
}

/// The drive a folder is on: the one mounted closest to it. Some drives are not in the
/// list, for example ones in the network. `mounts` knows them, so that what is there is
/// not counted for the drive around it.
pub fn drive_of(drives: &[Drive], mounts: &[PathBuf], folder: &Path) -> Option<usize> {
    let folder = platform::path_key(folder);
    let (index, drive) = drives
        .iter()
        .enumerate()
        .filter(|(_, drive)| is_inside(&folder, &platform::path_key(&drive.path)))
        .max_by_key(|(_, drive)| drive.path.components().count())?;
    let depth = drive.path.components().count();
    let elsewhere = mounts.iter().any(|mount| {
        mount.components().count() > depth && is_inside(&folder, &mount.to_string_lossy())
    });
    (!elsewhere).then_some(index)
}

/// Works on keys from `platform::path_key`. A folder is inside itself.
fn is_inside(path: &str, folder: &str) -> bool {
    Path::new(path).starts_with(Path::new(folder))
}

/// Adds up sizes without counting a folder twice that lies inside another one.
pub fn sum_distinct(sizes: &[(String, i64)]) -> i64 {
    let mut sizes: Vec<&(String, i64)> = sizes.iter().collect();
    // Outer folders come first, and of the same folder the larger number.
    sizes.sort_by_key(|(key, bytes)| (Path::new(key).components().count(), key, -bytes));
    let mut counted: Vec<&str> = Vec::new();
    let mut sum = 0_i64;
    for (key, bytes) in sizes {
        if counted.iter().all(|outer| !is_inside(key, outer)) {
            counted.push(key);
            sum = sum.saturating_add(*bytes);
        }
    }
    sum
}

/// Makes sure that a folder can belong to one game. A folder with many other
/// things in it would give a wrong and frightening number.
pub fn check_folder(folder: &Path, game_file: &Path) -> AppResult<()> {
    let refuse = |cause: Cause| Err(AppError::new(ErrorCode::SizeFolder, cause).path(folder));
    if !folder.exists() {
        return refuse(Cause::for_missing_folder(folder));
    }
    let key = platform::path_key(folder);
    if !is_inside(&platform::path_key(game_file), &key) {
        return refuse(Cause::FolderWithoutGame);
    }
    // The file alone is always fine.
    if folder.is_file() {
        return Ok(());
    }
    if is_shared(folder, &key) {
        return refuse(Cause::FolderTooBroad);
    }
    Ok(())
}

fn is_shared(folder: &Path, key: &str) -> bool {
    if folder.parent().is_none() {
        return true;
    }
    let home = env::home_dir();
    // The home folder and everything above it.
    if let Some(home) = &home
        && is_inside(&platform::path_key(home), key)
    {
        return true;
    }
    let personal = ["Desktop", "Documents", "Downloads"]
        .into_iter()
        .filter_map(|name| home.as_ref().map(|home| home.join(name)));
    platform::shared_folders()
        .into_iter()
        .chain(personal)
        .chain(drives().into_iter().map(|drive| drive.path))
        .any(|shared| shared.exists() && platform::path_key(&shared) == key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_up_a_folder_with_everything_in_it() {
        let dir = tempfile::tempdir().unwrap();
        let deep = dir.path().join("a").join("b");
        fs::create_dir_all(&deep).unwrap();
        fs::write(dir.path().join("one"), vec![1; 8192]).unwrap();
        fs::write(deep.join("two"), vec![1; 4096]).unwrap();
        let size = measure(dir.path()).unwrap();
        assert!(!size.partial);
        assert!((12288..100_000).contains(&size.bytes), "{size:?}");
        let file = measure(&deep.join("two")).unwrap();
        assert!((4096..50_000).contains(&file.bytes), "{file:?}");
        assert!(measure(&dir.path().join("gone")).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn links_are_not_followed() {
        let dir = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        fs::write(other.path().join("big"), vec![1; 1_000_000]).unwrap();
        std::os::unix::fs::symlink(other.path(), dir.path().join("link")).unwrap();
        std::os::unix::fs::symlink(dir.path(), dir.path().join("loop")).unwrap();
        assert!(measure(dir.path()).unwrap().bytes < 100_000);
    }

    #[test]
    fn a_folder_inside_another_is_counted_once() {
        let key = |parts: &[&str]| {
            let path: PathBuf = parts.iter().collect();
            path.to_string_lossy().into_owned()
        };
        let sizes = [
            (key(&["g", "pack", "one"]), 30),
            (key(&["g", "pack"]), 100),
            (key(&["g", "pack"]), 90),
            (key(&["g", "package"]), 5),
        ];
        assert_eq!(sum_distinct(&sizes), 105);
        assert_eq!(sum_distinct(&[]), 0);
    }

    #[test]
    fn finds_the_drive_of_a_folder() {
        let dir = tempfile::tempdir().unwrap();
        let found = drives();
        // Some build machines hide their drives.
        if !found.is_empty() {
            let drive =
                drive_of(&found, &platform::mounts(), dir.path()).map(|index| &found[index]);
            assert!(drive.is_none_or(|drive| drive.total >= drive.free));
        }
        let made_up = |path: &Path| Drive {
            path: path.to_path_buf(),
            name: String::new(),
            total: 1,
            free: 1,
            games: 0,
        };
        let inner = dir.path().join("inner");
        fs::create_dir(&inner).unwrap();
        let both = [made_up(dir.path()), made_up(&inner)];
        assert_eq!(drive_of(&both, &[], &inner.join("game")), Some(1));
        assert_eq!(drive_of(&both, &[], dir.path()), Some(0));
        // A drive in the network, which is not in the list.
        let network = [PathBuf::from(platform::path_key(&inner))];
        assert_eq!(drive_of(&both[..1], &network, &inner.join("game")), None);
        assert_eq!(drive_of(&both[..1], &network, dir.path()), Some(0));
    }

    #[test]
    fn refuses_folders_that_hold_more_than_one_game() {
        let home = env::home_dir().unwrap();
        let cause = |folder: &Path| {
            check_folder(folder, &folder.join("game.exe"))
                .map_err(|error| error.cause)
                .err()
        };
        assert_eq!(cause(&home), Some(Cause::FolderTooBroad));
        let root = home.ancestors().last().unwrap();
        assert_eq!(cause(root), Some(Cause::FolderTooBroad));
        for shared in platform::shared_folders() {
            if shared.exists() {
                assert_eq!(cause(&shared), Some(Cause::FolderTooBroad), "{shared:?}");
            }
        }
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(cause(dir.path()), None);
        assert_eq!(cause(&dir.path().join("gone")), Some(Cause::FolderNotFound));
        let other = tempfile::tempdir().unwrap();
        let error = check_folder(dir.path(), &other.path().join("game.exe")).unwrap_err();
        assert_eq!(error.cause, Cause::FolderWithoutGame);
    }
}
