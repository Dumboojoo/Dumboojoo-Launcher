<script lang="ts">
  import { missingText, selectGames } from "../lib/filter";
  import { i18n, t } from "../lib/i18n.svelte";
  import { importer } from "../lib/importer.svelte";
  import { library } from "../lib/library.svelte";
  import { router } from "../lib/router.svelte";
  import { sidebarRows, type Group } from "../lib/sidebar";
  import { view } from "../lib/view.svelte";
  import CollectionsDialog from "./CollectionsDialog.svelte";
  import GameIcon from "./GameIcon.svelte";
  import Icon from "./Icon.svelte";
  import ScrollGrid from "./ScrollGrid.svelte";

  let managing = $state(false);
  let searchField = $state<HTMLInputElement>();

  const openId = $derived(router.page.name === "game" ? router.page.id : undefined);
  const found = $derived(
    selectGames(library.games, { search: view.search, scope: "all", sort: "name" }, i18n.locale),
  );
  const groups = $derived.by<Group[]>(() => {
    const favorites = found.filter((game) => game.favorite);
    return [
      ...(favorites.length
        ? [{ id: "favorites", label: t("library.favorites"), games: favorites }]
        : []),
      ...library.collections
        .map(({ id, name }) => ({
          id: `collection-${id}`,
          label: name,
          games: found.filter((game) => game.collections.includes(id)),
        }))
        .filter(({ games }) => games.length > 0),
      { id: "all", label: t("library.all"), games: found },
    ];
  });
  // While searching, one plain list is easier to scan than repeated groups.
  const rows = $derived(
    view.search.trim() ? sidebarRows(groups.slice(-1), []) : sidebarRows(groups, view.folded),
  );

  function onkeydown(event: KeyboardEvent) {
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "f") {
      event.preventDefault();
      searchField?.select();
      searchField?.focus();
    }
  }
</script>

<svelte:window {onkeydown} />

<aside>
  <div class="search">
    <Icon name="search" size={18} />
    <input
      class="field"
      bind:this={searchField}
      bind:value={view.search}
      placeholder={t("library.search")}
      aria-label={t("library.search")}
      spellcheck="false"
      oninput={() => {
        if (router.page.name !== "library") router.go({ name: "library" });
      }}
    />
    {#if view.search}
      <button
        class="icon-button"
        aria-label={t("library.resetSearch")}
        onclick={() => (view.search = "")}
      >
        <Icon name="close" size={16} />
      </button>
    {/if}
  </div>

  <div class="list">
    <ScrollGrid
      items={rows}
      key={(row) => row.key}
      minItemWidth={10000}
      gap={0}
      itemHeight={() => 38}
      resetOn={view.search}
      label={t("library.list")}
    >
      {#snippet children(row)}
        {#if row.kind === "group"}
          <button
            class="group"
            aria-expanded={row.open}
            disabled={Boolean(view.search.trim())}
            onclick={() => view.toggleGroup(row.id)}
          >
            <span class={["arrow", row.open && "open"]}><Icon name="chevron" size={15} /></span>
            <span class="label">{row.label}</span>
            <span class="dim">{row.count}</span>
          </button>
        {:else}
          <button
            class={["entry", row.game.missing && "missing"]}
            aria-current={row.game.id === openId ? "page" : undefined}
            onclick={() => router.go({ name: "game", id: row.game.id })}
          >
            <GameIcon game={row.game} />
            <span class="label">{row.game.name}</span>
            {#if row.game.missing}
              <Icon name="warning" size={15} />
              <span class="visually-hidden">{t(missingText(row.game))}</span>
            {/if}
          </button>
        {/if}
      {/snippet}
    </ScrollGrid>
  </div>

  <footer>
    <button onclick={() => (importer.choosing = true)}>
      <Icon name="plus" size={18} />{t("actions.addGames")}
    </button>
    <button onclick={() => (managing = true)}>
      <Icon name="settings" size={18} />{t("library.manageCollections")}
    </button>
  </footer>
</aside>

{#if managing}<CollectionsDialog onclose={() => (managing = false)} />{/if}

<style>
  aside {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    border-right: 1px solid var(--dl-line);
    background: var(--dl-bg);
  }

  .search {
    position: relative;
    display: flex;
    align-items: center;
    margin: 12px 12px 10px;
  }

  .search > :global(svg) {
    position: absolute;
    left: 12px;
    color: var(--dl-text-dim);
    pointer-events: none;
  }

  .search .field {
    padding: 0 38px;
  }

  .search button {
    position: absolute;
    right: 3px;
    width: 34px;
    height: 34px;
  }

  .list {
    --grid-padding: 0 8px 12px;
    flex: 1;
    min-height: 0;
  }

  .group,
  .entry {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    height: 38px;
    padding: 0 10px 0 8px;
    border-radius: 8px;
    text-align: left;
  }

  .group {
    gap: 6px;
    font-size: 14px;
    font-weight: 600;
  }

  .group .dim {
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }

  .label {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .arrow {
    display: grid;
    color: var(--dl-text-dim);
    transition: transform 140ms var(--dl-ease);
  }

  .arrow.open {
    transform: rotate(90deg);
  }

  .entry {
    color: var(--dl-text-dim);
  }

  .entry:hover,
  .group:hover:not(:disabled) {
    background: var(--dl-surface);
    color: var(--dl-text);
  }

  .entry[aria-current] {
    background: var(--dl-surface-raised);
    color: var(--dl-text);
    font-weight: 550;
  }

  .entry.missing {
    color: var(--dl-danger);
  }

  .entry:focus-visible,
  .group:focus-visible {
    outline-offset: -2px;
  }

  footer {
    display: grid;
    padding: 6px 8px 8px;
    border-top: 1px solid var(--dl-line);
  }

  footer button {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 38px;
    padding: 0 10px;
    border-radius: 8px;
    color: var(--dl-text-dim);
    font-size: 14px;
    font-weight: 550;
  }

  footer button:hover {
    background: var(--dl-surface);
    color: var(--dl-text);
  }
</style>
