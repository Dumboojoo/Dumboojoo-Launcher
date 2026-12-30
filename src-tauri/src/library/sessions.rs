//! When games were running.

use rusqlite::params;

use super::Library;
use crate::errors::AppResult;

/// A session without an end, because the game runs or the launcher was closed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenSession {
    pub id: i64,
    pub game: i64,
    pub started_at: i64,
    pub last_seen_at: i64,
    pub processes: String,
}

impl Library<'_> {
    pub fn start_session(&self, game: i64, at: i64) -> AppResult<i64> {
        self.connection.execute(
            "INSERT INTO sessions (game_id, started_at, last_seen_at) VALUES (?1, ?2, ?2)",
            [game, at],
        )?;
        Ok(self.connection.last_insert_rowid())
    }

    /// Notes that the game was still running, in case the launcher crashes.
    pub fn touch_session(&self, session: i64, at: i64) -> AppResult<()> {
        self.connection.execute(
            "UPDATE sessions SET last_seen_at = max(last_seen_at, ?2) WHERE id = ?1",
            [session, at],
        )?;
        Ok(())
    }

    pub fn set_session_processes(&self, session: i64, processes: &str) -> AppResult<()> {
        self.connection.execute(
            "UPDATE sessions SET processes = ?2 WHERE id = ?1",
            params![session, processes],
        )?;
        Ok(())
    }

    /// The end is never before the start, even if the clock was changed.
    pub fn end_session(&self, session: i64, at: i64) -> AppResult<()> {
        self.connection.execute(
            "UPDATE sessions SET ended_at = max(started_at, ?2), last_seen_at = max(started_at, ?2)
             WHERE id = ?1 AND ended_at IS NULL",
            [session, at],
        )?;
        self.connection.execute(
            "UPDATE games SET last_played_at =
               max(coalesce(last_played_at, 0), (SELECT ended_at FROM sessions WHERE id = ?1))
             WHERE id = (SELECT game_id FROM sessions WHERE id = ?1 AND ended_at IS NOT NULL)",
            params![session],
        )?;
        Ok(())
    }

    pub fn open_sessions(&self) -> AppResult<Vec<OpenSession>> {
        let mut statement = self.connection.prepare(
            "SELECT id, game_id, started_at, last_seen_at, processes FROM sessions
             WHERE ended_at IS NULL ORDER BY id",
        )?;
        let sessions = statement
            .query_map([], |row| {
                Ok(OpenSession {
                    id: row.get(0)?,
                    game: row.get(1)?,
                    started_at: row.get(2)?,
                    last_seen_at: row.get(3)?,
                    processes: row.get(4)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(sessions)
    }
}
