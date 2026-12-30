<script lang="ts">
  import { LONG_DAYS, type DiceFilter } from "../lib/dice";
  import { dice } from "../lib/dice.svelte";
  import { formatDay, formatPlaytime } from "../lib/format";
  import { i18n, t } from "../lib/i18n.svelte";
  import { library } from "../lib/library.svelte";
  import { router } from "../lib/router.svelte";
  import Cover from "./Cover.svelte";
  import Dialog from "./Dialog.svelte";
  import Icon from "./Icon.svelte";
  import PlayButton from "./PlayButton.svelte";

  const FILTERS = ["all", "never", "long", "favorites"] as const;

  const result = $derived(dice.result);
  const passing = $derived(library.game(dice.passing));
  const none = $derived(
    t(`dice.none.${typeof dice.filter === "object" ? "collection" : dice.filter}`, {
      days: LONG_DAYS,
    }),
  );
  const chosen = $derived(
    typeof dice.filter === "object" ? String(dice.filter.collection) : dice.filter,
  );

  function choose(value: string) {
    const known = FILTERS.find((one) => one === value);
    dice.use((known ?? { collection: Number(value) }) as DiceFilter);
  }

  function details(id: number) {
    dice.close();
    router.go({ name: "game", id });
  }

  // The game starts, so the dice have done their job.
  $effect(() => {
    if (result && library.launching === result.id) dice.close();
  });
</script>

<Dialog title={t("dice.title")} width={620} onclose={() => dice.close()}>
  <label>
    <span class="dim">{t("dice.from")}</span>
    <select class="field" value={chosen} onchange={(event) => choose(event.currentTarget.value)}>
      {#each FILTERS as filter (filter)}
        <option value={filter}>{t(`dice.filters.${filter}`)}</option>
      {/each}
      {#each library.collections as collection (collection.id)}
        <option value={String(collection.id)}>{collection.name}</option>
      {/each}
    </select>
  </label>

  <div class="stage" aria-live="polite">
    {#if dice.rolling}
      <div class="cover rolling">
        {#if passing}<Cover game={passing} />{/if}
      </div>
      <div class="text">
        <span class="die"><Icon name="dice" size={64} /></span>
        <p class="dim">{t("dice.rolling")}</p>
      </div>
    {:else if result}
      {#key result.id}<div class="cover landed"><Cover game={result} /></div>{/key}
      <div class="text">
        <h3>{result.name}</h3>
        <p class="dim">
          {result.lastPlayedAt
            ? `${t("game.lastPlayed")}: ${formatDay(result.lastPlayedAt, i18n.locale)}`
            : t("home.neverPlayed")}
          {#if result.playtimeMinutes > 0}
            <br />{t("game.playtime")}: {formatPlaytime(result.playtimeMinutes, i18n.locale)}
          {/if}
        </p>
        <PlayButton game={result} />
        <button class="link" onclick={() => details(result.id)}>{t("home.details")}</button>
      </div>
    {:else}
      <p class="none">{none}</p>
    {/if}
  </div>

  <footer>
    <button class="button" onclick={() => dice.close()}>{t("actions.close")}</button>
    <button
      class="button"
      data-autofocus
      disabled={dice.games.length === 0}
      aria-disabled={dice.rolling}
      onclick={() => !dice.rolling && dice.roll()}
    >
      <Icon name="dice" />{t("dice.again")}
    </button>
  </footer>
</Dialog>

<style>
  label {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .field {
    width: auto;
    min-width: 240px;
    max-width: 100%;
  }

  .stage {
    display: flex;
    align-items: center;
    gap: 30px;
    min-height: 330px;
    margin: 20px 0;
  }

  .cover {
    flex-shrink: 0;
    width: 214px;
    border-radius: var(--dl-radius-cover);
  }

  .rolling {
    opacity: 0.75;
    filter: blur(1px);
  }

  .landed {
    box-shadow: 0 14px 60px -8px var(--dl-glow);
    animation: land 420ms var(--dl-ease);
  }

  .text {
    display: grid;
    justify-items: start;
    gap: 14px;
    min-width: 0;
  }

  h3 {
    font-size: 34px;
    font-stretch: 82%;
    font-weight: 700;
    line-height: 1.02;
    overflow-wrap: anywhere;
  }

  .die {
    display: block;
    animation: tumble 460ms linear infinite;
  }

  .none {
    max-width: 44ch;
    margin: auto;
    font-size: 17px;
    text-align: center;
  }

  .link {
    color: var(--dl-text-dim);
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  .link:hover {
    color: var(--dl-text);
  }

  footer {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
  }

  @keyframes land {
    from {
      transform: scale(0.82) rotate(-5deg);
      opacity: 0.4;
    }
  }

  @keyframes tumble {
    50% {
      transform: rotate(180deg) scale(0.86);
    }

    to {
      transform: rotate(360deg);
    }
  }
</style>
