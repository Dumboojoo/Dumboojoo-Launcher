import { listen } from "@tauri-apps/api/event";
import { api, themeUrl } from "./api";
import { i18n } from "./i18n.svelte";
import type { ThemeLook } from "./types";

const FONT = "Theme Font";

/** What mods change in every window: the theme and more languages. */
class Look {
  theme = $state.raw<ThemeLook | null>(null);
  #font: FontFace | undefined;
  #variables: string[] = [];
  #turn = 0;

  async start() {
    await listen("mods-changed", () => this.load());
  }

  async load() {
    const turn = ++this.#turn;
    const { theme, languages } = await api.modLook();
    if (turn !== this.#turn) return;
    i18n.setPacks(languages);
    this.theme = theme;
    this.#apply(theme);
  }

  /** Every value was checked in Rust. */
  #apply(theme: ThemeLook | null) {
    const { style } = document.documentElement;
    const variables = { ...theme?.variables };

    if (this.#font) document.fonts.delete(this.#font);
    this.#font = undefined;
    if (theme?.font) {
      this.#font = new FontFace(FONT, `url("${themeUrl("font", theme.font.stamp)}")`, {
        weight: "100 900",
      });
      document.fonts.add(this.#font);
      const others = variables["--dl-font"] ?? "var(--dl-font-default)";
      variables["--dl-font"] = `"${FONT}", ${others}`;
    }
    if (theme?.background) {
      const url = themeUrl("background", theme.background.stamp);
      variables["--dl-background"] = `url("${url}")`;
      variables["--dl-background-shade"] = `${Math.round(theme.shade * 100)}%`;
    }

    for (const name of this.#variables) if (!(name in variables)) style.removeProperty(name);
    for (const [name, value] of Object.entries(variables)) style.setProperty(name, value);
    this.#variables = Object.keys(variables);
    // Lists and scroll bars that belong to the system.
    style.colorScheme = theme?.light ? "light" : "dark";
  }
}

export const look = new Look();
