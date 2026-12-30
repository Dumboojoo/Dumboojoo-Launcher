use std::{
    env,
    ffi::{OsStr, OsString},
    fs,
    os::unix::{fs::PermissionsExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::Duration,
};

use tauri::{Runtime, WebviewWindowBuilder};

pub use super::unix::{awake_seconds, path_key, size_on_disk};
use super::{
    EpicFolders, Program, StartError, has_extension, missing_cause, unix::split_arguments,
};
use crate::errors::Cause;

/// Whether the menus of an app are at the top of the screen.
pub const HAS_MENU_BAR: bool = false;
pub const NAME: &str = "linux";
/// Programs on Linux usually have no extension, so every file can be chosen.
pub const GAME_FILE_EXTENSIONS: &[&str] = &[];
pub const CAN_RUN_AS_ADMIN: bool = false;
pub const CAN_SET_WORKING_DIR: bool = true;
pub const QUICK_SHORTCUT: &str = "Control+Shift+Space";
pub const TRAY_CLICK_OPENS: bool = true;
pub const EPIC_MISSING: Cause = Cause::EpicLinuxMissing;
/// Steam starts games through a program whose command names the game, and Windows
/// games can only be told apart by their command.
pub const READS_COMMANDS: bool = true;

/// With Wayland only the desktop itself can set shortcuts. Registering one the old
/// way seems to work there, but it never arrives.
pub fn has_global_shortcuts() -> bool {
    env::var_os("WAYLAND_DISPLAY").is_none()
        && env::var("XDG_SESSION_TYPE").map_or(true, |kind| kind != "wayland")
        && env::var_os("DISPLAY").is_some()
}

pub fn update_obstacle() -> Option<crate::updates::Obstacle> {
    use crate::updates::{Obstacle, is_writable};
    if tauri::utils::platform::bundle_type() != Some(tauri::utils::config::BundleType::AppImage) {
        return Some(Obstacle::Package);
    }
    let Some(file) = std::env::var_os("APPIMAGE").map(PathBuf::from) else {
        return Some(Obstacle::Package);
    };
    match file.parent() {
        Some(folder) if is_writable(folder) => None,
        _ => Some(Obstacle::Locked),
    }
}

/// Some desktops, such as GNOME, only show tray symbols with an extension.
pub fn has_tray() -> bool {
    let ask = || -> zbus::Result<bool> {
        let session = zbus::blocking::Connection::session()?;
        let name = "org.kde.StatusNotifierWatcher".try_into()?;
        Ok(zbus::blocking::fdo::DBusProxy::new(&session)?.name_has_owner(name)?)
    };
    ask().unwrap_or(false)
}

pub fn running_steam_app() -> Option<u32> {
    None
}

/// "Exec format error": the kernel does not know how to run this file.
const ENOEXEC: i32 = 8;

/// Folders that hold many programs, so they never belong to a single game.
pub fn shared_folders() -> Vec<PathBuf> {
    let home = env::home_dir().unwrap_or_default();
    let system = [
        "/bin",
        "/games",
        "/mnt",
        "/opt",
        "/usr",
        "/usr/bin",
        "/usr/games",
        "/usr/lib",
        "/usr/local",
        "/usr/local/bin",
        "/usr/share",
        "/var",
    ];
    system
        .into_iter()
        .map(PathBuf::from)
        .chain([
            home.join(".local"),
            home.join(".local/bin"),
            home.join(".local/share"),
        ])
        .collect()
}

/// Where drives are mounted, also the ones in the network. Nothing on them is touched,
/// because one that is gone would not answer.
pub fn mounts() -> Vec<PathBuf> {
    fs::read_to_string("/proc/self/mounts")
        .map(|list| read_mounts(&list))
        .unwrap_or_default()
}

fn read_mounts(list: &str) -> Vec<PathBuf> {
    list.lines()
        .filter_map(|line| line.split(' ').nth(1))
        .map(|path| {
            // Spaces and the like are written as octal numbers.
            let path = path
                .replace("\\040", " ")
                .replace("\\011", "\t")
                .replace("\\134", "\\");
            PathBuf::from(path)
        })
        .collect()
}

pub fn check_game_file(path: &Path) -> Result<(), Cause> {
    if let Some(cause) = missing_cause(path) {
        return Err(cause);
    }
    if has_extension(path, "exe") {
        return Err(Cause::WindowsFileElsewhere);
    }
    let info = path.metadata().map_err(|error| Cause::from_io(&error))?;
    if !info.is_file() {
        return Err(Cause::WrongFileType);
    }
    if info.permissions().mode() & 0o111 == 0 {
        return Err(Cause::NotExecutable);
    }
    Ok(())
}

/// Opens a file, folder or web address with the program the system has set for it.
pub fn open(target: &OsStr) -> Result<(), String> {
    let mut command = Command::new("xdg-open");
    command
        .arg(target)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0);
    remove_appimage_environment(&mut command);
    let mut child = command
        .spawn()
        .map_err(|error| format!("xdg-open: {error}"))?;
    // Problems show up at once. If it is still running, the program was opened.
    for _ in 0..30 {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(status)) => return Err(format!("xdg-open: {status}")),
            Ok(None) => thread::sleep(Duration::from_millis(100)),
            Err(error) => return Err(format!("xdg-open: {error}")),
        }
    }
    thread::spawn(move || child.wait());
    Ok(())
}

