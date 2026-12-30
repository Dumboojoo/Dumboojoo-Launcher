<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { onMount } from "svelte";
  import { artworkUrl } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { big } from "../lib/big.svelte";
  import { APP_NAME } from "../lib/brand";
  import { dialogs } from "../lib/dialogs.svelte";
  import { errors } from "../lib/errors.svelte";
  import { t } from "../lib/i18n.svelte";
  import { profile } from "../lib/profile.svelte";
  import { router } from "../lib/router.svelte";
  import Avatar from "./Avatar.svelte";
  import Icon from "./Icon.svelte";
  import Logo from "./Logo.svelte";

  let { navigation }: { navigation: boolean } = $props();

  const appWindow = getCurrentWindow();
  let maximized = $state(false);
  // macOS keeps its own window buttons on the left.
  const nativeButtons = $derived(app.info?.platform === "macos");
  const current = $derived(router.page.name === "game" ? "library" : router.page.name);

  const PAGES = ["home", "library", "statistics", "storage", "settings"] as const;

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
      {#each PAGES as name (name)}
        <button
          aria-current={current === name ? "page" : undefined}
          onclick={() => router.go({ name })}
        >
          {t(`nav.${name}`)}
        </button>
      {/each}
    </nav>
    <button
      class="big"
      inert={dialogs.open}
      title={t("big.open")}
      aria-label={t("big.open")}
      onclick={() => big.enter()}
    >
      <Icon name="gamepad" size={22} />
    </button>
    <button
      class="profile"
      inert={dialogs.open}
      title={profile.data.name || t("nav.profile")}
      aria-label={t("nav.profile")}
      aria-current={current === "profile" ? "page" : undefined}
      onclick={() => router.go({ name: "profile" })}
    >
      <Avatar
        url={profile.data.avatar ? artworkUrl(profile.data.avatar) : null}
        name={profile.data.name}
        size={28}
      />
    </button>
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
    /* A theme with a broken font must not make this unreadable. */
    font-family: var(--dl-font-default);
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

  .big {
    display: grid;
    place-items: center;
    width: 40px;
    height: 34px;
    margin: 0 8px 0 auto;
    border-radius: 8px;
    color: var(--dl-text-dim);
  }

  .big:hover {
    background: color-mix(in srgb, var(--dl-text) 14%, transparent);
    color: var(--dl-text);
  }

  .profile {
    margin-right: 14px;
    border-radius: 50%;
  }

  .profile[aria-current] {
    box-shadow:
      0 0 0 2px var(--dl-bg),
      0 0 0 4px var(--dl-accent);
  }

  .window {
    display: flex;
  }

  .brand + .window {
    margin-left: auto;
  }

  .window button {
    display: grid;
    place-items: center;
    width: 46px;
    height: var(--dl-titlebar);
  }

  .window button:hover {
    background: color-mix(in srgb, var(--dl-text) 14%, transparent);
  }

  .window .close:hover {
    background: #c42b1c;
    color: white;
  }

  .window button:focus-visible {
    outline-offset: -4px;
  }
</style>
