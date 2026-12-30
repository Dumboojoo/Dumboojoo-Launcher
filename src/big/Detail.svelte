<script lang="ts">
  import GameTitle from "../components/GameTitle.svelte";
  import Icon from "../components/Icon.svelte";
  import PlayButton from "../components/PlayButton.svelte";
  import { api } from "../lib/api";
  import { big } from "../lib/big.svelte";
  import { formatDay, formatPlaytime } from "../lib/format";
  import { i18n, t } from "../lib/i18n.svelte";
  import { library } from "../lib/library.svelte";
  import type { Achievements, Game } from "../lib/types";

  let { game }: { game: Game } = $props();

  let achievements = $state<Achievements | null>(null);
  const share = $derived(achievements && achievements.unlocked / achievements.total);

  $effect(() => {
    const { id, source } = game;
    let current = true;
    achievements = null;
    if (source === "manual") return;
    // Only an extra here. The page of the game explains it if they cannot be read.
    api
      .gameAchievements(id, i18n.locale)
      .then((found) => current && (achievements = found))
      .catch(() => {});
    return () => (current = false);
  });
</script>

<section data-scope>
  <GameTitle {game} tag="h1" />

  <dl>
    <div>
      <dt>{t("game.lastPlayed")}</dt>
      <dd>{game.lastPlayedAt ? formatDay(game.lastPlayedAt, i18n.locale) : t("game.never")}</dd>
    </div>
    <div>
      <dt>{t("game.playtime")}</dt>
      <dd>
        {game.playtimeMinutes > 0
          ? formatPlaytime(game.playtimeMinutes, i18n.locale)
          : t("game.playtimeNone")}
      </dd>
    </div>
    {#if achievements && share !== null}
      <div>
        <dt>{t("big.achievements")}</dt>
        <dd>
          {t("game.achievements.count", {
            unlocked: achievements.unlocked,
            total: achievements.total,
          })}
          <span class="bar"><span style:width="{share * 100}%"></span></span>
        </dd>
      </div>
    {/if}
  </dl>

  {#if game.missing}
    <p class="missing"><Icon name="warning" size={26} />{t("big.missing")}</p>
  {/if}

  <div class="actions">
    {#if !game.missing}<PlayButton {game} />{/if}
    <button
      class="button large"
      aria-pressed={game.favorite}
      onclick={() => library.toggleFavorite(game)}
    >
      <Icon name="star" size={22} filled={game.favorite} />
      {t(game.favorite ? "game.removeFavorite" : "game.addFavorite")}
    </button>
    <button class="button large" onclick={() => (big.layer = undefined)}>
      {t("actions.back")}
    </button>
  </div>
</section>

<style>
  section {
    display: flex;
    flex: 1;
    flex-direction: column;
    justify-content: flex-end;
    min-height: 0;
    padding: 0 var(--big-side) 2em;
  }

  dl {
    display: flex;
    flex-wrap: wrap;
    gap: 0.8em 3em;
    margin: 1.4em 0 1.8em;
  }

  dt {
    color: var(--dl-text-dim);
    font-size: 0.86em;
  }

  dd {
    font-size: 1.2em;
    font-weight: 600;
  }

  .bar {
    display: block;
    width: 12em;
    height: 0.36em;
    margin-top: 0.35em;
    overflow: hidden;
    border-radius: 0.2em;
    background: color-mix(in srgb, var(--dl-text) 20%, transparent);
  }

  .bar span {
    display: block;
    height: 100%;
    background: var(--dl-accent);
  }

  .missing {
    display: flex;
    align-items: center;
    gap: 0.6em;
    max-width: 46em;
    margin-bottom: 1.4em;
    color: var(--dl-danger);
  }

  .missing :global(svg) {
    flex-shrink: 0;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 1em;
  }
</style>
