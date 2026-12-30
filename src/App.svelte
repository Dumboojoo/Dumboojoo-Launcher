<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { onMount, untrack } from "svelte";
  import { fade } from "svelte/transition";
  import Big from "./big/Big.svelte";
  import EmptyLibrary from "./components/EmptyLibrary.svelte";
  import ErrorDialog from "./components/ErrorDialog.svelte";
  import AddOptions from "./components/AddOptions.svelte";
  import Dialog from "./components/Dialog.svelte";
  import DiceDialog from "./components/DiceDialog.svelte";
  import GameForm from "./components/GameForm.svelte";
  import GoalBanner from "./components/GoalBanner.svelte";
  import ImportDialog from "./components/ImportDialog.svelte";
  import ModDialog from "./components/ModDialog.svelte";
  import RestoreDialog from "./components/RestoreDialog.svelte";
  import ProfileDialog from "./components/ProfileDialog.svelte";
  import Sidebar from "./components/Sidebar.svelte";
  import SizeDialog from "./components/SizeDialog.svelte";
  import TitleBar from "./components/TitleBar.svelte";
  import TechnicalDetails from "./components/TechnicalDetails.svelte";
  import Toasts from "./components/Toasts.svelte";
  import UpdateDialog from "./components/UpdateDialog.svelte";
  import { api, toAppError } from "./lib/api";
  import { dialogs } from "./lib/dialogs.svelte";
  import { app } from "./lib/app.svelte";
  import { backup } from "./lib/backup.svelte";
  import { big } from "./lib/big.svelte";
  import { controller } from "./lib/controller.svelte";
  import { dice } from "./lib/dice.svelte";
  import { describeError, errors, technicalDetails } from "./lib/errors.svelte";
  import { goals } from "./lib/goals.svelte";
  import { i18n, t } from "./lib/i18n.svelte";
  import { importer } from "./lib/importer.svelte";
  import { library } from "./lib/library.svelte";
  import { look } from "./lib/look.svelte";
  import { mods } from "./lib/mods.svelte";
  import { online } from "./lib/online.svelte";
  import { playing } from "./lib/playing.svelte";
  import { recentGames } from "./lib/filter";
  import { profile } from "./lib/profile.svelte";
  import { router } from "./lib/router.svelte";
  import { sizes } from "./lib/sizes.svelte";
  import { theme } from "./lib/theme.svelte";
  import type { AppError, Game } from "./lib/types";
  import { updates } from "./lib/updates.svelte";
  import GamePage from "./pages/GamePage.svelte";
  import Home from "./pages/Home.svelte";
  import Library from "./pages/Library.svelte";
  import Profile from "./pages/Profile.svelte";
  import Settings from "./pages/Settings.svelte";
  import Statistics from "./pages/Statistics.svelte";
  import Storage from "./pages/Storage.svelte";
  import Welcome from "./pages/Welcome.svelte";

  /** The entries of the menu bar, see src-tauri/src/menu.rs. */
  const MENU = [
    "about",
    "services",
    "hide",
    "hideOthers",
    "showAll",
    "quit",
    "edit",
    "undo",
    "redo",
    "cut",
    "copy",
    "paste",
    "selectAll",
    "window",
    "minimize",
    "zoom",
    "fullscreen",
    "close",
  ];

  let phase = $state<"starting" | "failed" | "welcome" | "ready">("starting");
  let listening = false;
  /** Why the app could not start. */
  let failure = $state<AppError>();
  let resumed = $state(false);
  let checksUpdates = false;
  const page = $derived(router.page);
  const openGame = $derived(page.name === "game" ? library.game(page.id) : undefined);

  /** The game whose colours the interface takes on. Lists stay neutral. */
  const shownGame = $derived.by(() => {
    if (dice.open && dice.result) return dice.result;
    if (big.open) return big.game;
    if (page.name !== "home") return openGame;
    return library.game(library.selectedId) ?? recentGames(library.games, 1)[0];
  });
  $effect(() => void theme.show(shownGame));

  // Whatever changes in the library can reach a goal.
  $effect(() => {
    void library.activity;
    if (phase === "ready") void goals.check();
  });

  $effect(() => {
    if (phase === "ready") untrack(() => void updates.start(checksUpdates));
  });

  // The menu bar of macOS needs its words, too.
  $effect(() => {
    if (!app.info?.hasMenuBar || phase === "starting") return;
    const labels = Object.fromEntries(MENU.map((name) => [name, t(`menu.${name}`)]));
    api.setMenuLabels(labels).catch((error) => errors.show(error));
  });

  // The symbol next to the clock belongs to the system, which knows no language files.
  $effect(() => {
    if (phase !== "ready" && phase !== "welcome") return;
    const labels = { open: t("tray.open"), quick: t("tray.quick"), quit: t("tray.quit") };
    api.setTrayLabels(labels).catch((error) => errors.show(error));
  });

  /** The search window has no room for errors, and does not know this list of games. */
  async function listenToWindows() {
    await listen("leave-big-screen", () => big.leave());
    await listen<Game>("quick-started", ({ payload }) => library.update(payload));
    await listen<{ gameId?: number; error: AppError }>("quick-failed", ({ payload }) => {
      const game = library.game(payload.gameId);
      if (game) library.showLaunchError(game, payload.error);
      else errors.show(payload.error);
    });
  }

  /** After coming back, for example from a game. */
  function refresh() {
    void library.checkFiles();
    void library.refreshPlaytimes();
  }

  async function start() {
    phase = "starting";
    try {
      app.info = await api.appInfo();
      await api.startupCheck();
      // Before the first text, because the language can come from a mod.
      await look.load();
      const settings = await api.getSettings();
      i18n.use(settings.language ?? i18n.suggested());
      theme.enabled = settings.coverColors;
      await Promise.all([library.load(), profile.load()]);
      resumed = settings.language !== null;
      checksUpdates = settings.checkUpdates;
      phase = resumed && !settings.welcomeOpen ? "ready" : "welcome";
      backup.greet();
      void library.checkFiles();
      void library.refreshPlaytimes();
      playing.start().catch((error) => errors.show(error));
      if (!listening) {
        listening = true;
        listenToWindows().catch((error) => errors.show(error));
        controller.start().catch((error) => errors.show(error));
        look.start().catch((error) => errors.show(error));
        mods.start().catch((error) => errors.show(error));
      }
      online.start(settings.steamGridDb).catch((error) => errors.show(error));
    } catch (error) {
      phase = "failed";
      failure = toAppError(error);
      errors.show(error, () => [
        { label: "actions.retry", run: start },
        { label: "actions.openDataFolder", run: openDataFolder },
      ]);
    }
  }

  /** From a game to where it was opened. */
  function goBack(event: Event) {
    if (page.name !== "game" || dialogs.open || big.open || event.defaultPrevented) return;
    event.preventDefault();
    router.back();
  }

  // The keyboard goes on at the game that was just open.
  let before: number | undefined;
  $effect(() => {
    const left = before;
    before = page.name === "game" ? page.id : undefined;
    if (left !== undefined && before === undefined) focusTile(left);
  });

  /** The list first has to scroll back to where it was, which takes a few pictures. */
  function focusTile(id: number, tries = 10) {
    requestAnimationFrame(() => {
      if (document.activeElement !== document.body) return;
      const tile = document.querySelector<HTMLElement>(`.view [data-game="${id}"]`);
      if (tile) tile.focus({ preventScroll: true });
      else if (tries > 0) focusTile(id, tries - 1);
    });
  }

  function openDataFolder() {
    api.openDataFolder().catch((error) => errors.show(error));
  }

  onMount(() => {
    // Until the saved language is known, errors use the one of the system.
    i18n.use(i18n.suggested());
    void start();
  });
