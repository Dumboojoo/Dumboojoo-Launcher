use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use rusqlite::{OptionalExtension, Row, named_params, params};

use super::{Game, GameForm, Library, PictureChange, PictureKind, Pictures, now};
use crate::{
    errors::{AppError, AppResult, Cause, ErrorCode},
    sources::{FoundGame, SourceId, Stats},
    storage::Size,
};

const COLUMNS: &str = "id, source, source_id, name, custom_name, exec_path, install_dir, launch_args, \
     working_dir, run_as_admin, favorite, missing, added_at, last_played_at, \
     cover_image, hero_image, logo_image, icon_image, \
     source_cover, source_hero, source_logo, source_icon, artwork_searched, \
     source_playtime_minutes, source_last_played_at, previous_playtime_minutes, \
     size_folder, size_bytes, size_measured_at, size_partial, \
     (SELECT coalesce(sum(ended_at - started_at), 0) FROM sessions \
      WHERE game_id = games.id AND ended_at IS NOT NULL) AS measured_seconds";

impl Library<'_> {
    pub fn games(&self) -> AppResult<Vec<Game>> {
        let mut memberships: HashMap<i64, Vec<i64>> = HashMap::new();
        let mut statement = self.connection.prepare(
            "SELECT game_id, collection_id FROM collection_games ORDER BY collection_id",
        )?;
        for row in statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))? {
            let (game, collection) = row?;
            memberships.entry(game).or_default().push(collection);
        }

        let mut statement = self
            .connection
            .prepare(&format!("SELECT {COLUMNS} FROM games ORDER BY id"))?;
        let mut games = Vec::new();
        for game in statement.query_map([], read_game)? {
            // A source this version does not know is skipped, not deleted.
            if let Some(mut game) = game? {
                game.collections = memberships.remove(&game.id).unwrap_or_default();
                games.push(game);
            }
        }
        Ok(games)
    }

    pub fn game(&self, id: i64) -> AppResult<Game> {
        let mut game = self
            .connection
            .query_row(
                &format!("SELECT {COLUMNS} FROM games WHERE id = ?1"),
                [id],
                read_game,
            )
            .optional()?
            .flatten()
            .ok_or_else(|| AppError::new(ErrorCode::GameNotFound, Cause::SelfExplanatory))?;
        game.collections = self
            .connection
            .prepare("SELECT collection_id FROM collection_games WHERE game_id = ?1 ORDER BY 1")?
            .query_map([id], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(game)
    }

    pub fn find(&self, source: SourceId, source_id: &str) -> AppResult<Option<Game>> {
        let id: Option<i64> = self
            .connection
            .query_row(
                "SELECT id FROM games WHERE source = ?1 AND source_id = ?2",
                [source.as_str(), source_id],
                |row| row.get(0),
            )
            .optional()?;
        id.map(|id| self.game(id)).transpose()
    }

    pub fn ensure_new(&self, found: &FoundGame, except: Option<i64>) -> AppResult<()> {
        match self.find(found.source, &found.source_id)? {
            Some(existing) if Some(existing.id) != except => Err(AppError::new(
                ErrorCode::GameDuplicate,
                Cause::SelfExplanatory,
            )
            .with("game", existing.name)
            .with("gameId", existing.id)),
            _ => Ok(()),
        }
    }

    pub fn add(&self, found: &FoundGame, form: &GameForm, own: &Pictures) -> AppResult<Game> {
        self.ensure_new(found, None)?;
        self.connection.execute(
            "INSERT INTO games (source, source_id, name, custom_name, exec_path, install_dir,
                                launch_args, working_dir, run_as_admin, previous_playtime_minutes,
                                cover_image, hero_image, logo_image, icon_image, added_at)
             VALUES (:source, :source_id, :name, :custom_name, :exec_path, :install_dir,
                     :launch_args, :working_dir, :run_as_admin, :previous, :cover, :hero, :logo,
                     :icon, :added_at)",
            named_params! {
                ":source": found.source.as_str(),
                ":source_id": found.source_id,
                ":name": found.name,
                ":custom_name": custom_name(&form.name, &found.name)?,
                ":exec_path": found.exec_path.as_deref().map(to_text),
                ":install_dir": found.install_dir.as_deref().map(to_text),
                ":launch_args": form.launch_args.trim(),
                ":working_dir": working_dir(form),
                ":run_as_admin": form.run_as_admin,
                ":previous": form.previous_playtime_minutes,
                ":cover": own.cover,
                ":hero": own.hero,
                ":logo": own.logo,
                ":icon": own.icon,
                ":added_at": now(),
            },
        )?;
        self.game(self.connection.last_insert_rowid())
    }

    pub fn update(
        &self,
        id: i64,
        form: &GameForm,
        own: &Pictures,
        source: &Pictures,
    ) -> AppResult<Game> {
        let game = self.game(id)?;
        let custom_name = custom_name(&form.name, &game.source_name)?;
        // Another name can find pictures the old one did not.
        let renamed = custom_name.as_ref().unwrap_or(&game.source_name) != &game.name;
        // A picture the user does not want must not be filled in again.
        let gap = PictureKind::ALL
            .into_iter()
            .filter(|kind| matches!(form.pictures.get(kind), Some(PictureChange::Remove)))
            .any(|kind| own.get(kind).is_none() && source.get(kind).is_none());
        self.connection.execute(
            "UPDATE games SET custom_name = :custom_name, launch_args = :launch_args,
                              working_dir = :working_dir, run_as_admin = :run_as_admin,
                              previous_playtime_minutes = :previous,
                              artwork_searched =
                                iif(:renamed, 0, iif(:gap, 1, artwork_searched))
             WHERE id = :id",
            named_params! {
                ":id": id,
                ":custom_name": custom_name,
                ":launch_args": form.launch_args.trim(),
                ":working_dir": working_dir(form),
                ":run_as_admin": form.run_as_admin,
                ":previous": form.previous_playtime_minutes,
                ":renamed": renamed,
                ":gap": gap,
            },
        )?;
        self.connection.execute(
            "UPDATE games SET cover_image = ?2, hero_image = ?3, logo_image = ?4, icon_image = ?5
             WHERE id = ?1",
            params![id, own.cover, own.hero, own.logo, own.icon],
        )?;
        self.set_source_pictures(id, source)?;
        self.game(id)
    }

    fn set_source_pictures(&self, id: i64, source: &Pictures) -> AppResult<()> {
        self.connection.execute(
            "UPDATE games SET source_cover = ?2, source_hero = ?3, source_logo = ?4,
                              source_icon = ?5
             WHERE id = ?1",
            params![id, source.cover, source.hero, source.logo, source.icon],
        )?;
        Ok(())
    }

    /// Stores a picture that was found online. Fills only gaps, and nothing at all if
    /// the game has another name by now or needs no search any more: returns `None`.
    pub fn fill_picture(
        &self,
        searched: &Game,
        kind: PictureKind,
        picture: &str,
    ) -> AppResult<Option<Game>> {
        let game = self.game(searched.id)?;
        if game.name != searched.name || game.artwork_searched || game.picture(kind).is_some() {
            return Ok(None);
        }
        let mut source = game.source_pictures;
        source.set(kind, Some(picture.to_owned()));
        self.set_source_pictures(game.id, &source)?;
        self.game(game.id).map(Some)
    }

    /// Remembers that this game was searched under this name.
    pub fn finish_artwork_search(&self, searched: &Game) -> AppResult<()> {
        self.connection.execute(
            "UPDATE games SET artwork_searched = 1
             WHERE id = ?1 AND coalesce(custom_name, name) = ?2",
            params![searched.id, searched.name],
        )?;
        Ok(())
    }

    /// Takes over new playtimes from a source and returns the games that changed.
    pub fn update_stats(
        &self,
        source: SourceId,
        stats: &HashMap<String, Stats>,
    ) -> AppResult<Vec<Game>> {
        let mut changed = Vec::new();
        for (source_id, stats) in stats {
            let id: Option<i64> = self
                .connection
                .query_row(
                    "UPDATE games SET source_playtime_minutes = ?3, source_last_played_at = ?4
                     WHERE source = ?1 AND source_id = ?2
                       AND (source_playtime_minutes IS NOT ?3 OR source_last_played_at IS NOT ?4)
                     RETURNING id",
                    params![
                        source.as_str(),
                        source_id,
                        stats.playtime_minutes,
                        stats.last_played_at
                    ],
                    |row| row.get(0),
                )
                .optional()?;
            if let Some(id) = id {
                changed.push(self.game(id)?);
            }
        }
        Ok(changed)
    }

    /// Adds a game from another launcher or brings a known one up to date.
    /// The user's own name, pictures, favourites and collections stay as they are.
    pub fn import(&self, found: &FoundGame, pictures: &Pictures) -> AppResult<Game> {
        self.connection.execute(
            "INSERT INTO games (source, source_id, name, exec_path, install_dir, source_cover,
                                source_hero, source_logo, source_icon, source_playtime_minutes,
                                source_last_played_at, added_at)
             VALUES (:source, :source_id, :name, :exec_path, :install_dir, :cover, :hero, :logo,
                     :icon, :playtime, :last_played, :added_at)
             ON CONFLICT (source, source_id) DO UPDATE SET
               size_bytes = iif(install_dir IS excluded.install_dir, size_bytes, NULL),
               size_measured_at = iif(install_dir IS excluded.install_dir, size_measured_at, NULL),
               name = iif(:name_is_guess, name, excluded.name),
               exec_path = excluded.exec_path,
               install_dir = excluded.install_dir,
               source_cover = excluded.source_cover,
               source_hero = excluded.source_hero,
               source_logo = excluded.source_logo,
               source_icon = excluded.source_icon,
               source_playtime_minutes =
                 coalesce(excluded.source_playtime_minutes, source_playtime_minutes),
               source_last_played_at =
                 iif(:has_stats, excluded.source_last_played_at, source_last_played_at),
               missing = 0",
            named_params! {
                ":source": found.source.as_str(),
                ":source_id": found.source_id,
                ":name": found.name,
                ":name_is_guess": found.name_is_guess,
                ":has_stats": found.stats.is_some(),
                ":exec_path": found.exec_path.as_deref().map(to_text),
                ":install_dir": found.install_dir.as_deref().map(to_text),
                ":cover": pictures.cover,
                ":hero": pictures.hero,
                ":logo": pictures.logo,
                ":icon": pictures.icon,
                ":playtime": found.stats.map(|stats| stats.playtime_minutes),
                ":last_played": found.stats.and_then(|stats| stats.last_played_at),
                ":added_at": now(),
            },
        )?;
        self.find(found.source, &found.source_id)?
            .ok_or_else(|| AppError::new(ErrorCode::GameNotFound, Cause::SelfExplanatory))
    }

    /// Points a game to a file that was moved. Name, images and statistics stay.
    pub fn relocate(&self, id: i64, found: &FoundGame) -> AppResult<Game> {
        let game = self.game(id)?;
        // Games of a launcher are found by importing again, not by picking a file.
        if game.source != found.source {
            return Err(
                AppError::new(ErrorCode::GameFileInvalid, Cause::WrongFileType)
                    .path(found.exec_path.as_deref().unwrap_or(Path::new(""))),
            );
        }
        self.ensure_new(found, Some(id))?;
        // A working folder that vanished together with the old file is useless now.
        let working_dir = game.working_dir.filter(|folder| folder.is_dir());
        self.connection.execute(
            "UPDATE games SET source_id = ?2, exec_path = ?3, install_dir = ?4,
                              working_dir = ?5, missing = 0, size_folder = NULL,
                              size_bytes = NULL, size_measured_at = NULL, size_partial = 0
             WHERE id = ?1",
            params![
                id,
                found.source_id,
                found.exec_path.as_deref().map(to_text),
                found.install_dir.as_deref().map(to_text),
                working_dir.as_deref().map(to_text),
            ],
        )?;
        self.game(id)
    }

    /// Stores a size, unless the game was removed or got another folder while it was
    /// measured.
    pub fn set_size(&self, measured: &Game, size: Size, at: i64) -> AppResult<Option<Game>> {
        let changed = self.connection.execute(
            "UPDATE games SET size_bytes = ?2, size_partial = ?3, size_measured_at = ?4
             WHERE id = ?1 AND install_dir IS ?5 AND size_folder IS ?6",
            params![
                measured.id,
                size.bytes,
                size.partial,
                at,
                measured.install_dir.as_deref().map(to_text),
                measured.size_folder.as_deref().map(to_text),
            ],
        )?;
        (changed > 0).then(|| self.game(measured.id)).transpose()
    }

    pub fn set_size_folder(&self, id: i64, folder: &Path) -> AppResult<Game> {
        self.set(
            id,
            "UPDATE games SET size_folder = ?2, size_bytes = NULL, size_measured_at = NULL,
                              size_partial = 0
             WHERE id = ?1",
            to_text(folder),
        )?;
        self.game(id)
    }

    /// Forgets the game. Its files on disk are never touched.
    pub fn remove(&self, id: i64) -> AppResult<Game> {
        let game = self.game(id)?;
        self.connection
            .execute("DELETE FROM games WHERE id = ?1", [id])?;
        Ok(game)
    }

    pub fn set_favorite(&self, id: i64, favorite: bool) -> AppResult<()> {
        self.set(id, "UPDATE games SET favorite = ?2 WHERE id = ?1", favorite)
    }

    pub fn set_missing(&self, id: i64, missing: bool) -> AppResult<()> {
        self.set(id, "UPDATE games SET missing = ?2 WHERE id = ?1", missing)
    }

    /// Stores the result of a file check, unless the game got a new path meanwhile.
    pub fn set_missing_at(&self, checked: &Game, missing: bool) -> AppResult<()> {
        self.connection.execute(
            "UPDATE games SET missing = ?2 WHERE id = ?1 AND exec_path IS ?3 AND install_dir IS ?4",
            params![
                checked.id,
                missing,
                checked.exec_path.as_deref().map(to_text),
                checked.install_dir.as_deref().map(to_text),
            ],
        )?;
        Ok(())
    }

    /// Another launcher keeps the game in another folder now. Its size has to be measured
    /// again, and its programs are recognised there.
    pub fn set_moved(&self, checked: &Game, folder: &Path) -> AppResult<()> {
        self.connection.execute(
            "UPDATE games SET install_dir = ?2, size_folder = NULL, size_bytes = NULL,
                              size_measured_at = NULL, size_partial = 0
             WHERE id = ?1 AND install_dir IS ?3",
            params![
                checked.id,
                to_text(folder),
                checked.install_dir.as_deref().map(to_text),
            ],
        )?;
        Ok(())
    }

    pub fn mark_played(&self, id: i64) -> AppResult<Game> {
        self.set(
            id,
            "UPDATE games SET last_played_at = ?2, missing = 0 WHERE id = ?1",
            now(),
        )?;
        self.game(id)
    }

    fn set(&self, id: i64, sql: &str, value: impl rusqlite::ToSql) -> AppResult<()> {
        self.connection.execute(sql, params![id, value])?;
        Ok(())
    }
}

