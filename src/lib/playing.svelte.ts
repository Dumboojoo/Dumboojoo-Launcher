import { listen } from "@tauri-apps/api/event";
import { api } from "./api";
import { t } from "./i18n.svelte";
import { library } from "./library.svelte";
import { toasts } from "./toasts.svelte";
import type { Game, Running } from "./types";

const TICK = 20_000;

/** Which games are running right now. Rust watches them and reports every change. */
class PlayingStore {
  #running = $state<Running[]>([]);
  #now = $state(Date.now() / 1000);

  async start() {
    await listen<{ running: Running[]; changed: Game[] }>("playing", ({ payload }) => {
      this.#set(payload.running);
      for (const game of payload.changed) library.update(game);
    });
    await listen<number>("not-measured", ({ payload }) => {
      const game = library.game(payload);
      if (game) toasts.show(t("game.notMeasured", { game: game.name }), true);
    });
    this.#set(await api.runningGames());
    setInterval(() => {
      if (this.#running.length > 0) this.#now = Date.now() / 1000;
    }, TICK);
  }

  #set(running: Running[]) {
    this.#now = Date.now() / 1000;
    this.#running = running;
  }

  /** The first running game. */
  get current(): Running | undefined {
    return this.#running[0];
  }

  has(id: number): boolean {
    return this.#running.some(({ gameId }) => gameId === id);
  }

  /** Whole minutes since the start, `undefined` if the game is not running. */
  minutes(id: number): number | undefined {
    const running = this.#running.find(({ gameId }) => gameId === id);
    return running && Math.max(0, Math.floor((this.#now - running.startedAt) / 60));
  }
}

export const playing = new PlayingStore();
