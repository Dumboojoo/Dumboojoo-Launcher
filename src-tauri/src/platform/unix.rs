//! Shared by macOS and Linux.

use std::{fs, os::unix::fs::MetadataExt, path::Path};

use super::{StartError, real_path};
use crate::errors::Cause;

pub fn path_key(path: &Path) -> String {
    real_path(path).to_string_lossy().into_owned()
}

pub fn split_arguments(arguments: &str) -> Result<Vec<String>, StartError> {
    shell_words::split(arguments).map_err(|error| StartError::new(Cause::ArgumentsInvalid, error))
}

/// What a file really takes up. Some files have holes or are compressed.
pub fn size_on_disk(_path: &Path, file: &fs::Metadata) -> u64 {
    file.blocks() * 512
}

/// Seconds since the start of the computer, without the time it was asleep.
pub fn awake_seconds() -> Option<i64> {
    #[cfg(target_os = "macos")]
    const CLOCK: libc::clockid_t = libc::CLOCK_UPTIME_RAW;
    #[cfg(not(target_os = "macos"))]
    const CLOCK: libc::clockid_t = libc::CLOCK_MONOTONIC;
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: the pointer is valid for the whole call.
    let result = unsafe { libc::clock_gettime(CLOCK, &mut time) };
    (result == 0).then_some(time.tv_sec)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_quoted_arguments() {
        assert_eq!(
            split_arguments("-w 'My World' --fast").unwrap(),
            ["-w", "My World", "--fast"]
        );
        assert_eq!(
            split_arguments("'open").unwrap_err().cause,
            Cause::ArgumentsInvalid
        );
    }
}
