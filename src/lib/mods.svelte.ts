import { listen } from "@tauri-apps/api/event";
import { api } from "./api";
import { errors } from "./errors.svelte";
import { router } from "./router.svelte";
import { toasts } from "./toasts.svelte";
import type { ModInfo, ModList, ModPanel, ModPlace } from "./types";

/** After this time with mods, the interface has shown that it works. */
const DRAWN = 500;
/** After this time, a start counts as finished. */
const SETTLED = 3000;

class ModStore {
  list = $state<ModInfo[]>([]);
  safeMode = $state<ModList["safeMode"]>(null);
  /** The areas for the page that is open. */
  panels = $state<ModPanel[]>([]);
  /** The mod the user is asked about. */
  asking = $state<ModInfo>();

  #view: { place: ModPlace; game: number | null } | undefined;
  /** One after the other, otherwise a page that was left could win. */
  #showing: Promise<unknown> = Promise.resolve();
  #reported = new Set<string>();

  async start() {
    await listen("mods-changed", () => {
      this.load().catch((error) => errors.show(error));
    });
    await listen<ModPanel>("mod-panel", ({ payload }) => this.#put(payload));
    await listen<{ name: string; text: string }>("mod-note", ({ payload }) =>
      toasts.show(`${payload.name}: ${payload.text}`, true),
    );
    await this.load();
    if (this.safeMode === "crashed") this.#explainPause();
    this.#settle();
  }

  async load() {
    const { mods, safeMode } = await api.listMods();
    this.list = mods;
    this.safeMode = safeMode;
    // Whatever still runs draws its area again.
    this.panels = [];
    this.#show();
    this.#report();
  }

  #explainPause() {
    const error = { code: "MODS_PAUSED", cause: "start_unfinished", params: {}, details: "" };
    errors.show(error, () => [
      { label: "actions.openSettings", run: () => router.go({ name: "settings" }) },
    ]);
  }

  #settle() {
    const tell = (finished: boolean) =>
      api.modsReady(finished).catch((error) => errors.show(error));
    setTimeout(() => tell(false), DRAWN);
    setTimeout(() => tell(true), SETTLED);
  }

  /** The settings show problems next to the mod. Everywhere else they need a message. */
  #report() {
    for (const mod of this.list) {
      const { problem, id } = mod;
      if (!mod.enabled || !problem || !id) continue;
      const key = `${mod.folder}|${problem.cause}|${problem.details}`;
      if (this.#reported.has(key)) continue;
      this.#reported.add(key);
      if (router.page.name === "settings") continue;
      const retry = { label: "actions.retry", run: () => this.enable(mod) };
      const settings = {
        label: "actions.openSettings",
        run: () => router.go({ name: "settings" }),
      };
      errors.show(problem, () => (mod.status === "stopped" ? [retry, settings] : [settings]));
    }
  }

  open(place: ModPlace, game: number | null) {
    const view = { place, game };
    this.#view = view;
    this.panels = this.panels.filter((panel) => panel.place === place && panel.game === game);
    this.#show();
    return () => {
      if (this.#view !== view) return;
      this.#view = undefined;
      this.panels = [];
      this.#show();
    };
  }

  #show() {
    const view = this.#view;
    this.#showing = this.#showing
      .then(() => api.showModPanels(view?.place ?? null, view?.game ?? null))
      .catch((error) => errors.show(error));
  }

  #put(panel: ModPanel) {
    const view = this.#view;
    if (view?.place !== panel.place || view.game !== panel.game) return;
    const index = this.panels.findIndex((other) => other.mod === panel.mod);
    if (index === -1) this.panels.push(panel);
    else this.panels[index] = panel;
    this.panels.sort((a, b) => a.mod.localeCompare(b.mod));
  }

  click(panel: ModPanel, action: number) {
    api.clickModButton(panel.mod, action).catch((error) => errors.show(error));
  }

  /** Themes and languages can do nothing on their own, so only scripts need a question. */
  async switchOn(mod: ModInfo) {
    if (mod.hasScript) this.asking = mod;
    else await this.enable(mod);
  }

  async enable(mod: ModInfo) {
    if (!mod.id) return;
    this.#reported.clear();
    try {
      await api.enableMod(mod.id, mod.permissions, mod.hasScript);
    } catch (error) {
      errors.showWithRetry(error, () => this.enable(mod), mod.name);
    }
  }

  async disable(mod: ModInfo) {
    if (!mod.id) return;
    try {
      await api.disableMod(mod.id);
    } catch (error) {
      errors.showWithRetry(error, () => this.disable(mod), mod.name);
    }
  }

  async remove(mod: ModInfo) {
    try {
      await api.removeMod(mod.folder);
    } catch (error) {
      errors.showWithRetry(error, () => this.remove(mod), mod.name);
    }
  }

  /** Resolves to `undefined` if it did not work; the error is already shown then. */
  async install(path: string): Promise<{ mod: ModInfo; replaced: boolean } | undefined> {
    try {
      const { id, replaced } = await api.installMod(path);
      await this.load();
      const mod = this.list.find((mod) => mod.id === id);
      return mod && { mod, replaced };
    } catch (error) {
      errors.showWithRetry(error, () => this.install(path));
    }
  }

  async setSafeMode(enabled: boolean) {
    try {
      await api.setSafeMode(enabled);
      if (!enabled) this.#settle();
    } catch (error) {
      errors.showWithRetry(error, () => this.setSafeMode(enabled));
    }
  }
}

export const mods = new ModStore();
