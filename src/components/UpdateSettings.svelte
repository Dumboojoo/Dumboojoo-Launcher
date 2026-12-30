<script lang="ts">
  import { app } from "../lib/app.svelte";
  import { t } from "../lib/i18n.svelte";
  import { updates } from "../lib/updates.svelte";
  import Toggle from "./Toggle.svelte";
</script>

<div>
  <Toggle
    label={t("updates.auto")}
    text={t("updates.autoText")}
    checked={updates.enabled}
    onchange={(enabled) => updates.setEnabled(enabled)}
  />
  <div class="row">
    <button class="button" disabled={!!updates.busy} onclick={() => updates.check()}>
      {t(updates.busy === "check" ? "updates.checking" : "updates.check")}
    </button>
    <p class="dim" role="status">
      {#if updates.newest}
        {t("updates.newest", { version: app.info?.version ?? "" })}
      {:else if updates.found}
        {t("updates.available", { version: updates.found.version })}
      {/if}
    </p>
  </div>
</div>

<style>
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px 16px;
    margin-top: 18px;
  }
</style>
