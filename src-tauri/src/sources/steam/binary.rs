//! Reads Valve's binary key-value format, used by the files in `appcache/stats`.

/// No real file comes close. Protects against damaged ones.
const MAX_DEPTH: usize = 32;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Map(Vec<(String, Value)>),
    Text(String),
    Number(i64),
    /// Known, but of no use here.
    Other,
}

impl Value {
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.entries()
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(key))
            .map(|(_, value)| value)
    }

    pub fn entries(&self) -> &[(String, Value)] {
        match self {
            Self::Map(entries) => entries,
            _ => &[],
        }
    }

    pub fn text(&self, key: &str) -> Option<&str> {
        match self.get(key)? {
            Self::Text(text) => Some(text),
            _ => None,
        }
    }

    pub fn number(&self, key: &str) -> Option<i64> {
        match self.get(key)? {
            Self::Number(number) => Some(*number),
            Self::Text(text) => text.trim().parse().ok(),
            _ => None,
        }
    }
}

/// Returns a map with the top-level entries of the file.
pub fn parse(bytes: &[u8]) -> Result<Value, String> {
    let mut reader = Reader { bytes, at: 0 };
    reader.map(0)
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn map(&mut self, depth: usize) -> Result<Value, String> {
        if depth > MAX_DEPTH {
            return Err(format!("too many levels at byte {}", self.at));
        }
        let mut entries = Vec::new();
        loop {
            // The last end marker of the file may be missing.
            if depth == 0 && self.at == self.bytes.len() {
                break;
            }
            let start = self.at;
            let [kind] = self.take()?;
            if kind == 8 || kind == 11 {
                break;
            }
            let key = self.text()?;
            let value = match kind {
                0 => self.map(depth + 1)?,
                1 => Value::Text(self.text()?),
                2 => Value::Number(i32::from_le_bytes(self.take()?).into()),
                // Decimal numbers, pointers and colours.
                3 | 4 | 6 => {
                    self.take::<4>()?;
                    Value::Other
                }
                // Larger than any time or count that is needed here.
                7 => {
                    self.take::<8>()?;
                    Value::Other
                }
                10 => Value::Number(i64::from_le_bytes(self.take()?)),
                _ => return Err(format!("unknown type {kind} at byte {start}")),
            };
            entries.push((key, value));
        }
        Ok(Value::Map(entries))
    }

    fn take<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let end = self.at + N;
        let taken = self
            .bytes
            .get(self.at..end)
            .and_then(|bytes| bytes.try_into().ok())
            .ok_or_else(|| format!("ends too early at byte {}", self.at))?;
        self.at = end;
        Ok(taken)
    }

    fn text(&mut self) -> Result<String, String> {
        let rest = self.bytes.get(self.at..).unwrap_or_default();
        let length = rest
            .iter()
            .position(|byte| *byte == 0)
            .ok_or_else(|| format!("text without an end at byte {}", self.at))?;
        self.at += length + 1;
        Ok(String::from_utf8_lossy(&rest[..length]).into_owned())
    }
}

/// Writes files for the tests.
#[cfg(test)]
pub mod build {
    pub fn map(key: &str, content: &[Vec<u8>]) -> Vec<u8> {
        [&[0], key.as_bytes(), &[0], &content.concat(), &[8]].concat()
    }

    pub fn text(key: &str, value: &str) -> Vec<u8> {
        [&[1], key.as_bytes(), &[0], value.as_bytes(), &[0]].concat()
    }

    pub fn number(key: &str, value: i32) -> Vec<u8> {
        [&[2], key.as_bytes(), &[0], &value.to_le_bytes()[..]].concat()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_nested_values() {
        let file = build::map(
            "root",
            &[
                build::text("Name", "Tiny Farm"),
                build::number("data", -2),
                build::map("inner", &[build::number("5", 7)]),
            ],
        );
        let parsed = parse(&[file, vec![8]].concat()).unwrap();
        let root = parsed.get("root").unwrap();
        assert_eq!(root.text("name"), Some("Tiny Farm"));
        assert_eq!(root.number("data"), Some(-2));
        assert_eq!(root.get("inner").unwrap().number("5"), Some(7));
        assert_eq!(root.number("missing"), None);
    }

    #[test]
    fn every_cut_off_file_is_an_error_and_never_a_crash() {
        let file = build::map("root", &[build::text("a", "b"), build::number("c", 1)]);
        assert!(parse(&file).is_ok());
        for length in 1..file.len() {
            assert!(parse(&file[..length]).is_err(), "{length}");
        }
        assert!(parse(&[99, 0]).is_err());
        assert!(parse(&[0, 0].repeat(200)).is_err());
    }
}
