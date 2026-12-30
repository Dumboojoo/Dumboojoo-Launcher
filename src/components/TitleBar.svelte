<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { onMount } from "svelte";
  import { app } from "../lib/app.svelte";
  import { APP_NAME } from "../lib/brand";
  import { dialogs } from "../lib/dialogs.svelte";
  import { errors } from "../lib/errors.svelte";
  import { t } from "../lib/i18n.svelte";
  import { router } from "../lib/router.svelte";
  import Icon from "./Icon.svelte";
  import Logo from "./Logo.svelte";

  let { navigation }: { navigation: boolean } = $props();

  const appWindow = getCurrentWindow();
  let maximized = $state(false);
  // macOS keeps its own window buttons on the left.
  const nativeButtons = $derived(app.info?.platform === "macos");
  const inLibrary = $derived(router.page.name === "library" || router.page.name === "game");

  const report = (error: unknown) => errors.show(error);

  onMount(() => {
    const update = () =>
      appWindow
        .isMaximized()
        .then((value) => (maximized = value))
        .catch(report);
    update();
    const listening = appWindow.onResized(update);
    listening.catch(report);
    return () => listening.then((stop) => stop()).catch(() => {});
  });
</script>

<header class={{ native: nativeButtons }} data-tauri-drag-region>
  <div class="brand">
    <Logo size={22} />
    <span>{APP_NAME}</span>
  </div>

  {#if navigation}
    <nav inert={dialogs.open}>
      <button
        aria-current={router.page.name === "home" ? "page" : undefined}
        onclick={() => router.go({ name: "home" })}
      >
        {t("nav.home")}
      </button>
      <button
        aria-current={inLibrary ? "page" : undefined}
        onclick={() => router.go({ name: "library" })}
      >
        {t("nav.library")}
      </button>
      <button
        aria-current={router.page.name === "settings" ? "page" : undefined}
        onclick={() => router.go({ name: "settings" })}
      >
        {t("nav.settings")}
      </button>
    </nav>
  {/if}

  {#if !nativeButtons}
    <div class="window">
      <button aria-label={t("window.minimize")} onclick={() => appWindow.minimize().catch(report)}>
        <Icon name="minimize" size={16} />
      </button>
      <button
        aria-label={t(maximized ? "window.restore" : "window.maximize")}
        onclick={() => appWindow.toggleMaximize().catch(report)}
      >
        <Icon name={maximized ? "restore" : "maximize"} size={16} />
      </button>
      <button
        class="close"
        aria-label={t("window.close")}
        onclick={() => appWindow.close().catch(report)}
      >
        <Icon name="close" size={16} />
      </button>
    </div>
  {/if}
</header>

<style>
  header {
    position: relative;
    z-index: 10;
    display: flex;
    align-items: center;
    height: var(--dl-titlebar);
    padding-left: 16px;
  }

  header.native {
    padding-left: 88px;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 9px;
    font-weight: 600;
    font-size: 14px;
    pointer-events: none;
  }

  nav {
    display: flex;
    gap: 4px;
    margin-left: 28px;
  }

  nav button {
    position: relative;
    height: var(--dl-titlebar);
    padding: 0 12px;
    color: var(--dl-text-dim);
    font-size: 14px;
    font-weight: 550;
    transition: color 140ms var(--dl-ease);
  }

  nav button:hover,
  nav button[aria-current] {
    color: var(--dl-text);
  }

  nav button[aria-current]::after {
    content: "";
    position: absolute;
    inset: auto 12px 6px;
    height: 2px;
    border-radius: 1px;
    background: var(--dl-accent);
  }

  nav button:focus-visible {
    outline-offset: -4px;
  }

  .window {
    display: flex;
    margin-left: auto;
  }

  .window button {
    display: grid;
    place-items: center;
    width: 46px;
    height: var(--dl-titlebar);
  }

  .window button:hover {
    background: rgb(255 255 255 / 0.14);
  }

  .window .close:hover {
    background: #c42b1c;
    color: white;
  }

  .window button:focus-visible {
    outline-offset: -4px;
  }
</style>
