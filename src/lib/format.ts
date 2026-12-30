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
