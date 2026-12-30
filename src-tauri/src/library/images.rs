//! Copies of the user's pictures, stored in the app's own folder.
//!
//! The original is kept untouched. If it is larger than the interface needs, a
//! smaller `-view` copy is stored next to it, so that hundreds of covers scroll
//! smoothly.

use std::{
    fs,
    io::{BufWriter, Cursor, Write},
    path::{Path, PathBuf},
};

use image::{
    DynamicImage, ImageDecoder, ImageFormat, ImageReader, codecs::jpeg::JpegEncoder,
    metadata::Orientation,
};
use uuid::Uuid;

use super::ImageChange;
use crate::errors::{AppError, AppResult, Cause, ErrorCode};

const MAX_FILE_BYTES: u64 = 50 * 1024 * 1024;
const MAX_SIDE: u32 = 16_384;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageKind {
    Cover,
    Hero,
}

impl ImageKind {
    /// The largest size the interface shows, with room for sharp displays.
    fn view_size(self) -> (u32, u32) {
        match self {
            Self::Cover => (600, 900),
            Self::Hero => (2560, 1440),
        }
    }
}

pub struct ImageStore<'a> {
    folder: &'a Path,
}

impl<'a> ImageStore<'a> {
    pub fn new(folder: &'a Path) -> Self {
        Self { folder }
    }

    /// Returns the file name to store in the database. Old files are not deleted
    /// here, because saving the game can still fail.
    pub fn apply(
        &self,
        change: &ImageChange,
        current: Option<&str>,
        kind: ImageKind,
    ) -> AppResult<Option<String>> {
        match change {
            ImageChange::Keep => Ok(current.map(str::to_owned)),
            ImageChange::Remove => Ok(None),
            ImageChange::Replace { path } => self.import(path, kind).map(Some),
        }
    }

    /// Copies a picture from another launcher. If it is the one that is already
    /// stored, nothing is copied again.
    pub fn refresh(
        &self,
        source: Option<&Path>,
        current: Option<&str>,
        kind: ImageKind,
    ) -> AppResult<Option<String>> {
        let kept = current.map(str::to_owned);
        let Some(source) = source else {
            return Ok(kept);
        };
        let stored = current.and_then(|name| fs::read(self.folder.join(name)).ok());
        if stored.is_some() && stored == fs::read(source).ok() {
            return Ok(kept);
        }
        self.import(source, kind).map(Some)
    }

    fn import(&self, source: &Path, kind: ImageKind) -> AppResult<String> {
        let failed = |cause: Cause, details: String| {
            AppError::new(ErrorCode::ImageImport, cause)
                .path(source)
                .details(details)
        };
        let io_failed = |error: std::io::Error| failed(Cause::from_io(&error), error.to_string());

        let size = fs::metadata(source).map_err(io_failed)?.len();
        if size > MAX_FILE_BYTES {
            return Err(failed(Cause::ImageTooLarge, format!("{size} bytes")));
        }
        let bytes = fs::read(source).map_err(io_failed)?;
        let decoded = decode(&bytes).map_err(|(cause, details)| failed(cause, details))?;

        fs::create_dir_all(self.folder).map_err(io_failed)?;
        let id = Uuid::new_v4();
        let name = format!("{id}.{}", extension(decoded.format));
        fs::write(self.folder.join(&name), &bytes).map_err(io_failed)?;

        let smaller = smaller_size(&decoded.image, kind.view_size());
        if smaller.is_some() || decoded.rotated {
            let view = match smaller {
                Some((width, height)) => decoded.image.thumbnail_exact(width, height),
                None => decoded.image,
            };
            if let Err(error) = self.write_view(&id, &view) {
                self.delete(&name);
                let cause = match &error {
                    image::ImageError::IoError(error) => Cause::from_io(error),
                    _ => Cause::Unknown,
                };
                return Err(failed(cause, error.to_string()));
            }
        }
        Ok(name)
    }

    fn write_view(&self, id: &Uuid, view: &DynamicImage) -> image::ImageResult<()> {
        let create = |extension: &str| {
            fs::File::create(self.folder.join(format!("{id}-view.{extension}"))).map(BufWriter::new)
        };
        if view.color().has_alpha() {
            let mut file = create("png")?;
            view.write_to(&mut file, ImageFormat::Png)?;
            file.flush()?;
        } else {
            let mut file = create("jpg")?;
            view.to_rgb8()
                .write_with_encoder(JpegEncoder::new_with_quality(&mut file, 88))?;
            file.flush()?;
        }
        Ok(())
    }

    /// Removes an image and its smaller copy. Only names made here are accepted.
    pub fn delete(&self, name: &str) {
        let Some((id, _)) = parse_name(name) else {
            return;
        };
        for file in [
            name.to_owned(),
            format!("{id}-view.jpg"),
            format!("{id}-view.png"),
        ] {
            let path = self.folder.join(file);
            if path.exists()
                && let Err(error) = fs::remove_file(path)
            {
                log::warn!("Could not remove an unused image: {error}");
            }
        }
    }

    /// Finds the file for a name from the interface, preferring the smaller copy.
    pub fn resolve(&self, name: &str) -> Option<(PathBuf, &'static str)> {
        let (id, extension) = parse_name(name)?;
        [
            (format!("{id}-view.jpg"), "image/jpeg"),
            (format!("{id}-view.png"), "image/png"),
            (name.to_owned(), mime(extension)),
        ]
        .into_iter()
        .map(|(file, mime)| (self.folder.join(file), mime))
        .find(|(path, _)| path.is_file())
    }
}

