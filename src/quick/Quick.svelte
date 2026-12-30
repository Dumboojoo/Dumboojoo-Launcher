<script lang="ts">
  import { emitTo, listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import GameIcon from "../components/GameIcon.svelte";
  import Icon from "../components/Icon.svelte";
  import { api, toAppError } from "../lib/api";
  import { errors } from "../lib/errors.svelte";
  import { missingText } from "../lib/filter";
  import { formatDay } from "../lib/format";
  import { i18n, t } from "../lib/i18n.svelte";
  import { look } from "../lib/look.svelte";
  import { quickMatches } from "../lib/quick";
  import type { Game } from "../lib/types";

  const ROWS = 7;

  let games = $state<Game[]>();
  let search = $state("");
  let index = $state(0);
  let starting = $state<Game>();
  let input: HTMLInputElement;
  /** They cannot be started a second time. */
  let running = $state<number[]>([]);

  const found = $derived(quickMatches(games ?? [], search, ROWS));
  const chosen = $derived(found[Math.min(index, found.length - 1)]);

  async function open() {
    search = "";
    index = 0;
    starting = undefined;
    input.focus();
    try {
      await look.load();
      i18n.use((await api.getSettings()).language ?? i18n.suggested());
      games = await api.listGames();
      running = (await api.runningGames()).map(({ gameId }) => gameId);
    } catch (error) {
      errors.show(error);
    }
  }

  // There is no room for an explanation here, so the big window shows it.
  $effect(() => {
    const shown = errors.current;
    if (!shown) return;
    errors.dismiss();
    void handOver(undefined, shown.error);
  });

  async function handOver(game: Game | undefined, error: unknown) {
    await api.showMain().catch(() => {});
    await emitTo("main", "quick-failed", { gameId: game?.id, error: toAppError(error) });
    await api.hideQuickStart().catch(() => {});
  }

  async function start(game: Game | undefined) {
    if (!game || starting || running.includes(game.id)) return;
    starting = game;
    try {
      const played = await api.launchGame(game.id);
      await emitTo("main", "quick-started", played);
      await api.hideQuickStart();
    } catch (error) {
      await handOver(game, error);
    } finally {
      starting = undefined;
    }
  }

  function onkeydown(event: KeyboardEvent) {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step && found.length > 0) {
      event.preventDefault();
      index = (Math.min(index, found.length - 1) + step + found.length) % found.length;
    } else if (event.key === "Enter" && !event.isComposing) {
      event.preventDefault();
      void start(chosen);
    } else if (event.key === "Escape") {
      event.preventDefault();
      api.hideQuickStart().catch((error) => errors.show(error));
    }
  }

  onMount(() => {
    i18n.use(i18n.suggested());
    // The mods may only be ready after this window.
    look.start().catch((error) => errors.show(error));
    void open();
    const listening = listen("quick-opened", open);
    listening.catch((error) => errors.show(error));
    return () => void listening.then((stop) => stop()).catch(() => {});
  });
</script>

<svelte:window {onkeydown} />

<main>
  <label>
    <Icon name="search" size={22} />
    <span class="visually-hidden">{t("quick.search")}</span>
    <input
      bind:this={input}
      bind:value={search}
      oninput={() => (index = 0)}
      placeholder={t("quick.search")}
      role="combobox"
      aria-expanded="true"
      aria-controls="found"
      aria-activedescendant={chosen ? `game-${chosen.id}` : undefined}
      autocomplete="off"
      spellcheck="false"
    />
  </label>

  {#if starting}
    <p class="note" role="status">{t("game.starting", { game: starting.name })}</p>
  {:else if games && found.length === 0}
    <p class="note" role="status">
      {t(search.trim() ? "library.nothingFound" : "home.empty")}
    </p>
  {/if}

  <ul id="found" role="listbox" aria-label={t("nav.library")} hidden={starting !== undefined}>
    {#each found as game (game.id)}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <li
        id="game-{game.id}"
        role="option"
        aria-selected={game.id === chosen?.id}
        onmousemove={() => (index = found.indexOf(game))}
        onclick={() => start(game)}
      >
        <GameIcon {game} />
        <span class="name">{game.name}</span>
        <span class={game.missing ? "gone" : "dim"}>
          {#if running.includes(game.id)}
            {t("game.running")}
          {:else if game.missing}
            {t(missingText(game))}
          {:else if game.lastPlayedAt}
            {formatDay(game.lastPlayedAt, i18n.locale)}
          {/if}
        </span>
      </li>
    {/each}
  </ul>
</main>

<style>
  main {
    display: flex;
    flex-direction: column;
    height: 100%;
    border: 1px solid var(--dl-line);
    background: var(--dl-surface);
  }

  label {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 0 20px;
    border-bottom: 1px solid var(--dl-line);
    color: var(--dl-text-dim);
  }

  input {
    flex: 1;
    min-width: 0;
    height: 64px;
    border: 0;
    outline: none;
    background: none;
    color: var(--dl-text);
    font-size: 21px;
    font-weight: 550;
    user-select: text;
  }

  input::placeholder {
    color: var(--dl-text-dim);
    opacity: 1;
  }

  ul {
    padding: 8px;
  }

  li {
    display: flex;
    align-items: center;
    gap: 14px;
    height: 50px;
    padding: 0 12px;
    border-radius: var(--dl-radius);
    cursor: pointer;
  }

  li[aria-selected="true"] {
    background: color-mix(in srgb, var(--dl-text) 14%, transparent);
  }

  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    font-size: 16px;
    font-weight: 550;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .gone {
    color: var(--dl-danger);
  }

  .note {
    padding: 22px 24px;
    font-size: 16px;
  }
</style>
