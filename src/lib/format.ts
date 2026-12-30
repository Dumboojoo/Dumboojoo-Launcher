const DAY = 86_400_000;

function startOfDay(date: Date): number {
  return new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime();
}

/** "today", "yesterday", "5 days ago", and the date for anything older than a week. */
export function formatDay(seconds: number, locale: string, now = new Date()): string {
  const date = new Date(seconds * 1000);
  // Rounding absorbs the hour that daylight saving time adds or removes.
  const days = Math.round((startOfDay(now) - startOfDay(date)) / DAY);
  if (days >= 0 && days < 7) {
    return new Intl.RelativeTimeFormat(locale, { numeric: "auto" }).format(-days, "day");
  }
  return formatDate(seconds, locale);
}

export function formatDate(seconds: number, locale: string): string {
  return new Intl.DateTimeFormat(locale, { dateStyle: "long" }).format(new Date(seconds * 1000));
}

/** "45 min" below one hour, "15.4 hr" above. */
export function formatPlaytime(minutes: number, locale: string): string {
  const [value, unit] = minutes < 60 ? [minutes, "minute"] : [minutes / 60, "hour"];
  return new Intl.NumberFormat(locale, {
    style: "unit",
    unit,
    unitDisplay: "short",
    maximumFractionDigits: value < 100 ? 1 : 0,
  }).format(value);
}

/** "36%", with one digit after the comma for rare things. */
export function formatPercent(percent: number, locale: string): string {
  return new Intl.NumberFormat(locale, {
    style: "percent",
    maximumFractionDigits: percent < 10 ? 1 : 0,
  }).format(percent / 100);
}

/** Minutes as hours for a text field, without a unit. */
export function hoursText(minutes: number, locale: string): string {
  if (minutes === 0) return "";
  return new Intl.NumberFormat(locale, { maximumFractionDigits: 2, useGrouping: false }).format(
    minutes / 60,
  );
}

/** Longer than anybody can have played. Stops typing errors. */
const MAX_HOURS = 100_000;

/** Typed hours as minutes. Accepts "12,5" and "12.5". `undefined` if it is no number. */
export function parseHours(text: string): number | undefined {
  const typed = text.trim().replace(",", ".");
  if (typed === "") return 0;
  // More digits would be a thousands separator: "1,000" is not one hour.
  if (!/^(\d+\.?\d{0,2}|\.\d{1,2})$/.test(typed)) return undefined;
  const hours = Number(typed);
  return hours <= MAX_HOURS ? Math.round(hours * 60) : undefined;
}

/** "2.5 hr" from seconds. */
export function formatSeconds(seconds: number, locale: string): string {
  return formatPlaytime(Math.round(seconds / 60), locale);
}

const SIZES = ["byte", "kilobyte", "megabyte", "gigabyte", "terabyte"];

/** Windows counts in steps of 1024, the others in steps of 1000. So the number is the
 * same as in the file manager of the system. */
export function formatBytes(bytes: number, locale: string, binary: boolean): string {
  const base = binary ? 1024 : 1000;
  let value = bytes;
  let unit = 0;
  // 999.9 would be shown as 1,000 of the smaller unit.
  while (value >= 999.5 && unit < SIZES.length - 1) {
    value /= base;
    unit += 1;
  }
  return new Intl.NumberFormat(locale, {
    style: "unit",
    unit: SIZES[unit],
    unitDisplay: "short",
    maximumFractionDigits: unit > 2 && value < 100 ? 1 : 0,
  }).format(value);
}
