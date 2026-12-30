//! What was played when, worked out from the sessions.
//!
//! Days, weeks and months are those of the clock on this computer. A session that
//! goes past midnight counts for both days.

use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, Datelike, Days, MappedLocalTime, Months, NaiveDate, TimeZone};
use serde::Serialize;

/// Shorter sessions still add to the playtime, but do not make it a day on which
/// something was played. Often the game just did not start properly.
const MIN_SECONDS: i64 = 60;
/// Coming back to a game after this long is something special.
const COMEBACK_SECONDS: i64 = 90 * 24 * 60 * 60;
const NIGHT_HOUR: u32 = 3;

const DAYS: u64 = 30;
const WEEKS: u64 = 12;
const MONTHS: u32 = 12;
const TOP_GAMES: usize = 5;

/// Unix times in seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Session {
    pub game: i64,
    pub start: i64,
    pub end: i64,
}

impl Session {
    fn seconds(&self) -> i64 {
        (self.end - self.start).max(0)
    }

    fn counts(&self) -> bool {
        self.seconds() >= MIN_SECONDS
    }
}

pub struct History<Z: TimeZone> {
    /// Sorted by start.
    sessions: Vec<Session>,
    zone: Z,
    /// Seconds per day and game.
    days: BTreeMap<NaiveDate, HashMap<i64, i64>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameTime {
    pub game_id: i64,
    pub seconds: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Bucket {
    /// The first day.
    pub start: NaiveDate,
    /// The most played game first.
    pub games: Vec<GameTime>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Statistics {
    /// The day of the first session, `None` if nothing was measured yet.
    pub measured_since: Option<NaiveDate>,
    pub days: Vec<Bucket>,
    pub weeks: Vec<Bucket>,
    pub months: Vec<Bucket>,
    /// Years with sessions, the newest first.
    pub years: Vec<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YearReview {
    pub year: i32,
    pub seconds: i64,
    pub days_played: usize,
    pub games_played: usize,
    /// Days in a row.
    pub longest_streak: usize,
    pub longest_session: Option<GameTime>,
    pub top_games: Vec<GameTime>,
    /// Seconds from January to December.
    pub months: Vec<i64>,
}

impl<Z: TimeZone> History<Z> {
    pub fn new(mut sessions: Vec<Session>, zone: Z) -> Self {
        sessions.sort_by_key(|session| session.start);
        let mut days: BTreeMap<NaiveDate, HashMap<i64, i64>> = BTreeMap::new();
        for session in &sessions {
            for (day, seconds) in split(session, &zone) {
                *days
                    .entry(day)
                    .or_default()
                    .entry(session.game)
                    .or_default() += seconds;
            }
        }
        Self {
            sessions,
            zone,
            days,
        }
    }

    pub fn statistics(&self, today: NaiveDate) -> Statistics {
        let monday = |day: NaiveDate| back(day, day.weekday().num_days_from_monday().into());
        let this_week = monday(today);
        let this_month = today.with_day(1).unwrap_or(today);
        let days = (0..DAYS).rev().map(|ago| {
            let day = back(today, ago);
            (day, day)
        });
        let weeks = (0..WEEKS).rev().map(|ago| {
            let start = back(this_week, ago * 7);
            (start, start.checked_add_days(Days::new(6)).unwrap_or(start))
        });
        let months = (0..MONTHS).rev().map(|ago| {
            let start = this_month
                .checked_sub_months(Months::new(ago))
                .unwrap_or(this_month);
            (start, last_of_month(start))
        });
        let buckets = |ranges: &mut dyn Iterator<Item = (NaiveDate, NaiveDate)>| {
            ranges
                .map(|(start, end)| Bucket {
                    start,
                    games: self.games_between(start, end),
                })
                .collect()
        };
        let mut years: Vec<i32> = self.days.keys().map(Datelike::year).collect();
        years.dedup();
        years.reverse();
        Statistics {
            measured_since: self.days.keys().next().copied(),
            days: buckets(&mut days.into_iter()),
            weeks: buckets(&mut weeks.into_iter()),
            months: buckets(&mut months.into_iter()),
            years,
        }
    }

    pub fn year(&self, year: i32) -> YearReview {
        let within = |day: &NaiveDate| day.year() == year;
        let mut months = vec![0; 12];
        for (day, games) in self.days.iter().filter(|(day, _)| within(day)) {
            if let Some(month) = months.get_mut(day.month0() as usize) {
                *month += games.values().sum::<i64>();
            }
        }
        let first = NaiveDate::from_ymd_opt(year, 1, 1).unwrap_or_default();
        let last = NaiveDate::from_ymd_opt(year, 12, 31).unwrap_or_default();
        let mut top_games = self.games_between(first, last);
        let games_played = top_games
            .iter()
            .filter(|game| game.seconds >= MIN_SECONDS)
            .count();
        top_games.truncate(TOP_GAMES);
        let played: Vec<NaiveDate> = self.days_played().filter(within).collect();
        YearReview {
            year,
            seconds: months.iter().sum(),
            days_played: played.len(),
            games_played,
            longest_streak: longest_streak(&played),
            longest_session: self
                .sessions
                .iter()
                .filter(|session| session.counts())
                .filter(|session| self.day_of(session.start).as_ref().is_some_and(within))
                .max_by_key(|session| session.seconds())
                .map(|session| GameTime {
                    game_id: session.game,
                    seconds: session.seconds(),
                }),
            top_games,
            months,
        }
    }

    /// Both days are included.
    fn games_between(&self, first: NaiveDate, last: NaiveDate) -> Vec<GameTime> {
        let mut sums: HashMap<i64, i64> = HashMap::new();
        if first <= last {
            for (game, seconds) in self.days.range(first..=last).flat_map(|(_, games)| games) {
                *sums.entry(*game).or_default() += seconds;
            }
        }
        let mut games: Vec<GameTime> = sums
            .into_iter()
            .map(|(game_id, seconds)| GameTime { game_id, seconds })
            .collect();
        games.sort_by_key(|game| (-game.seconds, game.game_id));
        games
    }

    fn day_of(&self, moment: i64) -> Option<NaiveDate> {
        day_of(moment, &self.zone)
    }

    /// Sorted, each day once.
    fn days_played(&self) -> impl Iterator<Item = NaiveDate> {
        self.days
            .iter()
            .filter(|(_, games)| games.values().sum::<i64>() >= MIN_SECONDS)
            .map(|(day, _)| *day)
    }

    /// How many sessions were long enough to count.
    pub fn sessions(&self) -> usize {
        self.sessions
            .iter()
            .filter(|session| session.counts())
            .count()
    }

    pub fn longest_streak(&self) -> usize {
        longest_streak(&self.days_played().collect::<Vec<_>>())
    }

    pub fn most_games_in_a_day(&self) -> usize {
        self.days
            .values()
            .map(|games| {
                games
                    .values()
                    .filter(|seconds| **seconds >= MIN_SECONDS)
                    .count()
            })
            .max()
            .unwrap_or(0)
    }

    /// Whether something was still running at three o'clock at night.
    pub fn played_at_night(&self) -> bool {
        self.sessions
            .iter()
            .filter(|session| session.counts())
            .any(|session| {
                let Some(first) = self.day_of(session.start) else {
                    return false;
                };
                [Some(first), first.succ_opt()]
                    .into_iter()
                    .flatten()
                    .filter_map(|day| moment(day, NIGHT_HOUR, &self.zone))
                    .any(|night| (session.start..session.end).contains(&night))
            })
    }

    /// Whether a game was played again after a very long break.
    pub fn came_back(&self) -> bool {
        let mut last: HashMap<i64, i64> = HashMap::new();
        self.sessions
            .iter()
            .filter(|session| session.counts())
            .any(|session| {
                last.insert(session.game, session.end)
                    .is_some_and(|end| session.start - end >= COMEBACK_SECONDS)
            })
    }

    pub fn days_with(&self, game: i64) -> usize {
        self.days
            .values()
            .filter(|games| {
                games
                    .get(&game)
                    .is_some_and(|played| *played >= MIN_SECONDS)
            })
            .count()
    }

    pub fn longest_session(&self, game: i64) -> i64 {
        self.sessions
            .iter()
            .filter(|session| session.game == game)
            .map(Session::seconds)
            .max()
            .unwrap_or(0)
    }
}

fn back(day: NaiveDate, days: u64) -> NaiveDate {
    day.checked_sub_days(Days::new(days)).unwrap_or(day)
}

fn last_of_month(first: NaiveDate) -> NaiveDate {
    first
        .checked_add_months(Months::new(1))
        .and_then(|next| next.pred_opt())
        .unwrap_or(first)
}

fn longest_streak(days: &[NaiveDate]) -> usize {
    let mut longest = 0;
    let mut current = 0;
    let mut previous: Option<NaiveDate> = None;
    for day in days {
        let continues = previous.and_then(|one| one.succ_opt()) == Some(*day);
        current = if continues { current + 1 } else { 1 };
        longest = longest.max(current);
        previous = Some(*day);
    }
    longest
}

fn day_of<Z: TimeZone>(moment: i64, zone: &Z) -> Option<NaiveDate> {
    zone.timestamp_opt(moment, 0)
        .single()
        .map(|moment| moment.date_naive())
}

/// The clock skips an hour once a year, in some places even midnight. Then it is
/// the next hour that exists.
fn moment<Z: TimeZone>(day: NaiveDate, hour: u32, zone: &Z) -> Option<i64> {
    (hour..hour + 3)
        .filter_map(|hour| day.and_hms_opt(hour, 0, 0))
        .find_map(|time| first(&zone.from_local_datetime(&time)))
}

/// Once a year an hour comes twice. The order of the two depends on the system.
fn first<Z: TimeZone>(found: &MappedLocalTime<DateTime<Z>>) -> Option<i64> {
    match found {
        MappedLocalTime::Single(one) => Some(one.timestamp()),
        MappedLocalTime::Ambiguous(one, other) => Some(one.timestamp().min(other.timestamp())),
        MappedLocalTime::None => None,
    }
}

/// A wrong clock can make a session look decades long. Broken data must not fill the memory.
const MAX_DAYS: usize = 100_000;

fn split<Z: TimeZone>(session: &Session, zone: &Z) -> Vec<(NaiveDate, i64)> {
    let mut parts = Vec::new();
    let mut at = session.start;
    while at < session.end && parts.len() < MAX_DAYS {
        let Some(day) = day_of(at, zone) else {
            break;
        };
        let midnight = day
            .succ_opt()
            .and_then(|next| moment(next, 0, zone))
            .filter(|midnight| *midnight > at)
            .unwrap_or(session.end);
        let until = midnight.min(session.end);
        parts.push((day, until - at));
        at = until;
    }
    parts
}

#[cfg(test)]
mod tests {
    use chrono::FixedOffset;

    use super::*;

    const HOUR: i64 = 3600;

    #[test]
    fn a_broken_session_does_not_fill_the_memory() {
        let session = Session {
            game: 1,
            start: 0,
            end: i64::MAX,
        };
        assert_eq!(split(&session, &chrono::Utc).len(), MAX_DAYS);
    }
    const DAY: i64 = 24 * HOUR;

    fn zone() -> FixedOffset {
        FixedOffset::east_opt(2 * 3600).unwrap()
    }

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    fn at(year: i32, month: u32, day: u32, hour: u32) -> i64 {
        moment(date(year, month, day), hour, &zone()).unwrap()
    }

    fn history(sessions: &[(i64, i64, i64)]) -> History<FixedOffset> {
        let sessions = sessions
            .iter()
            .map(|(game, start, seconds)| Session {
                game: *game,
                start: *start,
                end: start + seconds,
            })
            .collect();
        History::new(sessions, zone())
    }

    #[test]
    fn takes_the_first_of_an_hour_that_comes_twice() {
        let time = date(2026, 10, 25).and_hms_opt(0, 0, 0).unwrap();
        let [early, late] = [1, 0].map(|hours| {
            let zone = FixedOffset::east_opt(hours * 3600).unwrap();
            zone.from_local_datetime(&time).unwrap()
        });
        let expected = Some(early.timestamp());
        assert_eq!(first(&MappedLocalTime::Ambiguous(early, late)), expected);
        assert_eq!(first(&MappedLocalTime::Ambiguous(late, early)), expected);
        assert_eq!(first::<FixedOffset>(&MappedLocalTime::None), None);
    }

    fn total(bucket: &Bucket) -> i64 {
        bucket.games.iter().map(|game| game.seconds).sum()
    }

    #[test]
    fn nothing_played_is_no_problem() {
        let history = history(&[]);
        let statistics = history.statistics(date(2026, 12, 30));
        assert_eq!(statistics.measured_since, None);
        assert_eq!(statistics.days.len(), 30);
        assert!(statistics.months.iter().all(|month| month.games.is_empty()));
        let year = history.year(2026);
        assert_eq!((year.seconds, year.longest_session), (0, None));
        assert!(!history.played_at_night() && !history.came_back());
    }

    #[test]
    fn a_session_past_midnight_counts_for_both_days() {
        let history = history(&[(1, at(2026, 12, 31, 23), 3 * HOUR)]);
        let statistics = history.statistics(date(2027, 1, 2));
        let days: Vec<i64> = statistics.days.iter().map(total).collect();
        assert_eq!(days[27..], [HOUR, 2 * HOUR, 0]);
        assert_eq!(statistics.years, [2027, 2026]);
        assert_eq!(history.year(2026).seconds, HOUR);
        assert_eq!(history.year(2027).months[0], 2 * HOUR);
        assert_eq!(
            history.year(2026).longest_session.unwrap().seconds,
            3 * HOUR
        );
        assert_eq!(history.year(2027).longest_session, None);
        assert_eq!(history.longest_streak(), 2);
    }

    #[test]
    fn weeks_start_on_monday_and_months_on_the_first() {
        // 27 December 2026 is a Sunday.
        let history = history(&[
            (1, at(2026, 12, 27, 12), HOUR),
            (2, at(2026, 12, 28, 12), 2 * HOUR),
            (1, at(2026, 11, 30, 12), 4 * HOUR),
        ]);
        let statistics = history.statistics(date(2026, 12, 30));
        let weeks = &statistics.weeks;
        assert_eq!(weeks[11].start, date(2026, 12, 28));
        assert_eq!((total(&weeks[11]), total(&weeks[10])), (2 * HOUR, HOUR));
        let months = &statistics.months;
        assert_eq!(months[0].start, date(2026, 1, 1));
        assert_eq!(
            (total(&months[11]), total(&months[10])),
            (3 * HOUR, 4 * HOUR)
        );
        assert_eq!(months[11].games[0].game_id, 2);
    }

    #[test]
    fn a_day_needs_more_than_a_failed_start() {
        let noon = at(2026, 5, 1, 12);
        let history = history(&[
            (1, noon, 30),
            (2, noon + DAY, HOUR),
            (3, noon + DAY + HOUR, HOUR),
            (3, noon + 2 * DAY, 90),
        ]);
        assert_eq!(history.sessions(), 3);
        assert_eq!(history.longest_streak(), 2);
        assert_eq!(history.most_games_in_a_day(), 2);
        assert_eq!(history.days_with(3), 2);
        assert_eq!(history.days_with(1), 0);
        assert_eq!(history.longest_session(3), HOUR);
        let year = history.year(2026);
        assert_eq!((year.days_played, year.games_played), (2, 2));
        assert_eq!(year.seconds, 2 * HOUR + 120);
    }

    #[test]
    fn knows_nights_and_long_breaks() {
        assert!(history(&[(1, at(2026, 5, 1, 22), 6 * HOUR)]).played_at_night());
        assert!(history(&[(1, at(2026, 5, 1, 2), 2 * HOUR)]).played_at_night());
        assert!(!history(&[(1, at(2026, 5, 1, 4), 10 * HOUR)]).played_at_night());
        let start = at(2026, 1, 1, 12);
        assert!(history(&[(1, start, HOUR), (1, start + 91 * DAY, HOUR)]).came_back());
        assert!(!history(&[(1, start, HOUR), (2, start + 91 * DAY, HOUR)]).came_back());
        assert!(!history(&[(1, start, HOUR), (1, start + 20 * DAY, HOUR)]).came_back());
    }

    #[test]
    fn a_session_with_a_wrong_clock_does_no_harm() {
        let history = history(&[
            (1, 0, i64::from(u32::MAX)),
            (2, 500, -100),
            (3, i64::MAX - 5, 5),
        ]);
        assert_eq!(history.year(1990).days_played, 365);
        assert_eq!(history.longest_session(2), 0);
    }
}
