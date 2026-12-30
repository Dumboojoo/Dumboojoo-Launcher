<script lang="ts">
  import { app } from "../lib/app.svelte";
  import { i18n, t } from "../lib/i18n.svelte";
  import { readNotes } from "../lib/notes";
  import { playing } from "../lib/playing.svelte";
  import type { NewVersion } from "../lib/types";
  import { updates } from "../lib/updates.svelte";
  import Dialog from "./Dialog.svelte";

  let { found }: { found: NewVersion } = $props();

  const language = $derived(i18n.available.find(({ code }) => code === i18n.locale)?.name);
  const notes = $derived(readNotes(found.notes, [language ?? "", "English"]));
  const working = $derived(updates.busy === "download" || updates.busy === "install");
</script>

<Dialog title={t("updates.title")} width={560} onclose={() => updates.later()}>
  <p class="version">
    {t("updates.version", { version: found.version, current: app.info?.version ?? "" })}
  </p>

  {#if notes.length > 0}
    <h3>{t("updates.changes")}</h3>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div class="notes selectable" tabindex="0" role="region" aria-label={t("updates.changes")}>
      {#each notes as { kind, text }, index (index)}
        <p class={kind}>{text}</p>
      {/each}
    </div>
  {/if}

  {#if working}
    <div class="working">
      <p role="status">
        {t(updates.busy === "install" ? "updates.installing" : "updates.downloading")}
      </p>
      <progress value={updates.progress} aria-label={t("updates.downloading")}></progress>
    </div>
  {:else if found.obstacle}
    <p>{t(`updates.obstacles.${found.obstacle}`)}</p>
  {:else if playing.current}
    <p>{t("updates.gameRunning")}</p>
  {:else}
    <p class="dim">{t("updates.text")}</p>
  {/if}

  <footer>
    <button class="button" disabled={updates.busy === "install"} onclick={() => updates.later()}>
      {t(working ? "actions.cancel" : "updates.later")}
    </button>
    {#if found.obstacle}
      <button
        class="button primary"
        data-autofocus={updates.quiet ? undefined : true}
        onclick={() => updates.openPage()}
      >
        {t("updates.openPage")}
      </button>
    {:else if !working}
      <button
        class="button primary"
        data-autofocus={updates.quiet ? undefined : true}
        disabled={playing.current !== undefined}
        onclick={() => updates.install()}
      >
        {t("updates.install")}
      </button>
    {/if}
  </footer>
</Dialog>

<style>
  .version {
    font-size: 17px;
    font-weight: 600;
  }

  h3 {
    margin: 18px 0 8px;
    font-size: 15px;
  }

  .notes {
    max-height: 240px;
    margin-bottom: 18px;
    padding: 14px 18px;
    overflow-y: auto;
    border-radius: var(--dl-radius);
    background: var(--dl-bg);
    overflow-wrap: anywhere;
  }

  .notes .heading {
    font-weight: 600;
  }

  .notes .item {
    display: list-item;
    margin-left: 18px;
    list-style: disc;
  }

  .notes p + p {
    margin-top: 6px;
  }

  .working {
    display: grid;
    gap: 10px;
  }

  progress {
    width: 100%;
    height: 6px;
    overflow: hidden;
    appearance: none;
    border: 0;
    border-radius: 3px;
    background: var(--dl-line-strong);
    accent-color: var(--dl-accent);
  }

  progress::-webkit-progress-bar {
    background: var(--dl-line-strong);
  }

  progress::-webkit-progress-value {
    background: var(--dl-accent);
  }

  footer {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
    margin-top: 24px;
  }
</style>