/// Hands a link such as `steam://…` to the launcher it belongs to.
pub fn open_link(link: &str) -> Result<(), StartError> {
    let scheme = link.split(':').next().unwrap_or_default();
    let mut query = Command::new("xdg-mime");
    query.args(["query", "default", &format!("x-scheme-handler/{scheme}")]);
    remove_appimage_environment(&mut query);
    // If the question cannot be asked, trying is still worth it.
    if let Ok(answer) = query.output()
        && answer.status.success()
        && answer.stdout.trim_ascii().is_empty()
    {
        return Err(StartError::new(
            Cause::LauncherMissing,
            format!("no program is registered for {scheme}:"),
        ));
    }
    open(link.as_ref()).map_err(|error| StartError::new(Cause::Unknown, error))
}

fn data_home() -> Option<PathBuf> {
    env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|folder| folder.is_absolute())
        .or_else(|| Some(env::home_dir()?.join(".local/share")))
}

fn in_home(paths: &[&str]) -> Vec<PathBuf> {
    env::home_dir()
        .map(|home| paths.iter().map(|path| home.join(path)).collect())
        .unwrap_or_default()
}

/// Installed normally, as a Flatpak or as a Snap.
pub fn steam_candidates() -> Vec<PathBuf> {
    let mut folders: Vec<_> = data_home()
        .map(|folder| folder.join("Steam"))
        .into_iter()
        .collect();
    folders.extend(in_home(&[
        ".local/share/Steam",
        ".steam/steam",
        ".steam/root",
        ".steam/debian-installation",
        ".var/app/com.valvesoftware.Steam/.local/share/Steam",
        ".var/app/com.valvesoftware.Steam/data/Steam",
        "snap/steam/common/.local/share/Steam",
    ]));
    folders
}

/// Steam as a Flatpak or Snap has a home folder of its own and lists its libraries
/// as it sees them. Other drives have the same path inside and outside.
pub fn steam_library(root: &Path, listed: PathBuf) -> PathBuf {
    env::home_dir()
        .and_then(|home| outside_sandbox(&home, root, &listed))
        .filter(|folder| folder.is_dir() || !listed.is_dir())
        .unwrap_or(listed)
}

fn outside_sandbox(home: &Path, root: &Path, listed: &Path) -> Option<PathBuf> {
    [".var/app/com.valvesoftware.Steam", "snap/steam/common"]
        .iter()
        .map(|sandbox| home.join(sandbox))
        .find(|sandbox| root.starts_with(sandbox) && !listed.starts_with(sandbox))
        .and_then(|sandbox| Some(sandbox.join(listed.strip_prefix(home).ok()?)))
}

pub fn epic_candidates() -> EpicFolders {
    let mut data: Vec<_> = data_home()
        .map(|folder| folder.join("com.epicgames.eglv2"))
        .into_iter()
        .collect();
    data.extend(in_home(&[
        ".var/app/com.epicgames.launcher/data/com.epicgames.eglv2",
        ".var/app/com.epicgames.eglv2/data/com.epicgames.eglv2",
    ]));
    EpicFolders {
        data,
        manifests: Vec::new(),
    }
}

pub fn configure_window<'a, R: Runtime, M: tauri::Manager<R>>(
    builder: WebviewWindowBuilder<'a, R, M>,
) -> WebviewWindowBuilder<'a, R, M> {
    builder.decorations(false)
}