fn read_game(row: &Row<'_>) -> rusqlite::Result<Option<Game>> {
    let Some(source) = SourceId::parse(&row.get::<_, String>("source")?) else {
        return Ok(None);
    };
    let source_name: String = row.get("name")?;
    let source_playtime: Option<u32> = row.get("source_playtime_minutes")?;
    let previous: u32 = row.get("previous_playtime_minutes")?;
    let measured = u32::try_from(row.get::<_, i64>("measured_seconds")? / 60).unwrap_or(0);
    let path = |column: &str| -> rusqlite::Result<Option<PathBuf>> {
        Ok(row.get::<_, Option<String>>(column)?.map(PathBuf::from))
    };
    Ok(Some(Game {
        id: row.get("id")?,
        source,
        source_id: row.get("source_id")?,
        name: row
            .get::<_, Option<String>>("custom_name")?
            .unwrap_or_else(|| source_name.clone()),
        source_name,
        exec_path: path("exec_path")?,
        install_dir: path("install_dir")?,
        launch_args: row.get("launch_args")?,
        working_dir: path("working_dir")?,
        run_as_admin: row.get("run_as_admin")?,
        favorite: row.get("favorite")?,
        missing: row.get("missing")?,
        pictures: Pictures {
            cover: row.get("cover_image")?,
            hero: row.get("hero_image")?,
            logo: row.get("logo_image")?,
            icon: row.get("icon_image")?,
        },
        source_pictures: Pictures {
            cover: row.get("source_cover")?,
            hero: row.get("source_hero")?,
            logo: row.get("source_logo")?,
            icon: row.get("source_icon")?,
        },
        artwork_searched: row.get("artwork_searched")?,
        source_playtime_minutes: source_playtime,
        previous_playtime_minutes: previous,
        playtime_minutes: source_playtime.unwrap_or_else(|| previous.saturating_add(measured)),
        added_at: row.get("added_at")?,
        // Started from here or directly in the other launcher, whatever was later.
        last_played_at: row
            .get::<_, Option<i64>>("last_played_at")?
            .max(row.get("source_last_played_at")?),
        collections: Vec::new(),
        size_folder: path("size_folder")?,
        size_bytes: row.get("size_bytes")?,
        size_measured_at: row.get("size_measured_at")?,
        size_partial: row.get("size_partial")?,
    }))
}

