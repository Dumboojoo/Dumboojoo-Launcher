import type { Game } from "./types";

const DAY = 86_400;
export const FORGOTTEN_DAYS = 90;
const LARGE = 10 * 1000 ** 3;

/** Large and not played for a long time, so worth a look when space is needed. */
export function isForgotten(game: Game, now = Date.now() / 1000): boolean {
  if (game.missing) return false;
  const last = game.lastPlayedAt ?? game.addedAt;
  return (game.sizeBytes ?? 0) >= LARGE && now - last >= FORGOTTEN_DAYS * DAY;
}

/** The largest first. Unknown sizes and missing games come last, by name. */
export function bySize(games: Game[], locale: string): Game[] {
  const names = new Intl.Collator(locale, { numeric: true, sensitivity: "base" });
  const size = (game: Game) => (game.missing ? -1 : (game.sizeBytes ?? -1));
  return [...games].sort((a, b) => size(b) - size(a) || names.compare(a.name, b.name));
}

/** Single games need a folder the user has confirmed. */
export function needsFolder(game: Game): boolean {
  return game.source === "manual" && game.sizeFolder === null;
}
