//! Themes: a CSS file that only sets the documented variables.
//!
//! Real CSS could hide the name, load things from the web or cover up warnings. So the
//! file is not handed to the browser. It is read here, and only checked values go on.

use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use serde::Serialize;

use super::{
    color::{BLACK, Color, WHITE},
    files,
    manifest::{one_line, read_bytes, read_text},
};
use crate::errors::{AppError, AppResult, Cause, ErrorCode};

const MAX_FILE: u64 = 64 * 1024;
const MAX_PICTURE: u64 = 20 * 1024 * 1024;
const MAX_FONT: u64 = 5 * 1024 * 1024;
/// A small file can hold a picture that needs gigabytes of memory.
const MAX_SIDE: u32 = 8192;
const MAX_PIXELS: u64 = 40_000_000;

/// Text has to stand out this much, everything else that much. From WCAG, level AA.
const TEXT: f64 = 4.5;
const SHAPE: f64 = 3.0;

const COLORS: [&str; 10] = [
    "--dl-bg",
    "--dl-surface",
    "--dl-surface-raised",
    "--dl-line",
    "--dl-line-strong",
    "--dl-text",
    "--dl-text-dim",
    "--dl-accent",
    "--dl-on-accent",
    "--dl-danger",
];

/// Name, smallest and largest value in pixels.
const LENGTHS: [(&str, f64, f64); 4] = [
    ("--dl-radius", 0.0, 24.0),
    ("--dl-radius-cover", 0.0, 32.0),
    ("--dl-gap", 8.0, 48.0),
    ("--dl-page", 16.0, 96.0),
];

const FONT: &str = "--dl-font";
const FONT_FILE: &str = "--dl-font-file";
const BACKGROUND: &str = "--dl-background";
const BACKGROUND_SHADE: &str = "--dl-background-shade";
const COVER_COLORS: &str = "--dl-cover-colors";

/// Everything a theme can set.
#[cfg(test)]
pub fn names() -> impl Iterator<Item = &'static str> {
    COLORS
        .into_iter()
        .chain(LENGTHS.map(|(name, ..)| name))
        .chain([FONT, FONT_FILE, BACKGROUND, BACKGROUND_SHADE, COVER_COLORS])
}

/// Handed to the interface.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Theme {
    pub variables: BTreeMap<&'static str, String>,
    /// Dark text on a light background.
    pub light: bool,
    /// The colours of the games may still show.
    pub cover_colors: bool,
    pub background: Option<Asset>,
    /// How much of the background colour lies over the picture, from 0 to 1.
    pub shade: f64,
    pub font: Option<Asset>,
}

/// A picture or font of the theme. The interface only learns the stamp, never the path.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Asset {
    #[serde(skip)]
    path: PathBuf,
    #[serde(skip)]
    pub mime: &'static str,
    /// Changes together with the file, so that no old one is shown.
    pub stamp: String,
}

impl Asset {
    fn picture(path: PathBuf) -> AppResult<Self> {
        let bytes = head(&path, MAX_PICTURE)?;
        let format = image::guess_format(&bytes).ok().filter(|format| {
            use image::ImageFormat::{Jpeg, Png, WebP};
            matches!(format, Jpeg | Png | WebP)
        });
        let Some(format) = format else {
            return Err(wrong(format!(
                "{}: only JPG, PNG and WebP pictures",
                files::name(&path)
            )));
        };
        let mut reader = image::ImageReader::open(&path)
            .map_err(|error| AppError::from_io(ErrorCode::ModRead, &error))?;
        reader.set_format(format);
        let (width, height) = reader
            .into_dimensions()
            .map_err(|error| wrong(format!("{}: {error}", files::name(&path))))?;
        if width.max(height) > MAX_SIDE || u64::from(width) * u64::from(height) > MAX_PIXELS {
            return Err(wrong(format!(
                "{}: {width} x {height} is too large, at most {MAX_SIDE} pixels on each side \
                 and {} million together",
                files::name(&path),
                MAX_PIXELS / 1_000_000
            )));
        }
        Ok(Self::new(path, format.to_mime_type()))
    }

