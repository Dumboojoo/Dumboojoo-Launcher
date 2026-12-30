import { describe, expect, it } from "vitest";
import en from "../locales/en.json";
import { isLocale, usableTexts } from "./pack";
import { flatten, lookup } from "./translate";

const original = {
  hello: "Hello from {app}",
  games: { one: "{count} game", other: "{count} games" },
  plain: "Plain",
};

describe("usableTexts", () => {
  it("keeps texts that fit", () => {
    const pack = { hello: "{app} dit bonjour", plain: "Simple" };
    expect(usableTexts(pack, original)).toEqual(pack);
  });

  it("drops texts that lose or invent something", () => {
    const pack = {
      hello: "Bonjour de Super Launcher",
      games: { one: "{count} {name}", other: "{count} jeux" },
      plain: " ",
      unknown: "?",
    };
    expect(usableTexts(pack, original)).toEqual({ games: { other: "{count} jeux" } });
  });

  it("allows more plural forms", () => {
    const pack = { games: { few: "{count} gry", many: "{count} gier" } };
    expect(usableTexts(pack, original)).toEqual(pack);
  });

  it("is not confused by special names", () => {
    const pack = JSON.parse('{ "__proto__": { "plain": "x" }, "constructor": { "name": "y" } }');
    expect(flatten(usableTexts(pack, original))).toEqual([]);
    expect(({} as Record<string, unknown>)["plain"]).toBeUndefined();
  });

  it("keeps every original text", () => {
    const same = usableTexts(en, en);
    const left = flatten(en).filter((key) => lookup(same, key) !== lookup(en, key));
    expect(left.every((key) => key.startsWith("mods."))).toBe(true);
  });

  it("leaves the question about permissions alone", () => {
    const mods = { permissions: { games: "Nothing" }, wantsNothing: "Fine", title: "Extras" };
    expect(usableTexts({ mods }, en)).toEqual({ mods: { title: "Extras" } });
  });
});

describe("isLocale", () => {
  it("knows what the system can work with", () => {
    expect(["fr", "pt-BR", "zh-Hant"].every(isLocale)).toBe(true);
    expect(["fr-a1b", "", "x"].some(isLocale)).toBe(false);
  });
});
