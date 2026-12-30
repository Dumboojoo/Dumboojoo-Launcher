<script lang="ts">
  import { onMount } from "svelte";
  import GameIcon from "../components/GameIcon.svelte";
  import Icon from "../components/Icon.svelte";
  import { api } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { errors } from "../lib/errors.svelte";
  import { formatBytes, formatDay, formatPlaytime } from "../lib/format";
  import { i18n, t } from "../lib/i18n.svelte";
  import { library } from "../lib/library.svelte";
  import { router } from "../lib/router.svelte";
  import { bySize, isForgotten, needsFolder } from "../lib/sizes";
  import { sizes } from "../lib/sizes.svelte";
  import type { Drive, Game } from "../lib/types";

  const games = $derived(bySize(library.games, i18n.locale));
  const size = (bytes: number) => formatBytes(bytes, i18n.locale, app.info?.platform === "windows");

  onMount(() => void sizes.measureAll());

  /** Games can never take up more than what is used, even while files change. */
  function parts({ total, free, games }: Drive) {
    const used = Math.max(0, total - free);
    const own = Math.min(games, used);
    return [
      { key: "games", bytes: own },
      { key: "other", bytes: used - own },
      { key: "free", bytes: free },
    ];
  }

  async function openLauncher(game: Game) {
    try {
      await api.openInLauncher(game.id);
    } catch (error) {
      errors.showWithRetry(error, () => openLauncher(game), game.name);
    }
  }
</script>

