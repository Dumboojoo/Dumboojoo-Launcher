import type { Game } from "./types";

/** A game without anything special, for tests. */
export function testGame(id: number, name: string, extra: Partial<Game> = {}): Game {
  return {
    id,
    name,
    source: "manual",
    sourceName: name,
    execPath: null,
    installDir: null,
    launchArgs: "",
    workingDir: null,
    runAsAdmin: false,
    favorite: false,
    missing: false,
    pictures: { cover: null, hero: null, logo: null, icon: null },
    sourcePictures: { cover: null, hero: null, logo: null, icon: null },
    sourcePlaytimeMinutes: null,
    previousPlaytimeMinutes: 0,
    playtimeMinutes: 0,
    addedAt: id,
    lastPlayedAt: null,
    collections: [],
    sizeFolder: null,
    sizeBytes: null,
    sizeMeasuredAt: null,
    sizePartial: false,
    ...extra,
  };
}
