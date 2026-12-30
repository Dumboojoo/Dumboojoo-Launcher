<script lang="ts">
  import Cover from "../components/Cover.svelte";
  import Icon from "../components/Icon.svelte";
  import PlayButton from "../components/PlayButton.svelte";
  import { LONG_DAYS, type DiceFilter } from "../lib/dice";
  import { dice } from "../lib/dice.svelte";
  import { formatDay } from "../lib/format";
  import { i18n, t } from "../lib/i18n.svelte";
  import { library } from "../lib/library.svelte";
  import { turn } from "../lib/pad";

  const filters = $derived<DiceFilter[]>([
    "all",
    "never",
    "long",
    "favorites",
    ...library.collections.map(({ id }) => ({ collection: id })),
  ]);
  const result = $derived(dice.result);
  const cover = $derived(dice.rolling ? library.game(dice.passing) : result);
  const kind = $derived(typeof dice.filter === "object" ? "collection" : dice.filter);

  function name(filter: DiceFilter): string {
    if (typeof filter !== "object") return t(`dice.filters.${filter}`);
    return library.collections.find(({ id }) => id === filter.collection)?.name ?? "";
  }

  function next() {
    const index = filters.findIndex((one) => JSON.stringify(one) === JSON.stringify(dice.filter));
    const filter = filters[turn(index, 1, filters.length)];
    if (filter) dice.use(filter);
  }
</script>

<section data-scope>
  <div class={["cover", { rolling: dice.rolling }]}>
    {#if cover}<Cover game={cover} />{/if}
  </div>
  <div class="text">
    <p class="dim">{t("dice.title")}</p>
    <h1 aria-live="polite">
      {#if dice.rolling}
        {t("dice.rolling")}
      {:else if result}
        {result.name}
      {:else}
        <span class="none">{t(`dice.none.${kind}`, { days: LONG_DAYS })}</span>
      {/if}
    </h1>
    {#if result}
      <p>
        {result.lastPlayedAt
          ? `${t("game.lastPlayed")}: ${formatDay(result.lastPlayedAt, i18n.locale)}`
          : t("home.neverPlayed")}
      </p>
    {/if}
    <div class="actions">
      {#if result}<PlayButton game={result} />{/if}
      <button
        class="button large"
        data-first
        aria-disabled={dice.rolling || dice.games.length === 0}
        onclick={() => !dice.rolling && dice.roll()}
      >
        <Icon name="dice" size={22} />{t("dice.again")}
      </button>
      <button class="button large" onclick={next}>
        {t("dice.from")}: {name(dice.filter)}
      </button>
    </div>
  </div>
</section>

<style>
  section {
    display: flex;
    flex: 1;
    align-items: center;
    gap: 4em;
    min-height: 0;
    padding: 0 var(--big-side);
  }

  .cover {
    flex-shrink: 0;
    width: 19em;
    aspect-ratio: 2 / 3;
    border-radius: var(--dl-radius-cover);
    background: color-mix(in srgb, var(--dl-text) 6%, transparent);
  }

  .rolling {
    opacity: 0.7;
    filter: blur(1px);
  }

  .text {
    display: grid;
    gap: 0.9em;
    min-width: 0;
  }

  h1 {
    font-size: 3.4em;
    font-stretch: 78%;
    font-weight: 700;
    overflow-wrap: anywhere;
  }

  .none {
    display: block;
    max-width: 24em;
    font-size: 0.46em;
    font-stretch: 100%;
    font-weight: 600;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 1em;
    margin-top: 1em;
  }
</style>
