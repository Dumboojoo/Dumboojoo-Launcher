import { describe, expect, it } from "vitest";
import { recentGames, selectGames, type Scope, type SortKey } from "./filter";
import type { Game } from "./types";

function game(id: number, name: string, extra: Partial<Game> = {}): Game {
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
    ...extra,
  };
}

const games = [
  game(1, "Part 10", { lastPlayedAt: 50, playtimeMinutes: 300 }),
  game(2, "Part 2", { favorite: true }),
  game(3, "Crème Quest", { collections: [7], lastPlayedAt: 90 }),
];

function names(search: string, scope: Scope, sort: SortKey) {
  return selectGames(games, { search, scope, sort }, "en").map(({ name }) => name);
}

describe("selectGames", () => {
  it("sorts numbers the way people do", () => {
    expect(names("", "all", "name")).toEqual(["Crème Quest", "Part 2", "Part 10"]);
  });

  it("puts games that were never played last", () => {
    expect(names("", "all", "lastPlayed")).toEqual(["Crème Quest", "Part 10", "Part 2"]);
  });

  it("puts the most played game first", () => {
    expect(names("", "all", "playtime")).toEqual(["Part 10", "Crème Quest", "Part 2"]);
  });

  it("finds words in any order and ignores accents", () => {
    expect(names("quest creme", "all", "name")).toEqual(["Crème Quest"]);
  });

  it("shows the games of one source", () => {
    const mixed = [...games, game(4, "From Steam", { source: "steam" })];
    const found = selectGames(
      mixed,
      { search: "", scope: { source: "steam" }, sort: "name" },
      "en",
    );
    expect(found.map(({ id }) => id)).toEqual([4]);
  });

  it("combines search and scope", () => {
    expect(names("part", "favorites", "name")).toEqual(["Part 2"]);
    expect(names("", { collection: 7 }, "name")).toEqual(["Crème Quest"]);
    expect(names("part", { collection: 7 }, "name")).toEqual([]);
  });
});

describe("recentGames", () => {
  it("fills up with the newest games and respects the limit", () => {
    expect(recentGames(games, 3).map(({ id }) => id)).toEqual([3, 1, 2]);
    expect(recentGames(games, 1)).toHaveLength(1);
  });
});