    fn font(path: PathBuf) -> AppResult<Self> {
        let bytes = head(&path, MAX_FONT)?;
        let mime = match bytes.get(..4) {
            Some(b"wOF2") => "font/woff2",
            Some(b"wOFF") => "font/woff",
            Some(b"OTTO") => "font/otf",
            Some([0, 1, 0, 0] | b"true") => "font/ttf",
            _ => {
                return Err(wrong(format!(
                    "{}: only WOFF2, WOFF, TTF and OTF fonts",
                    files::name(&path)
                )));
            }
        };
        Ok(Self::new(path, mime))
    }

    fn new(path: PathBuf, mime: &'static str) -> Self {
        let stamp = path
            .metadata()
            .and_then(|data| Ok((data.modified()?, data.len())))
            .map_or_else(
                |_| "0".to_owned(),
                |(changed, size)| {
                    let since = changed.duration_since(UNIX_EPOCH).unwrap_or_default();
                    format!("{}-{size}", since.as_millis())
                },
            );
        Self { path, mime, stamp }
    }

    pub fn read(&self) -> Option<Vec<u8>> {
        read_bytes(&self.path, MAX_PICTURE).ok()
    }
}

/// Enough to tell what kind of file it is.
fn head(path: &Path, limit: u64) -> AppResult<Vec<u8>> {
    let failed = |error: std::io::Error| AppError::from_io(ErrorCode::ModRead, &error);
    let file = fs::File::open(path).map_err(failed)?;
    if file.metadata().map_err(failed)?.len() > limit {
        return Err(
            AppError::new(ErrorCode::ModRead, Cause::ModTooLarge).details(format!(
                "{} is larger than {} MB",
                files::name(path),
                limit / 1024 / 1024
            )),
        );
    }
    let mut bytes = Vec::new();
    file.take(64).read_to_end(&mut bytes).map_err(failed)?;
    Ok(bytes)
}

fn wrong(details: impl ToString) -> AppError {
    AppError::new(ErrorCode::ModRead, Cause::ThemeInvalid).details(details)
}

pub fn read(folder: &Path, file: &str) -> AppResult<Theme> {
    let text = read_text(&files::inside(folder, file)?, MAX_FILE)?;
    let values = parse(&text)?;
    build(folder, &values)
}

/// `:root { --dl-…: …; }` and comments, nothing else.
fn parse(text: &str) -> AppResult<BTreeMap<String, String>> {
    let clean = without_comments(text)?;
    let body = clean
        .trim()
        .strip_prefix(":root")
        .and_then(|rest| rest.trim_start().strip_prefix('{'))
        .and_then(|rest| rest.strip_suffix('}'))
        .ok_or_else(|| wrong("the file has to be a single :root { … } block"))?;
    if body.contains(['{', '}', '@']) {
        return Err(wrong("only one :root { … } block, no other rules"));
    }
    let mut values = BTreeMap::new();
    for line in body
        .split(';')
        .map(str::trim)
        .filter(|line| !line.is_empty())
    {
        let Some((name, value)) = line.split_once(':') else {
            return Err(wrong(format!("this is no variable: {}", short(line))));
        };
        let (name, value) = (name.trim(), value.trim());
        if values.insert(name.to_owned(), value.to_owned()).is_some() {
            return Err(wrong(format!("{} is there twice", short(name))));
        }
    }
    Ok(values)
}

fn without_comments(text: &str) -> AppResult<String> {
    let mut clean = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("/*") {
        clean.push_str(before);
        clean.push(' ');
        rest = after
            .split_once("*/")
            .ok_or_else(|| wrong("a comment never ends"))?
            .1;
    }
    clean.push_str(rest);
    Ok(clean)
}

fn short(text: &str) -> String {
    one_line(text).chars().take(80).collect()
}

