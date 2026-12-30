import { api } from "./api";
import { errors } from "./errors.svelte";
import { tCount } from "./i18n.svelte";
import { library } from "./library.svelte";
import { toasts } from "./toasts.svelte";
import type { KeyStatus } from "./types";

/** Pictures from SteamGridDB: whether they are wanted, and the search for missing ones. */
class OnlineStore {
  enabled = $state(false);
  key = $state<KeyStatus>({ present: false, onlyThisSession: false });
  #searching = false;
  #again = false;

  /** Whether suggestions can be shown. */
  get ready(): boolean {
    return this.enabled && this.key.present;
  }

  async start(enabled: boolean) {
    this.enabled = enabled;
    // The key store is only asked if somebody wants to use it.
    if (!enabled) return;
    await this.loadKey();
    await this.loadMissing();
  }

  async loadKey() {
    this.key = await api.artworkKeyStatus();
  }

  /**
   * Runs in the background. Without a connection it simply tries again next time,
   * but a key that no longer works needs the user.
   */
  async loadMissing() {
    if (!this.ready) return;
    // Never two at once: what is new gets its turn afterwards.
    if (this.#searching) {
      this.#again = true;
      return;
    }
    this.#searching = true;
    this.#again = false;
    try {
      const count = await api.loadMissingPictures((game) => library.update(game));
      if (count > 0) toasts.show(tCount("settings.artworkLoaded", count));
    } catch (error) {
      const cause = (error as { cause?: string }).cause;
      if (cause === "key_rejected") errors.show(error);
      this.#again = false;
    } finally {
      this.#searching = false;
    }
    if (this.#again) await this.loadMissing();
  }
}

export const online = new OnlineStore();
