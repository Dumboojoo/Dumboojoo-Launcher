CREATE TABLE games (
  id             INTEGER PRIMARY KEY,
  source         TEXT NOT NULL,
  -- Unique within a source. For single games this is the normalised file path.
  source_id      TEXT NOT NULL,
  -- The name the source reports. A name typed by the user goes to custom_name
  -- so that importing again never overwrites it.
  name           TEXT NOT NULL,
  custom_name    TEXT,
  exec_path      TEXT,
  install_dir    TEXT,
  launch_args    TEXT NOT NULL DEFAULT '',
  working_dir    TEXT,
  run_as_admin   INTEGER NOT NULL DEFAULT 0,
  favorite       INTEGER NOT NULL DEFAULT 0,
  missing        INTEGER NOT NULL DEFAULT 0,
  cover_image    TEXT,
  hero_image     TEXT,
  added_at       INTEGER NOT NULL,
  last_played_at INTEGER,
  UNIQUE (source, source_id)
) STRICT;

CREATE TABLE collections (
  id   INTEGER PRIMARY KEY,
  name TEXT NOT NULL UNIQUE COLLATE NOCASE
) STRICT;

CREATE TABLE collection_games (
  collection_id INTEGER NOT NULL REFERENCES collections (id) ON DELETE CASCADE,
  game_id       INTEGER NOT NULL REFERENCES games (id) ON DELETE CASCADE,
  PRIMARY KEY (collection_id, game_id)
) STRICT, WITHOUT ROWID;

CREATE INDEX collection_games_by_game ON collection_games (game_id);

CREATE TABLE settings (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
) STRICT, WITHOUT ROWID;
