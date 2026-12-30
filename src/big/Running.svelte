<script lang="ts">
  import GameTitle from "../components/GameTitle.svelte";
  import { api } from "../lib/api";
  import { big } from "../lib/big.svelte";
  import { errors } from "../lib/errors.svelte";
  import { formatPlaytime } from "../lib/format";
  import { i18n, t } from "../lib/i18n.svelte";
  import { playing } from "../lib/playing.svelte";
  import type { Game } from "../lib/types";

  let { game }: { game: Game } = $props();
  const minutes = $derived(playing.minutes(game.id) ?? 0);

  function stop() {
    api.stopMeasuring(game.id).catch((error) => errors.showWithRetry(error, stop, game.name));
  }
</script>

<section data-scope>
  <GameTitle {game} tag="h1" />
  <p class="state">
    {minutes > 0
      ? t("game.runningSince", { time: formatPlaytime(minutes, i18n.locale) })
      : t("game.runningNow")}
  </p>
  <p class="dim">{t("big.paused")}</p>
  <div class="actions">
    <button class="button large" onclick={stop}>{t("game.stopMeasuring")}</button>
    <button class="button large" onclick={() => big.leave()}>{t("big.leave")}</button>
  </div>
</section>

<style>
  section {
    display: flex;
    flex: 1;
    flex-direction: column;
    justify-content: flex-end;
    padding: 0 var(--big-side) 2em;
  }

  .state {
    margin: 1em 0 0.3em;
    font-size: 1.3em;
    font-weight: 600;
  }

  .actions {
    display: flex;
    gap: 1em;
    margin-top: 1.8em;
  }
</style>
