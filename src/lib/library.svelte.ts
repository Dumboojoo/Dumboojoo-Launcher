import { api, pickFile } from "./api";
import { app } from "./app.svelte";
import { errors, type ErrorAction } from "./errors.svelte";
import { t } from "./i18n.svelte";
import { router } from "./router.svelte";
import { toasts } from "./toasts.svelte";
import type { AppError, Collection, Game, GameFileSuggestion } from "./types";

/** What the add and edit dialog is working on. */
export type Editor =
  { mode: "add"; file: GameFileSuggestion } | { mode: "edit"; game: Game } | undefined;

const CHECK_INTERVAL = 30_000;
/** Long enough that an impatient second click does not start the game twice. */
const LAUNCH_PAUSE = 4000;

function location({ execPath, installDir }: Game): string {
  return `${execPath}|${installDir}`;
}

/** The text of a button that calls openLauncher. */
export function openLabel({ source }: Game): string {
  return source === "steam" ? "storage.openSteam" : "storage.openEpic";
}

class LibraryStore {
  games = $state<Game[]>([]);
  collections = $state<Collection[]>([]);
  editor = $state<Editor>();
  launching = $state<number>();
  /** The game shown large on the home page. */
  selectedId = $state<number>();
  /** Changes whenever something was played, added or removed. */
  readonly activity = $derived(
    this.games.map((game) => `${game.id}:${game.playtimeMinutes}:${game.lastPlayedAt}`).join(),
  );
  #lastCheck = 0;

  game(id: number | undefined): Game | undefined {
    return this.games.find((game) => game.id === id);
  }

  async load() {
    [this.games, this.collections] = await Promise.all([api.listGames(), api.listCollections()]);
  }

  put(game: Game) {
    const index = this.games.findIndex((other) => other.id === game.id);
    if (index === -1) this.games.push(game);
    else this.games[index] = game;
  }

