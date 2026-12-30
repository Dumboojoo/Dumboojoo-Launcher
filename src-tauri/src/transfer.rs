//! Saves the whole library in one file and reads it again, also on another computer.
//!
//! The file is a ZIP archive with a copy of the database, the pictures and a short
//! description. Settings, mods and keys belong to a computer and are never part of it.

use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use chrono::Local;
use rusqlite::{Connection, params_from_iter};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{
    brand, db,
    errors::{AppError, AppResult, Cause, ErrorCode, database_cause},
    library::{Library, images::ImageStore, now},
};

const FORMAT: u32 = 1;
const ABOUT: &str = "backup.json";
const DATABASE: &str = "library.db";
const PICTURES: &str = "artwork/";
/// The year 10000. Later times cannot be shown.
const MAX_TIME: i64 = 253_402_300_800;
const MAX_ABOUT_BYTES: u64 = 64 * 1024;
const MAX_DATABASE_BYTES: u64 = 1024 * 1024 * 1024;
/// A smaller copy of a picture can be larger than its original.
const MAX_PICTURE_BYTES: u64 = 100 * 1024 * 1024;
/// How many copies of replaced libraries are kept.
const KEEP: usize = 3;
const REPLACED: &str = "replaced-";
const TEMPORARY: &str = "restore-";

/// Everything the user has collected. A test makes sure that no table is forgotten.
const TABLES: [&str; 10] = [
    "games",
    "collections",
    "collection_games",
    "sessions",
    "picture_colors",
    "goals",
    "milestones",
    "profile",
    "profile_games",
    "showcase",
];
/// Where the names of pictures are.
const PICTURE_COLUMNS: [(&str, &str); 10] = [
    ("games", "cover_image"),
    ("games", "hero_image"),
    ("games", "logo_image"),
    ("games", "icon_image"),
    ("games", "source_cover"),
    ("games", "source_hero"),
    ("games", "source_logo"),
    ("games", "source_icon"),
    ("profile", "avatar"),
    ("profile", "banner"),
];

/// What the user sees before a backup replaces the library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct About {
    format: u32,
    app: String,
    version: String,
    pub created_at: i64,
    pub games: u32,
    pub playtime_minutes: u64,
}

fn failed(code: ErrorCode, cause: Cause, details: impl ToString) -> AppError {
    AppError::new(code, cause).details(details)
}

fn unusable(details: impl ToString) -> AppError {
    failed(ErrorCode::BackupImport, Cause::BackupInvalid, details)
}

fn import_io(error: &io::Error) -> AppError {
    AppError::from_io(ErrorCode::BackupImport, error)
}

/// Keeps the reason, but says that it was the backup that failed.
fn during(code: ErrorCode) -> impl Fn(AppError) -> AppError {
    move |error| AppError { code, ..error }
}

/// A folder that is gone as soon as it is no longer needed.
struct Workplace(PathBuf);

impl Workplace {
    fn new(data: &Path, code: ErrorCode) -> AppResult<Self> {
        let folder = data.join(format!("{TEMPORARY}{}", Uuid::new_v4()));
        fs::create_dir_all(&folder).map_err(|error| AppError::from_io(code, &error))?;
        Ok(Self(folder))
    }
}

impl Drop for Workplace {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            log::warn!("Files of a backup could not be removed: {error}");
        }
    }
}

