use std::{
    ffi::OsStr,
    fs, io,
    os::windows::{ffi::OsStrExt, process::CommandExt},
    path::Path,
    process::Command,
    ptr,
};

use tauri::{Runtime, WebviewWindowBuilder};
use windows_sys::Win32::{
    Foundation::{
        ERROR_BAD_EXE_FORMAT, ERROR_CANCELLED, ERROR_ELEVATION_REQUIRED,
        ERROR_EXE_MACHINE_TYPE_MISMATCH,
    },
    System::Com::{
        COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
    },
    UI::{
        Shell::{SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW},
        WindowsAndMessaging::SW_SHOWNORMAL,
    },
};

use super::{Program, StartError, has_extension, missing_cause};
use crate::errors::Cause;

const CREATE_NEW_CONSOLE: u32 = 0x10;

pub const NAME: &str = "windows";
pub const GAME_FILE_EXTENSIONS: &[&str] = &["exe"];
pub const CAN_RUN_AS_ADMIN: bool = true;
pub const CAN_SET_WORKING_DIR: bool = true;

pub fn check_game_file(path: &Path) -> Result<(), Cause> {
    if let Some(cause) = missing_cause(path) {
        return Err(cause);
    }
    if !path.is_file() || !has_extension(path, "exe") {
        return Err(Cause::WrongFileType);
    }
    Ok(())
}

/// Windows ignores upper and lower case, so the key does too.
pub fn path_key(path: &Path) -> String {
    let full = fs::canonicalize(path)
        .or_else(|_| std::path::absolute(path))
        .unwrap_or_else(|_| path.to_path_buf());
    full.to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_lowercase()
}

/// Opens a file, folder or web address with the program the system has set for it.
pub fn open(target: &OsStr) -> Result<(), String> {
    tauri_plugin_opener::open_path(target, None::<&str>).map_err(|error| error.to_string())
}

pub fn configure_window<'a, R: Runtime, M: tauri::Manager<R>>(
    builder: WebviewWindowBuilder<'a, R, M>,
) -> WebviewWindowBuilder<'a, R, M> {
    builder.decorations(false).shadow(true)
}

pub fn start(program: &Program) -> Result<(), StartError> {
    if program.as_admin {
        return start_as_admin(program);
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
        .map(drop)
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