/// Returns the id of the new program if it is known.
pub fn start(program: &Program) -> Result<Option<u32>, StartError> {
    let mut command = Command::new(&program.file);
    command
        .args(split_arguments(&program.arguments)?)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        // Closing the launcher must not close the game.
        .process_group(0);
    if let Some(folder) = &program.working_dir {
        command.current_dir(folder);
    }
    remove_appimage_environment(&mut command);
    let mut child = command.spawn().map_err(|error| {
        let cause = match error.raw_os_error() {
            Some(ENOEXEC) => Cause::WrongFileType,
            _ => Cause::from_io(&error),
        };
        StartError::new(cause, error)
    })?;
    let id = child.id();
    // Collects the exit status so that no zombie process is left behind.
    thread::spawn(move || child.wait());
    Ok(Some(id))
}

/// When the launcher runs as an AppImage, its own library paths are in the
/// environment. Games must not load those libraries.
pub fn remove_appimage_environment(command: &mut Command) {
    let Some(mount) = env::var_os("APPDIR") else {
        return;
    };
    for (name, value) in env::vars_os() {
        match without_mount(&value, &mount) {
            Some(cleaned) if cleaned.is_empty() => command.env_remove(&name),
            Some(cleaned) => command.env(&name, cleaned),
            None => continue,
        };
    }
    for name in ["APPDIR", "APPIMAGE", "ARGV0", "OWD"] {
        command.env_remove(name);
    }
}

/// `None` if the value does not mention the mounted AppImage.
fn without_mount(value: &OsString, mount: &OsString) -> Option<OsString> {
    let mount = Path::new(mount);
    if mount.as_os_str().is_empty() {
        return None;
    }
    let parts: Vec<_> = env::split_paths(value).collect();
    let kept: Vec<_> = parts
        .iter()
        .filter(|part| !part.starts_with(mount))
        .collect();
    if kept.len() == parts.len() {
        return None;
    }
    env::join_paths(kept).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_where_drives_are_mounted() {
        let list = "/dev/sda1 / ext4 rw 0 0\n//nas/games /mnt/my\\040games cifs rw 0 0\n";
        assert_eq!(
            read_mounts(list),
            [PathBuf::from("/"), PathBuf::from("/mnt/my games")]
        );
    }

    #[test]
    fn needs_the_executable_bit() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("game");
        fs::write(&file, "#!/bin/sh\n").unwrap();
        assert_eq!(check_game_file(&file), Err(Cause::NotExecutable));
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(check_game_file(&file), Ok(()));
    }

    #[test]
    fn passes_arguments_and_working_dir_on() {
        let dir = tempfile::tempdir().unwrap();
        start(&Program {
            file: "/bin/sh".into(),
            arguments: r#"-c 'printf "%s" "$1" > "out put.txt"' sh 'a b'"#.into(),
            working_dir: Some(dir.path().to_path_buf()),
            as_admin: false,
        })
        .unwrap();
        let written = (0..100).any(|_| {
            thread::sleep(std::time::Duration::from_millis(50));
            fs::read_to_string(dir.path().join("out put.txt")).is_ok_and(|text| text == "a b")
        });
        assert!(written);
    }

    #[test]
    fn finds_libraries_of_a_sandboxed_steam() {
        let map = |root: &str, listed: &str| {
            outside_sandbox(Path::new("/home/u"), Path::new(root), Path::new(listed))
        };
        let flatpak = "/home/u/.var/app/com.valvesoftware.Steam/.local/share/Steam";
        assert_eq!(
            map(flatpak, "/home/u/Games").unwrap(),
            Path::new("/home/u/.var/app/com.valvesoftware.Steam/Games")
        );
        assert_eq!(map(flatpak, "/run/media/u/Disk"), None);
        assert_eq!(map(flatpak, flatpak), None);
        assert_eq!(map("/home/u/.local/share/Steam", "/home/u/Games"), None);
    }

    #[test]
    fn removes_only_appimage_paths() {
        let mount = OsString::from("/tmp/.mount_x");
        let clean = |value: &str| without_mount(&OsString::from(value), &mount);
        assert_eq!(clean("/tmp/.mount_x/usr/lib:/usr/lib").unwrap(), "/usr/lib");
        assert_eq!(clean("/tmp/.mount_x/usr/lib").unwrap(), "");
        assert_eq!(clean("/usr/bin:/bin"), None);
    }
}
