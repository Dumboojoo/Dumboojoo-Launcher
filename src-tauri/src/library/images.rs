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

use super::PictureKind;
use crate::errors::{AppError, AppResult, Cause, ErrorCode};

pub const MAX_FILE_BYTES: u64 = 50 * 1024 * 1024;
const MAX_SIDE: u32 = 16_384;

/// The largest size in which a picture is shown.
#[derive(Debug, Clone, Copy)]
pub struct Frame(pub u32, pub u32);

impl From<PictureKind> for Frame {
    fn from(kind: PictureKind) -> Self {
        let (width, height) = kind.view_size();
        Self(width, height)
    }
}

pub struct ImageStore<'a> {
    folder: &'a Path,
}

impl<'a> ImageStore<'a> {
    pub fn new(folder: &'a Path) -> Self {
        Self { folder }
    }

    pub fn folder(&self) -> &Path {
        self.folder
    }

    /// The names of all files a picture can consist of. None if the name was not made here.
    pub fn parts(name: &str) -> Vec<String> {
        parse_name(name).map_or_else(Vec::new, |(id, _)| {
            vec![
                name.to_owned(),
                format!("{id}-view.jpg"),
                format!("{id}-view.png"),
            ]
        })
    }

    /// The files of a picture that are there.
    pub fn files(&self, name: &str) -> Vec<PathBuf> {
        Self::parts(name)
            .into_iter()
            .map(|part| self.folder.join(part))
            .filter(|path| path.is_file())
            .collect()
    }

    /// Copies a picture from another launcher. If it is the one that is already
    /// stored, nothing is copied again.
    pub fn refresh(
        &self,
        source: Option<&Path>,
        current: Option<&str>,
        frame: impl Into<Frame>,
    ) -> AppResult<Option<String>> {
        let kept = current.map(str::to_owned);
        let Some(source) = source else {
            return Ok(kept);
        };
        let stored = current.and_then(|name| fs::read(self.folder.join(name)).ok());
        if stored.is_some() && stored == fs::read(source).ok() {
            return Ok(kept);
        }
        self.import(source, frame).map(Some)
    }

    /// Copies a picture and returns its new name.
    pub fn import(&self, source: &Path, frame: impl Into<Frame>) -> AppResult<String> {
        self.store(&read(source)?, frame)
            .map_err(|error| error.path(source))
    }

    /// Stores the content of a picture file and returns its new name.
    pub fn store(&self, bytes: &[u8], frame: impl Into<Frame>) -> AppResult<String> {
        let io_failed = |error: std::io::Error| AppError::from_io(ErrorCode::ImageImport, &error);
        let decoded = decode(bytes)?;

        fs::create_dir_all(self.folder).map_err(io_failed)?;
        let id = Uuid::new_v4();
        let name = format!("{id}.{}", extension(decoded.format));
        fs::write(self.folder.join(&name), bytes).map_err(io_failed)?;

        let smaller = smaller_size(&decoded.image, frame.into());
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
                return Err(AppError::new(ErrorCode::ImageImport, cause).details(error));
            }
        }
        Ok(name)
    }

    /// Loads the picture the way it is shown.
    pub fn open(&self, name: &str) -> Option<DynamicImage> {
        let (path, _) = self.resolve(name)?;
        decode(&fs::read(path).ok()?).ok().map(|found| found.image)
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
        for path in self.files(name) {
            if let Err(error) = fs::remove_file(path) {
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
fn smaller_size(image: &DynamicImage, frame: Frame) -> Option<(u32, u32)> {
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

/// Reads a picture file the user chose. Fails if it is too large or no picture.
pub fn read(source: &Path) -> AppResult<Vec<u8>> {
    let io_failed =
        |error: std::io::Error| AppError::from_io(ErrorCode::ImageImport, &error).path(source);
    let size = fs::metadata(source).map_err(io_failed)?.len();
    if size > MAX_FILE_BYTES {
        return Err(AppError::new(ErrorCode::ImageImport, Cause::ImageTooLarge)
            .path(source)
            .details(format!("{size} bytes")));
    }
    fs::read(source).map_err(io_failed)
}

/// Makes sure that a file can be used, before the user saves anything.
pub fn check(source: &Path) -> AppResult<()> {
    decode(&read(source)?)
        .map(drop)
        .map_err(|error| error.path(source))
}

fn decode(bytes: &[u8]) -> AppResult<Decoded> {
    let failed = |cause: Cause, error: &dyn std::fmt::Display| {
        AppError::new(ErrorCode::ImageImport, cause).details(error)
    };
    let unreadable = |error: &dyn std::fmt::Display| failed(Cause::ImageUnreadable, error);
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
        image::ImageError::Limits(_) => failed(Cause::ImageTooLarge, &error),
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

pub fn mime(extension: &str) -> &'static str {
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

    #[test]
    fn copies_and_shrinks_a_large_picture() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("artwork");
        let store = ImageStore::new(&folder);
        let source = picture(dir.path(), "big.png", 1200, 1800);

        let name = store.import(&source, PictureKind::Cover).unwrap();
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
        assert_eq!(smaller_size(&wide, Frame(600, 900)), Some((1600, 900)));
        assert_eq!(smaller_size(&wide, Frame(2560, 1440)), None);
    }

    #[test]
    fn a_small_picture_needs_no_second_copy() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("artwork");
        let store = ImageStore::new(&folder);
        let source = picture(dir.path(), "small.png", 300, 450);
        let name = store.import(&source, PictureKind::Cover).unwrap();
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
                .refresh(Some(&source), current, PictureKind::Cover)
                .unwrap()
                .unwrap()
        };
        let first = refresh(None);
        assert_eq!(refresh(Some(&first)), first);
        picture(dir.path(), "steam.png", 310, 450);
        assert_ne!(refresh(Some(&first)), first);
        let kept = store
            .refresh(None, Some(&first), PictureKind::Cover)
            .unwrap();
        assert_eq!(kept, Some(first));
    }

    #[test]
    fn explains_a_file_that_is_no_picture() {
        let dir = tempfile::tempdir().unwrap();
        let fake = dir.path().join("fake.png");
        fs::write(&fake, "not a picture").unwrap();
        let error = ImageStore::new(dir.path())
            .import(&fake, PictureKind::Hero)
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
