<script lang="ts">
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { onMount } from "svelte";
  import { api, artworkUrl, pickFile, pickUrl } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { PICTURE_SIZES, pictureOf } from "../lib/artwork";
  import { errors } from "../lib/errors.svelte";
  import { t } from "../lib/i18n.svelte";
  import { online } from "../lib/online.svelte";
  import { toasts } from "../lib/toasts.svelte";
  import {
    PICTURE_KINDS,
    type Game,
    type GameForm,
    type PictureKind,
    type Suggestions,
  } from "../lib/types";
  import Icon from "./Icon.svelte";

  let {
    game,
    name,
    changes = $bindable(),
  }: { game: Game | undefined; name: string; changes: GameForm["pictures"] } = $props();

  /** The field a dragged file is over. */
  let target = $state<PictureKind>();
  let open = $state<PictureKind>();
  let suggestions = $state<Suggestions>();
  let loading = $state(false);
  let turn = 0;

  function preview(kind: PictureKind): string | null {
    const change = changes[kind];
    if (change?.action === "replace") return pickUrl(change.pick);
    if (!game) return null;
    // Without the user's own picture, the one from the source shows up again.
    const own = game.pictures[kind];
    const stored =
      change?.action === "remove"
        ? own && game.sourcePictures[kind]
        : (own ?? pictureOf(game, kind));
    return stored ? artworkUrl(stored) : null;
  }

  const urls = $derived({
    cover: preview("cover"),
    hero: preview("hero"),
    logo: preview("logo"),
    icon: preview("icon"),
  });
  const chosenPick = $derived.by(() => {
    const change = open && changes[open];
    return change?.action === "replace" ? change.pick : undefined;
  });

  function remove(kind: PictureKind) {
    if (changes[kind]?.action === "replace") delete changes[kind];
    else changes[kind] = { action: "remove" };
  }

  async function use(kind: PictureKind, path: string) {
    try {
      changes[kind] = { action: "replace", pick: await api.pickPicture(path) };
    } catch (error) {
      errors.show(error, () => [{ label: "actions.chooseOtherFile", run: () => choose(kind) }]);
    }
  }

  async function choose(kind: PictureKind) {
    try {
      const types = ["png", "jpg", "jpeg", "webp"];
      const path = await pickFile(t("add.chooseImage"), t("add.imageType"), types);
      if (path) await use(kind, path);
    } catch (error) {
      errors.show(error);
    }
  }

  async function suggest(kind: PictureKind, chosen: number | null = null) {
    const own = ++turn;
    const matches = chosen === null ? [] : (suggestions?.matches ?? []);
    open = kind;
    loading = true;
    if (chosen === null) suggestions = undefined;
    try {
      const found = await api.suggestPictures(kind, game?.id ?? null, name, chosen);
      if (own !== turn) return;
      suggestions = chosen === null ? found : { ...found, matches };
    } catch (error) {
      if (own !== turn) return;
      open = undefined;
      errors.showWithRetry(error, () => suggest(kind, chosen), name);
    } finally {
      if (own === turn) loading = false;
    }
  }

  function closeSuggestions() {
    turn++;
    open = undefined;
    loading = false;
  }

  onMount(() => {
    // Only Windows tells the position in real pixels. The page counts in its own.
    const scale = app.info?.platform === "windows" ? devicePixelRatio : 1;
    const kindAt = ({ x, y }: { x: number; y: number }) =>
      document.elementFromPoint(x / scale, y / scale)?.closest<HTMLElement>("[data-picture]")
        ?.dataset["picture"] as PictureKind | undefined;
    const listening = getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (payload.type === "leave") {
        target = undefined;
        return;
      }
      const kind = kindAt(payload.position);
      target = payload.type === "drop" ? undefined : kind;
      const [path] = payload.type === "drop" ? payload.paths : [];
      if (kind && path) void use(kind, path);
      else if (path) toasts.show(t("add.dropOutside"));
    });
    listening.catch((error) => errors.show(error));
    return () => {
      // Answers that arrive later belong to a form that is gone.
      turn++;
      void listening.then((stop) => stop()).catch(() => {});
    };
  });
</script>

