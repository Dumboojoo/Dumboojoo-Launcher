<script lang="ts">
  import { onMount, tick, untrack } from "svelte";
  import Backdrop from "../components/Backdrop.svelte";
  import Cover from "../components/Cover.svelte";
  import GameTitle from "../components/GameTitle.svelte";
  import Icon from "../components/Icon.svelte";
  import Logo from "../components/Logo.svelte";
  import ScrollGrid from "../components/ScrollGrid.svelte";
  import { big } from "../lib/big.svelte";
  import { controller } from "../lib/controller.svelte";
  import { dialogs } from "../lib/dialogs.svelte";
  import { dice } from "../lib/dice.svelte";
  import { missingText, recentGames, selectGames, type Scope } from "../lib/filter";
  import { isDirection, nearest, type Direction } from "../lib/focus";
  import { formatDay } from "../lib/format";
  import { i18n, t } from "../lib/i18n.svelte";
  import { library } from "../lib/library.svelte";
  import { turn } from "../lib/pad";
  import { playing } from "../lib/playing.svelte";
  import type { Game } from "../lib/types";
  import BigDice from "./BigDice.svelte";
  import Detail from "./Detail.svelte";
  import Glyph from "./Glyph.svelte";
  import Menu from "./Menu.svelte";
  import Running from "./Running.svelte";

  interface Tab {
    id: string;
    name: string;
    /** Without a scope, the games played last. */
    scope?: Scope;
  }

  const tabs = $derived<Tab[]>([
    { id: "start", name: t("nav.home") },
    { id: "all", name: t("library.all"), scope: "all" },
    ...(library.games.some(({ favorite }) => favorite)
      ? [{ id: "favorites", name: t("library.favorites"), scope: "favorites" as const }]
      : []),
    ...library.collections
      .filter(({ id }) => library.games.some(({ collections }) => collections.includes(id)))
      .map(({ id, name }) => ({ id: `collection-${id}`, name, scope: { collection: id } })),
  ]);
  let tabId = $state("start");
  // The last favourite can disappear while its tab is open.
  const index = $derived(
    Math.max(
      0,
      tabs.findIndex(({ id }) => id === tabId),
    ),
  );
  const tab = $derived(tabs[index]);
  const games = $derived(
    tab?.scope
      ? selectGames(library.games, { search: "", scope: tab.scope, sort: "name" }, i18n.locale)
      : recentGames(library.games, 15),
  );
  const running = $derived(library.game(playing.current?.gameId));
  const shown = $derived(
    running ?? (big.layer === "dice" ? dice.result : undefined) ?? big.game ?? games[0],
  );
  const layer = $derived(big.layer === "detail" && !big.game ? undefined : big.layer);

  let root: HTMLElement;
  let clock = $state(new Date());
  /** Where the grid was before a game was opened. */
  let gridTop = $state(0);
  let windowHeight = $state(innerHeight);

  // Dialogs are outside of this element, and older systems cannot calculate this in CSS.
  $effect(() => {
    const zoom = Math.min(2.6, Math.max(1, windowHeight / 760));
    document.documentElement.style.setProperty("--dl-big-zoom", String(zoom));
  });

  /** Only the topmost layer can have the focus. */
  function scope(): HTMLElement | undefined {
    const dialog = [...document.querySelectorAll<HTMLElement>(".overlay:not([inert])")].at(-1);
    return dialog ?? [...root.querySelectorAll<HTMLElement>("[data-scope]")].at(-1);
  }

  function focusables(area: HTMLElement): HTMLElement[] {
    const all = area.querySelectorAll<HTMLElement>("button:not(:disabled), summary, input, select");
    // Closed details have a position, but cannot take the focus.
    const closed = "details:not([open]) > :not(summary)";
    return [...all].filter((one) => one.offsetParent !== null && !one.closest(closed));
  }

  function focus(element: HTMLElement | undefined) {
    if (!element) return;
    element.focus({ preventScroll: true });
    const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
    element.scrollIntoView({
      block: "nearest",
      inline: "center",
      behavior: calm ? "auto" : "smooth",
    });
  }

  /** Something always has the focus, otherwise a controller could do nothing. */
  function keepFocus() {
    const area = scope();
    const active = document.activeElement;
    if (!area || (active !== area && area.contains(active))) return;
    const wanted =
      area.querySelector<HTMLElement>(`[data-game="${untrack(() => big.gameId)}"]`) ??
      area.querySelector<HTMLElement>("[data-autofocus], [data-first]");
    focus(wanted ?? focusables(area)[0]);
  }

  function move(direction: Direction) {
    const area = scope();
    if (!area) return;
    const from = document.activeElement;
    if (!(from instanceof HTMLElement) || from === area || !area.contains(from)) {
      return keepFocus();
    }
    const others = focusables(area).filter((one) => one !== from);
    const next = nearest(
      from.getBoundingClientRect(),
      others.map((one) => one.getBoundingClientRect()),
      direction,
    );
    if (next !== undefined) focus(others[next]);
  }

  function openDice() {
    big.layer = "dice";
    dice.start();
  }

  function closeLayer() {
    if (big.layer === "dice") dice.close();
    big.layer = undefined;
  }

  function switchTab(step: number) {
    const next = tabs[turn(index, step, tabs.length)];
    if (!next || next.id === tab?.id) return;
    showTab(next.id);
  }

  function showTab(id: string) {
    tabId = id;
    gridTop = 0;
    big.gameId = undefined;
  }

  function play(game: Game | undefined) {
    if (game && !game.missing) void library.launch(game);
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.isTrusted) {
      controller.style = undefined;
      big.usePointer(false);
    }
    if (event.defaultPrevented || event.ctrlKey || event.altKey || event.metaKey) return;
    if (isDirection(event.key)) {
      event.preventDefault();
      move(event.key);
      return;
    }
    // A dialog closes itself.
    if (dialogs.open || running) return;
    const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
    const actions: Record<string, () => void> = {
      Escape: closeLayer,
      m: () => (layer === "menu" ? closeLayer() : (closeLayer(), (big.layer = "menu"))),
    };
    if (!layer) {
      actions["PageUp"] = () => switchTab(-1);
      actions["PageDown"] = () => switchTab(1);
      actions["p"] = () => play(big.game);
      if (library.games.length > 0) actions["r"] = openDice;
    } else if (layer === "dice") {
      actions["p"] = () => play(dice.result);
      actions["r"] = () => void (!dice.rolling && dice.roll());
    } else if (layer === "detail") {
      actions["p"] = () => play(big.game);
    }
    const action = actions[key];
    if (!action) return;
    event.preventDefault();
    action();
  }

  function open(game: Game) {
    big.gameId = game.id;
    big.layer = "detail";
  }

  // The first cover of another tab, the play button of a game, the way back.
  $effect(() => {
    void [tabId, layer, running?.id, dialogs.open, dice.rolling];
    void tick().then(() => requestAnimationFrame(() => big.open && keepFocus()));
  });

  // The game starts, so the layer has done its job.
  $effect(() => {
    if (running) untrack(closeLayer);
  });

  onMount(() => {
    const { documentElement } = document;
    documentElement.dataset["big"] = "";
    const timer = setInterval(() => (clock = new Date()), 5000);
    // A control that disappears takes the focus with it.
    const lost = () => requestAnimationFrame(() => big.open && document.hasFocus() && keepFocus());
    root.addEventListener("focusout", lost);
    return () => {
      delete documentElement.dataset["big"];
      clearInterval(timer);
      dice.close();
    };
  });