fn to_text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn working_dir(form: &GameForm) -> Option<String> {
    form.working_dir
        .as_deref()
        .map(to_text)
        .filter(|folder| !folder.trim().is_empty())
}

/// `None` while the name is the one from the source.
fn custom_name(typed: &str, source_name: &str) -> AppResult<Option<String>> {
    let typed = typed.trim();
    if typed.is_empty() {
        return Err(AppError::new(
            ErrorCode::GameNameEmpty,
            Cause::SelfExplanatory,
        ));
    }
    Ok((typed != source_name).then(|| typed.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_a_game_that_another_launcher_has_moved() {
        let db = crate::db::open_in_memory();
        let library = Library::new(&db);
        let id = super::super::test_game(&library, "a");
        db.execute("UPDATE games SET install_dir = 'old', size_bytes = 5", [])
            .unwrap();
        let checked = library.game(id).unwrap();
        library.set_moved(&checked, Path::new("new")).unwrap();
        let game = library.game(id).unwrap();
        assert_eq!(game.install_dir.as_deref(), Some(Path::new("new")));
        assert_eq!(game.size_bytes, None);
        // Imported again in the meantime.
        library.set_moved(&checked, Path::new("other")).unwrap();
        assert_eq!(library.game(id).unwrap().install_dir, game.install_dir);
    }
    use crate::db;

    fn found(key: &str) -> FoundGame {
        FoundGame {
            source: SourceId::Manual,
            source_id: key.into(),
            name: "Tiny Farm".into(),
            name_is_guess: false,
            exec_path: Some(PathBuf::from(key)),
            install_dir: None,
            stats: None,
            pictures: Pictures::default(),
        }
    }

    fn form(name: &str) -> GameForm {
        GameForm {
            name: name.into(),
            launch_args: " --windowed ".into(),
            working_dir: None,
            run_as_admin: false,
            previous_playtime_minutes: 0,
            pictures: HashMap::new(),
        }
    }

    #[test]
    fn adds_a_game_once() {
        let connection = db::open_in_memory();
        let library = Library::new(&connection);
        let game = library
            .add(&found("a"), &form("My Farm"), &Pictures::default())
            .unwrap();
        assert_eq!(game.name, "My Farm");
        assert_eq!(game.source_name, "Tiny Farm");
        assert_eq!(game.launch_args, "--windowed");

        let error = library
            .add(&found("a"), &form("Again"), &Pictures::default())
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::GameDuplicate);
        assert_eq!(error.params["game"], "My Farm");
        assert_eq!(library.games().unwrap().len(), 1);
    }

    #[test]
    fn typing_the_suggested_name_is_no_custom_name() {
        assert_eq!(custom_name(" Tiny Farm ", "Tiny Farm").unwrap(), None);
        assert_eq!(
            custom_name("  ", "Tiny Farm").unwrap_err().code,
            ErrorCode::GameNameEmpty
        );
    }

    #[test]
    fn relocating_keeps_everything_personal() {
        let connection = db::open_in_memory();
        let library = Library::new(&connection);
        let images = Pictures {
            cover: Some("cover.png".into()),
            ..Pictures::default()
        };
        let game = library.add(&found("a"), &form("My Farm"), &images).unwrap();
        library.set_favorite(game.id, true).unwrap();
        library.set_missing(game.id, true).unwrap();

        let moved = library.relocate(game.id, &found("b")).unwrap();
        assert_eq!(moved.exec_path, Some(PathBuf::from("b")));
        assert_eq!(moved.name, "My Farm");
        assert_eq!(moved.pictures.cover.as_deref(), Some("cover.png"));
        assert!(moved.favorite && !moved.missing);
    }

    #[test]
    fn an_old_file_check_does_not_touch_a_relocated_game() {
        let connection = db::open_in_memory();
        let library = Library::new(&connection);
        let before = library
            .add(&found("a"), &form("A"), &Pictures::default())
            .unwrap();
        library.relocate(before.id, &found("b")).unwrap();
        library.set_missing_at(&before, true).unwrap();
        assert!(!library.game(before.id).unwrap().missing);
    }

    #[test]
    fn relocating_onto_another_game_is_refused() {
        let connection = db::open_in_memory();
        let library = Library::new(&connection);
        let none = Pictures::default();
        let first = library.add(&found("a"), &form("A"), &none).unwrap();
        library.add(&found("b"), &form("B"), &none).unwrap();
        let error = library.relocate(first.id, &found("b")).unwrap_err();
        assert_eq!(error.code, ErrorCode::GameDuplicate);
        library.relocate(first.id, &found("a")).unwrap();
    }

    #[test]
    fn importing_again_keeps_everything_personal() {
        let connection = db::open_in_memory();
        let library = Library::new(&connection);
        let mut steam = FoundGame {
            source: SourceId::Steam,
            source_id: "10".into(),
            stats: Some(Stats {
                playtime_minutes: 90,
                last_played_at: Some(500),
            }),
            ..found("x")
        };
        let pictures = |name: &str| Pictures {
            cover: Some(name.into()),
            ..Pictures::default()
        };
        let game = library.import(&steam, &pictures("steam.jpg")).unwrap();
        assert_eq!(game.source_playtime_minutes, Some(90));
        assert_eq!(game.last_played_at, Some(500));

        library
            .update(
                game.id,
                &form("Mine"),
                &pictures("own.jpg"),
                &game.source_pictures,
            )
            .unwrap();
        library.set_favorite(game.id, true).unwrap();
        library.set_missing(game.id, true).unwrap();
        steam.name = "New Name".into();
        steam.stats = Some(Stats {
            playtime_minutes: 95,
            last_played_at: Some(400),
        });
        let again = library.import(&steam, &pictures("new.jpg")).unwrap();
        assert_eq!(again.id, game.id);
        assert_eq!(again.name, "Mine");
        assert_eq!(again.source_name, "New Name");
        assert_eq!(again.pictures.cover.as_deref(), Some("own.jpg"));
        assert_eq!(again.source_pictures.cover.as_deref(), Some("new.jpg"));
        assert_eq!(again.source_playtime_minutes, Some(95));
        // Another account can have an older date, and then that one counts.
        assert_eq!(again.last_played_at, Some(400));
        assert!(again.favorite && !again.missing);

        // An unknown playtime or name does not erase the known one.
        steam.stats = None;
        steam.name = "folder_name".into();
        steam.name_is_guess = true;
        let again = library.import(&steam, &pictures("new.jpg")).unwrap();
        assert_eq!(again.source_playtime_minutes, Some(95));
        assert_eq!(again.last_played_at, Some(400));
        assert_eq!(again.source_name, "New Name");
        assert!(library.mark_played(game.id).unwrap().last_played_at > Some(500));
        assert_eq!(library.games().unwrap().len(), 1);
        assert!(library.relocate(game.id, &found("b")).is_err());
    }

    #[test]
    fn playtime_is_never_counted_twice() {
        let connection = db::open_in_memory();
        let library = Library::new(&connection);
        let play = |id: i64, from: i64, to: i64| {
            let session = library.start_session(id, from).unwrap();
            library.end_session(session, to).unwrap();
        };
        let typed = GameForm {
            previous_playtime_minutes: 100,
            ..form("A")
        };
        let single = library
            .add(&found("a"), &typed, &Pictures::default())
            .unwrap();
        assert_eq!(single.playtime_minutes, 100);
        play(single.id, 1000, 1000 + 30 * 60);
        play(single.id, 9000, 9000 + 50);
        play(single.id, 9100, 9100 + 10);
        // Two short sessions of 60 seconds together count as one minute.
        assert_eq!(library.game(single.id).unwrap().playtime_minutes, 131);
        assert_eq!(library.game(single.id).unwrap().last_played_at, Some(9110));

        let steam = FoundGame {
            source: SourceId::Steam,
            source_id: "10".into(),
            stats: Some(Stats {
                playtime_minutes: 90,
                last_played_at: Some(500),
            }),
            ..found("x")
        };
        let steam = library.import(&steam, &Pictures::default()).unwrap();
        play(steam.id, 1000, 1000 + 30 * 60);
        assert_eq!(library.game(steam.id).unwrap().playtime_minutes, 90);

        let stats = Stats {
            playtime_minutes: 120,
            last_played_at: Some(600),
        };
        let stats = HashMap::from([("10".to_owned(), stats), ("11".to_owned(), stats)]);
        let changed = library.update_stats(SourceId::Steam, &stats).unwrap();
        assert_eq!(changed.len(), 1);
        assert_eq!(changed[0].playtime_minutes, 120);
        let again = library.update_stats(SourceId::Steam, &stats).unwrap();
        assert!(again.is_empty());
    }

    #[test]
    fn sessions_end_even_if_the_clock_was_changed() {
        let connection = db::open_in_memory();
        let library = Library::new(&connection);
        let game = library
            .add(&found("a"), &form("A"), &Pictures::default())
            .unwrap();
        let session = library.start_session(game.id, 5000).unwrap();
        library.touch_session(session, 5300).unwrap();
        library.touch_session(session, 5200).unwrap();
        let open = library.open_sessions().unwrap();
        assert_eq!(open.len(), 1);
        assert_eq!(open[0].last_seen_at, 5300);
        library.end_session(session, 100).unwrap();
        assert!(library.open_sessions().unwrap().is_empty());
        assert_eq!(library.game(game.id).unwrap().playtime_minutes, 0);
        library.remove(game.id).unwrap();
    }

    #[test]
    fn a_size_belongs_to_its_folder() {
        let connection = db::open_in_memory();
        let library = Library::new(&connection);
        let game = library
            .add(&found("a"), &form("A"), &Pictures::default())
            .unwrap();
        let size = Size {
            bytes: 5_000_000_000,
            partial: true,
        };
        let folder = library.set_size_folder(game.id, Path::new("f")).unwrap();
        // Measured before the folder was confirmed.
        assert!(library.set_size(&game, size, 9).unwrap().is_none());
        let known = library.set_size(&folder, size, 9).unwrap().unwrap();
        assert_eq!(known.size_bytes, Some(5_000_000_000));
        assert!(known.size_partial);
        let moved = library.relocate(game.id, &found("b")).unwrap();
        assert_eq!((moved.size_bytes, moved.size_folder), (None, None));

        let mut steam = FoundGame {
            source: SourceId::Steam,
            source_id: "10".into(),
            install_dir: Some("x".into()),
            ..found("x")
        };
        let game = library.import(&steam, &Pictures::default()).unwrap();
        library.set_size(&game, size, 9).unwrap();
        let same = library.import(&steam, &Pictures::default()).unwrap();
        assert_eq!(same.size_bytes, Some(5_000_000_000));
        steam.install_dir = Some("y".into());
        let other = library.import(&steam, &Pictures::default()).unwrap();
        assert_eq!((other.size_bytes, other.size_measured_at), (None, None));
    }

    #[test]
    fn a_new_name_allows_another_search_for_pictures() {
        let connection = db::open_in_memory();
        let library = Library::new(&connection);
        let none = Pictures::default();
        let game = library.add(&found("a"), &form("A"), &none).unwrap();
        library.finish_artwork_search(&game).unwrap();
        assert!(library.game(game.id).unwrap().artwork_searched);
        let same = library.update(game.id, &form("A"), &none, &none).unwrap();
        assert!(same.artwork_searched);
        let other = library.update(game.id, &form("B"), &none, &none).unwrap();
        assert!(!other.artwork_searched);

        // A search that began under the old name.
        library.finish_artwork_search(&game).unwrap();
        assert!(!library.game(game.id).unwrap().artwork_searched);
        let fill = |game: &Game| {
            library
                .fill_picture(game, PictureKind::Logo, "l.png")
                .unwrap()
        };
        assert!(fill(&game).is_none());
        let filled = fill(&other).unwrap();
        assert_eq!(filled.source_pictures.logo.as_deref(), Some("l.png"));
        assert!(fill(&other).is_none());
    }

    #[test]
    fn a_removed_picture_is_not_searched_again() {
        let connection = db::open_in_memory();
        let library = Library::new(&connection);
        let none = Pictures::default();
        let game = library.add(&found("a"), &form("A"), &none).unwrap();
        let mut form = form("A");
        form.pictures
            .insert(PictureKind::Logo, PictureChange::Remove);
        let saved = library.update(game.id, &form, &none, &none).unwrap();
        assert!(saved.artwork_searched);
        assert!(
            library
                .fill_picture(&saved, PictureKind::Logo, "l.png")
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn games_of_an_unknown_source_are_kept_but_hidden() {
        let connection = db::open_in_memory();
        connection
            .execute(
                "INSERT INTO games (source, source_id, name, added_at) VALUES ('future', 'x', 'X', 0)",
                [],
            )
            .unwrap();
        assert!(Library::new(&connection).games().unwrap().is_empty());
        let count: i64 = connection
            .query_row("SELECT count(*) FROM games", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 1);
    }
}
