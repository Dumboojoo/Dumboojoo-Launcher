<script lang="ts">
  import { api } from "../lib/api";
  import { errors } from "../lib/errors.svelte";
  import { formatSeconds } from "../lib/format";
  import { i18n, t, tCount } from "../lib/i18n.svelte";
  import { library } from "../lib/library.svelte";
  import { router } from "../lib/router.svelte";
  import type { YearReview } from "../lib/types";
  import BarChart from "./BarChart.svelte";
  import Cover from "./Cover.svelte";

  /** The newest first. */
  let { years }: { years: number[] } = $props();

  let wanted = $state<number>();
  const year = $derived(wanted !== undefined && years.includes(wanted) ? wanted : years[0]);
  let review = $state<YearReview>();

  $effect(() => {
    void library.activity;
    if (year !== undefined) void load(year);
  });

  async function load(which: number) {
    try {
      const found = await api.yearReview(which);
      if (which === year) review = found;
    } catch (error) {
      errors.showWithRetry(error, () => load(which));
    }
  }

  const month = (index: number, style: "short" | "long") =>
    new Intl.DateTimeFormat(i18n.locale, { month: style }).format(new Date(2026, index, 1));
  const best = $derived.by(() => {
    const most = Math.max(...(review?.months ?? [0]));
    return most > 0 ? { index: review?.months.indexOf(most) ?? 0, seconds: most } : undefined;
  });
  const bars = $derived(
    (review?.months ?? []).map((seconds, index) => ({
      key: String(index),
      label: month(index, "short"),
      title: month(index, "long"),
      seconds,
    })),
  );
  const favorites = $derived(
    (review?.topGames ?? []).flatMap(({ gameId, seconds }) => {
      const game = library.game(gameId);
      return game ? [{ game, seconds }] : [];
    }),
  );
</script>

{#if review}
  <section>
    <header>
      <h2>{t("statistics.review", { year: String(review.year) })}</h2>
      {#if years.length > 1}
        <label>
          <span class="visually-hidden">{t("statistics.year")}</span>
          <select
            class="field"
            value={year}
            onchange={(event) => (wanted = Number(event.currentTarget.value))}
          >
            {#each years as one (one)}<option value={one}>{one}</option>{/each}
          </select>
        </label>
      {/if}
    </header>

    <dl>
      <div class="hero">
        <dt>{t("statistics.hours")}</dt>
        <dd>{formatSeconds(review.seconds, i18n.locale)}</dd>
      </div>
      <div>
        <dt>{t("statistics.gamesPlayed")}</dt>
        <dd>{review.gamesPlayed}</dd>
      </div>
      <div>
        <dt>{t("statistics.daysPlayed")}</dt>
        <dd>{review.daysPlayed}</dd>
      </div>
      <div>
        <dt>{t("statistics.streak")}</dt>
        <dd>{tCount("statistics.streakDays", review.longestStreak)}</dd>
      </div>
      {#if best}
        <div>
          <dt>{t("statistics.bestMonth")}</dt>
          <dd>{month(best.index, "long")}</dd>
        </div>
      {/if}
      {#if review.longestSession}
        <div>
          <dt>{t("statistics.longest")}</dt>
          <dd>{formatSeconds(review.longestSession.seconds, i18n.locale)}</dd>
          <p class="dim">{library.game(review.longestSession.gameId)?.name}</p>
        </div>
      {/if}
    </dl>

    {#if favorites.length > 0}
      <h3>{t("statistics.favorites")}</h3>
      <ol>
        {#each favorites as { game, seconds } (game.id)}
          <li>
            <button aria-label={game.name} onclick={() => router.go({ name: "game", id: game.id })}>
              <Cover {game} />
            </button>
            <p>{formatSeconds(seconds, i18n.locale)}</p>
          </li>
        {/each}
      </ol>
    {/if}
    <BarChart {bars} label={t("statistics.review", { year: String(review.year) })} height={150} />
  </section>
{/if}

<style>
  section {
    padding: 28px;
    border: 1px solid var(--dl-line);
    border-radius: 14px;
    background: var(--dl-surface);
  }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 20px;
  }

  h2 {
    font-size: 36px;
    font-stretch: 78%;
    font-weight: 700;
  }

  h3 {
    margin: 28px 0 12px;
    font-size: 16px;
  }

  dl {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(170px, 1fr));
    gap: 20px 28px;
  }

  dt,
  dl p {
    font-size: 13px;
  }

  dt {
    color: var(--dl-text-dim);
  }

  dd {
    font-size: 24px;
    font-weight: 650;
    line-height: 1.3;
  }

  .hero {
    grid-column: 1 / -1;
  }

  .hero dd {
    font-size: clamp(52px, 7vw, 84px);
    font-stretch: 78%;
    font-weight: 700;
    line-height: 1;
  }

  ol {
    display: flex;
    gap: 14px;
    margin: 0 0 34px;
    padding: 0;
    list-style: none;
  }

  li {
    flex: 0 1 130px;
    min-width: 0;
  }

  li button {
    display: block;
    width: 100%;
    border-radius: var(--dl-radius-cover);
    transition: transform 160ms var(--dl-ease);
  }

  li button:hover {
    transform: translateY(-4px);
  }

  li p {
    margin-top: 6px;
    font-size: 14px;
    font-weight: 550;
  }
</style>
