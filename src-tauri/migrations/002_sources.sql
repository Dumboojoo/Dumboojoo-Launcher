-- Pictures and playtime that come from a launcher such as Steam. Kept apart from
-- the user's own pictures, so importing again never overwrites those.
ALTER TABLE games ADD COLUMN source_cover TEXT;
ALTER TABLE games ADD COLUMN source_hero TEXT;
-- Total playtime as the launcher reports it. NULL if it reports none.
ALTER TABLE games ADD COLUMN source_playtime_minutes INTEGER;
