<script lang="ts">
  import { tick } from "svelte";
  import Achievements from "../components/Achievements.svelte";
  import Backdrop from "../components/Backdrop.svelte";
  import CollectionsDialog from "../components/CollectionsDialog.svelte";
  import ConfirmDialog from "../components/ConfirmDialog.svelte";
  import Cover from "../components/Cover.svelte";
  import GameGoals from "../components/GameGoals.svelte";
  import GameTitle from "../components/GameTitle.svelte";
  import Icon from "../components/Icon.svelte";
  import ModPanels from "../components/ModPanels.svelte";
  import PlayButton from "../components/PlayButton.svelte";
  import { api } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { errors } from "../lib/errors.svelte";
  import { formatBytes, formatDate, formatDay, formatPlaytime } from "../lib/format";
  import { i18n, t } from "../lib/i18n.svelte";
  import { importer } from "../lib/importer.svelte";
  import { library, openLabel } from "../lib/library.svelte";
  import { playing } from "../lib/playing.svelte";
  import { router } from "../lib/router.svelte";
  import { sizes } from "../lib/sizes.svelte";
  import type { Game } from "../lib/types";

  let { game }: { game: Game } = $props();

  let choosingCollections = $state(false);
  let removing = $state(false);

  const launcher = $derived(game.source === "manual" ? undefined : game.source);
  const collections = $derived(
    library.collections.filter(({ id }) => game.collections.includes(id)),
  );
  const runningMinutes = $derived(playing.minutes(game.id));
  /** Where the number comes from, because Steam and this app count differently. */
  const playtimeNote = $derived.by(() => {
    if (game.sourcePlaytimeMinutes !== null) return t("game.playtimeSteam");
    if (game.source === "epic") return t("game.playtimeEpic");
    const previous = game.previousPlaytimeMinutes;
    return previous > 0
      ? t("game.playtimeWithPrevious", { time: formatPlaytime(previous, i18n.locale) })
      : t("game.playtimeMeasured");
  });

  const size = $derived(
    game.sizeBytes === null
      ? undefined
      : formatBytes(game.sizeBytes, i18n.locale, app.info?.platform === "windows"),
  );

  /** What was clicked is gone, so the keyboard goes on here. */
  function takeFocus(element: HTMLElement) {
    void tick().then(() => {
      if (document.activeElement === document.body) element.focus({ preventScroll: true });
    });
  }

  async function stopMeasuring() {
    try {
      await api.stopMeasuring(game.id);
    } catch (error) {
      errors.showWithRetry(error, stopMeasuring, game.name);
    }
  }
</script>

