//! Finding files inside the folder of a mod, and never outside of it.

use std::path::{Component, Path, PathBuf};

use crate::errors::{AppError, AppResult, Cause, ErrorCode};

/// Only the name, because full paths can contain the name of the user.
pub fn name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// A file named in a mod. Links that lead out of the folder are refused as well.
pub fn inside(folder: &Path, file: &str) -> AppResult<PathBuf> {
    let missing = || {
        AppError::new(ErrorCode::ModRead, Cause::ModFileMissing)
            .with("file", file)
            .details(format!("{file} is not in the folder of the mod"))
    };
    let relative = Path::new(file);
    // A colon could mean a drive or a hidden stream on Windows.
    let harmless = !file.is_empty()
        && !file.contains([':', '\\'])
        && relative
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
    if !harmless {
        return Err(missing());
    }
    let folder = folder.canonicalize().map_err(|_| missing())?;
    let real = folder
        .join(relative)
        .canonicalize()
        .map_err(|_| missing())?;
    if real.starts_with(&folder) && real.is_file() {
        Ok(real)
    } else {
        Err(missing())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn stays_inside_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("mod");
        fs::create_dir_all(folder.join("sub")).unwrap();
        fs::write(folder.join("sub").join("a.css"), "").unwrap();
        fs::write(dir.path().join("secret.txt"), "").unwrap();
        assert!(inside(&folder, "sub/a.css").is_ok());
        let absolute = dir.path().join("secret.txt");
        for wrong in [
            "",
            "sub",
            "b.css",
            "../secret.txt",
            "sub/../../secret.txt",
            "sub\\a.css",
            "sub/a.css:stream",
            "/etc/passwd",
            absolute.to_str().unwrap(),
        ] {
            let error = inside(&folder, wrong).unwrap_err();
            assert_eq!(error.cause, Cause::ModFileMissing, "{wrong}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn links_do_not_lead_out() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("mod");
        fs::create_dir(&folder).unwrap();
        fs::write(dir.path().join("secret.txt"), "").unwrap();
        std::os::unix::fs::symlink(dir.path().join("secret.txt"), folder.join("a.css")).unwrap();
        assert!(inside(&folder, "a.css").is_err());
    }
}
