export type Direction = "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight";

export interface Box {
  left: number;
  right: number;
  top: number;
  bottom: number;
}

/** Edges that touch or overlap a little still count as next to each other. */
const TOLERANCE = 4;

export function isDirection(key: string): key is Direction {
  return ["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"].includes(key);
}

/**
 * Which of `others` lies next to `from`? Things in the same row or column win over
 * closer ones that are off to the side.
 */
export function nearest(from: Box, others: Box[], direction: Direction): number | undefined {
  const sideways = direction === "ArrowLeft" || direction === "ArrowRight";
  const forward = direction === "ArrowRight" || direction === "ArrowDown";
  const along = (box: Box) => (sideways ? [box.left, box.right] : [box.top, box.bottom]);
  const across = (box: Box) => (sideways ? [box.top, box.bottom] : [box.left, box.right]);
  const [start = 0, end = 0] = along(from);
  const [low = 0, high = 0] = across(from);

  let best: { index: number; score: number } | undefined;
  others.forEach((box, index) => {
    const [boxStart = 0, boxEnd = 0] = along(box);
    const [boxLow = 0, boxHigh = 0] = across(box);
    const distance = forward ? boxStart - end : start - boxEnd;
    if (distance < -TOLERANCE) return;
    const gap = Math.max(0, boxLow - high, low - boxHigh);
    const shift = Math.abs((boxLow + boxHigh) / 2 - (low + high) / 2);
    const score = Math.max(0, distance) + gap * 3 + shift * 0.2;
    if (!best || score < best.score) best = { index, score };
  });
  return best?.index;
}
