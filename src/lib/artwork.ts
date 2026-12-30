import type { Game, PictureKind } from "./types";

/** The user's own picture wins over the one from Steam or from the web. */
export function pictureOf(
  game: Pick<Game, "pictures" | "sourcePictures">,
  kind: PictureKind,
): string | null {
  return game.pictures[kind] ?? game.sourcePictures[kind];
}
