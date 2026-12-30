import { describe, expect, it } from "vitest";
import { bySize, isForgotten } from "./sizes";
import { testGame as game } from "./testing";

const NOW = 200 * 86_400;
const GB = 1000 ** 3;

describe("isForgotten", () => {
  const forgotten = (sizeBytes: number | null, lastPlayedAt: number | null, addedAt = 0) =>
    isForgotten(game(1, "A", { sizeBytes, lastPlayedAt, addedAt }), NOW);

  it("means large and not played for a long time", () => {
    expect(forgotten(20 * GB, 100 * 86_400)).toBe(true);
    expect(forgotten(20 * GB, 190 * 86_400)).toBe(false);
    expect(forgotten(2 * GB, 100 * 86_400)).toBe(false);
    expect(forgotten(null, 100 * 86_400)).toBe(false);
  });

  it("leaves out games that are already gone", () => {
    expect(isForgotten(game(1, "A", { sizeBytes: 20 * GB, missing: true }), NOW)).toBe(false);
  });

  it("gives new games some time", () => {
    expect(forgotten(20 * GB, null, 190 * 86_400)).toBe(false);
    expect(forgotten(20 * GB, null, 10 * 86_400)).toBe(true);
  });
});

describe("bySize", () => {
  it("puts missing games last", () => {
    const games = [game(1, "A", { sizeBytes: 9, missing: true }), game(2, "B", { sizeBytes: 1 })];
    expect(bySize(games, "en").map(({ id }) => id)).toEqual([2, 1]);
  });

  it("puts unknown sizes last", () => {
    const games = [
      game(1, "B"),
      game(2, "A"),
      game(3, "C", { sizeBytes: 1 }),
      game(4, "D", { sizeBytes: 9 }),
    ];
    expect(bySize(games, "en").map(({ id }) => id)).toEqual([4, 3, 2, 1]);
  });
});