<div class="page">
  <div class="banner"><Backdrop {game} /></div>

  <div class="layout">
    <header>
      <button class="button back" {@attach takeFocus} onclick={() => router.back()}>
        <Icon name="back" size={18} />{t("actions.back")}
      </button>
      <div class="identity">
        <div class="cover-frame"><Cover {game} /></div>
        <div>
          <GameTitle {game} tag="h1" />
          <ul>
            {#each collections as collection (collection.id)}<li>{collection.name}</li>{/each}
          </ul>
        </div>
      </div>
    </header>

    <section class="panel play">
      {#if game.missing}
        {#if launcher}
          <p class="notice">
            <Icon name="warning" />{t("game.notInstalled", {
              launcher: t(`game.sources.${launcher}`),
            })}
          </p>
          <button class="button primary large" onclick={() => library.openLauncher(game)}>
            {t(openLabel(game))}
          </button>
          <button class="button" onclick={() => importer.start(launcher)}>
            <Icon name="import" />{t("actions.importAgain")}
          </button>
        {:else}
          <p class="notice"><Icon name="warning" />{t("game.missingText")}</p>
          <button class="button primary large" onclick={() => library.relocate(game)}>
            <Icon name="folder" />{t("actions.relocate")}
          </button>
        {/if}
      {:else}
        <PlayButton {game} />
      {/if}
      {#if runningMinutes !== undefined}
        <div class="running">
          <p role="status">
            {runningMinutes === 0
              ? t("game.runningNow")
              : t("game.runningSince", { time: formatPlaytime(runningMinutes, i18n.locale) })}
          </p>
          <button class="link" onclick={stopMeasuring}>{t("game.stopMeasuring")}</button>
        </div>
      {/if}
      <dl>
        <div>
          <dt>{t("game.lastPlayed")}</dt>
          <dd>
            {game.lastPlayedAt ? formatDay(game.lastPlayedAt, i18n.locale) : t("game.never")}
          </dd>
        </div>
        <div>
          <dt>{t("game.playtime")}</dt>
          <dd>
            {game.playtimeMinutes > 0
              ? formatPlaytime(game.playtimeMinutes, i18n.locale)
              : t("game.playtimeNone")}
          </dd>
        </div>
        <div>
          <dt>{t("game.source")}</dt>
          <dd>{t(`game.sources.${game.source}`)}</dd>
        </div>
      </dl>
      <p class="note dim">{playtimeNote}</p>
      <div class="tools">
        <button
          class={["icon-button", game.favorite && "active"]}
          aria-pressed={game.favorite}
          title={t(game.favorite ? "game.removeFavorite" : "game.addFavorite")}
          aria-label={t("library.favorites")}
          onclick={() => library.toggleFavorite(game)}
        >
          <Icon name="star" size={22} filled={game.favorite} />
        </button>
        <button
          class="icon-button"
          title={t("library.collections")}
          aria-label={t("library.collections")}
          onclick={() => (choosingCollections = true)}
        >
          <Icon name="collection" size={22} />
        </button>
        <button
          class="icon-button"
          title={t("actions.openFolder")}
          aria-label={t("actions.openFolder")}
          onclick={() => library.openFolder(game)}
        >
          <Icon name="folder" size={22} />
        </button>
        <button
          class="icon-button"
          title={t("actions.editGame")}
          aria-label={t("actions.editGame")}
          onclick={() => library.edit(game)}
        >
          <Icon name="edit" size={22} />
        </button>
        <button
          class="icon-button"
          title={t("game.remove")}
          aria-label={t("game.remove")}
          onclick={() => (removing = true)}
        >
          <Icon name="trash" size={22} />
        </button>
      </div>
    </section>

    {#if launcher}
      <div class="panel wide"><Achievements {game} {launcher} /></div>
    {/if}

    <div class="panel wide"><GameGoals {game} /></div>

    <div class="wide mods"><ModPanels place="game" game={game.id} /></div>

    <section class="panel wide info">
      <h2>{t("game.info")}</h2>
      <dl class="selectable">
        <div>
          <dt>{t("game.added")}</dt>
          <dd>{formatDate(game.addedAt, i18n.locale)}</dd>
        </div>
        <div>
          <dt>{t("game.storage")}</dt>
          <dd>
            {#if sizes.measuring.includes(game.id)}
              {t("game.storageMeasuring")}
            {:else if size}
              {game.sizePartial ? t("storage.atLeast", { size }) : size}
              {#if game.source === "manual" && !game.missing}
                <button class="link" onclick={() => (sizes.asking = game)}>
                  {t("storage.folderChange")}
                </button>
              {/if}
            {:else if game.missing}
              {t("storage.unknown")}
            {:else}
              <button class="link" onclick={() => sizes.measure(game)}>
                {t("storage.measure")}
              </button>
            {/if}
          </dd>
        </div>
        {#if game.installDir}
          <div>
            <dt>{t("game.installDir")}</dt>
            <dd>{game.installDir}</dd>
          </div>
        {/if}
        {#if game.execPath && game.execPath !== game.installDir}
          <div>
            <dt>{t("game.file")}</dt>
            <dd>{game.execPath}</dd>
          </div>
        {/if}
        {#if game.workingDir}
          <div>
            <dt>{t("game.workingDir")}</dt>
            <dd>{game.workingDir}</dd>
          </div>
        {/if}
        {#if game.launchArgs}
          <div>
            <dt>{t("game.launchArgs")}</dt>
            <dd>{game.launchArgs}</dd>
          </div>
        {/if}
        {#if game.runAsAdmin}
          <div>
            <dt>{t("game.admin")}</dt>
            <dd>{t("game.yes")}</dd>
          </div>
        {/if}
      </dl>
    </section>
  </div>
</div>

{#if choosingCollections}
  <CollectionsDialog {game} onclose={() => (choosingCollections = false)} />
{/if}
{#if removing}
  <ConfirmDialog
    title={t("game.removeTitle", { game: game.name })}
    text={t("game.removeText")}
    confirm={t("game.remove")}
    onconfirm={() => library.remove(game)}
    onclose={() => (removing = false)}
  />
{/if}

<style>
  .page {
    position: relative;
    height: 100%;
    overflow-y: auto;
  }

  .banner {
    position: absolute;
    inset: 0 0 auto;
    height: max(62vh, 400px);
  }

  .layout {
    position: relative;
    display: grid;
    grid-template-columns: minmax(0, 1fr) 320px;
    align-items: end;
    gap: 24px 28px;
    padding: 16px 28px 32px;
  }

  header {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    justify-content: space-between;
    gap: 24px;
    min-height: calc(max(62vh, 400px) - 40px);
  }

  .back {
    padding-left: 10px;
    background: color-mix(in srgb, var(--dl-bg) 60%, transparent);
  }

  .identity {
    display: flex;
    align-items: flex-end;
    gap: 24px;
  }

  .cover-frame {
    flex-shrink: 0;
    width: clamp(110px, 13vw, 180px);
    border-radius: var(--dl-radius-cover);
    box-shadow: 0 14px 44px rgb(0 0 0 / 0.5);
  }

  .identity > div:last-child {
    min-width: 0;
  }

  .identity :global(.title:not(.logo)) {
    font-size: clamp(34px, 5vw, 68px);
    font-stretch: 78%;
    font-weight: 700;
    line-height: 0.98;
    overflow-wrap: anywhere;
  }

  ul {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 14px;
  }

  li {
    padding: 3px 11px;
    border: 1px solid var(--dl-line-strong);
    border-radius: 7px;
    font-size: 14px;
    overflow-wrap: anywhere;
  }

  .panel {
    padding: 20px;
    border: 1px solid var(--dl-line);
    border-radius: 14px;
    background: var(--dl-surface);
  }

  .play {
    display: grid;
    gap: 18px;
  }

  .play > :global(.button) {
    width: 100%;
  }

  .play dl {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }

  .play dd {
    font-size: 17px;
    font-weight: 600;
  }

  dt {
    color: var(--dl-text-dim);
    font-size: 13px;
  }

  dd {
    overflow-wrap: anywhere;
  }

  .notice {
    display: flex;
    gap: 10px;
    color: var(--dl-danger);
  }

  .tools {
    display: flex;
    gap: 4px;
    margin: -4px -8px -8px;
  }

  .active {
    color: var(--dl-accent);
  }

  .running {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 4px 12px;
    font-size: 14px;
  }

  .link {
    color: var(--dl-text-dim);
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  .link:hover {
    color: var(--dl-text);
  }

  .note {
    margin-top: -6px;
    font-size: 13px;
  }

  .wide {
    grid-column: 1 / -1;
  }

  .mods {
    display: grid;
    gap: 24px;
  }

  .mods:empty {
    display: none;
  }

  .info h2 {
    margin-bottom: 14px;
    font-size: 17px;
  }

  .info dl {
    display: grid;
    gap: 10px;
  }

  .info dl > div {
    display: grid;
    grid-template-columns: 170px minmax(0, 1fr);
    gap: 16px;
  }

  .info dt {
    font-size: inherit;
  }
</style>
