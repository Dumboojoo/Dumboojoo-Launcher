use std::{
    env,
    ffi::OsStr,
    fs, io,
    os::windows::{ffi::OsStrExt, process::CommandExt},
    path::{Path, PathBuf},
    process::Command,
    ptr,
};

use tauri::{Runtime, WebviewWindowBuilder};
use windows_sys::Win32::{
    Foundation::{
        ERROR_BAD_EXE_FORMAT, ERROR_CANCELLED, ERROR_ELEVATION_REQUIRED,
        ERROR_EXE_MACHINE_TYPE_MISMATCH, ERROR_SUCCESS, GetLastError, SetLastError,
    },
    Storage::FileSystem::{GetCompressedFileSizeW, INVALID_FILE_SIZE},
    System::Com::{
        COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
    },
    System::Registry::{
        HKEY, HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD,
        RRF_RT_REG_SZ, RegGetValueW,
    },
    System::WindowsProgramming::QueryUnbiasedInterruptTime,
    UI::{
        Shell::{SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW},
        WindowsAndMessaging::SW_SHOWNORMAL,
    },
};

use super::{EpicFolders, Program, StartError, has_extension, missing_cause, real_path};
use crate::errors::Cause;

const CREATE_NEW_CONSOLE: u32 = 0x10;

/// Whether the menus of an app are at the top of the screen.
pub const HAS_MENU_BAR: bool = false;
pub const NAME: &str = "windows";
pub const GAME_FILE_EXTENSIONS: &[&str] = &["exe"];
pub const CAN_RUN_AS_ADMIN: bool = true;
pub const CAN_SET_WORKING_DIR: bool = true;
pub const QUICK_SHORTCUT: &str = "Control+Shift+Space";
pub const TRAY_CLICK_OPENS: bool = true;
pub const EPIC_MISSING: Cause = Cause::LauncherMissing;
/// Steam says it in the registry instead.
pub const READS_COMMANDS: bool = false;

/// The number of the Steam game that is running. Only right while Steam runs.
pub fn has_global_shortcuts() -> bool {
    true
}

pub fn update_obstacle() -> Option<crate::updates::Obstacle> {
    use crate::updates::Obstacle;
    // Only the installer can replace an installed app.
    match tauri::utils::platform::bundle_type() {
        Some(tauri::utils::config::BundleType::Nsis) => None,
        _ => Some(Obstacle::Package),
    }
}

pub fn has_tray() -> bool {
    true
}

pub fn running_steam_app() -> Option<u32> {
    let (key, value) = (wide(r"Software\Valve\Steam"), wide("RunningAppID"));
    let mut app = 0_u32;
    let mut bytes = size_of::<u32>() as u32;
    // SAFETY: both names are NUL-terminated, and `bytes` holds the size of `app`.
    // All of them live until the call returns.
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            ptr::null_mut(),
            (&raw mut app).cast(),
            &mut bytes,
        )
    };
    (result == ERROR_SUCCESS && app != 0).then_some(app)
}

pub fn check_game_file(path: &Path) -> Result<(), Cause> {
    if let Some(cause) = missing_cause(path) {
        return Err(cause);
    }
    if !path.is_file() || !has_extension(path, "exe") {
        return Err(Cause::WrongFileType);
    }
    Ok(())
}

/// Folders that hold many programs, so they never belong to a single game.
pub fn shared_folders() -> Vec<PathBuf> {
    [
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramData",
        "SystemRoot",
        "LOCALAPPDATA",
        "APPDATA",
    ]
    .into_iter()
    .filter_map(|variable| env::var_os(variable).map(PathBuf::from))
    .collect()
}

/// Seconds since the start of the computer, without the time it was asleep.
pub fn awake_seconds() -> Option<i64> {
    let mut ticks = 0_u64;
    // SAFETY: the pointer is valid for the whole call.
    let known = unsafe { QueryUnbiasedInterruptTime(&mut ticks) };
    // Counted in steps of 100 nanoseconds.
    (known != 0).then(|| (ticks / 10_000_000).cast_signed())
}

