import { describe, expect, it } from "vitest";
import { diceGames, roll, type DiceFilter } from "./dice";
import { testGame as game } from "./testing";

const NOW = 100 * 86_400;
const games = [
  game(1, "New"),
  game(2, "Old", { lastPlayedAt: 10 * 86_400, playtimeMinutes: 5, favorite: true }),
  game(3, "Recent", { lastPlayedAt: 99 * 86_400, collections: [7] }),
  game(4, "Gone", { missing: true, favorite: true, collections: [7] }),
  // Steam knows a playtime but not when.
  game(5, "Played", { playtimeMinutes: 60 }),
];

describe("diceGames", () => {
  const ids = (filter: DiceFilter) => diceGames(games, filter, NOW).map(({ id }) => id);

  it("never offers a game that cannot be started", () => {
    expect(ids("all")).toEqual([1, 2, 3, 5]);
    expect(ids({ collection: 7 })).toEqual([3]);
    expect(ids("favorites")).toEqual([2]);
  });

  it("tells new games from forgotten ones", () => {
    expect(ids("never")).toEqual([1]);
    expect(ids("long")).toEqual([2]);
  });
});

describe("roll", () => {
  it("does not choose the same game twice in a row", () => {
    for (let turn = 0; turn < 100; turn++) expect(roll(games, 3)?.id).not.toBe(3);
  });

  it("can reach every game", () => {
    const values = [0, 0.3, 0.6, 0.999];
    expect(values.map((value) => roll(games, 3, () => value)?.id)).toEqual([1, 2, 4, 5]);
  });

  it("repeats the only game there is and copes with none", () => {
    expect(roll(games.slice(0, 1), 1)?.id).toBe(1);
    expect(roll([], 1)).toBeUndefined();
  });
});