</script>

<svelte:window
  bind:innerHeight={windowHeight}
  {onkeydown}
  onmousemove={() => big.usePointer(true)}
/>

{#snippet tile(game: Game)}
  <button
    class={["tile", { missing: game.missing }]}
    data-game={game.id}
    aria-label={game.name}
    onfocus={() => (big.gameId = game.id)}
    onclick={() => open(game)}
  >
    <Cover {game} />
  </button>
{/snippet}

{#snippet hint(button: "south" | "east" | "west" | "north" | "menu", text: string)}
  <span class="hint"><Glyph {button} />{t(text)}</span>
{/snippet}

<div class={["big", { hidden: !big.pointer }]} bind:this={root}>
  {#if shown}<Backdrop game={shown} />{/if}

  <header>
    <Logo size={34} />
    {#if !running}
      <div class={["tabs", { faded: layer }]}>
        <Glyph button="leftShoulder" />
        <nav>
          {#each tabs as one (one.id)}
            <button
              tabindex="-1"
              aria-current={one.id === tab?.id ? "page" : undefined}
              onclick={() => (closeLayer(), showTab(one.id))}
              {@attach (element) => {
                if (one.id === tab?.id)
                  element.scrollIntoView({ inline: "center", block: "nearest" });
              }}
            >
              {one.name}
            </button>
          {/each}
        </nav>
        <Glyph button="rightShoulder" />
      </div>
    {/if}
    <time>
      {clock.toLocaleTimeString(i18n.locale, { hour: "2-digit", minute: "2-digit" })}
    </time>
  </header>

  <main inert={dialogs.open}>
    {#if running}
      <Running game={running} />
    {:else if layer === "detail" && big.game}
      <Detail game={big.game} />
    {:else if layer === "dice"}
      <BigDice />
    {:else if library.games.length === 0}
      <section class="empty" data-scope>
        <h1>{t("home.empty")}</h1>
        <p>{t("big.empty")}</p>
        <button class="button large" onclick={() => big.leave()}>{t("big.leave")}</button>
      </section>
    {:else if tab?.scope}
      <section class="grid" data-scope>
        {#key tab.id}
          <ScrollGrid
            items={games}
            key={(game) => game.id}
            minItemWidth={windowHeight * 0.21}
            gap={windowHeight * 0.03}
            itemHeight={(width) => width * 1.5}
            resetOn={tab.id}
            startAt={gridTop}
            onscrolled={(top) => (gridTop = top)}
            label={tab.name}
            children={tile}
          />
        {/key}
      </section>
      <p class="caption">
        {#if big.game}
          {big.game.name}
          {#if big.game.missing}<span class="gone">{t(missingText(big.game))}</span>{/if}
        {/if}
      </p>
    {:else}
      <section class="start" data-scope>
        {#if shown}
          <div class="about">
            <GameTitle game={shown} tag="h1" />
            <p>
              {#if shown.missing}
                <span class="gone"><Icon name="warning" size={24} />{t(missingText(shown))}</span>
              {:else if library.launching === shown.id}
                {t("game.starting", { game: shown.name })}
              {:else if shown.lastPlayedAt}
                {t("game.lastPlayed")}: {formatDay(shown.lastPlayedAt, i18n.locale)}
              {:else}
                {t("home.neverPlayed")}
              {/if}
            </p>
          </div>
        {/if}
        <ul>
          {#each games as game (game.id)}<li>{@render tile(game)}</li>{/each}
        </ul>
      </section>
    {/if}
  </main>

  {#if !running}
    <footer inert>
      {#if dialogs.open}
        {@render hint("south", "big.hints.select")}
        {@render hint("east", "actions.close")}
      {:else if layer}
        {@render hint("south", "big.hints.select")}
        {#if layer === "dice"}{@render hint("north", "dice.again")}{/if}
        {@render hint("east", "actions.back")}
      {:else if library.games.length === 0}
        {@render hint("south", "big.hints.select")}
        {@render hint("menu", "big.menu")}
      {:else}
        {@render hint("south", "home.details")}
        {@render hint("west", "game.play")}
        {@render hint("north", "dice.button")}
        {@render hint("menu", "big.menu")}
      {/if}
    </footer>
  {/if}

  {#if layer === "menu" && !running}<Menu />{/if}
</div>

<style>
  .big {
    --big-side: 3.6em;
    --dl-radius-cover: 0.5em;
    position: fixed;
    inset: 0;
    display: flex;
    flex-direction: column;
    background: var(--dl-bg);
    /* Read from a sofa, so everything grows with the screen. */
    font-size: clamp(14px, 2.05vh, 48px);
  }

  .hidden,
  .hidden :global(*) {
    cursor: none;
  }

  header,
  main,
  footer {
    position: relative;
  }

  header {
    display: flex;
    align-items: center;
    gap: 2em;
    padding: 1.6em var(--big-side) 0;
  }

  .tabs {
    display: flex;
    flex: 1;
    align-items: center;
    gap: 0.8em;
    min-width: 0;
    transition: opacity 160ms var(--dl-ease);
  }

  .faded {
    opacity: 0.35;
  }

  nav {
    display: flex;
    gap: 0.3em;
    min-width: 0;
    overflow: hidden;
  }

  nav button {
    flex-shrink: 0;
    max-width: 14em;
    padding: 0.4em 1em;
    overflow: hidden;
    border-radius: 0.6em;
    font-size: 1.1em;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  nav button[aria-current] {
    background: var(--dl-text);
    color: var(--dl-on-accent);
  }

  time {
    margin-left: auto;
    font-size: 1.3em;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }

  main {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }

  .start {
    display: flex;
    flex: 1;
    flex-direction: column;
    justify-content: flex-end;
    min-height: 0;
  }

  .about {
    padding: 0 var(--big-side);
  }

  .about p {
    margin-top: 0.8em;
    font-size: 1.15em;
  }

  .big :global(.title:not(.logo)) {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    max-width: 18ch;
    padding-bottom: 0.08em;
    font-size: 4.4em;
    font-stretch: 78%;
    font-weight: 700;
    line-height: 0.98;
    overflow-wrap: anywhere;
  }

  .big :global(h1.logo img) {
    max-width: min(100%, 30em);
    max-height: 10em;
  }

  ul {
    display: flex;
    flex-shrink: 0;
    gap: 1.3em;
    overflow-x: auto;
    padding: 1.8em var(--big-side);
    scrollbar-width: none;
  }

  li {
    flex-shrink: 0;
    width: 11.5em;
  }

  .tile {
    display: block;
    width: 100%;
    border-radius: var(--dl-radius-cover);
    opacity: 0.75;
    transition:
      transform 160ms var(--dl-ease),
      opacity 160ms var(--dl-ease);
  }

  .tile:focus {
    z-index: 1;
    transform: scale(1.07);
    opacity: 1;
  }

  .tile.missing :global(.cover) {
    filter: grayscale(0.9);
  }

  .grid {
    --grid-padding: 1.8em var(--big-side);
    flex: 1;
    min-height: 0;
    margin-top: 1em;
  }

  .grid :global(.viewport) {
    scroll-padding: 2em;
    scrollbar-width: none;
  }

  .caption {
    min-height: 2.6em;
    padding: 0.5em var(--big-side) 0;
    font-size: 1.3em;
    font-weight: 650;
  }

  .gone {
    display: inline-flex;
    align-items: center;
    gap: 0.4em;
    color: var(--dl-danger);
  }

  .empty {
    display: grid;
    flex: 1;
    align-content: center;
    justify-items: center;
    gap: 1.2em;
    text-align: center;
  }

  footer {
    display: flex;
    justify-content: flex-end;
    gap: 2.2em;
    padding: 0.4em var(--big-side) 1.5em;
  }

  .hint {
    display: flex;
    align-items: center;
    gap: 0.6em;
    font-weight: 600;
  }

  .big :global(.button) {
    min-height: 3.1em;
    padding: 0 1.7em;
    border-radius: 0.7em;
    font-size: 1.1em;
  }

  .big :global(.button:focus),
  .tile:focus {
    outline: 0.24em solid var(--dl-text);
    outline-offset: 0.28em;
  }
</style>