<main>
  <header>
    <div>
      <h1>{t("storage.title")}</h1>
      <p class="dim">{t("storage.text")}</p>
    </div>
    <button
      class="button"
      disabled={sizes.progress !== undefined}
      onclick={() => sizes.measureAll(true)}
    >
      {t("storage.measureAgain")}
    </button>
  </header>

  {#if sizes.drives.length > 0}
    <ul class="drives">
      {#each sizes.drives as drive (drive.path)}
        <li>
          <h2>
            <Icon name="drive" />{drive.path}
            {#if drive.name && drive.name !== drive.path}
              <span class="dim">{drive.name}</span>
            {/if}
          </h2>
          <p class="free">
            {t("storage.total", { free: size(drive.free), total: size(drive.total) })}
          </p>
          <div class="bar" aria-hidden="true">
            {#each parts(drive) as { key, bytes } (key)}
              {#if bytes > 0}<div class={key} style:flex-grow={bytes / drive.total}></div>{/if}
            {/each}
          </div>
          <dl>
            {#each parts(drive) as { key, bytes } (key)}
              <div>
                <dt><span class={["swatch", key]}></span>{t(`storage.${key}`)}</dt>
                <dd>{size(bytes)}</dd>
              </div>
            {/each}
          </dl>
        </li>
      {/each}
    </ul>
  {/if}

  <p class="progress dim" role="status">
    {#if sizes.progress}
      {sizes.progress.total > 0
        ? t("storage.measuring", sizes.progress)
        : t("storage.measuringStart")}
    {/if}
  </p>

  <table>
    <thead>
      <tr>
        <th>{t("storage.game")}</th>
        <th class="number">{t("storage.size")}</th>
        <th>{t("game.lastPlayed")}</th>
        <th class="number">{t("game.playtime")}</th>
        <th><span class="visually-hidden">{t("storage.action")}</span></th>
      </tr>
    </thead>
    <tbody>
      {#each games as game (game.id)}
        <tr>
          <td>
            <button class="game" onclick={() => router.go({ name: "game", id: game.id })}>
              <GameIcon {game} />
              <span>
                {game.name}
                {#if isForgotten(game)}
                  <span class="forgotten">
                    <Icon name="clock" size={14} />{t("storage.forgotten")}
                  </span>
                {/if}
              </span>
            </button>
          </td>
          <td class="number size">
            {#if sizes.measuring.includes(game.id)}
              <span class="dim">{t("game.storageMeasuring")}</span>
            {:else if game.missing}
              <span class="dim">{t("storage.missing")}</span>
            {:else if needsFolder(game)}
              <button class="link" onclick={() => sizes.measure(game)}>
                {t("storage.confirm")}
              </button>
            {:else if sizes.problems[game.id]}
              <button
                class="link"
                onclick={() =>
                  errors.show(sizes.problems[game.id], () => [
                    { label: "actions.retry", run: () => sizes.measure(game) },
                  ])}
              >
                {t("storage.problem")}
              </button>
            {:else if game.sizeBytes === null}
              <span class="dim">{t("storage.unknown")}</span>
            {:else if game.sizePartial}
              <span title={t("storage.partial")}>
                {t("storage.atLeast", { size: size(game.sizeBytes) })}
              </span>
            {:else}
              {size(game.sizeBytes)}
            {/if}
          </td>
          <td>{game.lastPlayedAt ? formatDay(game.lastPlayedAt, i18n.locale) : t("game.never")}</td>
          <td class="number">
            {game.playtimeMinutes > 0
              ? formatPlaytime(game.playtimeMinutes, i18n.locale)
              : t("game.playtimeNone")}
          </td>
          <td class="action">
            {#if game.source === "manual"}
              <button class="button" onclick={() => library.openFolder(game)}>
                {t("actions.openFolder")}
              </button>
            {:else}
              <button
                class="button"
                title={game.source === "epic" ? t("storage.openEpicText") : undefined}
                onclick={() => openLauncher(game)}
              >
                {t(game.source === "steam" ? "storage.openSteam" : "storage.openEpic")}
              </button>
            {/if}
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
</main>

<style>
  main {
    height: calc(100% - var(--dl-titlebar));
    margin-top: var(--dl-titlebar);
    padding: 32px var(--dl-page) 48px;
    overflow-y: auto;
  }

  header {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 32px;
    margin-bottom: 24px;
  }

  header p {
    max-width: 68ch;
    margin-top: 8px;
  }

  h1 {
    font-size: 44px;
    font-stretch: 78%;
    font-weight: 700;
  }

  .drives {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(360px, 1fr));
    gap: 20px;
  }

  .drives li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 14px;
    padding: 20px;
    border: 1px solid var(--dl-line);
    border-radius: 14px;
    background: var(--dl-surface);
  }

  h2 {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
    font-size: 17px;
    overflow-wrap: anywhere;
  }

  h2 .dim {
    font-weight: 400;
  }

  .free {
    font-weight: 550;
  }

  .bar {
    display: flex;
    grid-column: 1 / -1;
    gap: 2px;
    height: 14px;
  }

  .bar div {
    flex-basis: 0;
    min-width: 2px;
  }

  .bar div:first-child {
    border-radius: 4px 0 0 4px;
  }

  .bar div:last-child {
    border-radius: 0 4px 4px 0;
  }

  .games {
    background: var(--dl-text);
  }

  .other {
    background: color-mix(in srgb, var(--dl-text) 47%, var(--dl-bg));
  }

  .bar .free,
  .swatch.free {
    background: color-mix(in srgb, var(--dl-text) 12%, transparent);
  }

  dl {
    display: flex;
    grid-column: 1 / -1;
    gap: 32px;
  }

  dt {
    display: flex;
    align-items: center;
    gap: 7px;
    color: var(--dl-text-dim);
    font-size: 13px;
  }

  .swatch {
    width: 10px;
    height: 10px;
    border-radius: 3px;
  }

  dd {
    font-weight: 600;
  }

  .progress {
    min-height: 24px;
    margin: 18px 0 6px;
    font-size: 14px;
  }

  table {
    width: 100%;
    border-collapse: collapse;
  }

  th {
    padding: 8px 16px 8px 0;
    color: var(--dl-text-dim);
    font-size: 13px;
    font-weight: 550;
    text-align: left;
  }

  td {
    padding: 9px 16px 9px 0;
    border-top: 1px solid var(--dl-line);
  }

  .number {
    text-align: right;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .number + td:not(.number),
  .number + th:not(.number) {
    padding-left: 24px;
  }

  .size {
    font-weight: 600;
  }

  .action {
    padding-right: 0;
    text-align: right;
  }

  .game {
    display: flex;
    align-items: center;
    gap: 12px;
    font-weight: 550;
    text-align: left;
    overflow-wrap: anywhere;
  }

  .game:hover > span {
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  .forgotten {
    display: flex;
    align-items: center;
    gap: 5px;
    width: fit-content;
    margin-top: 3px;
    padding: 1px 8px 1px 6px;
    border: 1px solid var(--dl-line-strong);
    border-radius: 6px;
    font-size: 12px;
  }

  .link {
    font-weight: 550;
    text-decoration: underline;
    text-underline-offset: 3px;
  }
</style>
