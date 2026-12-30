import type { Game, SourceId } from "./types";

export type SortKey = "name" | "lastPlayed" | "playtime" | "added";
export type Scope = "all" | "favorites" | { collection: number } | { source: SourceId };

export function normalise(text: string): string {
  // "Pokemon" also finds "Pokémon".
  return text
    .normalize("NFD")
    .replace(/\p{Diacritic}/gu, "")
    .toLowerCase();
}

export function selectGames(
  games: Game[],
  { search, scope, sort }: { search: string; scope: Scope; sort: SortKey },
  locale: string,
): Game[] {
  const words = normalise(search).split(/\s+/).filter(Boolean);
  const byName = new Intl.Collator(locale, { numeric: true, sensitivity: "base" });
  const compareNames = (a: Game, b: Game) => byName.compare(a.name, b.name) || a.id - b.id;

  return games
    .filter((game) => {
      if (scope === "favorites" && !game.favorite) return false;
      if (typeof scope === "object") {
        if (
          "source" in scope
            ? game.source !== scope.source
            : !game.collections.includes(scope.collection)
        )
          return false;
      }
      const name = normalise(game.name);
      return words.every((word) => name.includes(word));
    })
    .sort((a, b) => {
      if (sort === "lastPlayed") {
        return (b.lastPlayedAt ?? 0) - (a.lastPlayedAt ?? 0) || compareNames(a, b);
      }
      if (sort === "playtime") {
        return b.playtimeMinutes - a.playtimeMinutes || compareNames(a, b);
      }
      if (sort === "added") return b.addedAt - a.addedAt || compareNames(a, b);
      return compareNames(a, b);
    });
}

/** The row on the home page: recently played games, then the newest ones to fill up. */
/** Games of other launchers have no file of their own that could have moved. */
export function missingText({ source }: Pick<Game, "source">): string {
  return source === "manual" ? "game.missing" : "game.missingInstalled";
}

export function recentGames(games: Game[], limit: number): Game[] {
  return [...games]
    .sort(
      (a, b) =>
        (b.lastPlayedAt ?? 0) - (a.lastPlayedAt ?? 0) || b.addedAt - a.addedAt || b.id - a.id,
    )
    .slice(0, limit);
}
