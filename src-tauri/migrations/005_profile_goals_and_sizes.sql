-- Goals the user made for one game. `unlocked_at` is set by hand or once the
-- condition is met. Not to be mixed up with the achievements of a launcher.
CREATE TABLE goals (
  id          INTEGER PRIMARY KEY,
  game_id     INTEGER NOT NULL REFERENCES games (id) ON DELETE CASCADE,
  name        TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  icon        TEXT NOT NULL,
  condition   TEXT NOT NULL,
  -- Minutes or days, depending on the condition.
  target      INTEGER NOT NULL DEFAULT 0,
  created_at  INTEGER NOT NULL,
  unlocked_at INTEGER
) STRICT;

CREATE INDEX goals_by_game ON goals (game_id);

-- Goals for the whole launcher that were reached. The list itself is in the code.
CREATE TABLE milestones (
  id          TEXT PRIMARY KEY,
  unlocked_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE profile (
  id     INTEGER PRIMARY KEY CHECK (id = 1),
  name   TEXT NOT NULL DEFAULT '',
  bio    TEXT NOT NULL DEFAULT '',
  avatar TEXT,
  banner TEXT
) STRICT;

INSERT INTO profile (id) VALUES (1);

CREATE TABLE profile_games (
  position INTEGER PRIMARY KEY,
  game_id  INTEGER NOT NULL UNIQUE REFERENCES games (id) ON DELETE CASCADE
) STRICT;

CREATE TABLE showcase (
  position  INTEGER PRIMARY KEY,
  milestone TEXT UNIQUE,
  goal_id   INTEGER UNIQUE REFERENCES goals (id) ON DELETE CASCADE,
  CHECK ((milestone IS NULL) <> (goal_id IS NULL))
) STRICT;

-- Only for single games: the folder the user confirmed as belonging to the game.
ALTER TABLE games ADD COLUMN size_folder TEXT;
ALTER TABLE games ADD COLUMN size_bytes INTEGER;
ALTER TABLE games ADD COLUMN size_measured_at INTEGER;
-- Some files could not be read, so the real size is larger.
ALTER TABLE games ADD COLUMN size_partial INTEGER NOT NULL DEFAULT 0;

-- A clock that stands still while the computer sleeps, noted with `last_seen_at`.
ALTER TABLE sessions ADD COLUMN last_seen_awake INTEGER;
