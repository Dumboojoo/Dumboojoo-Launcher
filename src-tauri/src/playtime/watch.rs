//! Turns "seen" and "not seen" into sessions. Knows neither programs nor the
//! database, only the time.

/// How long a game may take to appear. Another launcher may update it first.
pub const START_LIMIT: i64 = 120;
pub const START_LIMIT_LAUNCHER: i64 = 15 * 60;
/// Between two programs of the same game there can be a short gap.
const GAP: i64 = 8;
/// A longer gap means that the computer was asleep.
const SLEEP: i64 = 150;
/// Some launchers close and open the game again, for example after an update.
const AGAIN: i64 = 60;
/// How often "still running" is written down, in case of a crash.
const NOTE_EVERY: i64 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Waiting for the game to appear, until this time.
    Waiting { until: i64 },
    Playing {
        started_at: i64,
        last_seen: i64,
        noted: i64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Nothing,
    Start(i64),
    /// Still running, worth writing down.
    Note(i64),
    End(i64),
    /// The computer slept in between, so one session ends and another one starts.
    Split {
        end: i64,
        start: i64,
    },
    /// It never appeared.
    GiveUp,
}

impl Phase {
    pub fn playing(started_at: i64, now: i64) -> Self {
        Self::Playing {
            started_at,
            last_seen: now,
            noted: now,
        }
    }

    pub fn step(&mut self, now: i64, seen: bool) -> Step {
        match *self {
            Self::Waiting { .. } if seen => {
                *self = Self::playing(now, now);
                Step::Start(now)
            }
            Self::Waiting { until } if now > until => Step::GiveUp,
            Self::Waiting { .. } => Step::Nothing,
            Self::Playing {
                started_at,
                last_seen,
                noted,
            } => {
                let gap = now - last_seen;
                if seen && gap > SLEEP {
                    *self = Self::playing(now, now);
                    return Step::Split {
                        end: last_seen,
                        start: now,
                    };
                }
                if !seen {
                    // A clock that was set back must not keep the session open.
                    if (0..=GAP).contains(&gap) {
                        return Step::Nothing;
                    }
                    *self = Self::Waiting { until: now + AGAIN };
                    return Step::End(last_seen);
                }
                let note = !(0..NOTE_EVERY).contains(&(now - noted));
                *self = Self::Playing {
                    started_at,
                    last_seen: now,
                    noted: if note { now } else { noted },
                };
                if note { Step::Note(now) } else { Step::Nothing }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_normal_session() {
        let mut phase = Phase::Waiting { until: 200 };
        assert_eq!(phase.step(100, false), Step::Nothing);
        assert_eq!(phase.step(103, true), Step::Start(103));
        assert_eq!(phase.step(106, true), Step::Nothing);
        assert_eq!(phase.step(163, true), Step::Note(163));
        // A short gap between two programs of the game.
        assert_eq!(phase.step(166, false), Step::Nothing);
        assert_eq!(phase.step(169, true), Step::Nothing);
        assert_eq!(phase.step(172, false), Step::Nothing);
        assert_eq!(phase.step(178, false), Step::End(169));
        // It may come back shortly after, as a new session.
        assert_eq!(phase.step(200, true), Step::Start(200));
        assert_eq!(phase.step(220, false), Step::End(200));
        assert_eq!(phase.step(281, false), Step::GiveUp);
    }

    #[test]
    fn a_game_that_never_appears() {
        let mut phase = Phase::Waiting { until: 200 };
        assert_eq!(phase.step(200, false), Step::Nothing);
        assert_eq!(phase.step(201, false), Step::GiveUp);
    }

    #[test]
    fn sleeping_is_not_playing() {
        let mut phase = Phase::playing(0, 100);
        assert_eq!(
            phase.step(9000, true),
            Step::Split {
                end: 100,
                start: 9000
            }
        );
        let mut phase = Phase::playing(0, 100);
        assert_eq!(phase.step(9000, false), Step::End(100));
    }

    #[test]
    fn survives_a_clock_that_is_set_back() {
        let mut phase = Phase::playing(5000, 5000);
        assert_eq!(phase.step(1000, true), Step::Note(1000));
        assert_eq!(phase.step(900, false), Step::End(1000));
    }
}
