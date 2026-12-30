import { api } from "./api";
import { errors } from "./errors.svelte";
import { library } from "./library.svelte";
import { needsFolder } from "./sizes";
import type { AppError, Drive, Game } from "./types";

/** How much space games take up. Measuring runs in the background. */
class SizeStore {
  drives = $state<Drive[]>([]);
  progress = $state<{ done: number; total: number }>();
  /** Games that could not be measured. */
  problems = $state<Record<number, AppError>>({});
  /** Games to measure on their own. The first one is being measured. */
  measuring = $state<number[]>([]);
  /** The single game whose folder is being asked for. */
  asking = $state<Game>();

  async loadDrives() {
    this.drives = await api.listDrives();
  }

  /** Measures whatever is unknown or older than a day, or everything `again`. */
  async measureAll(again = false) {
    if (this.progress) return;
    this.progress = { done: 0, total: 0 };
    try {
      await this.loadDrives();
      const problems = await api.measureSizes(again, ({ done, total, game }) => {
        this.progress = { done, total };
        if (game) library.update(game);
      });
      this.problems = Object.fromEntries(problems.map(({ gameId, error }) => [gameId, error]));
      await this.loadDrives();
    } catch (error) {
      errors.showWithRetry(error, () => this.measureAll(again));
    } finally {
      this.progress = undefined;
    }
  }

  async measure(game: Game) {
    if (needsFolder(game)) {
      this.asking = game;
      return;
    }
    // A game whose folder changes while it is measured has to be measured again.
    if (this.measuring.lastIndexOf(game.id) > 0) return;
    this.measuring.push(game.id);
    if (this.measuring.length > 1) return;
    for (let id = this.measuring[0]; id !== undefined; id = this.measuring[0]) {
      await this.#measureOne(id);
      this.measuring.shift();
    }
  }

  async #measureOne(id: number) {
    const game = library.game(id);
    if (!game) return;
    try {
      library.update(await api.measureSize(id));
      delete this.problems[id];
      await this.loadDrives();
    } catch (error) {
      errors.showWithRetry(error, () => this.measure(library.game(id) ?? game), game.name);
    }
  }
}

export const sizes = new SizeStore();
