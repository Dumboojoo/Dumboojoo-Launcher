import type { Game } from "./types";

export type DiceFilter = "all" | "never" | "long" | "favorites" | { collection: number };

/** After this many days without it, a game counts as "not played for a long time". */
export const LONG_DAYS = 60;
const DAY = 86_400;

/** Games the dice can choose from. Missing ones cannot be played, so they are left out. */
export function diceGames(games: Game[], filter: DiceFilter, now = Date.now() / 1000): Game[] {
  return games.filter((game) => {
    if (game.missing) return false;
    if (typeof filter === "object") return game.collections.includes(filter.collection);
    switch (filter) {
      case "never":
        return game.lastPlayedAt === null && game.playtimeMinutes === 0;
      case "long":
        return game.lastPlayedAt !== null && now - game.lastPlayedAt >= LONG_DAYS * DAY;
      case "favorites":
        return game.favorite;
      default:
        return true;
    }
  });
}

/** Never the same game twice in a row, unless it is the only one. */
export function roll(
  games: Game[],
  last: number | undefined,
  random = Math.random,
): Game | undefined {
  const others = games.filter(({ id }) => id !== last);
  const pool = others.length > 0 ? others : games;
  return pool[Math.floor(random() * pool.length)];
}
