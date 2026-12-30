import type { Game, PictureKind } from "./types";

/** The user's own picture wins over the one from Steam or from the web. */
export function pictureOf(
  game: Pick<Game, "pictures" | "sourcePictures">,
  kind: PictureKind,
): string | null {
  return game.pictures[kind] ?? game.sourcePictures[kind];
}

/**
 * What looks best in the launcher. Smaller pictures get blurry, and other shapes are
 * cropped or leave a gap.
 */
export const PICTURE_SIZES = {
  cover: { ratio: "2:3", width: 600, height: 900 },
  hero: { ratio: "16:9", width: 1920, height: 1080 },
  logo: { ratio: "3:1", width: 960, height: 320 },
  icon: { ratio: "1:1", width: 256, height: 256 },
  avatar: { ratio: "1:1", width: 512, height: 512 },
  banner: { ratio: "6:1", width: 1920, height: 320 },
} as const satisfies Record<
  PictureKind | "avatar" | "banner",
  { ratio: string; width: number; height: number }
>;
