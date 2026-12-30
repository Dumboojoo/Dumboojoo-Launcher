import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import de from "../locales/de.json";
import { GOAL_ICONS, goalIcon, milestoneIcon, progress } from "./goals";

const goal = { id: "x", target: 60, current: 30, unlockedAt: null };

describe("goals", () => {
  it("are only full when they are reached", () => {
    expect(progress(goal)).toBe(50);
    expect(progress({ ...goal, current: 90 })).toBe(99);
    expect(progress({ ...goal, current: 0, unlockedAt: 5 })).toBe(100);
    expect(progress({ ...goal, target: 0 })).toBe(0);
  });

  it("always have a symbol Rust accepts", () => {
    expect(goalIcon("moon")).toBe("moon");
    expect(goalIcon("from the future")).toBe("trophy");
    for (const icon of GOAL_ICONS) expect(icon).toMatch(/^[a-z]{1,20}$/);
  });

  it("have a text and a symbol for every one of the launcher", () => {
    const rust = readFileSync("src-tauri/src/library/goals.rs", "utf8");
    const ids = [...rust.matchAll(/one\("(\w+)"/g)].map(([, id]) => id ?? "");
    expect(ids).toHaveLength(14);
    expect(Object.keys(de.goals.milestones).sort()).toEqual([...ids].sort());
    for (const id of ids) expect(milestoneIcon(id), id).not.toBe("trophy");
  });
});
