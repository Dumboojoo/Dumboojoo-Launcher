import { api, pickBackup, saveBackup } from "./api";
import { APP_NAME } from "./brand";
import { errors } from "./errors.svelte";
import { t } from "./i18n.svelte";
import { toasts } from "./toasts.svelte";
import type { BackupInfo } from "./types";

/** Survives loading the page again. */
const RESTORED = "restored";

/** Saving the library in a file and reading such a file. */
class Backup {
  busy = $state<"export" | "import">();
  /** Read, but not confirmed yet. */
  asking = $state<{ path: string; about: BackupInfo }>();

  async save() {
    if (this.busy) return;
    try {
      const day = new Date().toLocaleDateString("sv");
      const path = await saveBackup(t("backup.save"), t("backup.file"), `${APP_NAME} ${day}.zip`);
      if (path) await this.#write(path);
    } catch (error) {
      errors.showWithRetry(error, () => this.save());
    }
  }

  async #write(path: string) {
    this.busy = "export";
    try {
      await api.exportLibrary(path);
      toasts.show(t("backup.saved"));
    } finally {
      this.busy = undefined;
    }
  }

  async choose() {
    if (this.busy) return;
    try {
      const path = await pickBackup(t("backup.restore"), t("backup.file"));
      if (path) this.asking = { path, about: await api.inspectBackup(path) };
    } catch (error) {
      errors.show(error, () => [{ label: "actions.chooseOtherFile", run: () => this.choose() }]);
    }
  }

  async restore() {
    const chosen = this.asking;
    if (!chosen || this.busy) return;
    this.busy = "import";
    try {
      await api.importLibrary(chosen.path);
      sessionStorage.setItem(RESTORED, "yes");
      // Every part of the interface may still hold something of the old library.
      location.reload();
    } catch (error) {
      this.busy = undefined;
      this.asking = undefined;
      errors.show(error, ({ cause }) => [
        cause === "backup_invalid" || cause === "backup_too_new"
          ? { label: "actions.chooseOtherFile", run: () => this.choose() }
          : {
              label: "actions.retry",
              run: () => {
                this.asking = chosen;
                return this.restore();
              },
            },
      ]);
    }
  }

  cancel() {
    if (this.busy !== "import") this.asking = undefined;
  }

  /** Called once the library is on the screen again. */
  greet() {
    if (sessionStorage.getItem(RESTORED) === null) return;
    sessionStorage.removeItem(RESTORED);
    toasts.show(t("backup.restored"));
  }
}

export const backup = new Backup();
