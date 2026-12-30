<script lang="ts">
  import Backdrop from "../components/Backdrop.svelte";
  import CollectionsDialog from "../components/CollectionsDialog.svelte";
  import ConfirmDialog from "../components/ConfirmDialog.svelte";
  import Cover from "../components/Cover.svelte";
  import Icon from "../components/Icon.svelte";
  import PlayButton from "../components/PlayButton.svelte";
  import { formatDate, formatDay, formatPlaytime } from "../lib/format";
  import { i18n, t } from "../lib/i18n.svelte";
  import { importer } from "../lib/importer.svelte";
  import { library } from "../lib/library.svelte";
  import { router } from "../lib/router.svelte";
  import type { Game } from "../lib/types";

  let { game }: { game: Game } = $props();

  let choosingCollections = $state(false);
  let removing = $state(false);

  const launcher = $derived(game.source === "manual" ? undefined : game.source);
  const collections = $derived(
    library.collections.filter(({ id }) => game.collections.includes(id)),
  );
</script>

<div class="page">
  <div class="banner"><Backdrop {game} /></div>

  <div class="layout">
    <header>
      <button class="button back" onclick={() => router.back()}>
        <Icon name="back" size={18} />{t("actions.back")}
      </button>
      <div class="identity">
        <div class="cover-frame"><Cover {game} /></div>
        <div>
          <h1>{game.name}</h1>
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
          <button class="button primary large" onclick={() => importer.start(launcher)}>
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
      <dl>
        <div>
          <dt>{t("game.lastPlayed")}</dt>
          <dd>
            {game.lastPlayedAt ? formatDay(game.lastPlayedAt, i18n.locale) : t("game.never")}
          </dd>
        </div>
        {#if game.sourcePlaytimeMinutes}
          <div>
            <dt>{t("game.playtime")}</dt>
            <dd>{formatPlaytime(game.sourcePlaytimeMinutes, i18n.locale)}</dd>
          </div>
        {/if}
        <div>
          <dt>{t("game.source")}</dt>
          <dd>{t(`game.sources.${game.source}`)}</dd>
        </div>
      </dl>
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

    <section class="panel info">
      <h2>{t("game.info")}</h2>
      <dl class="selectable">
        <div>
          <dt>{t("game.added")}</dt>
          <dd>{formatDate(game.addedAt, i18n.locale)}</dd>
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
    background: rgb(12 12 12 / 0.6);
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

  h1 {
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

  .info {
    grid-column: 1 / -1;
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
