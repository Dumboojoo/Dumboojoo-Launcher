//! Shared by macOS and Linux.

use std::{fs, path::Path};

use super::StartError;
use crate::errors::Cause;

pub fn path_key(path: &Path) -> String {
    fs::canonicalize(path)
        .or_else(|_| std::path::absolute(path))
        .unwrap_or_else(|_| path.to_path_buf())
        .to_string_lossy()
        .into_owned()
}

pub fn split_arguments(arguments: &str) -> Result<Vec<String>, StartError> {
    shell_words::split(arguments).map_err(|error| StartError::new(Cause::ArgumentsInvalid, error))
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
