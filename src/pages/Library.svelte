<script lang="ts">
  import Backdrop from "../components/Backdrop.svelte";
  import Cover from "../components/Cover.svelte";
  import GameTitle from "../components/GameTitle.svelte";
  import Icon from "../components/Icon.svelte";
  import PlayButton from "../components/PlayButton.svelte";
  import ScrollGrid from "../components/ScrollGrid.svelte";
  import { dice } from "../lib/dice.svelte";
  import { missingText, recentGames, selectGames, type Scope, type SortKey } from "../lib/filter";
  import { formatDay } from "../lib/format";
  import { i18n, t, tCount } from "../lib/i18n.svelte";
  import { library } from "../lib/library.svelte";
  import { router } from "../lib/router.svelte";
  import type { SourceId } from "../lib/types";
  import { view } from "../lib/view.svelte";

  const SOURCES: SourceId[] = ["steam", "epic", "manual"];
  const SORTS: SortKey[] = ["name", "lastPlayed", "playtime", "added"];

  /** Only sources that have games, and only if there is something to choose from. */
  const sources = $derived.by(() => {
    const used = SOURCES.filter((id) => library.games.some(({ source }) => source === id));
    return used.length > 1 ? used : [];
  });
  // A collection that was just deleted must not leave an empty view behind.
  const scope = $derived.by<Scope>(() => {
    const wanted = view.scope;
    if (typeof wanted !== "object") return wanted;
    if ("source" in wanted) return sources.includes(wanted.source) ? wanted : "all";
    return library.collections.some(({ id }) => id === wanted.collection) ? wanted : "all";
  });
  const games = $derived(
    selectGames(library.games, { search: view.search, scope, sort: view.sort }, i18n.locale),
  );
  const resetOn = $derived(JSON.stringify([view.search, scope, view.sort]));
  const last = $derived.by(() => {
    if (view.search.trim() || scope !== "all") return undefined;
    const [game] = recentGames(library.games, 1);
    return game?.lastPlayedAt && !game.missing ? game : undefined;
  });
  const emptyText = $derived(
    view.search.trim()
      ? "library.nothingFound"
      : scope === "favorites"
        ? "library.noFavorites"
        : "library.nothingInCollection",
  );

  const isActive = (candidate: Scope) => JSON.stringify(candidate) === JSON.stringify(scope);
</script>

{#snippet scopeButton(candidate: Scope, label: string)}
  <button class="scope" aria-pressed={isActive(candidate)} onclick={() => (view.scope = candidate)}>
    {label}
  </button>
{/snippet}

{#snippet header()}
  <div class="header">
    {#if last}
      <section class="continue">
        <Backdrop game={last} side />
        <div>
          <p>{t("library.continue")}: {formatDay(last.lastPlayedAt ?? 0, i18n.locale)}</p>
          <GameTitle game={last} tag="h2" />
          <PlayButton game={last} />
        </div>
      </section>
    {/if}

    <div class="toolbar">
      <div class="scopes">
        {@render scopeButton("all", t("library.all"))}
        {@render scopeButton("favorites", t("library.favorites"))}
        {#each sources as source (source)}
          {@render scopeButton({ source }, t(`library.sources.${source}`))}
        {/each}
        {#each library.collections as collection (collection.id)}
          {@render scopeButton({ collection: collection.id }, collection.name)}
        {/each}
      </div>
      <p class="dim count" role="status">{tCount("library.count", games.length)}</p>
      <button class="button" onclick={() => dice.start()}>
        <Icon name="dice" />{t("dice.button")}
      </button>
      <label class="sort">
        <span class="visually-hidden">{t("library.sort.label")}</span>
        <select class="field" bind:value={view.sort}>
          {#each SORTS as sort (sort)}
            <option value={sort}>{t(`library.sort.${sort}`)}</option>
          {/each}
        </select>
      </label>
    </div>
    {#if games.length === 0}<p class="nothing dim">{t(emptyText)}</p>{/if}
  </div>
{/snippet}

<main>
  <ScrollGrid
    items={games}
    key={(game) => game.id}
    minItemWidth={150}
    gap={20}
    itemHeight={(width) => width * 1.5 + 34}
    {resetOn}
    {header}
    startAt={view.scrollTop}
    onscrolled={(top) => (view.scrollTop = top)}
    label={t("nav.library")}
  >
    {#snippet children(game)}
      <button
        class={["tile", game.missing && "missing"]}
        data-game={game.id}
        onclick={() => router.go({ name: "game", id: game.id })}
      >
        <Cover {game} />
        <span class="title">
          <span>{game.name}</span>
          {#if game.missing}
            <Icon name="warning" size={15} />
            <span class="visually-hidden">{t(missingText(game))}</span>
          {:else if game.favorite}
            <Icon name="star" size={15} filled />
            <span class="visually-hidden">{t("library.favorites")}</span>
          {/if}
        </span>
      </button>
    {/snippet}
  </ScrollGrid>
</main>

<style>
  main {
    --grid-padding: 16px 28px 28px;
    height: 100%;
  }

  .header {
    padding-bottom: 18px;
  }

  .continue {
    position: relative;
    display: flex;
    align-items: flex-end;
    min-height: clamp(210px, 32vh, 320px);
    margin-bottom: 22px;
    overflow: hidden;
    border-radius: 14px;
  }

  .continue > div:last-child {
    position: relative;
    display: grid;
    justify-items: start;
    gap: 8px;
    padding: 28px;
  }

  .continue p {
    font-weight: 550;
  }

  .continue :global(.title) {
    margin-bottom: 8px;
  }

  .continue :global(.title:not(.logo)) {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    padding-bottom: 0.08em;
    font-size: clamp(32px, 4.2vw, 56px);
    font-stretch: 78%;
    font-weight: 700;
    line-height: 1;
    overflow-wrap: anywhere;
  }

  .toolbar {
    display: flex;
    align-items: center;
    gap: 16px;
  }

  .scopes {
    display: flex;
    flex: 1;
    flex-wrap: wrap;
    gap: 4px;
    min-width: 0;
  }

  .scope {
    flex-shrink: 0;
    max-width: 200px;
    height: 38px;
    padding: 0 13px;
    overflow: hidden;
    border-radius: var(--dl-radius);
    color: var(--dl-text-dim);
    font-weight: 550;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .scope:hover {
    color: var(--dl-text);
  }

  .scope[aria-pressed="true"] {
    background: var(--dl-surface-raised);
    color: var(--dl-text);
  }

  .count {
    flex-shrink: 0;
    font-size: 14px;
  }

  .sort {
    flex-shrink: 0;
  }

  .nothing {
    padding: 40px 0 0 13px;
    font-size: 17px;
  }

  .tile {
    display: block;
    width: 100%;
    border-radius: var(--dl-radius-cover);
    text-align: left;
    transition: transform 160ms var(--dl-ease);
  }

  .tile:hover {
    transform: translateY(-4px);
  }

  .tile.missing :global(.cover) {
    filter: grayscale(0.9);
    opacity: 0.6;
  }

  .tile:focus-visible {
    outline-offset: 4px;
  }

  .title {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    height: 34px;
    padding-top: 6px;
    font-size: 14px;
    font-weight: 550;
  }

  .title span:first-child {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .title :global(svg) {
    color: var(--dl-accent);
  }

  .missing .title,
  .missing .title :global(svg) {
    color: var(--dl-danger);
  }
</style>