<div>
  <p class="label">{t("add.pictures")}</p>
  <p class="dim small">{t("add.dropHint")} {t("add.sizeHint")}</p>

  <div class="fields">
    {#each PICTURE_KINDS as kind (kind)}
      <div class={["picture", kind, { target: target === kind }]} data-picture={kind}>
        <div class="view">
          {#if urls[kind]}
            <img src={urls[kind]} alt="" draggable="false" />
          {:else}
            <Icon name="image" size={26} />
          {/if}
        </div>
        <div class="bar">
          <span class="name">
            {t(`add.${kind}`)}
            <span class="dim">{PICTURE_SIZES[kind].ratio}</span>
            <span class="dim pixels">{t("add.pixels", PICTURE_SIZES[kind])}</span>
          </span>
          <span class="tools">
            {#if online.ready}
              <button
                type="button"
                class="icon-button"
                title={t("add.suggestions")}
                aria-label={t("add.suggestionsFor", { kind: t(`add.${kind}`) })}
                aria-expanded={open === kind}
                onclick={() => (open === kind ? closeSuggestions() : suggest(kind))}
              >
                <Icon name="sparkle" size={18} />
              </button>
            {/if}
            <button
              type="button"
              class="icon-button"
              title={t("add.chooseImage")}
              aria-label="{t(`add.${kind}`)}: {t('add.chooseImage')}"
              onclick={() => choose(kind)}
            >
              <Icon name="folder" size={18} />
            </button>
            {#if urls[kind] && changes[kind]?.action !== "remove"}
              <button
                type="button"
                class="icon-button"
                title={t("add.removeImage")}
                aria-label="{t(`add.${kind}`)}: {t('add.removeImage')}"
                onclick={() => remove(kind)}
              >
                <Icon name="trash" size={18} />
              </button>
            {/if}
          </span>
        </div>
      </div>
    {/each}
  </div>

  {#if open}
    <div class="suggestions">
      <div class="head">
        <p class="label">{t("add.suggestionsFor", { kind: t(`add.${open}`) })}</p>
        {#if suggestions && suggestions.matches.length > 1}
          <select
            class="field"
            aria-label={t("add.suggestionsGame")}
            value={String(suggestions.chosen)}
            onchange={(event) => open && suggest(open, Number(event.currentTarget.value))}
          >
            {#each suggestions.matches as match (match.id)}
              <option value={String(match.id)}>{match.name}</option>
            {/each}
          </select>
        {/if}
      </div>
      {#if loading}
        <p class="dim" role="status">{t("add.suggestionsLoading")}</p>
      {:else if suggestions?.pictures.length}
        <ul class={open}>
          {#each suggestions.pictures as pick, index (pick)}
            <li>
              <button
                type="button"
                aria-label={t("add.suggestion", { number: index + 1 })}
                aria-pressed={pick === chosenPick}
                onclick={() => open && (changes[open] = { action: "replace", pick })}
              >
                <img src={pickUrl(pick)} alt="" loading="lazy" draggable="false" />
              </button>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="dim" role="status">{t("add.suggestionsNone")}</p>
      {/if}
      <p class="dim small">{t("add.suggestionsCredit")}</p>
    </div>
  {/if}
</div>

<style>
  .label {
    font-weight: 550;
  }

  .small {
    font-size: 13px;
  }

  .fields {
    display: grid;
    grid-template-columns: 148px minmax(0, 2fr) minmax(0, 1fr);
    gap: 12px;
    margin-top: 10px;
  }

  .picture {
    display: flex;
    flex-direction: column;
    overflow: hidden;
    border: 1px solid var(--dl-line);
    border-radius: var(--dl-radius);
    background: var(--dl-surface-raised);
  }

  .picture.cover {
    grid-row: span 2;
  }

  .picture.hero {
    grid-column: span 2;
  }

  .target {
    border-color: var(--dl-accent);
    outline: 1px solid var(--dl-accent);
  }

  .view {
    display: grid;
    flex: 1;
    place-items: center;
    min-height: 86px;
    background: var(--dl-bg);
    color: var(--dl-text-dim);
  }

  .view img {
    width: 100%;
    height: 100%;
    max-height: 210px;
    object-fit: cover;
  }

  .hero .view img {
    height: 110px;
  }

  .logo .view img,
  .icon .view img {
    height: 86px;
    padding: 10px;
    object-fit: contain;
  }

  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    padding: 4px 2px 4px 10px;
    font-size: 13px;
    line-height: 1.35;
  }

  /* Below the text if there is no room beside it. */
  .tools {
    display: flex;
    margin-left: auto;
  }

  .name .dim {
    margin-left: 4px;
  }

  .name .pixels {
    display: block;
    margin: 0;
    white-space: nowrap;
  }

  .bar .icon-button {
    width: 30px;
    height: 32px;
  }

  .suggestions {
    display: grid;
    gap: 10px;
    margin-top: 14px;
    padding: 14px;
    border: 1px solid var(--dl-line);
    border-radius: var(--dl-radius);
  }

  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
  }

  .head select {
    width: 260px;
  }

  ul {
    --height: 132px;
    display: flex;
    gap: 10px;
    overflow-x: auto;
    padding: 4px 4px 10px;
  }

  ul.hero,
  ul.logo {
    --height: 84px;
  }

  ul.icon {
    --height: 64px;
  }

  li {
    flex-shrink: 0;
  }

  li button {
    display: block;
    min-width: calc(var(--height) * 0.66);
    height: var(--height);
    overflow: hidden;
    border-radius: 6px;
    background: var(--dl-surface-raised);
  }

  li img {
    display: block;
    height: 100%;
    max-width: 280px;
    object-fit: contain;
  }

  li button[aria-pressed="true"] {
    box-shadow:
      0 0 0 2px var(--dl-surface),
      0 0 0 4px var(--dl-accent);
  }
</style>
