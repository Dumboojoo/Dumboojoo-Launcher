//! Goals: the ones of the launcher ("milestones") and the user's own ones for a
//! game. Achievements from Steam are something else, see `sources`.

use std::collections::HashMap;

use chrono::TimeZone;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::{Game, Library};
use crate::{
    errors::{AppError, AppResult, Cause, ErrorCode},
    history::History,
};

const MAX_TARGET: u32 = 6_000_000;
const MAX_NAME: usize = 80;
const MAX_DESCRIPTION: usize = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Condition {
    /// Ticked off by the user.
    Manual,
    /// Minutes played in total.
    Playtime,
    /// Minutes in one go.
    Session,
    /// Different days on which the game was played.
    Days,
}

impl Condition {
    fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Playtime => "playtime",
            Self::Session => "session",
            Self::Days => "days",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        [Self::Manual, Self::Playtime, Self::Session, Self::Days]
            .into_iter()
            .find(|condition| condition.as_str() == text)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct GoalForm {
    pub name: String,
    pub description: String,
    pub icon: String,
    pub condition: Condition,
    pub target: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Goal {
    pub id: i64,
    pub game_id: i64,
    pub name: String,
    pub description: String,
    pub icon: String,
    pub condition: Condition,
    pub target: u32,
    /// In the same unit as `target`.
    pub current: u32,
    pub unlocked_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Milestone {
    pub id: &'static str,
    pub target: u32,
    pub current: u32,
    pub unlocked_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GoalBook {
    pub milestones: Vec<Milestone>,
    pub goals: Vec<Goal>,
    /// What was reached since the last look, to celebrate it once.
    pub news: News,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct News {
    pub milestones: Vec<&'static str>,
    pub goals: Vec<i64>,
}

/// All goals of the launcher. The ids are stored and have texts in the language
/// files, so they never change.
fn milestones<Z: TimeZone>(
    games: &[Game],
    history: &History<Z>,
    own_goals: usize,
) -> [Milestone; 14] {
    let count = |number: usize| u32::try_from(number).unwrap_or(u32::MAX);
    let flag = u32::from;
    let hours = |minutes: u32| minutes / 60;
    let best = games.iter().map(|game| game.playtime_minutes).max();
    let best = hours(best.unwrap_or(0));
    let total = games
        .iter()
        .fold(0_u32, |sum, game| sum.saturating_add(game.playtime_minutes));
    let played = games.iter().filter(|game| game.playtime_minutes > 0);
    let played = count(played.count());
    let one = |id, target, current| Milestone {
        id,
        target,
        current,
        unlocked_at: None,
    };
    [
        one("first_session", 1, count(history.sessions())),
        one("library_10", 10, count(games.len())),
        one("library_50", 50, count(games.len())),
        one("played_10", 10, played),
        one("game_10h", 10, best),
        one("game_50h", 50, best),
        one("game_100h", 100, best),
        one("total_100h", 100, hours(total)),
        one("total_500h", 500, hours(total)),
        one("day_5_games", 5, count(history.most_games_in_a_day())),
        one("streak_7", 7, count(history.longest_streak())),
        one("night", 1, flag(history.played_at_night())),
        one("comeback", 1, flag(history.came_back())),
        one("own_goal", 1, count(own_goals)),
    ]
}

impl Library<'_> {
    /// Works out the progress of every goal and stores what was reached. Something
    /// that was reached once stays, even if a game is removed later.
    pub fn goal_book<Z: TimeZone>(&self, history: &History<Z>, now: i64) -> AppResult<GoalBook> {
        let transaction = self.connection.unchecked_transaction()?;
        let games = self.games()?;
        let mut news = News::default();

        let mut goals = self.goals()?;
        let playtimes: HashMap<i64, u32> = games
            .iter()
            .map(|game| (game.id, game.playtime_minutes))
            .collect();
        // Games of a source this version does not know are hidden, and so are their goals.
        goals.retain(|goal| playtimes.contains_key(&goal.game_id));
        for goal in &mut goals {
            let minutes = |seconds: i64| u32::try_from(seconds / 60).unwrap_or(0);
            goal.current = match goal.condition {
                Condition::Manual => 0,
                Condition::Playtime => playtimes.get(&goal.game_id).copied().unwrap_or(0),
                Condition::Session => minutes(history.longest_session(goal.game_id)),
                Condition::Days => u32::try_from(history.days_with(goal.game_id)).unwrap_or(0),
            };
            let reached = goal.condition != Condition::Manual && goal.current >= goal.target;
            if goal.unlocked_at.is_none() && reached {
                self.connection.execute(
                    "UPDATE goals SET unlocked_at = ?2 WHERE id = ?1",
                    [goal.id, now],
                )?;
                goal.unlocked_at = Some(now);
                news.goals.push(goal.id);
            }
        }

        let known: HashMap<String, i64> = self
            .connection
            .prepare("SELECT id, unlocked_at FROM milestones")?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<_, _>>()?;
        let own = goals.iter().filter(|goal| goal.unlocked_at.is_some());
        let mut milestones = milestones(&games, history, own.count());
        for milestone in &mut milestones {
            milestone.unlocked_at = known.get(milestone.id).copied();
            if milestone.unlocked_at.is_none() && milestone.current >= milestone.target {
                self.connection.execute(
                    "INSERT INTO milestones (id, unlocked_at) VALUES (?1, ?2)",
                    params![milestone.id, now],
                )?;
                milestone.unlocked_at = Some(now);
                news.milestones.push(milestone.id);
            }
        }
        transaction.commit()?;
        Ok(GoalBook {
            milestones: milestones.into(),
            goals,
            news,
        })
    }

    pub fn goals(&self) -> AppResult<Vec<Goal>> {
        let mut statement = self.connection.prepare(
            "SELECT id, game_id, name, description, icon, condition, target, unlocked_at
             FROM goals ORDER BY id",
        )?;
        let goals = statement
            .query_map([], |row| {
                let condition = Condition::parse(&row.get::<_, String>(5)?);
                Ok(condition.map(|condition| -> rusqlite::Result<Goal> {
                    Ok(Goal {
                        id: row.get(0)?,
                        game_id: row.get(1)?,
                        name: row.get(2)?,
                        description: row.get(3)?,
                        icon: row.get(4)?,
                        condition,
                        target: row.get(6)?,
                        current: 0,
                        unlocked_at: row.get(7)?,
                    })
                }))
            })?
            // A condition from a newer version is skipped, not deleted.
            .filter_map(|goal| match goal {
                Ok(goal) => goal,
                Err(error) => Some(Err(error)),
            })
            .collect::<Result<_, _>>()?;
        Ok(goals)
    }

    pub fn add_goal(&self, game: i64, form: &GoalForm, now: i64) -> AppResult<()> {
        let form = check(form)?;
        // Fails with a clear message if the game is gone.
        self.game(game)?;
        self.connection.execute(
            "INSERT INTO goals (game_id, name, description, icon, condition, target, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                game,
                form.name,
                form.description,
                form.icon,
                form.condition.as_str(),
                form.target,
                now
            ],
        )?;
        Ok(())
    }

    /// With another condition the goal starts again.
    pub fn update_goal(&self, id: i64, form: &GoalForm) -> AppResult<()> {
        let form = check(form)?;
        self.connection.execute(
            "UPDATE goals SET name = ?2, description = ?3, icon = ?4,
               unlocked_at = iif(condition = ?5 AND target = ?6, unlocked_at, NULL),
               condition = ?5, target = ?6
             WHERE id = ?1",
            params![
                id,
                form.name,
                form.description,
                form.icon,
                form.condition.as_str(),
                form.target
            ],
        )?;
        Ok(())
    }

    pub fn delete_goal(&self, id: i64) -> AppResult<()> {
        self.connection
            .execute("DELETE FROM goals WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Only goals without a condition can be ticked off.
    pub fn set_goal_done(&self, id: i64, done: bool, now: i64) -> AppResult<()> {
        self.connection
            .query_row(
                "UPDATE goals SET unlocked_at = ?2 WHERE id = ?1 AND condition = 'manual'
                 RETURNING id",
                params![id, done.then_some(now)],
                |row| row.get::<_, i64>(0),
            )
            .optional()?;
        Ok(())
    }
}

fn check(form: &GoalForm) -> AppResult<GoalForm> {
    let short = |text: &str, length: usize| text.trim().chars().take(length).collect::<String>();
    let name = short(&form.name, MAX_NAME);
    if name.is_empty() {
        return Err(AppError::new(
            ErrorCode::GoalNameEmpty,
            Cause::SelfExplanatory,
        ));
    }
    let manual = form.condition == Condition::Manual;
    let valid_icon = (1..=20).contains(&form.icon.len())
        && form.icon.bytes().all(|letter| letter.is_ascii_lowercase());
    if !valid_icon || !(manual || (1..=MAX_TARGET).contains(&form.target)) {
        return Err(AppError::new(
            ErrorCode::SettingInvalid,
            Cause::SelfExplanatory,
        ));
    }
    Ok(GoalForm {
        name,
        description: short(&form.description, MAX_DESCRIPTION),
        icon: form.icon.clone(),
        condition: form.condition,
        target: if manual { 0 } else { form.target },
    })
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;
    use crate::{db, library::test_game};

    fn form(condition: Condition, target: u32) -> GoalForm {
        GoalForm {
            name: " Finish it ".into(),
            description: String::new(),
            icon: "flag".into(),
            condition,
            target,
        }
    }

    fn book(library: &Library, now: i64) -> GoalBook {
        let history = History::new(library.sessions().unwrap(), Utc);
        library.goal_book(&history, now).unwrap()
    }

    fn play(library: &Library, game: i64, from: i64, seconds: i64) {
        let session = library.start_session(game, from).unwrap();
        library.end_session(session, from + seconds).unwrap();
    }

    #[test]
    fn goals_are_reached_once_and_stay() {
        let connection = db::open_in_memory();
        let library = Library::new(&connection);
        let game = test_game(&library, "a");
        library
            .add_goal(game, &form(Condition::Playtime, 90), 1)
            .unwrap();
        library
            .add_goal(game, &form(Condition::Session, 60), 1)
            .unwrap();
        library
            .add_goal(game, &form(Condition::Days, 2), 1)
            .unwrap();
        play(&library, game, 1000, 3600);
        let first = book(&library, 50);
        assert_eq!(first.goals[0].name, "Finish it");
        assert_eq!(first.goals[0].current, 60);
        assert_eq!(first.goals[1].unlocked_at, Some(50));
        assert_eq!(first.news.goals, [first.goals[1].id]);
        assert_eq!(first.news.milestones, ["first_session", "own_goal"]);

        play(&library, game, 200_000, 1800);
        let second = book(&library, 60);
        assert_eq!(second.news.goals, [first.goals[0].id, first.goals[2].id]);
        assert_eq!(second.goals[1].unlocked_at, Some(50));
        assert_eq!(book(&library, 70).news, News::default());

        library.remove(game).unwrap();
        let after = book(&library, 80);
        assert!(after.goals.is_empty());
        assert_eq!(after.milestones[0].unlocked_at, Some(50));
        assert_eq!(after.milestones[0].current, 0);
    }

    #[test]
    fn only_manual_goals_can_be_ticked() {
        let connection = db::open_in_memory();
        let library = Library::new(&connection);
        let game = test_game(&library, "a");
        library
            .add_goal(game, &form(Condition::Manual, 7), 1)
            .unwrap();
        library
            .add_goal(game, &form(Condition::Playtime, 90), 1)
            .unwrap();
        let goals = book(&library, 5).goals;
        assert_eq!(goals[0].target, 0);
        for goal in &goals {
            library.set_goal_done(goal.id, true, 6).unwrap();
        }
        let goals = book(&library, 7).goals;
        assert_eq!(goals[0].unlocked_at, Some(6));
        assert_eq!(goals[1].unlocked_at, None);
        library.set_goal_done(goals[0].id, false, 8).unwrap();
        assert_eq!(book(&library, 9).goals[0].unlocked_at, None);
    }

    #[test]
    fn another_condition_starts_again_but_another_name_does_not() {
        let connection = db::open_in_memory();
        let library = Library::new(&connection);
        let game = test_game(&library, "a");
        play(&library, game, 1000, 3600);
        library
            .add_goal(game, &form(Condition::Playtime, 30), 1)
            .unwrap();
        let id = book(&library, 5).goals[0].id;
        let renamed = GoalForm {
            name: "Other".into(),
            ..form(Condition::Playtime, 30)
        };
        library.update_goal(id, &renamed).unwrap();
        assert_eq!(book(&library, 6).goals[0].unlocked_at, Some(5));
        library
            .update_goal(id, &form(Condition::Playtime, 300))
            .unwrap();
        assert_eq!(book(&library, 7).goals[0].unlocked_at, None);
        library.delete_goal(id).unwrap();
        assert!(book(&library, 8).goals.is_empty());
    }

    #[test]
    fn refuses_what_makes_no_sense() {
        let connection = db::open_in_memory();
        let library = Library::new(&connection);
        let game = test_game(&library, "a");
        let code = |form: GoalForm| library.add_goal(game, &form, 1).unwrap_err().code;
        let empty = GoalForm {
            name: "  ".into(),
            ..form(Condition::Manual, 0)
        };
        assert_eq!(code(empty), ErrorCode::GoalNameEmpty);
        assert_eq!(code(form(Condition::Days, 0)), ErrorCode::SettingInvalid);
        let icon = GoalForm {
            icon: "../x".into(),
            ..form(Condition::Manual, 0)
        };
        assert_eq!(code(icon), ErrorCode::SettingInvalid);
        let gone = library.add_goal(99, &form(Condition::Manual, 0), 1);
        assert_eq!(gone.unwrap_err().code, ErrorCode::GameNotFound);
    }
}
