<script lang="ts">
  import { onMount } from "svelte";
  import { fade } from "svelte/transition";
  import EmptyLibrary from "./components/EmptyLibrary.svelte";
  import ErrorDialog from "./components/ErrorDialog.svelte";
  import AddOptions from "./components/AddOptions.svelte";
  import Dialog from "./components/Dialog.svelte";
  import GameForm from "./components/GameForm.svelte";
  import ImportDialog from "./components/ImportDialog.svelte";
  import Sidebar from "./components/Sidebar.svelte";
  import TitleBar from "./components/TitleBar.svelte";
  import Toasts from "./components/Toasts.svelte";
  import { api } from "./lib/api";
  import { dialogs } from "./lib/dialogs.svelte";
  import { app } from "./lib/app.svelte";
  import { errors } from "./lib/errors.svelte";
  import { i18n, t } from "./lib/i18n.svelte";
  import { importer } from "./lib/importer.svelte";
  import { library } from "./lib/library.svelte";
  import { router } from "./lib/router.svelte";
  import GamePage from "./pages/GamePage.svelte";
  import Home from "./pages/Home.svelte";
  import Library from "./pages/Library.svelte";
  import Settings from "./pages/Settings.svelte";
  import Welcome from "./pages/Welcome.svelte";

  let phase = $state<"starting" | "failed" | "welcome" | "ready">("starting");
  const page = $derived(router.page);
  const openGame = $derived(page.name === "game" ? library.game(page.id) : undefined);

  async function start() {
    phase = "starting";
    try {
      app.info = await api.appInfo();
      await api.startupCheck();
      const settings = await api.getSettings();
      i18n.use(settings.language ?? i18n.suggested());
      await library.load();
      phase = settings.language ? "ready" : "welcome";
      void library.checkFiles();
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

<svelte:window onfocus={() => phase === "ready" && library.checkFiles()} />

<div class="app">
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
      {:else if library.games.length === 0}
        <EmptyLibrary />
      {:else if page.name === "home"}
        <div class="view" in:fade={{ duration: 160 }}><Home /></div>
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
<ErrorDialog />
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
