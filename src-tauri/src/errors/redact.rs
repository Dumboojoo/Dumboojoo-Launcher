//! Keeps private data out of the log file and out of copied error details.

use std::sync::OnceLock;

static HOME_VARIANTS: OnceLock<Vec<String>> = OnceLock::new();

/// Replaces the home folder, which usually contains the user's real name, with `~`.
pub fn redact(text: &str) -> String {
    let variants = HOME_VARIANTS.get_or_init(|| {
        std::env::home_dir()
            .map(|home| home_variants(&home.to_string_lossy()))
            .unwrap_or_default()
    });
    replace_all(text, variants)
}

fn home_variants(home: &str) -> Vec<String> {
    let home = home.trim_end_matches(['/', '\\']);
    // A home folder this short (such as "/") would match everything.
    if home.len() < 4 {
        return Vec::new();
    }
    let mut variants = vec![
        // Longest first: debug output doubles every backslash.
        home.replace('\\', "\\\\"),
        home.to_owned(),
        home.replace('\\', "/"),
    ];
    variants.dedup();
    variants
}

fn replace_all(text: &str, variants: &[String]) -> String {
    let mut result = text.to_owned();
    for variant in variants {
        result = replace_ignoring_ascii_case(&result, variant);
    }
    result
}

fn replace_ignoring_ascii_case(text: &str, needle: &str) -> String {
    // ASCII lowercasing keeps every byte offset, so slicing `text` stays valid.
    let haystack = text.to_ascii_lowercase();
    let needle = needle.to_ascii_lowercase();
    let mut result = String::with_capacity(text.len());
    let mut position = 0;
    while let Some(found) = haystack[position..].find(&needle) {
        let start = position + found;
        result.push_str(&text[position..start]);
        result.push('~');
        position = start + needle.len();
    }
    result.push_str(&text[position..]);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_the_home_folder_in_every_spelling() {
        let variants = home_variants(r"C:\Users\Jörg Test");
        for text in [
            r"open C:\Users\Jörg Test\game.exe",
            r#"open "C:\\Users\\Jörg Test\\game.exe""#,
            r"open c:/users/Jörg test/game.exe",
        ] {
            let clean = replace_all(text, &variants);
            assert!(!clean.to_lowercase().contains("test"), "{clean}");
            assert!(clean.contains('~') && clean.contains("game.exe"));
        }
    }

    #[test]
    fn ignores_a_root_home() {
        assert!(home_variants("/").is_empty());
    }
}
