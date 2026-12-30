<script lang="ts">
  import BarChart, { type Bar } from "../components/BarChart.svelte";
  import GameIcon from "../components/GameIcon.svelte";
  import Icon from "../components/Icon.svelte";
  import ModPanels from "../components/ModPanels.svelte";
  import YearInReview from "../components/YearInReview.svelte";
  import { api } from "../lib/api";
  import { parseDay } from "../lib/chart";
  import { errors } from "../lib/errors.svelte";
  import { formatPercent, formatPlaytime, formatSeconds } from "../lib/format";
  import { i18n, t } from "../lib/i18n.svelte";
  import { library } from "../lib/library.svelte";
  import { router } from "../lib/router.svelte";
  import type { Bucket, SourceId, Statistics } from "../lib/types";

  const PERIODS = ["days", "weeks", "months"] as const;
  type Period = (typeof PERIODS)[number];
  const TOP = 10;

  let found = $state<Statistics>();
  let period = $state<Period>("days");
  let asTable = $state(false);

  // Again after every game that was played while this page is open.
  $effect(() => {
    void library.activity;
    void load();
  });

  async function load() {
    try {
      found = await api.statistics();
    } catch (error) {
      errors.showWithRetry(error, load);
    }
  }

  const sum = (bucket: Bucket) => bucket.games.reduce((all, { seconds }) => all + seconds, 0);

  /** At most three names, the rest is only hinted at. */
  function names(bucket: Bucket): string {
    const all = bucket.games.flatMap(({ gameId }) => library.game(gameId)?.name ?? []);
    const first = all.slice(0, 3).join(", ");
    return all.length > 3 ? t("statistics.others", { names: first }) : first;
  }

  const bars = $derived.by<Bar[]>(() => {
    const short = new Intl.DateTimeFormat(
      i18n.locale,
      period === "months" ? { month: "short" } : { day: "numeric", month: "numeric" },
    );
    const long = new Intl.DateTimeFormat(
      i18n.locale,
      period === "months" ? { month: "long", year: "numeric" } : { dateStyle: "full" },
    );
    const week = new Intl.DateTimeFormat(i18n.locale, { dateStyle: "long" });
    return (found?.[period] ?? []).map((bucket) => {
      const day = parseDay(bucket.start);
      return {
        key: bucket.start,
        label: short.format(day),
        title:
          period === "weeks" ? t("statistics.week", { date: week.format(day) }) : long.format(day),
        seconds: sum(bucket),
        detail: names(bucket),
      };
    });
  });
  const quiet = $derived(bars.every(({ seconds }) => seconds === 0));
  const month = $derived((found?.days ?? []).reduce((all, bucket) => all + sum(bucket), 0));

  const total = $derived(library.games.reduce((all, game) => all + game.playtimeMinutes, 0));
  const played = $derived(library.games.filter((game) => game.playtimeMinutes > 0));
  const top = $derived(
    [...played].sort((a, b) => b.playtimeMinutes - a.playtimeMinutes).slice(0, TOP),
  );
  const sources = $derived(
    (["steam", "epic", "manual"] satisfies SourceId[])
      .map((id) => ({
        id,
        minutes: played
          .filter(({ source }) => source === id)
          .reduce((all, game) => all + game.playtimeMinutes, 0),
      }))
      .filter(({ minutes }) => minutes > 0)
      .sort((a, b) => b.minutes - a.minutes),
  );
  const since = $derived(
    found?.measuredSince
      ? new Intl.DateTimeFormat(i18n.locale, { dateStyle: "long" }).format(
          parseDay(found.measuredSince),
        )
      : undefined,
  );
</script>

