import { expect, it } from "vitest";
import { KEYS, readPad, shoulderName, turn } from "./pad";

it("gives every button its own key", () => {
  const keys = Object.values(KEYS);
  expect(new Set(keys).size).toBe(keys.length);
});

it("names shoulder buttons like the maker does", () => {
  expect(shoulderName("leftShoulder", "xbox")).toBe("LB");
  expect(shoulderName("rightShoulder", "playstation")).toBe("R1");
  expect(shoulderName("rightShoulder", "other")).toBe("R");
});

it("goes round in a circle", () => {
  expect(turn(0, -1, 3)).toBe(2);
  expect(turn(2, 1, 3)).toBe(0);
  expect(turn(0, 1, 0)).toBe(0);
});

it("reads a controller from the browser", () => {
  const buttons = Array.from({ length: 17 }, (_, index) => ({
    pressed: [0, 9, 14, 16].includes(index),
    touched: false,
    value: 0,
  }));
  const raw = { index: 2, id: "Pad", mapping: "standard" as const, buttons, axes: [0.013, 0.98] };
  expect(readPad(raw)).toEqual({
    index: 2,
    name: "Pad",
    connected: true,
    pressed: ["south", "menu", "left"],
    x: 0,
    y: -1,
  });
  expect(readPad({ ...raw, mapping: "" })).toBeUndefined();
});
