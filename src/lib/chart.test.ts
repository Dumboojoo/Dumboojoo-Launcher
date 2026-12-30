import { describe, expect, it } from "vitest";
import { hasLabel, parseDay, timeTicks } from "./chart";

describe("timeTicks", () => {
  it("uses round steps and covers the largest value", () => {
    expect(timeTicks(0)).toEqual([0, 300]);
    expect(timeTicks(1500)).toEqual([0, 600, 1200, 1800]);
    expect(timeTicks(3 * 3600)).toEqual([0, 3600, 7200, 10_800]);
    for (const max of [1, 7000, 40_000, 100_000, 3_000_000, 90_000_000]) {
      const ticks = timeTicks(max);
      expect(ticks.length).toBeLessThanOrEqual(5);
      expect(ticks.at(-1)).toBeGreaterThanOrEqual(max);
    }
  });
});

describe("hasLabel", () => {
  it("always names the newest bar", () => {
    const named = (count: number) =>
      Array.from({ length: count }, (_, index) => index).filter((index) => hasLabel(index, count));
    expect(named(12)).toHaveLength(12);
    expect(named(30)).toEqual([2, 5, 8, 11, 14, 17, 20, 23, 26, 29]);
  });
});

describe("parseDay", () => {
  it("stays on the same day in every time zone", () => {
    const day = parseDay("2026-03-01");
    expect([day.getFullYear(), day.getMonth(), day.getDate()]).toEqual([2026, 2, 1]);
  });
});
