import { expect, it } from "vitest";
import { PICTURE_SIZES } from "./artwork";

it("recommends pixels that match the ratio", () => {
  for (const [kind, { ratio, width, height }] of Object.entries(PICTURE_SIZES)) {
    const [across = 0, down = 1] = ratio.split(":").map(Number);
    expect(width * down, kind).toBe(height * across);
  }
});
