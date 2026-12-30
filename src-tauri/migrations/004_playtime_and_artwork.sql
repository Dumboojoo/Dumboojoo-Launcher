-- One row for every time a game was running. `ended_at` stays NULL while it runs.
-- After a crash the session is closed with `last_seen_at`.
CREATE TABLE sessions (
  id           INTEGER PRIMARY KEY,
  game_id      INTEGER NOT NULL REFERENCES games (id) ON DELETE CASCADE,
  started_at   INTEGER NOT NULL,
  last_seen_at INTEGER NOT NULL,
  ended_at     INTEGER,
  -- The programs of the game, to find it again after a restart of the launcher.
  processes    TEXT NOT NULL DEFAULT ''
) STRICT;

CREATE INDEX sessions_by_game ON sessions (game_id);

-- Playtime from before this launcher, typed in by the user.
ALTER TABLE games ADD COLUMN previous_playtime_minutes INTEGER NOT NULL DEFAULT 0;

ALTER TABLE games ADD COLUMN logo_image TEXT;
ALTER TABLE games ADD COLUMN icon_image TEXT;
ALTER TABLE games ADD COLUMN source_logo TEXT;
ALTER TABLE games ADD COLUMN source_icon TEXT;
-- Missing pictures are looked up online only once per game.
ALTER TABLE games ADD COLUMN artwork_searched INTEGER NOT NULL DEFAULT 0;

-- The main colours of a picture, worked out once. NULL if it has no clear colour.
CREATE TABLE picture_colors (
  picture TEXT PRIMARY KEY,
  colors  TEXT
) STRICT, WITHOUT ROWID;
