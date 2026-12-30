//! Reads Valve's text format, used by `.vdf` and `.acf` files.

/// No real file comes close. Protects against damaged ones.
const MAX_DEPTH: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Text(String),
    Map(Vec<(String, Value)>),
}

impl Value {
    /// Steam is not consistent about upper and lower case in keys.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.entries()
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(key))
            .map(|(_, value)| value)
    }

    pub fn at(&self, path: &[&str]) -> Option<&Value> {
        path.iter().try_fold(self, |value, key| value.get(key))
    }

    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            Self::Map(_) => None,
        }
    }

    pub fn text(&self, key: &str) -> Option<&str> {
        self.get(key)?.as_text()
    }

    pub fn number<T: std::str::FromStr>(&self, key: &str) -> Option<T> {
        self.text(key)?.trim().parse().ok()
    }

    pub fn entries(&self) -> &[(String, Value)] {
        match self {
            Self::Map(entries) => entries,
            Self::Text(_) => &[],
        }
    }
}

enum Token {
    Text(String),
    Open,
    Close,
}

/// Returns a map with the top-level entries of the file.
pub fn parse(text: &str) -> Result<Value, String> {
    let mut rest = text.trim_start_matches('\u{feff}');
    // The maps that are still open, each with the key it will be stored under.
    let mut open: Vec<(String, Vec<(String, Value)>)> = Vec::new();
    let mut current: Vec<(String, Value)> = Vec::new();
    let mut key: Option<String> = None;

    while let Some(token) = next_token(&mut rest)? {
        match (token, key.take()) {
            (Token::Text(text), None) => key = Some(text),
            (Token::Text(text), Some(name)) => current.push((name, Value::Text(text))),
            (Token::Open, Some(name)) => {
                if open.len() >= MAX_DEPTH {
                    return Err("nested too deeply".into());
                }
                open.push((name, std::mem::take(&mut current)));
            }
            (Token::Open, None) => return Err("block without a name".into()),
            (Token::Close, Some(_)) => {
                // The text itself could be private, so only its place is named.
                let line = text[..text.len() - rest.len()].lines().count();
                return Err(format!("no value for a key in line {line}"));
            }
            (Token::Close, None) => {
                let (name, parent) = open.pop().ok_or("one closing bracket too many")?;
                let finished = std::mem::replace(&mut current, parent);
                current.push((name, Value::Map(finished)));
            }
        }
    }
    if !open.is_empty() || key.is_some() {
        return Err("the file ends too early".into());
    }
    Ok(Value::Map(current))
}

fn next_token(rest: &mut &str) -> Result<Option<Token>, String> {
    loop {
        *rest = rest.trim_start();
        let Some(first) = rest.chars().next() else {
            return Ok(None);
        };
        match first {
            '{' | '}' => {
                *rest = &rest[1..];
                return Ok(Some(if first == '{' {
                    Token::Open
                } else {
                    Token::Close
                }));
            }
            '"' => return quoted(rest).map(|text| Some(Token::Text(text))),
            // Conditions such as [$WIN32] never matter for the files read here.
            '[' => skip_past(rest, ']'),
            '/' if rest.starts_with("//") => skip_past(rest, '\n'),
            _ => {
                let end = rest
                    .find(|letter: char| letter.is_whitespace() || "{}\"".contains(letter))
                    .unwrap_or(rest.len());
                let (word, after) = rest.split_at(end);
                *rest = after;
                return Ok(Some(Token::Text(word.to_owned())));
            }
        }
    }
}

fn skip_past(rest: &mut &str, end: char) {
    *rest = rest.split_once(end).map_or("", |(_, after)| after);
}

fn quoted(rest: &mut &str) -> Result<String, String> {
    let mut text = String::new();
    let mut letters = rest.char_indices().skip(1);
    while let Some((index, letter)) = letters.next() {
        match letter {
            '"' => {
                *rest = &rest[index + 1..];
                return Ok(text);
            }
            '\\' => match letters.next() {
                Some((_, 'n')) => text.push('\n'),
                Some((_, 't')) => text.push('\t'),
                Some((_, escaped @ ('\\' | '"'))) => text.push(escaped),
                // Not an escape after all.
                Some((_, other)) => text.extend(['\\', other]),
                None => break,
            },
            _ => text.push(letter),
        }
    }
    Err("a text has no closing quotation mark".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_nested_blocks_and_ignores_case() {
        let value = parse(
            "\u{feff}// comment\n\"Root\"\n{\n\t\"Path\"\t\"C:\\\\Games \\\"X\\\"\"\n\tplain 12 [$WIN32]\n\t\"Inner\" { \"a\" \"\" }\n}",
        )
        .unwrap();
        let root = value.get("root").unwrap();
        assert_eq!(root.text("path"), Some("C:\\Games \"X\""));
        assert_eq!(root.number::<u32>("PLAIN"), Some(12));
        assert_eq!(value.at(&["ROOT", "inner"]).unwrap().text("A"), Some(""));
        assert_eq!(root.number::<u32>("path"), None);
    }

    #[test]
    fn broken_files_are_errors_and_never_a_crash() {
        for text in [
            "\"a\"",
            "\"a\" {",
            "\"a",
            "}",
            "{ }",
            "\"a\" { \"b\" }",
            "\"a\\",
        ] {
            assert!(parse(text).is_err(), "{text}");
        }
        assert!(parse(&"\"a\" {".repeat(100_000)).is_err());
        assert_eq!(parse("").unwrap().entries(), []);
        parse("\"ü\" \"\u{fffd}ß\"").unwrap();
    }
}
