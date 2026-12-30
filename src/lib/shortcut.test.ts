import { describe, expect, it } from "vitest";
import { readShortcut, shortcutNames } from "./shortcut";

const event = (code: string, key: string, held = "") => ({
  code,
  key,
  ctrlKey: held.includes("c"),
  altKey: held.includes("a"),
  shiftKey: held.includes("s"),
  metaKey: held.includes("m"),
});

describe("readShortcut", () => {
  it("waits for the main key", () => {
    expect(readShortcut(event("ControlLeft", "Control", "c"), "windows")).toBe("waiting");
  });

  it("puts the parts in a fixed order", () => {
    expect(readShortcut(event("Space", " ", "sc"), "windows")).toBe("Control+Shift+Space");
    expect(readShortcut(event("F9", "F9", "a"), "linux")).toBe("Alt+F9");
    expect(readShortcut(event("Digit1", "!", "ms"), "macos")).toBe("Shift+Super+Digit1");
  });

  it("goes by the printed letter, except on macOS", () => {
    // The key right of T on a German keyboard.
    expect(readShortcut(event("KeyY", "z", "c"), "windows")).toBe("Control+KeyZ");
    expect(readShortcut(event("KeyY", "z", "m"), "macos")).toBe("unusable");
    expect(readShortcut(event("KeyG", "g", "m"), "macos")).toBe("Super+KeyG");
    // Option types another sign.
    expect(readShortcut(event("KeyG", "©", "a"), "macos")).toBe("Alt+KeyG");
  });

  it("refuses keys that are needed for typing", () => {
    expect(readShortcut(event("KeyG", "G", "s"), "windows")).toBe("unusable");
    expect(readShortcut(event("Minus", "ß", "c"), "windows")).toBe("unusable");
  });
});

it("names the keys like the keyboard does", () => {
  const t = (key: string) => key;
  expect(shortcutNames("Control+Alt+KeyG", "windows", t)).toEqual(["keys.control", "Alt", "G"]);
  expect(shortcutNames("Super+Shift+Space", "macos", t)).toEqual([
    "Cmd",
    "keys.shift",
    "keys.space",
  ]);
});