  /** Marks games whose files are gone, for example after a drive was unplugged. */
  async checkFiles() {
    if (Date.now() - this.#lastCheck < CHECK_INTERVAL) return;
    this.#lastCheck = Date.now();
    const paths = new Map(this.games.map((game) => [game.id, location(game)]));
    try {
      const missing = new Set(await api.checkGameFiles());
      for (const game of this.games) {
        // A game that got a new path in the meantime was not part of this check.
        if (paths.get(game.id) === location(game)) game.missing = missing.has(game.id);
      }
    } catch (error) {
      errors.showWithRetry(error, () => {
        this.#lastCheck = 0;
        return this.checkFiles();
      });
    }
  }

  /** Playtimes Steam has counted meanwhile. Problems are only in the log file. */
  async refreshPlaytimes() {
    const changed = await api.refreshPlaytimes().catch(() => []);
    for (const game of changed) this.update(game);
  }

  /** Like `put`, but does not bring back a game that was just removed. */
  update(game: Game) {
    if (this.game(game.id)) this.put(game);
  }

  async startAdding() {
    try {
      const path = await this.#pickGameFile();
      if (!path) return;
      this.editor = { mode: "add", file: await api.inspectGameFile(path) };
    } catch (error) {
      errors.show(error, (shown) => [
        ...this.#openDuplicate(shown),
        { label: "actions.chooseOtherFile", run: () => this.startAdding() },
      ]);
    }
  }

  edit(game: Game) {
    this.editor = { mode: "edit", game };
  }

  async launch(game: Game) {
    if (this.launching !== undefined) return;
    this.launching = game.id;
    try {
      this.put(await api.launchGame(game.id));
      toasts.show(t("game.starting", { game: game.name }));
      setTimeout(() => (this.launching = undefined), LAUNCH_PAUSE);
    } catch (error) {
      this.launching = undefined;
      this.showLaunchError(game, error);
    }
  }

  showLaunchError(game: Game, error: unknown) {
    errors.show(error, (shown) => this.#launchActions(game, shown));
  }

  #launchActions(game: Game, error: AppError): ErrorAction[] {
    if (error.code === "GAME_ALREADY_RUNNING") return [];
    const retry = { label: "actions.retry", run: () => this.launch(game) };
    const relocate = { label: "actions.relocate", run: () => this.relocate(game) };
    const edit = { label: "actions.editGame", run: () => this.edit(this.game(game.id) ?? game) };
    switch (error.cause) {
      case "file_not_found":
        game.missing = true;
        return [relocate, retry];
      case "drive_missing":
        game.missing = true;
        return game.source === "manual" ? [retry, relocate] : [retry];
      case "not_installed":
        game.missing = true;
        return [{ label: openLabel(game), run: () => this.openLauncher(game) }, retry];
      case "wrong_file_type":
      case "windows_file_elsewhere":
        return [relocate];
      case "working_dir_missing":
      case "arguments_invalid":
        return [edit];
      case "elevation_required":
        return app.info?.canRunAsAdmin
          ? [{ label: "actions.startAsAdmin", run: () => this.#launchAsAdmin(game) }]
          : [retry];
      default:
        return [retry];
    }
  }

  async #launchAsAdmin(game: Game) {
    try {
      const updated = await api.updateGame(game.id, {
        name: game.name,
        launchArgs: game.launchArgs,
        workingDir: game.workingDir,
        runAsAdmin: true,
        previousPlaytimeMinutes: game.previousPlaytimeMinutes,
        pictures: {},
      });
      this.put(updated);
      await this.launch(updated);
    } catch (error) {
      errors.showWithRetry(error, () => this.#launchAsAdmin(game), game.name);
    }
  }

  async relocate(game: Game) {
    try {
      const path = await this.#pickGameFile();
      if (!path) return;
      this.put(await api.relocateGame(game.id, path));
      toasts.show(t("game.relocated", { game: game.name }));
    } catch (error) {
      errors.show(error, (shown) => [
        { label: "actions.chooseOtherFile", run: () => this.relocate(game) },
        ...this.#openDuplicate(shown),
      ]);
    }
  }

  async toggleFavorite(game: Game) {
    const favorite = !game.favorite;
    try {
      await api.setFavorite(game.id, favorite);
      const current = this.game(game.id);
      if (current) current.favorite = favorite;
    } catch (error) {
      errors.showWithRetry(error, () => this.toggleFavorite(game), game.name);
    }
  }

  async remove(game: Game) {
    try {
      await api.removeGame(game.id);
      this.games = this.games.filter((other) => other.id !== game.id);
      if (router.page.name === "game" && router.page.id === game.id) router.back();
      toasts.show(t("game.removed", { game: game.name }));
    } catch (error) {
      errors.showWithRetry(error, () => this.remove(game), game.name);
    }
  }

  /** Shows the game in the launcher it belongs to, to install or uninstall it there. */
  async openLauncher(game: Game) {
    try {
      await api.openInLauncher(game.id);
    } catch (error) {
      errors.showWithRetry(error, () => this.openLauncher(game), game.name);
    }
  }

  async openFolder(game: Game) {
    try {
      await api.openGameFolder(game.id);
    } catch (error) {
      errors.show(error, ({ cause }) => {
        const retry = { label: "actions.retry", run: () => this.openFolder(game) };
        const relocate = { label: "actions.relocate", run: () => this.relocate(game) };
        return cause === "file_not_found" && game.source === "manual" ? [relocate, retry] : [retry];
      });
    }
  }

  async setCollections(game: Game, collections: number[]) {
    try {
      await api.setGameCollections(game.id, collections);
      const current = this.game(game.id);
      if (current) current.collections = collections;
    } catch (error) {
      errors.showWithRetry(error, () => this.setCollections(game, collections), game.name);
    }
  }

  /** Returns nothing if the name was refused; the error is already shown then. */
  async createCollection(name: string): Promise<Collection | undefined> {
    try {
      const collection = await api.createCollection(name);
      this.collections.push(collection);
      this.#sortCollections();
      return collection;
    } catch (error) {
      errors.showWithRetry(error, () => this.createCollection(name), name);
    }
  }

  async renameCollection(id: number, name: string): Promise<boolean> {
    try {
      const renamed = await api.renameCollection(id, name);
      this.collections = this.collections.map((other) => (other.id === id ? renamed : other));
      this.#sortCollections();
      return true;
    } catch (error) {
      errors.showWithRetry(error, () => this.renameCollection(id, name), name);
      return false;
    }
  }

  async deleteCollection(id: number) {
    try {
      await api.deleteCollection(id);
      this.collections = this.collections.filter((other) => other.id !== id);
      for (const game of this.games) {
        game.collections = game.collections.filter((other) => other !== id);
      }
    } catch (error) {
      errors.showWithRetry(
        error,
        () => this.deleteCollection(id),
        this.collections.find((other) => other.id === id)?.name,
      );
    }
  }

  #sortCollections() {
    this.collections.sort((a, b) => a.name.localeCompare(b.name));
  }

  #pickGameFile() {
    return pickFile(t("add.pickTitle"), t("add.fileType"), app.info?.gameFileExtensions ?? []);
  }

  #openDuplicate(error: AppError): ErrorAction[] {
    const id = Number(error.params["gameId"]);
    if (error.code !== "GAME_DUPLICATE" || !this.game(id)) return [];
    return [{ label: "actions.openExisting", run: () => router.go({ name: "game", id }) }];
  }
}

export const library = new LibraryStore();