/// What an interrupted run left behind.
pub fn clean(data: &Path) {
    for entry in fs::read_dir(data).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let id = name.to_string_lossy();
        let id = id.strip_prefix(TEMPORARY).map(Uuid::try_parse);
        if matches!(id, Some(Ok(_))) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// `with_db` lends the database for a moment, so the app can go on while files are copied.
pub fn export(
    data: &Path,
    images: &ImageStore,
    with_db: impl FnOnce(&dyn Fn(&Connection) -> AppResult<()>) -> AppResult<()>,
    target: &Path,
) -> AppResult<About> {
    let code = ErrorCode::BackupExport;
    let place = Workplace::new(data, code)?;
    let copy = place.0.join(DATABASE);
    with_db(&|db| db::snapshot(db, &copy).map_err(during(code)))?;
    let (about, pictures) = prepare_copy(&copy).map_err(during(code))?;

    // An interrupted export must never look like a finished one.
    let partial = PathBuf::from(format!("{}.partial", target.display()));
    let written = write(&partial, &copy, &about, &pictures, images)
        .and_then(|()| fs::rename(&partial, target));
    if let Err(error) = written {
        let _ = fs::remove_file(&partial);
        return Err(AppError::from_io(code, &error).path(target));
    }
    log::info!("Library exported with {} games", about.games);
    Ok(about)
}

/// Leaves out what only makes sense on this computer.
fn prepare_copy(copy: &Path) -> AppResult<(About, Vec<String>)> {
    let db = Connection::open(copy)?;
    db.execute_batch(
        "UPDATE sessions SET ended_at = last_seen_at WHERE ended_at IS NULL;
         UPDATE sessions SET processes = '', last_seen_awake = NULL;
         DELETE FROM settings;
         VACUUM;",
    )?;
    let games = Library::new(&db).games()?;
    let about = About {
        format: FORMAT,
        app: brand::APP_NAME.to_owned(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
        created_at: now(),
        games: u32::try_from(games.len()).unwrap_or(u32::MAX),
        playtime_minutes: games
            .iter()
            .map(|game| u64::from(game.playtime_minutes))
            .sum(),
    };
    Ok((about, picture_names(&db)?.into_iter().collect()))
}

fn picture_names(db: &Connection) -> AppResult<HashSet<String>> {
    let mut names = HashSet::new();
    for (table, column) in PICTURE_COLUMNS {
        let mut statement = db.prepare(&format!(
            "SELECT {column} FROM {table} WHERE {column} IS NOT NULL"
        ))?;
        for name in statement.query_map([], |row| row.get(0))? {
            names.insert(name?);
        }
    }
    Ok(names)
}

fn write(
    target: &Path,
    database: &Path,
    about: &About,
    pictures: &[String],
    images: &ImageStore,
) -> io::Result<()> {
    let small = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    // Pictures are compressed already.
    let plain = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let mut zip = ZipWriter::new(File::create(target)?);
    zip.start_file(ABOUT, small)?;
    zip.write_all(&serde_json::to_vec_pretty(about)?)?;
    zip.start_file(DATABASE, small)?;
    io::copy(&mut File::open(database)?, &mut zip)?;
    for name in pictures {
        for file in images.files(name) {
            let Some(name) = file.file_name() else {
                continue;
            };
            let mut from = match File::open(&file) {
                Ok(from) => from,
                // Changed a moment ago. The game then has one picture less.
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => return Err(error),
            };
            zip.start_file(format!("{PICTURES}{}", name.to_string_lossy()), plain)?;
            io::copy(&mut from, &mut zip)?;
        }
    }
    let file = zip.finish()?;
    match file.sync_all() {
        // Some network drives cannot promise that everything is on the disk. It is written.
        Err(error) if cannot_sync(&error) => {
            log::warn!("The backup could not be synced: {error}");
            Ok(())
        }
        result => result,
    }
}

fn cannot_sync(error: &io::Error) -> bool {
    #[cfg(unix)]
    let known = matches!(
        error.raw_os_error(),
        Some(libc::ENOTSUP | libc::EINVAL | libc::ENOTTY)
    );
    // "Incorrect function" and "not supported".
    #[cfg(windows)]
    let known = matches!(error.raw_os_error(), Some(1 | 50));
    known || error.kind() == io::ErrorKind::Unsupported
}

type Archive = ZipArchive<File>;

/// Looks into a backup without changing anything.
pub fn inspect(file: &Path) -> AppResult<About> {
    open(file).map(|(_, about)| about)
}

fn open(file: &Path) -> AppResult<(Archive, About)> {
    let opened = File::open(file).map_err(|error| import_io(&error).path(file))?;
    let mut archive = ZipArchive::new(opened).map_err(unusable)?;
    let mut text = Vec::new();
    let entry = archive.by_name(ABOUT).map_err(unusable)?;
    entry
        .take(MAX_ABOUT_BYTES)
        .read_to_end(&mut text)
        .map_err(unusable)?;
    /// Only this part is the same in every version.
    #[derive(Deserialize)]
    struct Format {
        format: u32,
        app: String,
    }
    let known: Format = serde_json::from_slice(&text).map_err(unusable)?;
    if known.app != brand::APP_NAME {
        return Err(unusable("made by another app"));
    }
    if known.format > FORMAT {
        return Err(failed(
            ErrorCode::BackupImport,
            Cause::BackupTooNew,
            format!("format {}", known.format),
        ));
    }
    let about = serde_json::from_slice(&text).map_err(unusable)?;
    Ok((archive, about))
}

/// A backup that was unpacked and checked. Nothing in the library has changed yet.
pub struct Prepared {
    place: Workplace,
    pictures: Vec<String>,
}

pub fn prepare(data: &Path, file: &Path) -> AppResult<Prepared> {
    let (mut archive, _) = open(file)?;
    let place = Workplace::new(data, ErrorCode::BackupImport)?;
    let database = place.0.join(DATABASE);
    unpack(&mut archive, DATABASE, &database, MAX_DATABASE_BYTES)?;
    check_schema(&database).map_err(|error| unusable(error.details))?;

    let copy = open_copy(&database, &place.0)?;
    let wanted = picture_names(&copy).map_err(|error| unusable(error.details))?;
    let folder = place.0.join("artwork");
    fs::create_dir(&folder).map_err(|error| import_io(&error))?;
    let store = ImageStore::new(&folder);
    let mut pictures = Vec::new();
    // Pictures are stored as they are, so together they are never larger than the backup.
    let mut left = fs::metadata(file)
        .map_err(|error| import_io(&error).path(file))?
        .len();
    for name in wanted {
        for part in ImageStore::parts(&name) {
            let entry = format!("{PICTURES}{part}");
            if archive.index_for_name(&entry).is_some() {
                let limit = left.min(MAX_PICTURE_BYTES);
                left -= unpack(&mut archive, &entry, &folder.join(&part), limit)?;
                pictures.push(part);
            }
        }
        // Better a made-up cover than a broken picture.
        if store.resolve(&name).is_none() {
            forget_picture(&copy, &name).map_err(|error| unusable(error.details))?;
        }
    }
    copy.close()
        .map_err(|(_, error)| AppError::from(error))
        .map_err(during(ErrorCode::BackupImport))?;
    Ok(Prepared { place, pictures })
}

/// Only real tables are read. A view could be endless, and a trigger could do anything.
fn check_schema(database: &Path) -> AppResult<()> {
    let db = Connection::open(database)?;
    let strange: i64 = db.query_row(
        "SELECT count(*) FROM sqlite_schema
         WHERE type NOT IN ('table', 'index') OR sql LIKE 'CREATE VIRTUAL%'",
        [],
        |row| row.get(0),
    )?;
    if strange > 0 {
        return Err(unusable("more than tables"));
    }
    Ok(())
}

/// Brings the copy to the current schema, like the library after an update.
fn open_copy(database: &Path, place: &Path) -> AppResult<Connection> {
    db::open(database, &place.join("backups")).map_err(|error| {
        let cause = match (error.code, error.cause) {
            (ErrorCode::DatabaseTooNew, _) => Cause::BackupTooNew,
            (_, Cause::DiskFull | Cause::PermissionDenied) => error.cause,
            _ => Cause::BackupInvalid,
        };
        failed(ErrorCode::BackupImport, cause, error.details)
    })
}

fn forget_picture(db: &Connection, name: &str) -> AppResult<()> {
    for (table, column) in PICTURE_COLUMNS {
        db.execute(
            &format!("UPDATE {table} SET {column} = NULL WHERE {column} = ?1"),
            [name],
        )?;
    }
    Ok(())
}

/// Returns how many bytes were written.
fn unpack(archive: &mut Archive, name: &str, target: &Path, limit: u64) -> AppResult<u64> {
    let entry = archive.by_name(name).map_err(unusable)?;
    let mut file = File::create(target).map_err(|error| import_io(&error))?;
    // The size an archive promises can be a lie, so the real bytes are counted.
    let written =
        io::copy(&mut entry.take(limit + 1), &mut file).map_err(|error| match error.kind() {
            io::ErrorKind::InvalidData
            | io::ErrorKind::InvalidInput
            | io::ErrorKind::UnexpectedEof => unusable(error),
            _ => import_io(&error),
        })?;
    if written > limit {
        return Err(unusable(format!("{name} is too large")));
    }
    Ok(written)
}

impl Prepared {
    /// Replaces the library, or changes nothing at all.
    pub fn apply(self, db: &Connection, images: &ImageStore) -> AppResult<()> {
        let before = picture_names(db).map_err(during(ErrorCode::BackupImport))?;
        let mut added = Vec::new();
        let result = self
            .copy_pictures(images, &mut added)
            .map_err(|error| import_io(&error))
            .and_then(|()| self.copy_tables(db));
        if let Err(error) = result {
            for file in added {
                let _ = fs::remove_file(file);
            }
            return Err(error);
        }
        // From here on the new library is in use. What is left over only takes up space.
        if let Ok(after) = picture_names(db) {
            for name in before.difference(&after) {
                images.delete(name);
            }
        }
        Ok(())
    }

    /// A picture never changes under the same name, so what is there already stays.
    fn copy_pictures(&self, images: &ImageStore, added: &mut Vec<PathBuf>) -> io::Result<()> {
        fs::create_dir_all(images.folder())?;
        for name in &self.pictures {
            let from = self.place.0.join("artwork").join(name);
            let target = images.folder().join(name);
            let same = fs::metadata(&target)
                .is_ok_and(|there| fs::metadata(&from).is_ok_and(|new| new.len() == there.len()));
            if same {
                continue;
            }
            let is_new = !target.exists();
            fs::rename(&from, &target)?;
            if is_new {
                added.push(target);
            }
        }
        Ok(())
    }

    fn copy_tables(&self, db: &Connection) -> AppResult<()> {
        let broken = |error: rusqlite::Error| match database_cause(&error) {
            Cause::Unknown | Cause::DatabaseDamaged => unusable(error),
            cause => failed(ErrorCode::BackupImport, cause, error),
        };
        let file = self.place.0.join(DATABASE);
        db.execute("ATTACH DATABASE ?1 AS backup", [file.to_string_lossy()])
            .map_err(broken)?;
        let result = (|| {
            let transaction = db.unchecked_transaction().map_err(broken)?;
            // Games and what belongs to them are only complete at the end.
            db.execute_batch("PRAGMA defer_foreign_keys = ON")
                .map_err(broken)?;
            for table in TABLES {
                db.execute(&format!("DELETE FROM main.{table}"), [])
                    .map_err(broken)?;
            }
            for table in TABLES {
                let columns = columns(db, table).map_err(broken)?.join(", ");
                db.execute(
                    &format!(
                        "INSERT INTO main.{table} ({columns})
                         SELECT {columns} FROM backup.{table}"
                    ),
                    [],
                )
                .map_err(broken)?;
            }
            readable(db).map_err(|error| unusable(error.details))?;
            transaction.commit().map_err(broken)
        })();
        if let Err(error) = db.execute_batch("DETACH DATABASE backup") {
            log::warn!("The backup is still open: {error}");
        }
        result
    }
}

fn columns(db: &Connection, table: &str) -> rusqlite::Result<Vec<String>> {
    db.prepare("SELECT name FROM pragma_table_info(?1, 'main')")?
        .query_map(params_from_iter([table]), |row| row.get(0))?
        .collect()
}

/// Reads everything the way the app does. A library that cannot be shown would lock
/// the user out.
fn readable(db: &Connection) -> AppResult<()> {
    let library = Library::new(db);
    library.games()?;
    library.collections()?;
    library.sessions()?;
    library.open_sessions()?;
    library.profile()?;
    library.goals()?;
    for table in TABLES {
        for column in columns(db, table)? {
            if !column.ends_with("_at") {
                continue;
            }
            let strange: bool = db.query_row(
                &format!(
                    "SELECT EXISTS (SELECT 1 FROM main.{table}
                                    WHERE {column} NOT BETWEEN 0 AND {MAX_TIME})"
                ),
                [],
                |row| row.get(0),
            )?;
            if strange {
                return Err(unusable(format!("impossible time in {table}.{column}")));
            }
        }
    }
    Ok(())
}

/// Where the library goes before a backup replaces it.
pub fn place_for_replaced(backups: &Path) -> PathBuf {
    let time = Local::now().format("%Y-%m-%d_%H-%M-%S%.3f");
    backups.join(format!("{REPLACED}{time}.zip"))
}

/// Only files this module created are considered.
pub fn remove_old(backups: &Path) {
    let mut old: Vec<PathBuf> = fs::read_dir(backups)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            name.starts_with(REPLACED) && name.ends_with(".zip")
        })
        .map(|entry| entry.path())
        .collect();
    old.sort();
    let surplus = old.len().saturating_sub(KEEP);
    for file in old.into_iter().take(surplus) {
        if let Err(error) = fs::remove_file(file) {
            log::warn!("Could not remove an old backup: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{PictureKind, test_game};
    use image::{DynamicImage, ImageFormat};

    struct Computer {
        dir: tempfile::TempDir,
        db: Connection,
    }

    impl Computer {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let db = db::open(&dir.path().join("library.db"), &dir.path().join("backups")).unwrap();
            Self { dir, db }
        }

        fn path(&self, name: &str) -> PathBuf {
            self.dir.path().join(name)
        }

        fn with_images<T>(&self, work: impl FnOnce(&ImageStore) -> T) -> T {
            work(&ImageStore::new(&self.path("artwork")))
        }

        fn picture(&self, width: u32) -> String {
            let mut bytes = io::Cursor::new(Vec::new());
            DynamicImage::new_rgb8(width, width)
                .write_to(&mut bytes, ImageFormat::Png)
                .unwrap();
            self.with_images(|images| images.store(bytes.get_ref(), PictureKind::Icon))
                .unwrap()
        }

        /// A game with everything that can belong to it.
        fn fill(&self, name: &str) -> (i64, String) {
            let game = test_game(&Library::new(&self.db), name);
            let picture = self.picture(400);
            self.db
                .execute(
                    "UPDATE games SET cover_image = ?1, previous_playtime_minutes = 60",
                    [&picture],
                )
                .unwrap();
            self.db
                .execute_batch(&format!(
                    "INSERT INTO collections (id, name) VALUES (7, 'C {name}');
                     INSERT INTO collection_games VALUES (7, {game});
                     INSERT INTO sessions (game_id, started_at, last_seen_at, processes)
                       VALUES ({game}, 1000, 1600, '1:2');
                     INSERT INTO goals (id, game_id, name, icon, condition, created_at, unlocked_at)
                       VALUES (3, {game}, 'G', 'star', 'manual', 5, 6);
                     INSERT INTO milestones VALUES ('first', 9);
                     INSERT INTO profile_games VALUES (0, {game});
                     INSERT INTO showcase (position, goal_id) VALUES (0, 3);
                     UPDATE profile SET name = '{name}';
                     INSERT OR REPLACE INTO settings VALUES ('language', '{name}'),
                       ('steam_account', '42');"
                ))
                .unwrap();
            (game, picture)
        }

        fn export(&self) -> PathBuf {
            let target = self.path("out.zip");
            self.with_images(|images| {
                export(self.dir.path(), images, |work| work(&self.db), &target)
            })
            .unwrap();
            target
        }

        fn import(&self, file: &Path) -> AppResult<()> {
            let prepared = prepare(self.dir.path(), file)?;
            self.with_images(|images| prepared.apply(&self.db, images))
        }

        fn names(&self) -> Vec<String> {
            let games = Library::new(&self.db).games().unwrap();
            games.into_iter().map(|game| game.name).collect()
        }

        fn leftovers(&self) -> usize {
            fs::read_dir(self.dir.path())
                .unwrap()
                .flatten()
                .filter(|entry| entry.file_name().to_string_lossy().starts_with(TEMPORARY))
                .count()
        }
    }

    fn zip_with(files: &[(&str, &[u8])], target: &Path) {
        let mut zip = ZipWriter::new(File::create(target).unwrap());
        for (name, content) in files {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(content).unwrap();
        }
        zip.finish().unwrap();
    }

    /// Takes a good backup and changes its database.
    fn tampered(from: &Path, target: &Path, sql: &str) {
        let mut archive = ZipArchive::new(File::open(from).unwrap()).unwrap();
        let mut files = Vec::new();
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).unwrap();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            files.push((entry.name().unwrap().into_owned(), bytes));
        }
        let dir = tempfile::tempdir().unwrap();
        let database = dir.path().join("a.db");
        for (name, bytes) in &mut files {
            if name == DATABASE {
                fs::write(&database, &bytes).unwrap();
                let db = Connection::open(&database).unwrap();
                db.execute_batch(sql).unwrap();
                db.close().unwrap();
                *bytes = fs::read(&database).unwrap();
            }
        }
        let files: Vec<_> = files.iter().map(|(n, b)| (n.as_str(), &**b)).collect();
        zip_with(&files, target);
    }

    #[test]
    fn no_table_and_no_picture_is_forgotten() {
        let db = db::open_in_memory();
        let mut statement = db
            .prepare("SELECT name FROM sqlite_schema WHERE type = 'table' ORDER BY name")
            .unwrap();
        let all: Vec<String> = statement
            .query_map([], |row| row.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        let mut known: Vec<&str> = TABLES.into_iter().chain(["settings"]).collect();
        known.sort_unstable();
        assert_eq!(all, known);
        let count: i64 = db
            .query_row(
                "SELECT count(*) FROM sqlite_schema AS t, pragma_table_info(t.name) AS c
                 WHERE t.type = 'table' AND (c.name LIKE '%\\_image' ESCAPE '\\'
                   OR c.name IN ('source_cover', 'source_hero', 'source_logo', 'source_icon',
                                 'avatar', 'banner'))",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, PICTURE_COLUMNS.len() as i64);
    }

    #[test]
    fn moves_to_another_computer() {
        let (old, new) = (Computer::new(), Computer::new());
        let (_, picture) = old.fill("Old");
        let (_, replaced) = new.fill("New");
        let file = old.export();
        let about = inspect(&file).unwrap();
        assert_eq!((about.games, about.playtime_minutes), (1, 70));

        new.import(&file).unwrap();
        assert_eq!(new.names(), ["Old"]);
        let library = Library::new(&new.db);
        let game = library.games().unwrap().remove(0);
        assert_eq!(game.playtime_minutes, 70);
        assert_eq!(game.collections, [7]);
        assert_eq!(game.pictures.cover.as_ref(), Some(&picture));
        let profile = library.profile().unwrap();
        assert_eq!((profile.name.as_str(), profile.games.len()), ("Old", 1));
        assert_eq!(profile.showcase.len(), 1);
        assert!(library.open_sessions().unwrap().is_empty());
        // The settings of this computer stay.
        let language: String = new
            .db
            .query_row(
                "SELECT value FROM settings WHERE key = 'language'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(language, "New");
        new.with_images(|images| {
            assert_eq!(images.files(&picture).len(), 2);
            assert!(images.files(&replaced).is_empty());
        });
        assert_eq!((old.leftovers(), new.leftovers()), (0, 0));

        // The same file again changes nothing.
        new.import(&file).unwrap();
        assert_eq!(new.names(), ["Old"]);
        new.with_images(|images| assert_eq!(images.files(&picture).len(), 2));
    }

    #[test]
    fn settings_and_accounts_are_not_in_the_file() {
        let computer = Computer::new();
        computer.fill("Name");
        let mut archive = ZipArchive::new(File::open(computer.export()).unwrap()).unwrap();
        let place = tempfile::tempdir().unwrap();
        let file = place.path().join("a.db");
        unpack(&mut archive, DATABASE, &file, MAX_DATABASE_BYTES).unwrap();
        let bytes = fs::read(&file).unwrap();
        assert!(!bytes.windows(13).any(|part| part == b"steam_account"));
    }

    #[test]
    fn a_bad_file_changes_nothing() {
        let (good, computer) = (Computer::new(), Computer::new());
        good.fill("Good");
        let (_, picture) = computer.fill("Mine");
        let file = good.export();
        let about = |format: u32, app: &str| {
            format!(
                r#"{{"format":{format},"app":"{app}","version":"1","createdAt":1,"games":1,"playtimeMinutes":1}}"#
            )
        };
        let bad = computer.path("bad.zip");
        let check = |expected: Cause| {
            let error = computer.import(&bad).unwrap_err();
            assert_eq!(
                (error.code, error.cause),
                (ErrorCode::BackupImport, expected),
                "{}",
                error.details
            );
            assert_eq!(computer.names(), ["Mine"]);
            computer.with_images(|images| assert_eq!(images.files(&picture).len(), 2));
            assert_eq!(computer.leftovers(), 0);
            assert_eq!(fs::read_dir(computer.path("artwork")).unwrap().count(), 2);
        };

        fs::write(&bad, "no archive").unwrap();
        check(Cause::BackupInvalid);
        zip_with(&[("a.txt", b"a")], &bad);
        check(Cause::BackupInvalid);
        zip_with(&[(ABOUT, about(1, "Other").as_bytes())], &bad);
        check(Cause::BackupInvalid);
        zip_with(
            &[(ABOUT, br#"{"format":2,"app":"Dumboojoo Launcher"}"#)],
            &bad,
        );
        check(Cause::BackupTooNew);
        let own = about(1, brand::APP_NAME);
        zip_with(&[(ABOUT, own.as_bytes())], &bad);
        check(Cause::BackupInvalid);
        zip_with(&[(ABOUT, own.as_bytes()), (DATABASE, b"garbage")], &bad);
        check(Cause::BackupInvalid);
        let whole = fs::read(&file).unwrap();
        fs::write(&bad, &whole[..whole.len() / 2]).unwrap();
        check(Cause::BackupInvalid);

        tampered(&file, &bad, "PRAGMA user_version = 999");
        check(Cause::BackupTooNew);
        tampered(&file, &bad, "DROP TABLE goals");
        check(Cause::BackupInvalid);
        tampered(
            &file,
            &bad,
            "PRAGMA foreign_keys = OFF; DELETE FROM games; ",
        );
        check(Cause::BackupInvalid);
        tampered(&file, &bad, "DELETE FROM profile");
        check(Cause::BackupInvalid);
        // Would never end.
        tampered(
            &file,
            &bad,
            "DROP TABLE sessions; CREATE VIEW sessions AS
             WITH RECURSIVE n(id) AS (SELECT 1 UNION ALL SELECT id + 1 FROM n)
             SELECT id, 1 AS game_id, 1 AS started_at FROM n",
        );
        check(Cause::BackupInvalid);
        tampered(
            &file,
            &bad,
            "UPDATE sessions SET ended_at = 9223372036854775807",
        );
        check(Cause::BackupInvalid);
        tampered(&file, &bad, "UPDATE games SET added_at = -1");
        check(Cause::BackupInvalid);
    }

    #[test]
    fn pictures_cannot_leave_their_folder() {
        let (good, computer) = (Computer::new(), Computer::new());
        good.fill("Good");
        let bad = computer.path("bad.zip");
        tampered(
            &good.export(),
            &bad,
            "UPDATE games SET cover_image = '../../evil.png', hero_image = 'gone.png'",
        );
        computer.import(&bad).unwrap();
        let game = Library::new(&computer.db).games().unwrap().remove(0);
        assert_eq!((game.pictures.cover, game.pictures.hero), (None, None));
    }

    #[test]
    fn a_failed_export_leaves_nothing_behind() {
        let computer = Computer::new();
        let target = computer.path("missing").join("out.zip");
        let error = computer
            .with_images(|images| {
                export(
                    computer.dir.path(),
                    images,
                    |work| work(&computer.db),
                    &target,
                )
            })
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::BackupExport);
        assert_eq!(computer.leftovers(), 0);
    }

    #[test]
    fn keeps_only_the_last_replaced_libraries() {
        let dir = tempfile::tempdir().unwrap();
        for day in 1..=5 {
            fs::write(dir.path().join(format!("{REPLACED}2026-01-0{day}.zip")), "").unwrap();
        }
        fs::write(dir.path().join("mine.zip"), "").unwrap();
        remove_old(dir.path());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), KEEP + 1);
        assert!(
            !dir.path()
                .join(format!("{REPLACED}2026-01-02.zip"))
                .exists()
        );
        clean(dir.path());
        assert!(dir.path().join("mine.zip").exists());
    }
}
