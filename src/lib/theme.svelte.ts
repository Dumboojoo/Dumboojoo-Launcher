import { api } from "./api";
import { pictureOf } from "./artwork";
import { look } from "./look.svelte";
import type { Colors, Game } from "./types";

const VARIABLES = {
  "--dl-game-accent": "accent",
  "--dl-game-glow": "glow",
  "--dl-game-tint": "tint",
} as const;

/** Colours the interface like the cover of the selected game. */
class Theme {
  enabled = $state(true);
  #known = new Map<string, Colors | null>();
  #turn = 0;

  /** Without a game, or if its cover has no clear colour, everything stays neutral. */
  async show(game: Game | undefined) {
    const turn = ++this.#turn;
    const picture = game && (pictureOf(game, "cover") ?? pictureOf(game, "hero"));
    // The colours of a theme were chosen together, a cover would only disturb them.
    const allowed = this.enabled && look.theme?.coverColors !== false;
    if (!allowed || !game || !picture) return this.#apply(null);
    if (!this.#known.has(picture)) {
      // Colours are decoration, so a problem with them is only in the log file.
      const colors = await api.gameColors(game.id).catch(() => null);
      this.#known.set(picture, colors);
      // Another game was selected in the meantime.
      if (turn !== this.#turn) return;
    }
    this.#apply(this.#known.get(picture) ?? null);
  }

  #apply(colors: Colors | null) {
    const { style } = document.documentElement;
    for (const [variable, name] of Object.entries(VARIABLES)) {
      if (colors) style.setProperty(variable, colors[name]);
      else style.removeProperty(variable);
    }
  }
}

export const theme = new Theme();