fn build(folder: &Path, values: &BTreeMap<String, String>) -> AppResult<Theme> {
    let mut theme = Theme {
        variables: BTreeMap::new(),
        light: false,
        cover_colors: true,
        background: None,
        shade: 0.0,
        font: None,
    };
    let mut colors = BTreeMap::new();
    let mut wanted_shade = 0.8;
    for (name, value) in values {
        let bad = |expected: &str| wrong(format!("{name}: {expected}, not {}", short(value)));
        if let Some(known) = COLORS.iter().find(|known| *known == name) {
            let color = Color::parse(value).ok_or_else(|| bad("a colour such as #1a2b3c"))?;
            if color.alpha < 1.0 && !known.starts_with("--dl-line") {
                return Err(bad("a colour without transparency"));
            }
            colors.insert(*known, color);
        } else if let Some((known, min, max)) = LENGTHS.iter().find(|(known, ..)| known == name) {
            let pixels = value
                .strip_suffix("px")
                .and_then(|number| number.parse::<f64>().ok())
                .filter(|pixels| (*min..=*max).contains(pixels))
                .ok_or_else(|| bad(&format!("{min}px to {max}px")))?;
            theme.variables.insert(known, format!("{pixels}px"));
        } else {
            match name.as_str() {
                FONT => {
                    let font = font_names(value).ok_or_else(|| bad("names of fonts"))?;
                    theme.variables.insert(FONT, font);
                }
                FONT_FILE => {
                    let file = url(value).ok_or_else(|| bad("url(\"font.woff2\")"))?;
                    theme.font = Some(Asset::font(files::inside(folder, file)?)?);
                }
                BACKGROUND => {
                    let file = url(value).ok_or_else(|| bad("url(\"picture.jpg\")"))?;
                    theme.background = Some(Asset::picture(files::inside(folder, file)?)?);
                }
                BACKGROUND_SHADE => {
                    wanted_shade = value
                        .strip_suffix('%')
                        .and_then(|number| number.parse::<f64>().ok())
                        .filter(|percent| (0.0..=100.0).contains(percent))
                        .ok_or_else(|| bad("0% to 100%"))?
                        / 100.0;
                }
                COVER_COLORS => match value.as_str() {
                    "on" => {}
                    "off" => theme.cover_colors = false,
                    _ => return Err(bad("on or off")),
                },
                _ => return Err(wrong(format!("there is no variable {}", short(name)))),
            }
        }
    }

    let palette = Palette::new(&colors);
    if !colors.is_empty() {
        palette.check()?;
        theme.light = palette.background.is_light();
        // The colours of a cover were made for the normal ones.
        theme.cover_colors = false;
        theme.variables.extend(palette.variables());
    }
    if theme.background.is_some() {
        theme.shade = wanted_shade.max(palette.needed_shade());
        theme.cover_colors = false;
    }
    Ok(theme)
}

/// Quoted or simple names, separated by commas. Nothing with brackets.
fn font_names(value: &str) -> Option<String> {
    let names: Option<Vec<String>> = value
        .split(',')
        .map(|name| {
            let name = name.trim();
            let bare = name
                .strip_prefix('"')
                .and_then(|rest| rest.strip_suffix('"'))
                .or_else(|| {
                    name.strip_prefix('\'')
                        .and_then(|rest| rest.strip_suffix('\''))
                });
            let inner = bare.unwrap_or(name);
            let good = (1..=60).contains(&inner.chars().count())
                && inner
                    .chars()
                    .all(|letter| letter.is_alphanumeric() || " -_".contains(letter));
            // Without quotes it could be a general one such as `serif`.
            let general = bare.is_none() && !inner.contains(' ');
            good.then(|| {
                if general {
                    inner.to_owned()
                } else {
                    format!("\"{inner}\"")
                }
            })
        })
        .collect();
    names
        .filter(|names| names.len() <= 8)
        .map(|names| names.join(", "))
}

fn url(value: &str) -> Option<&str> {
    let inner = value.strip_prefix("url(")?.strip_suffix(')')?.trim();
    Some(inner.trim_matches(['"', '\'']))
}

/// All colours, also those the theme leaves out. The same mixtures as in `base.css`.
struct Palette {
    background: Color,
    surface: Color,
    raised: Color,
    line: Color,
    line_strong: Color,
    text: Color,
    dim: Color,
    accent: Color,
    on_accent: Color,
    danger: Color,
    on_danger: Color,
}

