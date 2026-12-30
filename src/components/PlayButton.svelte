<script lang="ts">
  import { t } from "../lib/i18n.svelte";
  import { library } from "../lib/library.svelte";
  import type { Game } from "../lib/types";
  import Icon from "./Icon.svelte";

  let { game }: { game: Game } = $props();
  const starting = $derived(library.launching === game.id);
</script>

<button
  class="button primary large"
  disabled={library.launching !== undefined}
  onclick={() => library.launch(game)}
>
  <Icon name="play" size={22} />
  {t(starting ? "game.startingButton" : "game.play")}
</button>
