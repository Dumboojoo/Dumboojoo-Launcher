import { normalise, recentGames } from "./filter";
import type { Game } from "./types";

/** Lower is better, `undefined` means it does not fit at all. */
function rank(name: string, search: string): number | undefined {
  const words = name.split(/[^\p{L}\p{N}]+/u).filter(Boolean);
  if (name.startsWith(search)) return 0;
  if (words.some((word) => word.startsWith(search))) return 1;
  // "oni" finds "Oxygen Not Included".
  const initials = words.map((word) => word[0]).join("");
  if (search.length > 1 && initials.startsWith(search)) return 2;
  const parts = search.split(/\s+/);
  return parts.every((part) => name.includes(part)) ? 3 : undefined;
}

/** The best matches first. Without a search, the games played last. */
export function quickMatches(games: Game[], search: string, limit: number): Game[] {
  const wanted = normalise(search).trim();
  const recent = recentGames(games, games.length);
  if (!wanted) return recent.filter((game) => !game.missing).slice(0, limit);
  return recent
    .map((game) => ({ game, rank: rank(normalise(game.name), wanted) }))
    .filter((one): one is { game: Game; rank: number } => one.rank !== undefined)
    .sort((a, b) => a.rank - b.rank)
    .slice(0, limit)
    .map(({ game }) => game);
}