/// The size at which the picture still fills the whole frame, or `None` if it is
/// not larger than that anyway.
fn smaller_size(image: &DynamicImage, frame: (u32, u32)) -> Option<(u32, u32)> {
    let (width, height) = (f64::from(image.width()), f64::from(image.height()));
    let factor = (f64::from(frame.0) / width).max(f64::from(frame.1) / height);
    let scale = |side: f64| (side * factor).round().max(1.0) as u32;
    (factor < 1.0).then(|| (scale(width), scale(height)))
}

struct Decoded {
    image: DynamicImage,
    format: ImageFormat,
    rotated: bool,
}

fn decode(bytes: &[u8]) -> Result<Decoded, (Cause, String)> {
    let unreadable = |error: &dyn std::fmt::Display| (Cause::ImageUnreadable, error.to_string());
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| unreadable(&error))?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    reader.limits(limits.clone());
    let format = reader
        .format()
        .ok_or_else(|| unreadable(&"unknown image format"))?;

    let convert = |error: image::ImageError| match error {
        image::ImageError::Limits(_) => (Cause::ImageTooLarge, error.to_string()),
        _ => unreadable(&error),
    };
    let mut decoder = reader.into_decoder().map_err(convert)?;
    // Running out of memory would end the app, so the size is checked first.
    limits.reserve(decoder.total_bytes()).map_err(convert)?;
    // Photos are often stored sideways, with a note on how to turn them.
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut image = DynamicImage::from_decoder(decoder).map_err(convert)?;
    image.apply_orientation(orientation);
    Ok(Decoded {
        image,
        format,
        rotated: orientation != Orientation::NoTransforms,
    })
}

fn extension(format: ImageFormat) -> &'static str {
    match format {
        ImageFormat::Png => "png",
        ImageFormat::WebP => "webp",
        _ => "jpg",
    }
}

fn mime(extension: &str) -> &'static str {
    match extension {
        "png" => "image/png",
        "webp" => "image/webp",
        _ => "image/jpeg",
    }
}

/// Accepts only `<uuid>.<known extension>`, so a name can never leave the folder.
fn parse_name(name: &str) -> Option<(Uuid, &str)> {
    let (id, extension) = name.split_once('.')?;
    let parsed = Uuid::try_parse(id).ok()?;
    let canonical = parsed.to_string() == id;
    (canonical && ["jpg", "png", "webp"].contains(&extension)).then_some((parsed, extension))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(folder: &Path, name: &str, width: u32, height: u32) -> PathBuf {
        let path = folder.join(name);
        DynamicImage::new_rgb8(width, height).save(&path).unwrap();
        path
    }

    fn replace(path: PathBuf) -> ImageChange {
        ImageChange::Replace { path }
    }

    #[test]
    fn copies_and_shrinks_a_large_picture() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("artwork");
        let store = ImageStore::new(&folder);
        let source = picture(dir.path(), "big.png", 1200, 1800);

        let name = store
            .apply(&replace(source.clone()), None, ImageKind::Cover)
            .unwrap()
            .unwrap();
        assert_eq!(
            fs::read(folder.join(&name)).unwrap(),
            fs::read(&source).unwrap()
        );
        let (view, mime) = store.resolve(&name).unwrap();
        assert_eq!(mime, "image/jpeg");
        assert_eq!(image::image_dimensions(view).unwrap(), (600, 900));

        store.delete(&name);
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
        assert!(source.exists(), "the user's own file is never deleted");
    }

    #[test]
    fn a_wide_picture_stays_sharp_in_a_cover() {
        let wide = DynamicImage::new_rgb8(1920, 1080);
        assert_eq!(smaller_size(&wide, (600, 900)), Some((1600, 900)));
        assert_eq!(smaller_size(&wide, (2560, 1440)), None);
    }

    #[test]
    fn a_small_picture_needs_no_second_copy() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("artwork");
        let store = ImageStore::new(&folder);
        let source = picture(dir.path(), "small.png", 300, 450);
        let name = store
            .apply(&replace(source), None, ImageKind::Cover)
            .unwrap()
            .unwrap();
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
        assert_eq!(store.resolve(&name).unwrap().1, "image/png");
    }

    #[test]
    fn an_unchanged_picture_is_not_copied_again() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("artwork");
        let store = ImageStore::new(&folder);
        let source = picture(dir.path(), "steam.png", 300, 450);
        let refresh = |current: Option<&str>| {
            store
                .refresh(Some(&source), current, ImageKind::Cover)
                .unwrap()
                .unwrap()
        };
        let first = refresh(None);
        assert_eq!(refresh(Some(&first)), first);
        picture(dir.path(), "steam.png", 310, 450);
        assert_ne!(refresh(Some(&first)), first);
        let kept = store.refresh(None, Some(&first), ImageKind::Cover).unwrap();
        assert_eq!(kept, Some(first));
    }

    #[test]
    fn explains_a_file_that_is_no_picture() {
        let dir = tempfile::tempdir().unwrap();
        let fake = dir.path().join("fake.png");
        fs::write(&fake, "not a picture").unwrap();
        let error = ImageStore::new(dir.path())
            .apply(&replace(fake), None, ImageKind::Hero)
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::ImageImport);
        assert_eq!(error.cause, Cause::ImageUnreadable);
    }

    #[test]
    fn names_cannot_leave_the_folder() {
        for name in ["../library.db", "a.png", "..\\x.png", "", "x/../y.jpg"] {
            assert!(parse_name(name).is_none(), "{name}");
        }
        let id = Uuid::new_v4();
        assert!(parse_name(&format!("{id}.png")).is_some());
        assert!(parse_name(&format!("{id}.exe")).is_none());
        assert!(parse_name(&format!("{id}.png/../../x")).is_none());
    }
}
