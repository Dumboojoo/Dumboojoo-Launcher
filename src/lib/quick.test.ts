import { describe, expect, it } from "vitest";
import { quickMatches } from "./quick";
import { testGame } from "./testing";

const games = [
  testGame(1, "Oxygen Not Included", { lastPlayedAt: 50 }),
  testGame(2, "Pokémon Red"),
  testGame(3, "Red Dead Redemption", { lastPlayedAt: 10 }),
  testGame(4, "Hundred Days", { lastPlayedAt: 90 }),
  testGame(5, "Gone", { missing: true, lastPlayedAt: 99 }),
];
const names = (search: string, limit = 9) =>
  quickMatches(games, search, limit).map(({ name }) => name);

describe("quickMatches", () => {
  it("starts with the games played last, without missing ones", () => {
    expect(names("", 3)).toEqual(["Hundred Days", "Oxygen Not Included", "Red Dead Redemption"]);
  });

  it("puts the best match first", () => {
    expect(names("red")).toEqual(["Red Dead Redemption", "Pokémon Red", "Hundred Days"]);
  });

  it("understands initials, accents and several words", () => {
    expect(names("oni")).toEqual(["Oxygen Not Included"]);
    expect(names("pokemon")).toEqual(["Pokémon Red"]);
    expect(names("dead red")).toEqual(["Red Dead Redemption"]);
  });

  it("still finds a missing game by name", () => {
    expect(names("gone")).toEqual(["Gone"]);
    expect(names("nothing like it")).toEqual([]);
  });
});
