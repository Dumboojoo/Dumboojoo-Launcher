<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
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
  import ProfileDialog from "./components/ProfileDialog.svelte";
  import Sidebar from "./components/Sidebar.svelte";
  import SizeDialog from "./components/SizeDialog.svelte";
  import TitleBar from "./components/TitleBar.svelte";
  import Toasts from "./components/Toasts.svelte";
  import { api } from "./lib/api";
  import { dialogs } from "./lib/dialogs.svelte";
  import { app } from "./lib/app.svelte";
  import { big } from "./lib/big.svelte";
  import { controller } from "./lib/controller.svelte";
  import { dice } from "./lib/dice.svelte";
  import { errors } from "./lib/errors.svelte";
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
  import GamePage from "./pages/GamePage.svelte";
  import Home from "./pages/Home.svelte";
  import Library from "./pages/Library.svelte";
  import Profile from "./pages/Profile.svelte";
  import Settings from "./pages/Settings.svelte";
  import Statistics from "./pages/Statistics.svelte";
  import Storage from "./pages/Storage.svelte";
  import Welcome from "./pages/Welcome.svelte";

  let phase = $state<"starting" | "failed" | "welcome" | "ready">("starting");
  let listening = false;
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
      phase = settings.language ? "ready" : "welcome";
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
      errors.show(error, () => [
        { label: "actions.retry", run: start },
        { label: "actions.openDataFolder", run: openDataFolder },
      ]);
    }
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

<svelte:window onfocus={() => phase === "ready" && refresh()} />

{#if big.open}<Big />{/if}

<div class="app" hidden={big.open}>
  <div class="titlebar"><TitleBar navigation={phase === "ready"} /></div>

  <div class="content" inert={dialogs.open}>
    {#if phase === "welcome"}
      <Welcome ondone={() => (phase = "ready")} />
    {:else if phase === "failed"}
      <div class="failed">
        <p>{t("errors.codes.DATABASE_OPEN")}</p>
        <button class="button primary" onclick={start}>{t("actions.retry")}</button>
        <button class="button" onclick={openDataFolder}>{t("actions.openDataFolder")}</button>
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
    display: flex;
    flex-wrap: wrap;
    align-content: center;
    gap: 12px;
    height: 100%;
    padding: 0 9vw;
  }

  .failed p {
    flex-basis: 100%;
    font-size: 20px;
  }
</style>
