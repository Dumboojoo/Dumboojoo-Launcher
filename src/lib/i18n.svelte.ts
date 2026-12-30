import { APP_NAME, AUTHOR } from "./brand";
import { isLocale, usableTexts } from "./pack";
import { fill, lookup, type Messages, type Params } from "./translate";
import type { LanguagePack } from "./types";

/** A new language only needs a new file in this folder, or in a mod. */
const files = import.meta.glob<Messages>("../locales/*.json", { eager: true, import: "default" });

const builtIn = new Map(
  Object.entries(files).map(([path, messages]) => [
    path.replace(/^.*\/(.+)\.json$/, "$1"),
    messages,
  ]),
);

const FALLBACK = "en";

class I18n {
  #languages = $state.raw(builtIn);
  /** Stays, even while the mod with this language is switched off. */
  #wanted = $state(FALLBACK);

  readonly locale = $derived(this.#languages.has(this.#wanted) ? this.#wanted : FALLBACK);

  readonly available = $derived(
    [...this.#languages].map(([code, messages]) => ({
      code,
      name: lookup(messages, "language.name") ?? code,
    })),
  );

  /** The best match for the system language. */
  suggested(): string {
    for (const wanted of navigator.languages) {
      const short = wanted.split("-")[0] ?? "";
      if (this.#languages.has(wanted)) return wanted;
      if (this.#languages.has(short)) return short;
    }
    return FALLBACK;
  }

  use(code: string) {
    this.#wanted = code;
    document.documentElement.lang = this.locale;
  }

  /** Languages from mods. They can add to the ones of the app, but not replace them. */
  setPacks(packs: LanguagePack[]) {
    const original = builtIn.get(FALLBACK) ?? {};
    const more = packs
      .filter(({ code }) => !builtIn.has(code) && isLocale(code))
      .map(({ code, messages }) => [code, usableTexts(messages, original)] as const);
    this.#languages = new Map([...builtIn, ...more]);
    document.documentElement.lang = this.locale;
  }

  find(key: string, params: Params = {}): string | undefined {
    const text =
      lookup(this.#languages.get(this.locale) ?? {}, key) ??
      lookup(builtIn.get(FALLBACK) ?? {}, key);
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
