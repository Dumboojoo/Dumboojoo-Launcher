import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import de from "../locales/de.json";
import en from "../locales/en.json";
import { APP_NAME } from "./brand";
import { fill, flatten, lookup, type Messages } from "./translate";

const languages: Record<string, Messages> = { de, en };
const keys = flatten(en);

function sources(folder: string): string[] {
  return readdirSync(folder, { withFileTypes: true }).flatMap((entry) => {
    const path = join(folder, entry.name);
    if (entry.isDirectory()) return sources(path);
    return /\.(svelte|ts)$/.test(path) && !path.endsWith(".test.ts")
      ? [readFileSync(path, "utf8")]
      : [];
  });
}

describe("language files", () => {
  it("contain the same keys", () => {
    expect(flatten(de).sort()).toEqual([...keys].sort());
  });

  it("use the same placeholders", () => {
    const placeholders = (text = "") => (text.match(/\{\w+\}/g) ?? []).sort();
    for (const key of keys) {
      expect(placeholders(lookup(de, key)), key).toEqual(placeholders(lookup(en, key)));
    }
  });

  it("never contain the fixed name themselves", () => {
    for (const messages of Object.values(languages)) {
      expect(JSON.stringify(messages)).not.toContain(APP_NAME);
    }
  });

  it("have a text for every key used in the code", () => {
    const code = sources("src").join("\n");
    const used = [...code.matchAll(/(?:\bt|label:|label=\{t)\(?\s*"([a-z]\w*(?:\.\w+)+)"/g)];
    expect(used.length).toBeGreaterThan(50);
    for (const [, key] of used) expect(keys, key).toContain(key);
  });

  it("explain every error Rust can report", () => {
    const rust = readFileSync("src-tauri/src/errors/mod.rs", "utf8");
    const variants = (name: string) => {
      const body = rust.match(new RegExp(`pub enum ${name} \\{([^}]*)\\}`))?.[1] ?? "";
      return [...body.matchAll(/^ {4}([A-Z]\w+),/gm)].map(([, variant]) =>
        (variant ?? "").replace(/(?<=[a-z])(?=[A-Z])/g, "_").toLowerCase(),
      );
    };
    const codes = variants("ErrorCode");
    const causes = variants("Cause").filter((cause) => cause !== "self_explanatory");
    expect(codes.length).toBeGreaterThan(10);
    expect(causes.length).toBeGreaterThan(10);
    for (const code of codes) expect(keys).toContain(`errors.codes.${code.toUpperCase()}`);
    for (const cause of causes) {
      expect(keys).toContain(`errors.causes.${cause}`);
      expect(keys).toContain(`errors.hints.${cause}`);
    }
  });
});

describe("fill", () => {
  it("replaces known placeholders only", () => {
    expect(fill("{game} is {state}", { game: "Pong" })).toBe("Pong is {state}");
  });

  it("does not fill in placeholders that come from a value", () => {
    expect(fill("{game}", { game: "{app}", app: "x" })).toBe("{app}");
  });
});
