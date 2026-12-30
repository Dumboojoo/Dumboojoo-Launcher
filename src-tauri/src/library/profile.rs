//! The user's profile. It only exists on this computer.

use rusqlite::params;
use serde::{Deserialize, Serialize};

use super::{Library, PictureChange};
use crate::errors::AppResult;

const MAX_NAME: usize = 40;
const MAX_BIO: usize = 400;
/// Room for this many games and goals.
const PLACES: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Profile {
    pub name: String,
    pub bio: String,
    pub avatar: Option<String>,
    pub banner: Option<String>,
    /// Favourite games, in the user's order.
    pub games: Vec<i64>,
    pub showcase: Vec<Shown>,
}

/// A goal in the showcase.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum Shown {
    Milestone(String),
    Goal(i64),
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProfileForm {
    pub name: String,
    pub bio: String,
    /// `None` leaves the picture as it is.
    pub avatar: Option<PictureChange>,
    pub banner: Option<PictureChange>,
    pub games: Vec<i64>,
    pub showcase: Vec<Shown>,
}

impl Library<'_> {
    pub fn profile(&self) -> AppResult<Profile> {
        let mut profile = self.connection.query_row(
            "SELECT name, bio, avatar, banner FROM profile WHERE id = 1",
            [],
            |row| {
                Ok(Profile {
                    name: row.get(0)?,
                    bio: row.get(1)?,
                    avatar: row.get(2)?,
                    banner: row.get(3)?,
                    games: Vec::new(),
                    showcase: Vec::new(),
                })
            },
        )?;
        profile.games = self
            .connection
            .prepare("SELECT game_id FROM profile_games ORDER BY position")?
            .query_map([], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        profile.showcase = self
            .connection
            // A goal that was changed or unticked has to be reached again.
            .prepare(
                "SELECT milestone, goal_id FROM showcase
                 WHERE goal_id IS NULL
                    OR goal_id IN (SELECT id FROM goals WHERE unlocked_at IS NOT NULL)
                 ORDER BY position",
            )?
            .query_map([], |row| {
                Ok(match row.get::<_, Option<String>>(0)? {
                    Some(milestone) => Shown::Milestone(milestone),
                    None => Shown::Goal(row.get(1)?),
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(profile)
    }

    /// Games and goals that are gone or not reached yet are left out.
    pub fn save_profile(
        &self,
        form: &ProfileForm,
        avatar: Option<&str>,
        banner: Option<&str>,
    ) -> AppResult<Profile> {
        let short =
            |text: &str, length: usize| text.trim().chars().take(length).collect::<String>();
        let transaction = self.connection.unchecked_transaction()?;
        self.connection.execute(
            "UPDATE profile SET name = ?1, bio = ?2, avatar = ?3, banner = ?4 WHERE id = 1",
            params![
                short(&form.name, MAX_NAME),
                short(&form.bio, MAX_BIO),
                avatar,
                banner
            ],
        )?;
        self.connection.execute("DELETE FROM profile_games", [])?;
        for (position, game) in (0_i64..).zip(form.games.iter().take(PLACES)) {
            self.connection.execute(
                "INSERT OR IGNORE INTO profile_games (position, game_id)
                 SELECT ?1, id FROM games WHERE id = ?2",
                [position, *game],
            )?;
        }
        self.connection.execute("DELETE FROM showcase", [])?;
        for (position, shown) in (0_i64..).zip(form.showcase.iter().take(PLACES)) {
            match shown {
                Shown::Milestone(id) => self.connection.execute(
                    "INSERT OR IGNORE INTO showcase (position, milestone)
                     SELECT ?1, id FROM milestones WHERE id = ?2",
                    params![position, id],
                )?,
                Shown::Goal(id) => self.connection.execute(
                    "INSERT OR IGNORE INTO showcase (position, goal_id)
                     SELECT ?1, id FROM goals WHERE id = ?2 AND unlocked_at IS NOT NULL",
                    [position, *id],
                )?,
            };
        }
        transaction.commit()?;
        self.profile()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{db, library::test_game};

    #[test]
    fn a_goal_that_was_unticked_leaves_the_showcase() {
        let connection = db::open_in_memory();
        let library = Library::new(&connection);
        let game = test_game(&library, "a");
        connection
            .execute(
                "INSERT INTO goals (id, game_id, name, icon, condition, target, created_at, unlocked_at)
                 VALUES (1, ?1, 'A', 'star', 'manual', 0, 1, 2)",
                [game],
            )
            .unwrap();
        connection
            .execute("INSERT INTO showcase (position, goal_id) VALUES (0, 1)", [])
            .unwrap();
        assert_eq!(library.profile().unwrap().showcase, [Shown::Goal(1)]);
        library.set_goal_done(1, false, 3).unwrap();
        assert!(library.profile().unwrap().showcase.is_empty());
    }

    #[test]
    fn keeps_only_what_exists() {
        let connection = db::open_in_memory();
        let library = Library::new(&connection);
        assert_eq!(library.profile().unwrap().name, "");
        let (first, second) = (test_game(&library, "a"), test_game(&library, "b"));
        connection
            .execute_batch("INSERT INTO milestones VALUES ('night', 5)")
            .unwrap();
        let form = ProfileForm {
            name: format!("  {}", "ä".repeat(60)),
            bio: "Hello".into(),
            avatar: None,
            banner: None,
            games: vec![second, 99, first, second],
            showcase: vec![
                Shown::Milestone("streak_7".into()),
                Shown::Milestone("night".into()),
                Shown::Goal(4),
            ],
        };
        let saved = library.save_profile(&form, Some("a.png"), None).unwrap();
        assert_eq!(saved.name.chars().count(), 40);
        assert_eq!(saved.avatar.as_deref(), Some("a.png"));
        assert_eq!(saved.games, [second, first]);
        assert_eq!(saved.showcase, [Shown::Milestone("night".into())]);
        library.remove(second).unwrap();
        assert_eq!(library.profile().unwrap().games, [first]);
    }

    #[test]
    fn the_interface_can_read_and_write_the_showcase() {
        let json =
            serde_json::json!([{"kind": "milestone", "id": "night"}, {"kind": "goal", "id": 3}]);
        let shown: Vec<Shown> = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(shown[1], Shown::Goal(3));
        assert_eq!(serde_json::to_value(shown).unwrap(), json);
    }
}
