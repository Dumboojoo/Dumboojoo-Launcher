<script lang="ts">
  import { t } from "../lib/i18n.svelte";
  import { library } from "../lib/library.svelte";
  import { playing } from "../lib/playing.svelte";
  import type { Game } from "../lib/types";
  import Icon from "./Icon.svelte";

  let { game }: { game: Game } = $props();
  const running = $derived(playing.has(game.id));
  const starting = $derived(library.launching === game.id && !running);
</script>

<button
  class={["button primary large", { running }]}
  disabled={running || library.launching !== undefined}
  onclick={() => library.launch(game)}
>
  {#if running}<span class="dot"></span>{:else}<Icon name="play" size={22} />{/if}
  {t(running ? "game.running" : starting ? "game.startingButton" : "game.play")}
</button>

<style>
  .button:not(.running) {
    box-shadow: 0 6px 34px -6px var(--dl-glow);
  }

  .button.running {
    background: var(--dl-surface-raised);
    color: var(--dl-text);
    opacity: 1;
  }

  .dot {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--dl-accent);
  }
</style>