/// What a file really takes up. Some are compressed or only in the cloud. Asking takes
/// time, and with small files it makes no difference.
pub fn size_on_disk(path: &Path, file: &fs::Metadata) -> u64 {
    const WORTH_ASKING: u64 = 256 * 1024;
    if file.len() < WORTH_ASKING {
        return file.len();
    }
    let name = wide(path);
    let mut high = 0_u32;
    // SAFETY: the name is NUL-terminated, and both live until the call returns.
    let (low, error) = unsafe {
        SetLastError(ERROR_SUCCESS);
        let low = GetCompressedFileSizeW(name.as_ptr(), &mut high);
        (low, GetLastError())
    };
    if low == INVALID_FILE_SIZE && error != ERROR_SUCCESS {
        return file.len();
    }
    (u64::from(high) << 32) | u64::from(low)
}

/// Every drive has its own letter, so none is hidden inside another one.
pub fn mounts() -> Vec<PathBuf> {
    Vec::new()
}

/// Windows ignores upper and lower case, so the key does too.
pub fn path_key(path: &Path) -> String {
    real_path(path)
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_lowercase()
}

/// Opens a file, folder or web address with the program the system has set for it.
pub fn open(target: &OsStr) -> Result<(), String> {
    // `open_path` insists on a file that exists, which an address never is.
    match target.to_str().filter(|text| text.contains("://")) {
        Some(address) => tauri_plugin_opener::open_url(address, None::<&str>),
        None => tauri_plugin_opener::open_path(target, None::<&str>),
    }
    .map_err(|error| error.to_string())
}

/// Hands a link such as `steam://…` to the launcher it belongs to.
pub fn open_link(link: &str) -> Result<(), StartError> {
    // Without this check Windows would only offer to search its store.
    let scheme = link.split(':').next().unwrap_or_default();
    if registry_text(HKEY_CLASSES_ROOT, scheme, "URL Protocol").is_none() {
        return Err(StartError::new(
            Cause::LauncherMissing,
            format!("no program is registered for {scheme}:"),
        ));
    }
    open(link.as_ref()).map_err(|error| StartError::new(Cause::Unknown, error))
}

