<script lang="ts">
  import { api } from "../lib/api";
  import { backup } from "../lib/backup.svelte";
  import { errors } from "../lib/errors.svelte";
  import { t } from "../lib/i18n.svelte";
  import { library } from "../lib/library.svelte";
  import Icon from "./Icon.svelte";

  function openFolder() {
    api.openBackupsFolder().catch((error) => errors.showWithRetry(error, openFolder));
  }
</script>

<div>
  <p>{t("backup.text")}</p>
  <p class="dim">{t("backup.notInside")}</p>
  <div class="buttons">
    {#if library.games.length > 0}
      <button class="button" disabled={!!backup.busy} onclick={() => backup.save()}>
        {t(backup.busy === "export" ? "backup.saving" : "backup.save")}
      </button>
    {/if}
    <button class="button" disabled={!!backup.busy} onclick={() => backup.choose()}>
      <Icon name="import" size={18} />{t("backup.restore")}
    </button>
    <button class="button" onclick={openFolder}>
      <Icon name="folder" size={18} />{t("backup.openFolder")}
    </button>
  </div>
</div>

<style>
  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 16px;
  }
</style>
