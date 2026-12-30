<script lang="ts">
  import { api } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { errors } from "../lib/errors.svelte";
  import { t } from "../lib/i18n.svelte";
  import { readShortcut, shortcutNames } from "../lib/shortcut";
  import type { QuickShortcut } from "../lib/types";
  import Toggle from "./Toggle.svelte";

  let status = $state<QuickShortcut>();
  let recording = $state(false);
  let unusable = $state(false);
  let keepRunning = $state(false);

  const system = $derived(app.info?.platform ?? "windows");
  const names = $derived(status?.keys ? shortcutNames(status.keys, system, t) : []);

  const example = $derived(shortcutNames("Control+Alt+KeyG", system, t).join(" + "));
  const usable = $derived(shortcutNames("Control+Alt+Super", system, t).join(", "));

  $effect(() => void load());

  async function load() {
    try {
      const [shortcut, settings] = await Promise.all([api.quickShortcut(), api.getSettings()]);
      status = shortcut;
      keepRunning = settings.keepRunning;
    } catch (error) {
      errors.showWithRetry(error, load);
    }
  }

  async function use(keys: string | null) {
    recording = false;
    try {
      status = await api.setQuickShortcut(keys);
    } catch (error) {
      errors.show(error, () => [{ label: "settings.quick.other", run: record }]);
    }
  }

  function record() {
    recording = true;
    unusable = false;
  }

  function onkeydown(event: KeyboardEvent) {
    if (!recording) return;
    event.preventDefault();
    event.stopPropagation();
    if (event.key === "Escape") {
      recording = false;
      return;
    }
    const keys = readShortcut(event, system);
    unusable = keys === "unusable";
    if (keys !== "waiting" && keys !== "unusable") void use(keys);
  }

  async function setKeepRunning(enabled: boolean) {
    const previous = keepRunning;
    keepRunning = enabled;
    try {
      await api.setKeepRunning(enabled);
    } catch (error) {
      keepRunning = previous;
      errors.showWithRetry(error, () => setKeepRunning(enabled));
    }
  }

  function open() {
    api.openQuickStart().catch((error) => errors.showWithRetry(error, open));
  }
</script>

<svelte:window onkeydowncapture={onkeydown} onblur={() => (recording = false)} />

<div class="all">
  <p>{t("settings.quick.text")}</p>

  {#if status?.supported}
    <div class="row">
      {#if recording}
        <p class="field recording" role="status">
          {unusable
            ? t("settings.quick.unusable", { keys: usable })
            : t("settings.quick.press", { example })}
        </p>
        <button class="button" onclick={() => (recording = false)}>{t("actions.cancel")}</button>
      {:else}
        {#if status.keys}
          <p class="keys" role="img" aria-label={names.join(" + ")}>
            {#each names as name (name)}<kbd>{name}</kbd>{/each}
          </p>
        {:else}
          <p class="dim">{t("settings.quick.none")}</p>
        {/if}
        <button class="button" onclick={record}>
          {t(status.keys ? "settings.quick.change" : "settings.quick.choose")}
        </button>
        {#if status.keys}
          <button class="button" onclick={() => use(null)}>{t("settings.quick.off")}</button>
        {/if}
      {/if}
    </div>
    {#if status.keys && !status.active}
      <p class="problem">{t("settings.quick.taken")}</p>
    {/if}
    {#if system === "macos"}<p class="dim">{t("settings.quick.siri")}</p>{/if}
  {:else if status}
    <p class="dim">{t("settings.quick.unsupported")}</p>
    <code class="selectable">{status.command}</code>
  {/if}

  <div><button class="button" onclick={open}>{t("settings.quick.open")}</button></div>

  {#if app.info?.canKeepRunning}
    <Toggle
      label={t(system === "macos" ? "settings.quick.keepMac" : "settings.quick.keep")}
      text={t("settings.quick.keepText")}
      checked={keepRunning}
      onchange={setKeepRunning}
    />
  {:else if app.info}
    <p class="dim">{t("settings.quick.noTray")}</p>
  {/if}
</div>

<style>
  .all {
    display: grid;
    gap: 16px;
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
  }

  .keys {
    display: flex;
    gap: 6px;
    margin-right: 10px;
  }

  kbd {
    min-width: 34px;
    padding: 6px 11px;
    border: 1px solid var(--dl-line-strong);
    border-bottom-width: 3px;
    border-radius: 7px;
    font: 600 14px/1.3 var(--dl-font);
    text-align: center;
  }

  .recording {
    display: flex;
    flex: 1 1 300px;
    align-items: center;
    width: auto;
    border-color: var(--dl-accent);
  }

  .problem {
    color: var(--dl-danger);
  }

  code {
    padding: 12px;
    border-radius: var(--dl-radius);
    background: var(--dl-surface-raised);
    font:
      13px/1.5 ui-monospace,
      monospace;
    overflow-wrap: anywhere;
  }
</style>
