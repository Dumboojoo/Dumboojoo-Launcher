use rusqlite::params;
use serde::Serialize;

use super::Library;
use crate::errors::{AppError, AppResult, Cause, ErrorCode};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Collection {
    pub id: i64,
    pub name: String,
}

impl Library<'_> {
    pub fn collections(&self) -> AppResult<Vec<Collection>> {
        let mut statement = self
            .connection
            .prepare("SELECT id, name FROM collections ORDER BY name")?;
        let rows = statement.query_map([], |row| {
            Ok(Collection {
                id: row.get(0)?,
                name: row.get(1)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn create_collection(&self, name: &str) -> AppResult<Collection> {
        let name = valid_name(name)?;
        self.connection
            .execute("INSERT INTO collections (name) VALUES (?1)", [&name])
            .map_err(|error| name_error(error, &name))?;
        Ok(Collection {
            id: self.connection.last_insert_rowid(),
            name,
        })
    }

    pub fn rename_collection(&self, id: i64, name: &str) -> AppResult<Collection> {
        let name = valid_name(name)?;
        self.connection
            .execute(
                "UPDATE collections SET name = ?2 WHERE id = ?1",
                params![id, name],
            )
            .map_err(|error| name_error(error, &name))?;
        Ok(Collection { id, name })
    }

    /// The games in it stay in the library.
    pub fn delete_collection(&self, id: i64) -> AppResult<()> {
        self.connection
            .execute("DELETE FROM collections WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn set_game_collections(&self, game: i64, collections: &[i64]) -> AppResult<()> {
        let transaction = self.connection.unchecked_transaction()?;
        transaction.execute("DELETE FROM collection_games WHERE game_id = ?1", [game])?;
        for collection in collections {
            transaction.execute(
                "INSERT OR IGNORE INTO collection_games (collection_id, game_id) VALUES (?1, ?2)",
                [*collection, game],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }
}

fn valid_name(name: &str) -> AppResult<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::new(
            ErrorCode::CollectionNameEmpty,
            Cause::SelfExplanatory,
        ));
    }
    Ok(name.to_owned())
}

fn name_error(error: rusqlite::Error, name: &str) -> AppError {
    if error.sqlite_error_code() == Some(rusqlite::ffi::ErrorCode::ConstraintViolation) {
        return AppError::new(ErrorCode::CollectionDuplicate, Cause::SelfExplanatory)
            .with("collection", name);
    }
    error.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    #[test]
    fn collections_hold_games_without_owning_them() {
        let connection = db::open_in_memory();
        connection
            .execute(
                "INSERT INTO games (id, source, source_id, name, added_at) VALUES (1, 'manual', 'a', 'A', 0)",
                [],
            )
            .unwrap();
        let library = Library::new(&connection);
        let cosy = library.create_collection(" Cosy ").unwrap();
        assert_eq!(cosy.name, "Cosy");
        library.set_game_collections(1, &[cosy.id]).unwrap();
        assert_eq!(library.game(1).unwrap().collections, [cosy.id]);
        assert_eq!(library.games().unwrap()[0].collections, [cosy.id]);

        library.delete_collection(cosy.id).unwrap();
        assert!(library.game(1).unwrap().collections.is_empty());
    }

    #[test]
    fn names_are_unique_whatever_their_case() {
        let connection = db::open_in_memory();
        let library = Library::new(&connection);
        library.create_collection("Cosy").unwrap();
        let error = library.create_collection("COSY").unwrap_err();
        assert_eq!(error.code, ErrorCode::CollectionDuplicate);
        assert_eq!(
            library.create_collection("  ").unwrap_err().code,
            ErrorCode::CollectionNameEmpty
        );
    }
}
