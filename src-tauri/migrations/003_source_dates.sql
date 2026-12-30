-- The date from a launcher belongs to one of its accounts and is replaced on every
-- import. The date of a start from here belongs to the user and always stays.
ALTER TABLE games ADD COLUMN source_last_played_at INTEGER;
UPDATE games SET source_last_played_at = last_played_at, last_played_at = NULL
WHERE source <> 'manual';