pub fn steam_candidates() -> Vec<PathBuf> {
    [
        registry_text(
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\WOW6432Node\Valve\Steam",
            "InstallPath",
        ),
        registry_text(HKEY_LOCAL_MACHINE, r"SOFTWARE\Valve\Steam", "InstallPath"),
        registry_text(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath"),
    ]
    .into_iter()
    .flatten()
    // The value for the current user has forward slashes and is all lower case,
    // so it comes last.
    .map(|path| PathBuf::from(path.replace('/', r"\")))
    .chain(env::var_os("ProgramFiles(x86)").map(|folder| PathBuf::from(folder).join("Steam")))
    .collect()
}

/// Steam's list of libraries has the real folders here.
pub fn steam_library(_root: &Path, listed: PathBuf) -> PathBuf {
    listed
}

pub fn epic_candidates() -> EpicFolders {
    let folder = |variable: &str, path: &str| {
        env::var_os(variable)
            .map(|folder| PathBuf::from(folder).join(path))
            .into_iter()
            .collect()
    };
    EpicFolders {
        data: folder("LOCALAPPDATA", "com.epicgames.eglv2"),
        manifests: folder("ProgramData", r"Epic\EpicGamesLauncher\Data\Manifests"),
    }
}

/// `None` if the value does not exist or is no text.
fn registry_text(root: HKEY, key: &str, value: &str) -> Option<String> {
    let (key, value) = (wide(key), wide(value));
    let mut buffer = [0_u16; 1024];
    let mut bytes = size_of_val(&buffer) as u32;
    // SAFETY: both names are NUL-terminated, and `bytes` holds the size of
    // `buffer`. All of them live until the call returns.
    let result = unsafe {
        RegGetValueW(
            root,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if result != ERROR_SUCCESS {
        return None;
    }
    let length = buffer.iter().position(|unit| *unit == 0)?;
    String::from_utf16(&buffer[..length]).ok()
}

pub fn configure_window<'a, R: Runtime, M: tauri::Manager<R>>(
    builder: WebviewWindowBuilder<'a, R, M>,
) -> WebviewWindowBuilder<'a, R, M> {
    builder.decorations(false).shadow(true)
}

/// Returns the id of the new program if it is known.
pub fn start(program: &Program) -> Result<Option<u32>, StartError> {
    if program.as_admin {
        return start_as_admin(program).map(|()| None);
    }
    let mut command = Command::new(&program.file);
    // Windows programs split their command line themselves, so it is passed on as typed.
    command.raw_arg(&program.arguments);
    if let Some(folder) = &program.working_dir {
        command.current_dir(folder);
    }
    // Text games get a window of their own for input and output.
    command
        .creation_flags(CREATE_NEW_CONSOLE)
        .spawn()
        .map(|child| Some(child.id()))
        .map_err(|error| StartError::new(start_cause(&error), error))
}

fn start_cause(error: &io::Error) -> Cause {
    match error.raw_os_error().map(i32::cast_unsigned) {
        Some(ERROR_ELEVATION_REQUIRED) => Cause::ElevationRequired,
        Some(ERROR_CANCELLED) => Cause::ElevationCancelled,
        Some(ERROR_BAD_EXE_FORMAT | ERROR_EXE_MACHINE_TYPE_MISMATCH) => Cause::WrongFileType,
        _ => Cause::from_io(error),
    }
}

fn start_as_admin(program: &Program) -> Result<(), StartError> {
    let verb = wide("runas");
    let file = wide(&program.file);
    let arguments = wide(&program.arguments);
    let folder = program.working_dir.as_deref().map(wide);

    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        // This thread has no message loop, so the call must finish before returning.
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: verb.as_ptr(),
        lpFile: file.as_ptr(),
        lpParameters: arguments.as_ptr(),
        lpDirectory: folder.as_ref().map_or(ptr::null(), |text| text.as_ptr()),
        nShow: SW_SHOWNORMAL,
        ..Default::default()
    };

    // SAFETY: every pointer in `info` refers to a NUL-terminated buffer that lives
    // until the end of this function, and CoUninitialize only follows a successful
    // CoInitializeEx on the same thread.
    let result = unsafe {
        let com = CoInitializeEx(
            ptr::null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
        );
        let started = ShellExecuteExW(&mut info);
        let error = io::Error::last_os_error();
        if com >= 0 {
            CoUninitialize();
        }
        if started == 0 { Err(error) } else { Ok(()) }
    };
    result.map_err(|error| StartError::new(start_cause(&error), error))
}

fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain([0]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_key_ignores_case() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Game.exe");
        fs::write(&file, "").unwrap();
        let shouting = dir.path().join("GAME.EXE");
        assert_eq!(path_key(&file), path_key(&shouting));
    }

    #[test]
    fn reads_the_registry() {
        let key = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
        assert!(registry_text(HKEY_LOCAL_MACHINE, key, "SystemRoot").is_some());
        assert!(registry_text(HKEY_LOCAL_MACHINE, key, "Does Not Exist").is_none());
    }

    /// Needs a program for this kind of link, so it only runs on request.
    #[test]
    #[ignore = "needs the link type dumboojoo-selftest"]
    fn a_link_reaches_its_program() {
        open_link("dumboojoo-selftest://rungameid/1").unwrap();
    }

    #[test]
    fn a_link_without_a_launcher_is_explained() {
        let error = open_link("dumboojoo-test-scheme://x").unwrap_err();
        assert_eq!(error.cause, Cause::LauncherMissing);
    }

    #[test]
    fn a_file_that_is_no_program_reports_the_reason() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("broken.exe");
        fs::write(&file, "this is not a program").unwrap();
        let error = start(&Program {
            file,
            arguments: String::new(),
            working_dir: None,
            as_admin: false,
        })
        .unwrap_err();
        assert_eq!(error.cause, Cause::WrongFileType);
    }

    #[test]
    fn passes_arguments_and_working_dir_on() {
        let dir = tempfile::tempdir().unwrap();
        let system = std::env::var("SystemRoot").unwrap();
        start(&Program {
            file: Path::new(&system).join(r"System32\cmd.exe"),
            arguments: r#"/c echo "a b" > "out put.txt""#.into(),
            working_dir: Some(dir.path().to_path_buf()),
            as_admin: false,
        })
        .unwrap();
        let output = dir.path().join("out put.txt");
        let written = (0..100).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(50));
            fs::read_to_string(&output).is_ok_and(|text| text.contains(r#""a b""#))
        });
        assert!(written);
    }
}
