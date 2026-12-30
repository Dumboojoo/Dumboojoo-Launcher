import { flatten, lookup, type Messages } from "./translate";

const PLURAL = /\.(zero|one|two|few|many|other)$/;

/** Whatever the user decides by stays in the words of the app. */
const FIXED = /^mods\.(asks|enable|from|limits|permissions|safe|wants)/;

function placeholders(text: string): string {
  return [...new Set(text.match(/\{\w+\}/g))].sort().join();
}

function put(messages: Messages, key: string, text: string) {
  const parts = key.split(".");
  const last = parts.pop() ?? key;
  let node = messages;
  for (const part of parts) node = (node[part] ??= {}) as Messages;
  node[last] = text;
}

/**
 * The usable texts of a language pack. A text must have the same placeholders as the
 * original. So `{app}` stays where it is, and nobody can leave out the name of a game.
 * What is missing falls back to the original later.
 */
export function usableTexts(pack: Messages, original: Messages): Messages {
  const usable: Messages = {};
  for (const key of flatten(pack)) {
    if (FIXED.test(key)) continue;
    const text = lookup(pack, key) ?? "";
    // Some languages have more plural forms than the original.
    const model = lookup(original, key) ?? lookup(original, key.replace(PLURAL, ".other"));
    if (text.trim() === "" || model === undefined) continue;
    if (placeholders(text) === placeholders(model)) put(usable, key, text);
  }
  return usable;
}

/** Dates and numbers need a language the system can work with. */
export function isLocale(code: string): boolean {
  try {
    return Intl.getCanonicalLocales(code).length === 1;
  } catch {
    return false;
  }
}
