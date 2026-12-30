import { SvelteSet } from "svelte/reactivity";
import { api } from "./api";
import { errors } from "./errors.svelte";
import { i18n, tCount } from "./i18n.svelte";
import { library } from "./library.svelte";
import { online } from "./online.svelte";
import { router } from "./router.svelte";
import { toasts } from "./toasts.svelte";
import type { ImportPreview, ImportProgress, ImportReport, LauncherId } from "./types";

/** Importing from another launcher: search, choose, import, show what went wrong. */
class Importer {
  /** Whether the choice between the launchers and a single file is open. */
  choosing = $state(false);
  source = $state<LauncherId>();
  preview = $state<ImportPreview>();
  readonly selected = new SvelteSet<string>();
  /** Also while the list of another account is being fetched. */
  scanning = $state(false);
  account = $state<string | null>(null);
  progress = $state<ImportProgress>();
  report = $state<ImportReport>();
  #run = 0;

  get busy(): boolean {
    return this.progress !== undefined;
  }

  /** Playtimes belong to an account, so with several ones the user has to pick. */
  get needsAccount(): boolean {
    return (this.preview?.accounts.length ?? 0) > 1 && !this.account;
  }

  async start(source: LauncherId, account: string | null = null) {
    const run = ++this.#run;
    const again = this.source === source && this.preview !== undefined;
    this.choosing = false;
    this.source = source;
    this.report = undefined;
    if (!again) this.preview = undefined;
    this.scanning = true;
    try {
      const preview = await api.scanSource(source, account);
      // Closed or started again in the meantime.
      if (run !== this.#run) return;
      preview.games.sort((a, b) => a.name.localeCompare(b.name, i18n.locale));
      this.preview = preview;
      this.account = preview.account;
      const kept = again ? [...this.selected] : undefined;
      this.selected.clear();
      for (const { sourceId } of preview.games) {
        if (!kept || kept.includes(sourceId)) this.selected.add(sourceId);
      }
    } catch (error) {
      if (run !== this.#run) return;
      this.close();
      errors.show(error, () => [
        { label: "actions.retry", run: () => this.start(source, account) },
      ]);
    } finally {
      if (run === this.#run) this.scanning = false;
    }
  }

  toggle(id: string) {
    if (!this.selected.delete(id)) this.selected.add(id);
  }

  toggleAll() {
    const games = this.preview?.games ?? [];
    const all = this.selected.size === games.length;
    this.selected.clear();
    if (!all) for (const { sourceId } of games) this.selected.add(sourceId);
  }

  async run() {
    const { source, account } = this;
    const chosen = Object.fromEntries(
      (this.preview?.games ?? [])
        .filter(({ sourceId }) => this.selected.has(sourceId))
        .map(({ sourceId, name }) => [sourceId, name]),
    );
    const total = Object.keys(chosen).length;
    if (!source || total === 0 || this.busy || this.scanning || this.needsAccount) return;
    this.progress = { done: 0, total };
    try {
      const report = await api.importGames(source, account, chosen, (progress) => {
        if (this.progress) this.progress = progress;
      });
      await library.load();
      if (report.imported > 0) {
        void online.loadMissing();
        toasts.show(tCount("import.done", report.imported));
        router.go({ name: "library" });
      }
      if (report.problems.length > 0) this.report = report;
      else this.close();
    } catch (error) {
      errors.show(error, () => [{ label: "actions.retry", run: () => this.run() }]);
    } finally {
      this.progress = undefined;
    }
  }

  close() {
    this.#run++;
    this.source = undefined;
    this.preview = undefined;
    this.report = undefined;
    this.selected.clear();
    this.account = null;
    this.scanning = false;
  }
}

export const importer = new Importer();
