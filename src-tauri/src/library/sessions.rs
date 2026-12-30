//! When games were running.

use rusqlite::params;

use super::Library;
use crate::{errors::AppResult, history::Session, platform};

/// A session without an end, because the game runs or the launcher was closed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenSession {
    pub id: i64,
    pub game: i64,
    pub started_at: i64,
    pub last_seen_at: i64,
    /// `platform::awake_seconds` at that moment.
    pub last_seen_awake: Option<i64>,
    pub processes: String,
}

impl Library<'_> {
    pub fn start_session(&self, game: i64, at: i64) -> AppResult<i64> {
        self.connection.execute(
            "INSERT INTO sessions (game_id, started_at, last_seen_at, last_seen_awake)
             VALUES (?1, ?2, ?2, ?3)",
            params![game, at, platform::awake_seconds()],
        )?;
        Ok(self.connection.last_insert_rowid())
    }

    /// Notes that the game was still running, in case the launcher crashes.
    pub fn touch_session(&self, session: i64, at: i64) -> AppResult<()> {
        self.connection.execute(
            "UPDATE sessions SET last_seen_at = max(last_seen_at, ?2), last_seen_awake = ?3
             WHERE id = ?1",
            params![session, at, platform::awake_seconds()],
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

    /// All sessions. One that still runs counts up to now, or nearly.
    pub fn sessions(&self) -> AppResult<Vec<Session>> {
        let mut statement = self.connection.prepare(
            "SELECT game_id, started_at, coalesce(ended_at, last_seen_at) FROM sessions",
        )?;
        let sessions = statement
            .query_map([], |row| {
                Ok(Session {
                    game: row.get(0)?,
                    start: row.get(1)?,
                    end: row.get(2)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(sessions)
    }

    pub fn open_sessions(&self) -> AppResult<Vec<OpenSession>> {
        let mut statement = self.connection.prepare(
            "SELECT id, game_id, started_at, last_seen_at, last_seen_awake, processes FROM sessions
             WHERE ended_at IS NULL ORDER BY id",
        )?;
        let sessions = statement
            .query_map([], |row| {
                Ok(OpenSession {
                    id: row.get(0)?,
                    game: row.get(1)?,
                    started_at: row.get(2)?,
                    last_seen_at: row.get(3)?,
                    last_seen_awake: row.get(4)?,
                    processes: row.get(5)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(sessions)
    }
}
