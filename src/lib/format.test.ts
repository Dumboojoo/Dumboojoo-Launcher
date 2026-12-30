import { describe, expect, it } from "vitest";
import {
  formatDay,
  formatPercent,
  formatPlaytime,
  hoursText,
  parseHours,
  formatBytes,
} from "./format";
import { placeholderLook } from "./placeholder";

describe("formatDay", () => {
  const now = new Date(2026, 5, 15, 0, 30);
  const at = (day: number, hour: number) => new Date(2026, 5, day, hour).getTime() / 1000;

  it("counts calendar days, not hours", () => {
    expect(formatDay(at(15, 0), "en", now)).toBe("today");
    expect(formatDay(at(14, 23), "de", now)).toBe("gestern");
    expect(formatDay(at(12, 9), "en", now)).toBe("3 days ago");
  });

  it("shows a date for older and for future times", () => {
    expect(formatDay(at(1, 9), "de", now)).toBe("1. Juni 2026");
    expect(formatDay(at(20, 9), "de", now)).toBe("20. Juni 2026");
  });
});

describe("placeholderLook", () => {
  it("is the same for the same name and copes with odd names", () => {
    expect(placeholderLook("Pong")).toEqual(placeholderLook(" pong "));
    expect(placeholderLook("«übel»").letter).toBe("Ü");
    expect(placeholderLook("…").letter).toBe("?");
  });
});

describe("formatPlaytime", () => {
  it("switches from minutes to hours", () => {
    expect(formatPlaytime(45, "de")).toBe("45 Min.");
    expect(formatPlaytime(924, "de")).toBe("15,4 Std.");
    expect(formatPlaytime(16399, "en")).toBe("273 hr");
  });
});

describe("typed hours", () => {
  it("accept a comma and a point", () => {
    expect(parseHours("12,5")).toBe(750);
    expect(parseHours(" 12.5 ")).toBe(750);
    expect(parseHours("")).toBe(0);
  });

  it("refuse everything else", () => {
    for (const text of ["-1", "1.2.3", "ten", "1e9", "999999", ".", "Infinity", "1,000", "1.000"]) {
      expect(parseHours(text), text).toBeUndefined();
    }
  });

  it("stay the same after showing and saving them again", () => {
    for (const minutes of [0, 1, 59, 100, 754, 60_001]) {
      expect(parseHours(hoursText(minutes, "de"))).toBe(minutes);
    }
  });
});

describe("formatPercent", () => {
  it("is exact only for rare things", () => {
    expect(formatPercent(44.7, "en")).toBe("45%");
    expect(formatPercent(1.25, "en")).toBe("1.3%");
  });
});

describe("formatBytes", () => {
  // The space in front of the unit must not break.
  const show = (...args: Parameters<typeof formatBytes>) =>
    formatBytes(...args).replace(/\s/g, " ");

  it("counts like the file manager of the system", () => {
    expect(show(13_314_398_618, "de", true)).toBe("12,4 GB");
    expect(show(13_314_398_618, "en", false)).toBe("13.3 GB");
    expect(show(0, "en", true)).toBe("0 byte");
    expect(show(999_600_000, "en", false)).toBe("1 GB");
  });
});
