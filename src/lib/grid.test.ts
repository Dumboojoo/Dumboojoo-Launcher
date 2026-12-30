import { describe, expect, it } from "vitest";
import { layoutGrid, type GridOptions } from "./grid";

const base: GridOptions = {
  count: 500,
  width: 1000,
  viewportHeight: 800,
  scrollTop: 0,
  minItemWidth: 150,
  gap: 20,
  itemHeight: (width) => width * 1.5,
  overscan: 1,
};

describe("layoutGrid", () => {
  it("fills the width", () => {
    const layout = layoutGrid(base);
    expect(layout.columns).toBe(6);
    expect(layout.itemWidth * 6 + 20 * 5).toBeCloseTo(1000);
  });

  it("draws only a small part of a large library", () => {
    for (const scrollTop of [0, 5000, 20_000, 1e9]) {
      const { first, end } = layoutGrid({ ...base, scrollTop });
      expect(end - first).toBeGreaterThan(0);
      expect(end - first).toBeLessThanOrEqual(48);
    }
    expect(layoutGrid({ ...base, scrollTop: 1e9 }).end).toBe(500);
  });

  it("handles an empty list and a window without width", () => {
    expect(layoutGrid({ ...base, count: 0 })).toMatchObject({ first: 0, end: 0, totalHeight: 0 });
    expect(layoutGrid({ ...base, width: 0 }).columns).toBe(1);
  });
});
