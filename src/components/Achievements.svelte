<script lang="ts">
  import { api } from "../lib/api";
  import { errors } from "../lib/errors.svelte";
  import { formatDate, formatPercent } from "../lib/format";
  import { i18n, t } from "../lib/i18n.svelte";
  import type { Achievements, Game, LauncherId } from "../lib/types";
  import Icon from "./Icon.svelte";

  let { game, launcher }: { game: Game; launcher: LauncherId } = $props();

  const SHORT = 6;

  let found = $state<Achievements | null>();
  let all = $state(false);
  let turn = 0;

  // Read again after playing, because new ones may have been unlocked.
  $effect(() => {
    void game.lastPlayedAt;
    void load(game.id, i18n.locale);
  });

  async function load(id: number, language: string) {
    const own = ++turn;
    try {
      const result = await api.gameAchievements(id, language);
      if (own === turn) found = result;
    } catch (error) {
      if (own !== turn) return;
      found = null;
      errors.showWithRetry(error, () => load(id, language), game.name);
    }
  }

  const shown = $derived(all ? (found?.list ?? []) : (found?.list ?? []).slice(0, SHORT));
</script>

<section>
  <header>
    <h2>{t("game.achievements.title", { launcher: t(`game.sources.${launcher}`) })}</h2>
    {#if found}
      <p class="count">
        {t("game.achievements.count", { unlocked: found.unlocked, total: found.total })}
      </p>
    {/if}
  </header>

  {#if found}
    <div class="bar" aria-hidden="true">
      <div style:width="{(found.unlocked / found.total) * 100}%"></div>
    </div>
    <ul>
      {#each shown as one, index (index)}
        <li class={{ locked: !one.unlocked }}>
          <span class="badge"><Icon name={one.unlocked ? "trophy" : "lock"} size={20} /></span>
          <div>
            <p class="name">{one.name ?? t("game.achievements.hidden")}</p>
            {#if one.name === null}
              <p class="dim">{t("game.achievements.hiddenText")}</p>
            {:else if one.description}
              <p class="dim">{one.description}</p>
            {/if}
            {#if one.unlocked || one.rarity !== null}
              <p class="dim small">
                {#if one.unlockedAt}
                  <span>
                    {t("game.achievements.unlockedOn", {
                      date: formatDate(one.unlockedAt, i18n.locale),
                    })}
                  </span>
                {:else if one.unlocked}
                  <span>{t("game.achievements.unlocked")}</span>
                {/if}
                {#if one.rarity !== null}
                  <span>
                    {t("game.achievements.rarity", {
                      percent: formatPercent(one.rarity, i18n.locale),
                    })}
                  </span>
                {/if}
              </p>
            {/if}
          </div>
        </li>
      {/each}
    </ul>
    {#if found.list.length > SHORT}
      <button class="button" onclick={() => (all = !all)}>
        {t(all ? "game.achievements.showLess" : "game.achievements.showAll")}
      </button>
    {/if}
  {:else if found === null}
    <p>{t("game.achievements.unavailable")}</p>
    <p class="dim">
      {launcher === "steam"
        ? t("game.achievements.unavailableSteam")
        : t("game.achievements.unavailableOther", { launcher: t(`game.sources.${launcher}`) })}
    </p>
  {/if}
</section>

<style>
  header {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 16px;
    margin-bottom: 12px;
  }

  h2 {
    font-size: 17px;
  }

  .count {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }

  .bar {
    height: 6px;
    margin-bottom: 18px;
    overflow: hidden;
    border-radius: 3px;
    background: var(--dl-surface-raised);
  }

  .bar div {
    height: 100%;
    border-radius: 3px;
    background: var(--dl-accent);
  }

  ul {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
    gap: 16px 24px;
  }

  li {
    display: flex;
    gap: 14px;
    min-width: 0;
  }

  li > div {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .badge {
    display: grid;
    flex-shrink: 0;
    place-items: center;
    width: 42px;
    height: 42px;
    border-radius: 10px;
    background: color-mix(in srgb, var(--dl-accent) 16%, transparent);
    color: var(--dl-accent);
  }

  .locked .badge {
    background: var(--dl-surface-raised);
    color: var(--dl-text-dim);
  }

  .name {
    font-weight: 600;
    line-height: 1.35;
  }

  .locked .name {
    font-weight: 500;
  }

  li .dim {
    font-size: 14px;
  }

  li .small {
    display: flex;
    flex-wrap: wrap;
    gap: 0 14px;
    margin-top: 2px;
    font-size: 13px;
  }

  .button {
    margin-top: 20px;
  }
</style>
