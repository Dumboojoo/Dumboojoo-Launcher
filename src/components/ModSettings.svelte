<script lang="ts">
  import { api, pickFile, pickFolder } from "../lib/api";
  import { describeError, errors } from "../lib/errors.svelte";
  import { t } from "../lib/i18n.svelte";
  import { mods } from "../lib/mods.svelte";
  import { toasts } from "../lib/toasts.svelte";
  import type { ModInfo } from "../lib/types";
  import ConfirmDialog from "./ConfirmDialog.svelte";
  import Icon from "./Icon.svelte";
  import TechnicalDetails from "./TechnicalDetails.svelte";
  import Toggle from "./Toggle.svelte";

  let busy = $state(false);
  let removing = $state<ModInfo>();

  async function install(choose: () => Promise<string | null>) {
    if (busy) return;
    busy = true;
    try {
      const path = await choose();
      const installed = path && (await mods.install(path));
      if (!installed) return;
      const { mod, replaced } = installed;
      toasts.show(t(replaced ? "mods.updated" : "mods.installed", { mod: mod.name }));
      if (mod.status === "off") await mods.switchOn(mod);
    } catch (error) {
      errors.show(error);
    } finally {
      busy = false;
    }
  }

  const fromArchive = () => install(() => pickFile(t("mods.pickArchive"), "ZIP", ["zip"]));
  const fromFolder = () => install(() => pickFolder(t("mods.pickFolder")));

  function attempt(action: () => Promise<void>) {
    action().catch((error) => errors.showWithRetry(error, () => attempt(action)));
  }

  function about(mod: ModInfo): string {
    return [
      t("mods.by", { version: mod.version, maker: mod.author }),
      mod.hasTheme && t("mods.kinds.theme"),
      mod.languages.length > 0 && t("mods.kinds.language", { names: mod.languages.join(", ") }),
      mod.hasScript && t("mods.kinds.script"),
    ]
      .filter(Boolean)
      .join(" · ");
  }
</script>

<div class="mods">
  <p>{t("mods.text")}</p>

  {#if mods.safeMode}
    <div class="notice" role="status">
      <p>
        <Icon name="shield" />
        {t(mods.safeMode === "crashed" ? "mods.safeCrashed" : "mods.safeChosen")}
      </p>
      <button class="button primary" onclick={() => mods.setSafeMode(false)}>
        {t("mods.safeEnd")}
      </button>
    </div>
  {/if}

  {#if mods.list.length > 0}
    <ul>
      {#each mods.list as mod (mod.folder)}
        <li>
          <div class="row">
            <div class="what">
              {#if mod.status === "broken" && !mod.enabled}
                <p class="title">{mod.name}</p>
              {:else}
                <Toggle
                  label={mod.name}
                  checked={mod.enabled}
                  onchange={(enabled) => (enabled ? mods.switchOn(mod) : mods.disable(mod))}
                />
              {/if}
              {#if mod.version}
                <p class="dim">{about(mod)}</p>
              {/if}
              {#if mod.description}<p>{mod.description}</p>{/if}
            </div>
            <button
              class="icon-button"
              title={t("mods.remove")}
              aria-label={t("mods.removeNamed", { mod: mod.name })}
              onclick={() => (removing = mod)}
            >
              <Icon name="trash" />
            </button>
          </div>
          {#if mod.status === "asks"}
            <div class="notice">
              <p><Icon name="warning" />{t("mods.asks")}</p>
              <button class="button" onclick={() => (mods.asking = mod)}>{t("mods.check")}</button>
            </div>
          {:else if mod.problem}
            {const text = $derived(describeError(mod.problem))}
            <div class="problem">
              <p class="danger"><Icon name="warning" />{text.message} {text.cause ?? ""}</p>
              <p class="dim">{text.hint}</p>
              {#if mod.problem.details}<TechnicalDetails text={mod.problem.details} />{/if}
              {#if mod.status === "stopped"}
                <button class="button" onclick={() => mods.enable(mod)}>
                  {t("mods.restart")}
                </button>
              {/if}
            </div>
          {/if}
        </li>
      {/each}
    </ul>
  {:else}
    <p class="dim">{t("mods.none")}</p>
  {/if}

  <div class="buttons">
    <button class="button" disabled={busy} onclick={fromArchive}>
      <Icon name="import" size={18} />{t("mods.installArchive")}
    </button>
    <button class="button" disabled={busy} onclick={fromFolder}>{t("mods.installFolder")}</button>
    <button class="button" onclick={() => attempt(api.openModsFolder)}>
      <Icon name="folder" size={18} />{t("mods.openFolder")}
    </button>
    <button class="button" onclick={() => attempt(api.reloadMods)}>{t("mods.reload")}</button>
    <button class="button" onclick={() => attempt(api.openModGuide)}>{t("mods.guide")}</button>
    {#if !mods.safeMode && mods.list.some((mod) => mod.enabled)}
      <button class="button" onclick={() => mods.setSafeMode(true)}>{t("mods.safeStart")}</button>
    {/if}
  </div>
</div>

{#if removing}
  {const mod = $derived(removing)}
  <ConfirmDialog
    title={t("mods.removeTitle", { mod: mod.name })}
    text={t("mods.removeText")}
    confirm={t("mods.remove")}
    onconfirm={() => mods.remove(mod)}
    onclose={() => (removing = undefined)}
  />
{/if}

<style>
  .mods {
    display: grid;
    gap: 18px;
    /* A theme with a broken font must not make this unreadable. */
    font-family: var(--dl-font-default);
  }

  li {
    display: grid;
    gap: 10px;
    padding: 16px 0;
    border-top: 1px solid var(--dl-line);
  }

  li:last-child {
    border-bottom: 1px solid var(--dl-line);
  }

  .row {
    display: flex;
    gap: 12px;
  }

  .what {
    flex: 1;
    display: grid;
    gap: 4px;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .title,
  .what :global(label) {
    font-weight: 600;
  }

  .what > p:not(.title) {
    font-size: 14px;
  }

  .notice {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 14px 16px;
    border-radius: var(--dl-radius);
    background: var(--dl-surface-raised);
  }

  .notice p,
  .danger {
    display: flex;
    gap: 10px;
  }

  .danger {
    color: var(--dl-danger);
  }

  .problem {
    display: grid;
    gap: 8px;
    font-size: 14px;
  }

  .problem .button {
    justify-self: start;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }
</style>
