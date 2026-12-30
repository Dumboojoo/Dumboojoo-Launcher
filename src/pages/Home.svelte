<script lang="ts">
  import Backdrop from "../components/Backdrop.svelte";
  import Cover from "../components/Cover.svelte";
  import GameTitle from "../components/GameTitle.svelte";
  import Icon from "../components/Icon.svelte";
  import ModPanels from "../components/ModPanels.svelte";
  import PlayButton from "../components/PlayButton.svelte";
  import { dice } from "../lib/dice.svelte";
  import { recentGames } from "../lib/filter";
  import { formatDay, formatPlaytime } from "../lib/format";
  import { i18n, t } from "../lib/i18n.svelte";
  import { importer } from "../lib/importer.svelte";
  import { library } from "../lib/library.svelte";
  import { sidewaysWheel } from "../lib/wheel";
  import { router } from "../lib/router.svelte";

  const row = $derived(recentGames(library.games, 12));
  const selected = $derived(library.game(library.selectedId) ?? row[0]);
  const launcher = $derived(selected && selected.source !== "manual" ? selected.source : undefined);
  const played = $derived(row.filter((game) => game.lastPlayedAt !== null).length);
  const rowTitle = $derived(
    played === 0 ? "home.newlyAdded" : played < row.length ? "home.recentAndNew" : "home.recent",
  );

  function onkeydown(event: KeyboardEvent) {
    const step = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
    if (!step) return;
    const buttons = [...(event.currentTarget as HTMLElement).querySelectorAll("button")];
    const next = buttons[buttons.indexOf(event.target as HTMLButtonElement) + step];
    if (!next) return;
    event.preventDefault();
    next.focus();
    next.click();
  }
</script>

{#if selected}
  <Backdrop game={selected} />
  <main>
    <section class="hero">
      <GameTitle game={selected} tag="h1" />
      <p>
        {#if selected.missing}
          <span class="missing"><Icon name="warning" size={18} />{t("game.missing")}</span>
        {:else if selected.lastPlayedAt}
          {t("game.lastPlayed")}: {formatDay(selected.lastPlayedAt, i18n.locale)}
        {:else}
          {t("home.neverPlayed")}
        {/if}
        {#if selected.playtimeMinutes > 0}
          <span class="playtime">
            {t("game.playtime")}: {formatPlaytime(selected.playtimeMinutes, i18n.locale)}
          </span>
        {/if}
      </p>
      <div class="actions">
        {#if selected.missing && launcher}
          <button class="button primary large" onclick={() => importer.start(launcher)}>
            <Icon name="import" />{t("actions.importAgain")}
          </button>
        {:else if selected.missing}
          <button class="button primary large" onclick={() => library.relocate(selected)}>
            <Icon name="folder" />{t("actions.relocate")}
          </button>
        {:else}
          <PlayButton game={selected} />
        {/if}
        <button class="button large" onclick={() => router.go({ name: "game", id: selected.id })}>
          {t("home.details")}
        </button>
        <button class="button large" onclick={() => dice.start()}>
          <Icon name="dice" size={22} />{t("dice.button")}
        </button>
      </div>
    </section>

    <div class="mods"><ModPanels place="home" /></div>

    <section class="recent">
      <h2>{t(rowTitle)}</h2>
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <ul {onkeydown} {@attach sidewaysWheel}>
        {#each row as game (game.id)}
          <li>
            <button
              aria-label={game.name}
              aria-pressed={game.id === selected.id}
              class={{ faded: game.missing }}
              onclick={() => (library.selectedId = game.id)}
              ondblclick={() => router.go({ name: "game", id: game.id })}
            >
              <Cover {game} />
            </button>
          </li>
        {/each}
      </ul>
    </section>
  </main>
{/if}

<style>
  .mods {
    position: absolute;
    top: calc(var(--dl-titlebar) + 20px);
    right: var(--dl-page);
    display: grid;
    gap: 14px;
    width: 300px;
    /* The row with the games below stays free. */
    max-height: calc(100% - var(--dl-titlebar) - 360px);
    overflow-y: auto;
  }

  main {
    position: relative;
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    height: 100%;
  }

  .hero {
    padding: 0 var(--dl-page);
  }

  .hero :global(.title:not(.logo)) {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    max-width: 18ch;
    padding-bottom: 0.08em;
    font-size: clamp(42px, 7vw, 92px);
    font-stretch: 78%;
    font-weight: 700;
    line-height: 0.98;
    overflow-wrap: anywhere;
  }

  .hero p {
    margin: 12px 0 22px;
    color: var(--dl-text);
    font-size: 16px;
  }

  .playtime {
    margin-left: 22px;
  }

  .missing {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--dl-danger);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
  }

  .recent {
    margin-top: clamp(20px, 5vh, 48px);
  }

  .recent h2 {
    padding: 0 var(--dl-page);
    font-size: 16px;
    font-weight: 600;
  }

  ul {
    display: flex;
    gap: 14px;
    overflow-x: auto;
    padding: 20px var(--dl-page) 30px;
    scrollbar-width: none;
  }

  li button {
    display: block;
    width: clamp(104px, 10.5vw, 150px);
    border-radius: var(--dl-radius-cover);
    opacity: 0.72;
    transition:
      opacity 180ms var(--dl-ease),
      transform 180ms var(--dl-ease),
      box-shadow 180ms var(--dl-ease);
  }

  li button:hover,
  li button[aria-pressed="true"] {
    opacity: 1;
  }

  li button[aria-pressed="true"] {
    transform: translateY(-5px);
    box-shadow:
      0 0 0 2px var(--dl-bg),
      0 0 0 4px var(--dl-accent);
  }

  li button:focus-visible {
    outline-offset: 6px;
  }

  .faded :global(.cover) {
    filter: grayscale(0.9);
  }
</style>
