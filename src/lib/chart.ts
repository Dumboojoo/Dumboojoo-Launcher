const HOUR = 3600;
const STEPS = [300, 600, 900, 1800, HOUR, 2 * HOUR, 5 * HOUR];

/** Values for the scale of a chart in seconds: round numbers, at most five of them. */
export function timeTicks(max: number): number[] {
  let step = STEPS.find((candidate) => max / candidate <= 4);
  for (let hours = 10; step === undefined; hours *= 10) {
    step = [1, 2, 5].map((factor) => factor * hours * HOUR).find((one) => max / one <= 4);
  }
  const count = Math.max(1, Math.ceil(max / step));
  return Array.from({ length: count + 1 }, (_, index) => index * step);
}

/** Which bars get a label below: as many as fit, and always the newest one. */
export function hasLabel(index: number, count: number, limit = 12): boolean {
  const every = Math.ceil(count / limit);
  return (count - 1 - index) % every === 0;
}

/** Dates from Rust are days without a time zone. */
export function parseDay(day: string): Date {
  const [year = 0, month = 1, date = 1] = day.split("-").map(Number);
  return new Date(year, month - 1, date);
}
