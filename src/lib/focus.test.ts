import { describe, expect, it } from "vitest";
import { isDirection, nearest, type Box } from "./focus";

const box = (left: number, top: number, width = 100, height = 100): Box => ({
  left,
  top,
  right: left + width,
  bottom: top + height,
});

describe("nearest", () => {
  const row = [box(0, 200), box(120, 200), box(240, 200)];

  it("moves along a row and stops at its end", () => {
    expect(nearest(row[0]!, row.slice(1), "ArrowRight")).toBe(0);
    expect(nearest(row[2]!, row.slice(0, 2), "ArrowLeft")).toBe(1);
    expect(nearest(row[2]!, row.slice(0, 2), "ArrowRight")).toBeUndefined();
    expect(nearest(row[0]!, row.slice(1), "ArrowUp")).toBeUndefined();
  });

  it("stays in the column if it can", () => {
    // The one straight below is further away than the one off to the side.
    expect(nearest(box(0, 0), [box(130, 110), box(0, 160)], "ArrowDown")).toBe(1);
  });

  it("finds something off to the side if nothing else is there", () => {
    expect(nearest(box(400, 0), [box(0, 200)], "ArrowDown")).toBe(0);
  });

  it("copes with neighbours that touch", () => {
    expect(nearest(box(0, 0), [box(98, 0)], "ArrowRight")).toBe(0);
  });
});

it("knows the arrow keys", () => {
  expect(isDirection("ArrowUp")).toBe(true);
  expect(isDirection("Enter")).toBe(false);
});
