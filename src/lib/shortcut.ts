export type System = "windows" | "macos" | "linux";

type Keys = Pick<KeyboardEvent, "code" | "key" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey">;

const MODIFIERS = ["Control", "Alt", "AltGraph", "Shift", "Meta", "OS"];

/** The main key in the form Rust understands, `undefined` if it cannot be used. */
function mainKey({ code, key }: Keys, system: System): string | undefined {
  const printed = /^[a-z]$/i.test(key) ? `Key${key.toUpperCase()}` : undefined;
  if (/^Key[A-Z]$/.test(code) || printed) {
    // Windows and Linux go by what is printed on a key, macOS by where it is. On a
    // German keyboard Y and Z would be mixed up there.
    if (system !== "macos") return printed;
    return printed === undefined || printed === code ? code : undefined;
  }
  return /^(Digit\d|F\d{1,2}|Space|Arrow(Up|Down|Left|Right))$/.test(code) ? code : undefined;
}

/** `"waiting"` as long as only keys like Ctrl are held. */
export function readShortcut(event: Keys, system: System): string | "waiting" | "unusable" {
  if (MODIFIERS.includes(event.key)) return "waiting";
  const main = mainKey(event, system);
  if (!main || !(event.ctrlKey || event.altKey || event.metaKey)) return "unusable";
  return [
    event.ctrlKey && "Control",
    event.altKey && "Alt",
    event.shiftKey && "Shift",
    event.metaKey && "Super",
    main,
  ]
    .filter(Boolean)
    .join("+");
}

/** The names on the keys. `t` translates the ones that differ between languages. */
export function shortcutNames(keys: string, system: System, t: (key: string) => string): string[] {
  const mac = system === "macos";
  const names: Record<string, string> = {
    Control: mac ? "Ctrl" : t("keys.control"),
    Alt: mac ? "Option" : "Alt",
    Shift: t("keys.shift"),
    Super: mac ? "Cmd" : system === "windows" ? "Win" : "Super",
    Space: t("keys.space"),
    ArrowUp: "↑",
    ArrowDown: "↓",
    ArrowLeft: "←",
    ArrowRight: "→",
  };
  return keys.split("+").map((key) => names[key] ?? key.replace(/^(Key|Digit)/, ""));
}