impl Palette {
    fn new(own: &BTreeMap<&'static str, Color>) -> Self {
        let get = |name: &str, other: Color| own.get(name).copied().unwrap_or(other);
        let grey = |value: u8| {
            let part = f64::from(value) / 255.0;
            Color::solid(part, part, part)
        };
        /// Black or white, whichever can be read better.
        fn on(color: Color) -> Color {
            if color.contrast(BLACK) > color.contrast(WHITE) {
                BLACK
            } else {
                WHITE
            }
        }
        let background = get("--dl-bg", grey(12));
        let light = background.is_light();
        let text = get("--dl-text", grey(if light { 12 } else { 245 }));
        let accent = get("--dl-accent", text);
        let danger = if light {
            Color::solid(0.65, 0.08, 0.04)
        } else {
            Color::solid(1.0, 156.0 / 255.0, 134.0 / 255.0)
        };
        let danger = get("--dl-danger", danger);
        Self {
            background,
            surface: get("--dl-surface", background.mix(text, 0.05)),
            raised: get("--dl-surface-raised", background.mix(text, 0.11)),
            line: get("--dl-line", text.with_alpha(0.11)),
            line_strong: get("--dl-line-strong", text.with_alpha(0.42)),
            text,
            dim: get("--dl-text-dim", background.mix(text, 0.7)),
            accent,
            on_accent: get("--dl-on-accent", on(accent)),
            danger,
            on_danger: on(danger),
        }
    }

    /// A theme can never make a text, a warning or the name of the app disappear.
    fn check(&self) -> AppResult<()> {
        let places = [
            ("--dl-bg", self.background),
            ("--dl-surface", self.surface),
            ("--dl-surface-raised", self.raised),
        ];
        let inks = [
            ("--dl-text", self.text, TEXT),
            ("--dl-text-dim", self.dim, TEXT),
            ("--dl-danger", self.danger, TEXT),
            ("--dl-accent", self.accent, SHAPE),
        ];
        let pairs = inks
            .iter()
            .flat_map(|ink| places.iter().map(move |place| (*ink, *place)))
            .chain([(
                ("--dl-on-accent", self.on_accent, TEXT),
                ("--dl-accent", self.accent),
            )]);
        for ((ink, color, needed), (place, below)) in pairs {
            let found = color.contrast(below);
            if found < needed {
                return Err(
                    AppError::new(ErrorCode::ModRead, Cause::ThemeHardToRead).details(format!(
                        "{ink} ({}) on {place} ({}): contrast {found:.1}, needed {needed}",
                        color.css(),
                        below.css()
                    )),
                );
            }
        }
        Ok(())
    }

    /// Text stays readable even where the picture is completely black or white.
    fn needed_shade(&self) -> f64 {
        let readable = |shade: f64| {
            [BLACK, WHITE].iter().all(|picture| {
                let below = picture.mix(self.background, shade);
                [self.text, self.dim, self.danger]
                    .iter()
                    .all(|ink| ink.contrast(below) >= TEXT)
            })
        };
        (0..100)
            .map(|percent| f64::from(percent) / 100.0)
            .find(|shade| readable(*shade))
            .unwrap_or(1.0)
    }