</script>

<svelte:window
  onfocus={() => phase === "ready" && refresh()}
  onkeydown={(event) => {
    const typing = (event.target as HTMLElement).matches?.("input, textarea, select");
    if (!typing && (event.key === "Escape" || (event.key === "ArrowLeft" && event.altKey))) {
      goBack(event);
    }
  }}
  onmouseup={(event) => {
    if (event.button === 3) goBack(event);
  }}
/>

{#if big.open}<Big />{/if}

<div class="app" hidden={big.open}>
  <div class="titlebar"><TitleBar navigation={phase === "ready"} /></div>

  <div class="content" inert={dialogs.open}>
    {#if phase === "welcome"}
      <Welcome {resumed} ondone={() => (phase = "ready")} />
    {:else if phase === "failed" && failure}
      {const text = $derived(describeError(failure))}
      <div class="failed">
        <h1>{t("errors.title")}</h1>
        <p>{text.message} {text.cause ?? ""}</p>
        <p class="dim">{text.hint}</p>
        <div class="buttons">
          <button class="button primary" onclick={start}>{t("actions.retry")}</button>
          <button class="button" onclick={openDataFolder}>{t("actions.openDataFolder")}</button>
        </div>
        <p class="dim">{t("errors.code")}: <span class="selectable">{failure.code}</span></p>
        <TechnicalDetails text={technicalDetails(failure)} />
      </div>
    {:else if phase === "ready"}
      {#if page.name === "settings"}
        <div class="view" in:fade={{ duration: 160 }}><Settings /></div>
      {:else if page.name === "profile"}
        <div class="view" in:fade={{ duration: 160 }}><Profile /></div>
      {:else if library.games.length === 0}
        <EmptyLibrary />
      {:else if page.name === "home"}
        <div class="view" in:fade={{ duration: 160 }}><Home /></div>
      {:else if page.name === "statistics"}
        <div class="view" in:fade={{ duration: 160 }}><Statistics /></div>
      {:else if page.name === "storage"}
        <div class="view" in:fade={{ duration: 160 }}><Storage /></div>
      {:else}
        <div class="with-sidebar">
          <Sidebar />
          {#key openGame?.id}
            <div class="view" in:fade={{ duration: 160 }}>
              {#if openGame}<GamePage game={openGame} />{:else}<Library />{/if}
            </div>
          {/key}
        </div>
      {/if}
    {/if}
  </div>
</div>

{#if importer.choosing}
  <Dialog title={t("actions.addGames")} onclose={() => (importer.choosing = false)}>
    <AddOptions />
  </Dialog>
{/if}
{#if importer.source}<ImportDialog source={importer.source} />{/if}
{#if library.editor}
  {#key library.editor}<GameForm editor={library.editor} />{/key}
{/if}
{#if dice.open && !big.open}<DiceDialog />{/if}
{#if profile.editing}<ProfileDialog />{/if}
{#if mods.asking}<ModDialog mod={mods.asking} />{/if}
{#if backup.asking}<RestoreDialog about={backup.asking.about} />{/if}
{#if updates.open && updates.found}<UpdateDialog found={updates.found} />{/if}
{#if sizes.asking}<SizeDialog game={sizes.asking} />{/if}
<ErrorDialog />
<GoalBanner />
<Toasts />

<style>
  .app,
  .content,
  .view {
    position: relative;
    height: 100%;
  }

  .view {
    /* Keeps the margins of a page inside, otherwise they push the title bar down. */
    display: flow-root;
    min-width: 0;
    min-height: 0;
  }

  .with-sidebar {
    display: grid;
    grid-template-columns: 264px minmax(0, 1fr);
    grid-template-rows: 100%;
    height: 100%;
    padding-top: var(--dl-titlebar);
  }

  .titlebar {
    position: absolute;
    inset: 0 0 auto;
    z-index: 10;
  }

  .failed {
    display: grid;
    align-content: center;
    gap: 12px;
    overflow-y: auto;
    height: 100%;
    padding: 0 9vw;
  }

  .failed h1 {
    font-size: 28px;
  }

  .failed p {
    max-width: 68ch;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    margin: 12px 0;
  }
</style>