<main>
  <h1>{t("statistics.title")}</h1>

  <dl class="tiles">
    <div>
      <dt>{t("statistics.total")}</dt>
      <dd>{formatPlaytime(total, i18n.locale)}</dd>
      <p class="dim">{t("statistics.totalText")}</p>
    </div>
    <div>
      <dt>{t("statistics.month")}</dt>
      <dd>{formatSeconds(month, i18n.locale)}</dd>
      <p class="dim">{t("game.playtimeMeasured")}</p>
    </div>
    <div>
      <dt>{t("statistics.played")}</dt>
      <dd>{played.length}</dd>
      <p class="dim">{t("statistics.playedOf", { total: library.games.length })}</p>
    </div>
  </dl>

  {#if found}
    <section class="panel">
      <header>
        <h2>{t("statistics.over")}</h2>
        {#if since}
          <div class="switch" role="group" aria-label={t("statistics.period")}>
            {#each PERIODS as one (one)}
              <button aria-pressed={period === one} onclick={() => (period = one)}>
                {t(`statistics.periods.${one}`)}
              </button>
            {/each}
          </div>
          <button
            class="icon-button"
            title={t(asTable ? "statistics.asChart" : "statistics.asTable")}
            aria-label={t(asTable ? "statistics.asChart" : "statistics.asTable")}
            onclick={() => (asTable = !asTable)}
          >
            <Icon name={asTable ? "chart" : "table"} />
          </button>
        {/if}
      </header>
      {#if !since}
        <p class="dim">{t("statistics.nothing")}</p>
      {:else if asTable}
        <div class="table">
          <table>
            <thead>
              <tr>
                <th>{t("statistics.date")}</th>
                <th class="number">{t("game.playtime")}</th>
                <th>{t("statistics.games")}</th>
              </tr>
            </thead>
            <tbody>
              {#each bars.toReversed() as bar (bar.key)}
                <tr>
                  <td>{bar.title}</td>
                  <td class="number">{formatSeconds(bar.seconds, i18n.locale)}</td>
                  <td class="dim">{bar.detail}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {:else}
        <BarChart {bars} label={t("statistics.over")} />
        {#if quiet}<p class="dim">{t("statistics.quiet")}</p>{/if}
      {/if}
      {#if since}<p class="dim note">{t("statistics.measured", { date: since })}</p>{/if}
    </section>
  {/if}

  <div class="columns">
    <section class="panel">
      <h2>{t("statistics.top")}</h2>
      {#if top.length === 0}<p class="dim">{t("statistics.nonePlayed")}</p>{/if}
      <ol>
        {#each top as game (game.id)}
          <li>
            <button onclick={() => router.go({ name: "game", id: game.id })}>
              <GameIcon {game} />
              <span class="name">{game.name}</span>
              <span class="value">{formatPlaytime(game.playtimeMinutes, i18n.locale)}</span>
              <span class="track">
                <span style:width="{(game.playtimeMinutes / (top[0]?.playtimeMinutes ?? 1)) * 100}%"
                ></span>
              </span>
            </button>
          </li>
        {/each}
      </ol>
    </section>
    <section class="panel">
      <h2>{t("statistics.sources")}</h2>
      {#if sources.length === 0}<p class="dim">{t("statistics.nonePlayed")}</p>{/if}
      <ol class="sources">
        {#each sources as { id, minutes } (id)}
          <li>
            <span class="name">{t(`library.sources.${id}`)}</span>
            <span class="value">
              {formatPlaytime(minutes, i18n.locale)}
              <span class="dim">{formatPercent((minutes / total) * 100, i18n.locale)}</span>
            </span>
            <span class="track"><span style:width="{(minutes / total) * 100}%"></span></span>
          </li>
        {/each}
      </ol>
    </section>
  </div>

  <div class="mods"><ModPanels place="statistics" /></div>

  {#if found && found.years.length > 0}<YearInReview years={found.years} />{/if}
</main>

<style>
  .mods {
    display: grid;
    gap: 20px;
    margin: 20px 0;
  }

  main {
    height: calc(100% - var(--dl-titlebar));
    margin-top: var(--dl-titlebar);
    padding: 32px var(--dl-page) 48px;
    overflow-y: auto;
  }

  h1 {
    margin-bottom: 24px;
    font-size: 44px;
    font-stretch: 78%;
    font-weight: 700;
  }

  h2 {
    font-size: 17px;
  }

  .tiles {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 20px;
    margin-bottom: 20px;
  }

  .tiles > div,
  .panel {
    padding: 20px;
    border: 1px solid var(--dl-line);
    border-radius: 14px;
    background: var(--dl-surface);
  }

  .tiles dd {
    font-size: 34px;
    font-weight: 650;
    line-height: 1.25;
  }

  .tiles p,
  .note {
    font-size: 13px;
  }

  header {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 40px;
    margin-bottom: 14px;
  }

  header h2 {
    flex: 1;
  }

  .switch {
    display: flex;
    gap: 2px;
    padding: 3px;
    border-radius: var(--dl-radius);
    background: var(--dl-surface-raised);
  }

  .switch button {
    height: 32px;
    padding: 0 14px;
    border-radius: 7px;
    color: var(--dl-text-dim);
    font-size: 14px;
    font-weight: 550;
  }

  .switch button:hover {
    color: var(--dl-text);
  }

  .switch button[aria-pressed="true"] {
    background: var(--dl-text);
    color: var(--dl-on-accent);
  }

  .table {
    max-height: 320px;
    margin-bottom: 14px;
    overflow-y: auto;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 14px;
  }

  th,
  td {
    padding: 7px 14px 7px 0;
    border-bottom: 1px solid var(--dl-line);
    text-align: left;
  }

  th {
    position: sticky;
    top: 0;
    background: var(--dl-surface);
    color: var(--dl-text-dim);
    font-weight: 550;
  }

  .number {
    padding-right: 32px;
    text-align: right;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .columns {
    display: grid;
    grid-template-columns: minmax(0, 3fr) minmax(0, 2fr);
    align-items: start;
    gap: 20px;
    margin: 20px 0;
  }

  .columns h2 {
    margin-bottom: 12px;
  }

  ol {
    display: grid;
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  ol button,
  .sources li {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: 5px 12px;
    width: calc(100% + 16px);
    margin: 0 -8px;
    padding: 6px 8px;
    border-radius: 8px;
    text-align: left;
  }

  .sources li {
    grid-template-columns: minmax(0, 1fr) auto;
  }

  ol button:hover {
    background: color-mix(in srgb, var(--dl-text) 7%, transparent);
  }

  .name {
    overflow: hidden;
    font-weight: 550;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .value {
    font-variant-numeric: tabular-nums;
  }

  .value .dim {
    margin-left: 8px;
  }

  .track {
    grid-column: 1 / -1;
    height: 8px;
  }

  .track span {
    display: block;
    height: 100%;
    min-width: 2px;
    border-radius: 0 4px 4px 0;
    background: var(--dl-accent);
    opacity: 0.82;
  }
</style>
