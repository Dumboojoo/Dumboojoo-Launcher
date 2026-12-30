import { APP_NAME, AUTHOR } from "./brand";
import { fill, lookup, type Messages, type Params } from "./translate";

/** A new language only needs a new file in this folder. */
const files = import.meta.glob<Messages>("../locales/*.json", { eager: true, import: "default" });

const languages = new Map(
  Object.entries(files).map(([path, messages]) => [
    path.replace(/^.*\/(.+)\.json$/, "$1"),
    messages,
  ]),
);

const FALLBACK = "en";

class I18n {
  locale = $state(FALLBACK);

  readonly available = [...languages].map(([code, messages]) => ({
    code,
    name: lookup(messages, "language.name") ?? code,
  }));

  /** The best match for the system language. */
  suggested(): string {
    for (const wanted of navigator.languages) {
      const short = wanted.split("-")[0] ?? "";
      if (languages.has(wanted)) return wanted;
      if (languages.has(short)) return short;
    }
    return FALLBACK;
  }

  use(code: string) {
    this.locale = languages.has(code) ? code : FALLBACK;
    document.documentElement.lang = this.locale;
  }

  find(key: string, params: Params = {}): string | undefined {
    const text =
      lookup(languages.get(this.locale) ?? {}, key) ?? lookup(languages.get(FALLBACK) ?? {}, key);
    // The name comes last, so nothing can replace it.
    return text === undefined
      ? undefined
      : fill(text, { ...params, app: APP_NAME, author: AUTHOR });
  }
}

export const i18n = new I18n();

export function t(key: string, params?: Params): string {
  return i18n.find(key, params) ?? key;
}

/** Picks `<key>.one`, `<key>.other` and so on, as the language needs it. */
export function tCount(key: string, count: number): string {
  const form = new Intl.PluralRules(i18n.locale).select(count);
  const params = { count: new Intl.NumberFormat(i18n.locale).format(count) };
  return i18n.find(`${key}.${form}`, params) ?? t(`${key}.other`, params);
}
