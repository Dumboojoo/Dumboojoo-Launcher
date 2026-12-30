import { api } from "./api";
import { dialogs } from "./dialogs.svelte";
import { errors } from "./errors.svelte";
import { library } from "./library.svelte";

export type Layer = "detail" | "dice" | "menu";

/** The full-screen mode for controllers. */
class BigStore {
  open = $state(false);
  layer = $state<Layer>();
  /** The game whose cover has the focus. */
  gameId = $state<number>();
  /** The mouse is only visible while it moves. */
  pointer = $state(false);

  readonly game = $derived(library.game(this.gameId));

  async enter() {
    // What was typed into a dialog must not get lost.
    if (this.open || dialogs.open) return;
    try {
      await api.setBigScreen(true);
      this.layer = undefined;
      this.pointer = false;
      this.open = true;
    } catch (error) {
      errors.show(error);
    }
  }

  async leave() {
    this.open = false;
    this.layer = undefined;
    try {
      await api.setBigScreen(false);
    } catch (error) {
      errors.show(error);
    }
  }

  usePointer(visible: boolean) {
    this.pointer = visible;
  }
}

export const big = new BigStore();
