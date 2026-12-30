import { api } from "./api";
import { app } from "./app.svelte";
import { big } from "./big.svelte";
import { errors } from "./errors.svelte";
import { t } from "./i18n.svelte";
import { playing } from "./playing.svelte";
import { toasts } from "./toasts.svelte";
import type { NewVersion } from "./types";

const DAY = 24 * 60 * 60 * 1000;

/** New versions of the app itself. Rust checks, downloads and installs. */
class UpdateStore {
  enabled = $state(true);
  found = $state<NewVersion>();
  busy = $state<"check" | "download" | "install">();
  /** From 0 to 1, `undefined` if nobody knows the size. */
  progress = $state<number>();
  /** The last check found nothing. */
  newest = $state(false);
  #asking = $state<"quietly" | "wanted">();
  #started = false;

  /** Nobody is interrupted: a dialog that was not asked for waits until the game is over. */
  readonly open = $derived(
    this.found !== undefined &&
      (this.busy === "download" ||
        this.busy === "install" ||
        this.#asking === "wanted" ||
        (this.#asking === "quietly" && !big.open && !playing.current)),
  );

  async start(enabled: boolean) {
    if (this.#started) return;
    this.#started = true;
    this.enabled = enabled;
    try {
      const version = await api.finishedUpdate();
      if (version) toasts.show(t("updates.finished", { version }), true);
    } catch (error) {
      errors.show(error, () => this.#helpers());
    }
    if (!app.info?.canUpdate) return;
    const look = () => void (this.enabled && this.#lookQuietly());
    look();
    setInterval(look, DAY);
  }

  /** Without a connection everything goes on as usual. Problems are only in the log file. */
  async #lookQuietly() {
    if (this.busy || this.#asking) return;
    this.busy = "check";
    const known = this.found?.version;
    const found = await api.checkForUpdate().catch(() => undefined);
    this.busy = undefined;
    if (found === undefined) return;
    this.found = found ?? undefined;
    // "Later" counts for this version until the next start.
    if (found && found.version !== known) this.#asking = "quietly";
  }

  async check() {
    if (this.busy) return;
    this.busy = "check";
    this.newest = false;
    try {
      this.found = (await api.checkForUpdate()) ?? undefined;
      this.newest = !this.found;
      if (this.found) this.#asking = "wanted";
    } catch (error) {
      errors.show(error, () => [
        { label: "actions.retry", run: () => this.check() },
        { label: "updates.openPage", run: () => this.openPage() },
      ]);
    } finally {
      this.busy = undefined;
    }
  }

  async install() {
    if (this.busy) return;
    this.busy = "download";
    this.progress = undefined;
    try {
      // After the last step the app closes, so there is nothing to do if it works.
      const done = await api.installUpdate(({ done, total }) => {
        this.progress = total ? Math.min(1, done / total) : undefined;
        if (total && done >= total && this.busy === "download") this.busy = "install";
      });
      if (!done) this.busy = undefined;
    } catch (error) {
      this.busy = undefined;
      this.#asking = undefined;
      errors.show(error, ({ cause }) =>
        cause === "game_running"
          ? [{ label: "actions.retry", run: () => this.install() }]
          : [{ label: "actions.retry", run: () => this.install() }, ...this.#helpers()],
      );
    }
  }

  #helpers() {
    return [{ label: "updates.openPage", run: () => this.openPage() }];
  }

  stop() {
    api.stopUpdate().catch((error) => errors.show(error));
  }

  later() {
    if (this.busy === "download") this.stop();
    if (this.busy !== "install") this.#asking = undefined;
  }

  async openPage() {
    try {
      await api.openDownloadPage();
      this.#asking = undefined;
    } catch (error) {
      errors.showWithRetry(error, () => this.openPage());
    }
  }

  async setEnabled(enabled: boolean) {
    const previous = this.enabled;
    this.enabled = enabled;
    try {
      await api.setCheckUpdates(enabled);
    } catch (error) {
      this.enabled = previous;
      errors.showWithRetry(error, () => this.setEnabled(enabled));
    }
  }
}

export const updates = new UpdateStore();
