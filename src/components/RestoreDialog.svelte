<script lang="ts">
  import { backup } from "../lib/backup.svelte";
  import { formatDate, formatPlaytime } from "../lib/format";
  import { i18n, t, tCount } from "../lib/i18n.svelte";
  import { library } from "../lib/library.svelte";
  import type { BackupInfo } from "../lib/types";
  import Dialog from "./Dialog.svelte";

  let { about }: { about: BackupInfo } = $props();
  const busy = $derived(backup.busy === "import");
</script>

<Dialog title={t("backup.askTitle")} width={520} onclose={() => backup.cancel()}>
  <p class="content">
    {t("backup.askContent", {
      date: formatDate(about.createdAt, i18n.locale),
      games: tCount("library.count", about.games),
      time: formatPlaytime(about.playtimeMinutes, i18n.locale),
    })}
  </p>
  {#if library.games.length > 0}
    <p>{t("backup.askReplace", { games: tCount("library.count", library.games.length) })}</p>
  {/if}
  <p class="dim">{t("backup.askTrust")}</p>
  <footer>
    <button class="button" data-autofocus disabled={busy} onclick={() => backup.cancel()}>
      {t("actions.cancel")}
    </button>
    <button class="button primary" disabled={busy} onclick={() => backup.restore()}>
      {t(busy ? "backup.restoring" : "backup.askConfirm")}
    </button>
  </footer>
</Dialog>

<style>
  p + p {
    margin-top: 12px;
  }

  .content {
    font-weight: 600;
  }

  footer {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
    margin-top: 24px;
  }
</style>
