import { describe, expect, it } from "vitest";
import { formatDay, formatPlaytime } from "./format";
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