    fn variables(&self) -> [(&'static str, String); 11] {
        [
            ("--dl-bg", self.background),
            ("--dl-surface", self.surface),
            ("--dl-surface-raised", self.raised),
            ("--dl-line", self.line),
            ("--dl-line-strong", self.line_strong),
            ("--dl-text", self.text),
            ("--dl-text-dim", self.dim),
            ("--dl-accent", self.accent),
            ("--dl-on-accent", self.on_accent),
            ("--dl-danger", self.danger),
            ("--dl-on-danger", self.on_danger),
        ]
        .map(|(name, color)| (name, color.css()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theme(text: &str) -> AppResult<Theme> {
        build(Path::new("."), &parse(text)?)
    }

    #[test]
    fn reads_a_dark_and_a_light_theme() {
        let dark = theme(
            ":root {\n /* blue */ --dl-bg: #0b1220;\n --dl-accent: #7cc4ff; --dl-radius: 4px;\n }",
        )
        .unwrap();
        assert!(!dark.light && !dark.cover_colors);
        assert_eq!(dark.variables["--dl-accent"], "#7cc4ff");
        assert_eq!(dark.variables["--dl-radius"], "4px");
        assert_eq!(dark.variables["--dl-text"], "#f5f5f5");

        let light = theme(":root{--dl-bg:#fff}").unwrap();
        assert!(light.light);
        assert_eq!(light.variables["--dl-text"], "#0c0c0c");
    }

    #[test]
    fn without_colours_the_covers_still_count() {
        let found = theme(":root { --dl-font: 'My Font', serif; --dl-gap: 12.5px }").unwrap();
        assert!(found.cover_colors);
        assert_eq!(found.variables["--dl-font"], "\"My Font\", serif");
        assert_eq!(found.variables.len(), 2);
        assert!(
            !theme(":root { --dl-cover-colors: off }")
                .unwrap()
                .cover_colors
        );
    }

    #[test]
    fn nothing_but_checked_values_gets_through() {
        for wrong in [
            "",
            "body { display: none }",
            ":root { --dl-bg: #000 } .brand { display: none }",
            ":root { @import 'x'; }",
            ":root { color: red }",
            ":root { --dl-unknown: 1px }",
            ":root { --dl-bg: red }",
            ":root { --dl-bg: #0000 }",
            ":root { --dl-bg: url(http://example.com) }",
            ":root { --dl-radius: 999px }",
            ":root { --dl-radius: NaNpx }",
            ":root { --dl-radius: calc(1px) }",
            ":root { --dl-font: x; background: url(x) }",
            ":root { --dl-font: \"a\\\"b\" }",
            ":root { --dl-font: local(x) }",
            ":root { --dl-bg: #000; --dl-bg: #111 }",
            ":root { /* --dl-bg: #000 }",
            ":root { --dl-titlebar: 0px }",
        ] {
            let error = theme(wrong).unwrap_err();
            assert_eq!(error.cause, Cause::ThemeInvalid, "{wrong}");
        }
        for wrong in [
            ":root { --dl-background: url(\"https://example.com/a.png\") }",
            ":root { --dl-background: url(../a.png) }",
        ] {
            assert_eq!(theme(wrong).unwrap_err().cause, Cause::ModFileMissing);
        }
    }

    #[test]
    fn text_can_never_disappear() {
        for wrong in [
            ":root { --dl-bg: #111; --dl-text: #222 }",
            ":root { --dl-text-dim: #333 }",
            ":root { --dl-surface: #f5f5f5 }",
            ":root { --dl-accent: #0c0c0c }",
            ":root { --dl-accent: #fff; --dl-on-accent: #eee }",
            ":root { --dl-danger: #100 }",
        ] {
            let error = theme(wrong).unwrap_err();
            assert_eq!(error.cause, Cause::ThemeHardToRead, "{wrong}");
        }
    }

    #[test]
    fn pictures_and_fonts_are_what_they_say() {
        let dir = tempfile::tempdir().unwrap();
        image::RgbImage::new(2, 2)
            .save(dir.path().join("a.png"))
            .unwrap();
        fs::write(dir.path().join("b.png"), "<svg onload='x'>").unwrap();
        fs::write(dir.path().join("a.woff2"), b"wOF2....").unwrap();
        fs::write(dir.path().join("b.woff2"), "text").unwrap();
        let read = |text: &str| {
            fs::write(dir.path().join("theme.css"), text).unwrap();
            read(dir.path(), "theme.css")
        };
        let found =
            read(":root { --dl-background: url('a.png'); --dl-background-shade: 10%; --dl-font-file: url(a.woff2) }")
                .unwrap();
        assert_eq!(found.background.as_ref().unwrap().mime, "image/png");
        assert_eq!(found.font.unwrap().mime, "font/woff2");
        // A white picture would make the text unreadable.
        assert!(found.shade > 0.6 && found.shade < 0.9, "{}", found.shade);
        assert!(read(":root { --dl-background: url(b.png) }").is_err());
        assert!(read(":root { --dl-font-file: url(b.woff2) }").is_err());
    }
}
