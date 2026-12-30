import type { Game } from "./types";

type Pictures = Pick<Game, "coverImage" | "heroImage" | "sourceCover" | "sourceHero">;

/** The user's own picture wins over the one from Steam. */
export function coverOf(game: Pick<Pictures, "coverImage" | "sourceCover">): string | null {
  return game.coverImage ?? game.sourceCover;
}

export function heroOf(game: Pick<Pictures, "heroImage" | "sourceHero">): string | null {
  return game.heroImage ?? game.sourceHero;
}
