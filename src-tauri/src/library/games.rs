use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use rusqlite::{OptionalExtension, Row, named_params, params};

use super::{Game, GameForm, Library, now};
use crate::{
    errors::{AppError, AppResult, Cause, ErrorCode},
    sources::{FoundGame, SourceId},
};

const COLUMNS: &str = "id, source, source_id, name, custom_name, exec_path, install_dir, launch_args, \
     working_dir, run_as_admin, favorite, missing, cover_image, hero_image, added_at, \
     last_played_at, source_cover, source_hero, source_playtime_minutes, \
     source_last_played_at";

/// File names of the images a game should have after saving.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GameChanges {
    pub cover_image: Option<String>,
    pub hero_image: Option<String>,
}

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

    pub fn add(
        &self,
        found: &FoundGame,
        form: &GameForm,
        changes: &GameChanges,
    ) -> AppResult<Game> {
        self.ensure_new(found, None)?;
        self.connection.execute(
            "INSERT INTO games (source, source_id, name, custom_name, exec_path, install_dir,
                                launch_args, working_dir, run_as_admin, cover_image, hero_image,
                                added_at)
             VALUES (:source, :source_id, :name, :custom_name, :exec_path, :install_dir,
                     :launch_args, :working_dir, :run_as_admin, :cover, :hero, :added_at)",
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
                ":cover": changes.cover_image,
                ":hero": changes.hero_image,
                ":added_at": now(),
            },
        )?;
        self.game(self.connection.last_insert_rowid())
    }

    pub fn update(&self, id: i64, form: &GameForm, changes: &GameChanges) -> AppResult<Game> {
        let game = self.game(id)?;
        self.connection.execute(
            "UPDATE games SET custom_name = ?2, launch_args = ?3, working_dir = ?4,
                              run_as_admin = ?5, cover_image = ?6, hero_image = ?7
             WHERE id = ?1",
            params![
                id,
                custom_name(&form.name, &game.source_name)?,
                form.launch_args.trim(),
                working_dir(form),
                form.run_as_admin,
                changes.cover_image,
                changes.hero_image,
            ],
        )?;
        self.game(id)
    }

    /// Adds a game from another launcher or brings a known one up to date.
    /// The user's own name, pictures, favourites and collections stay as they are.
    pub fn import(&self, found: &FoundGame, pictures: &GameChanges) -> AppResult<Game> {
        self.connection.execute(
            "INSERT INTO games (source, source_id, name, exec_path, install_dir, source_cover,
                                source_hero, source_playtime_minutes, source_last_played_at,
                                added_at)
             VALUES (:source, :source_id, :name, :exec_path, :install_dir, :cover, :hero,
                     :playtime, :last_played, :added_at)
             ON CONFLICT (source, source_id) DO UPDATE SET
               name = iif(:name_is_guess, name, excluded.name),
               exec_path = excluded.exec_path,
               install_dir = excluded.install_dir,
               source_cover = excluded.source_cover,
               source_hero = excluded.source_hero,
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
                ":cover": pictures.cover_image,
                ":hero": pictures.hero_image,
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
                              working_dir = ?5, missing = 0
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
        cover_image: row.get("cover_image")?,
        hero_image: row.get("hero_image")?,
        source_cover: row.get("source_cover")?,
        source_hero: row.get("source_hero")?,
        source_playtime_minutes: row.get("source_playtime_minutes")?,
        added_at: row.get("added_at")?,
        // Started from here or directly in the other launcher, whatever was later.
        last_played_at: row
            .get::<_, Option<i64>>("last_played_at")?
            .max(row.get("source_last_played_at")?),
        collections: Vec::new(),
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
    use crate::{db, library::ImageChange, sources::Stats};

    fn found(key: &str) -> FoundGame {
        FoundGame {
            source: SourceId::Manual,
            source_id: key.into(),
            name: "Tiny Farm".into(),
            name_is_guess: false,
            exec_path: Some(PathBuf::from(key)),
            install_dir: None,
            stats: None,
            cover: None,
            hero: None,
        }
    }

    fn form(name: &str) -> GameForm {
        GameForm {
            name: name.into(),
            launch_args: " --windowed ".into(),
            working_dir: None,
            run_as_admin: false,
            cover: ImageChange::Keep,
            hero: ImageChange::Keep,
        }
    }

    #[test]
    fn adds_a_game_once() {
        let connection = db::open_in_memory();
        let library = Library::new(&connection);
        let game = library
            .add(&found("a"), &form("My Farm"), &GameChanges::default())
            .unwrap();
        assert_eq!(game.name, "My Farm");
        assert_eq!(game.source_name, "Tiny Farm");
        assert_eq!(game.launch_args, "--windowed");

        let error = library
            .add(&found("a"), &form("Again"), &GameChanges::default())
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
        let images = GameChanges {
            cover_image: Some("cover.png".into()),
            hero_image: None,
        };
        let game = library.add(&found("a"), &form("My Farm"), &images).unwrap();
        library.set_favorite(game.id, true).unwrap();
        library.set_missing(game.id, true).unwrap();

        let moved = library.relocate(game.id, &found("b")).unwrap();
        assert_eq!(moved.exec_path, Some(PathBuf::from("b")));
        assert_eq!(moved.name, "My Farm");
        assert_eq!(moved.cover_image.as_deref(), Some("cover.png"));
        assert!(moved.favorite && !moved.missing);
    }

    #[test]
    fn an_old_file_check_does_not_touch_a_relocated_game() {
        let connection = db::open_in_memory();
        let library = Library::new(&connection);
        let before = library
            .add(&found("a"), &form("A"), &GameChanges::default())
            .unwrap();
        library.relocate(before.id, &found("b")).unwrap();
        library.set_missing_at(&before, true).unwrap();
        assert!(!library.game(before.id).unwrap().missing);
    }

    #[test]
    fn relocating_onto_another_game_is_refused() {
        let connection = db::open_in_memory();
        let library = Library::new(&connection);
        let none = GameChanges::default();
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
        let pictures = |name: &str| GameChanges {
            cover_image: Some(name.into()),
            hero_image: None,
        };
        let game = library.import(&steam, &pictures("steam.jpg")).unwrap();
        assert_eq!(game.source_playtime_minutes, Some(90));
        assert_eq!(game.last_played_at, Some(500));

        library
            .update(game.id, &form("Mine"), &pictures("own.jpg"))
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
        assert_eq!(again.cover_image.as_deref(), Some("own.jpg"));
        assert_eq!(again.source_cover.as_deref(), Some("new.jpg"));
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
