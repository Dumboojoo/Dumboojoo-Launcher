<script lang="ts">
  import { fade } from "svelte/transition";
  import { artworkUrl } from "../lib/api";
  import { placeholderLook } from "../lib/placeholder";
  import type { Game } from "../lib/types";

  let { game }: { game: Game } = $props();

  const look = $derived(placeholderLook(game.name));
  const image = $derived(game.heroImage ?? game.coverImage);
</script>

<!-- Old and new picture overlap while they fade, so the change is soft. -->
<div class="backdrop" aria-hidden="true">
  {#key `${game.id}:${image}`}
    <div
      class="layer"
      style:--from={look.from}
      style:--to={look.to}
      transition:fade={{ duration: 420 }}
    >
      {#if image}
        <img
          class={{ blurred: !game.heroImage }}
          src={artworkUrl(image)}
          alt=""
          draggable="false"
        />
      {/if}
    </div>
  {/key}
  <div class="shade"></div>
</div>

<style>
  .backdrop,
  .layer,
  .shade,
  img {
    position: absolute;
    inset: 0;
  }

  .backdrop {
    overflow: hidden;
  }

  .layer {
    background: radial-gradient(120% 120% at 85% 0%, var(--from), var(--to) 55%, var(--dl-bg));
  }

  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    object-position: 50% 25%;
  }

  /* A cover is too small and too narrow for a sharp background. */
  .blurred {
    inset: -60px;
    width: calc(100% + 120px);
    height: calc(100% + 120px);
    filter: blur(36px) saturate(1.2);
  }

  .shade {
    background:
      linear-gradient(to bottom, rgb(12 12 12 / 0.62), transparent 110px),
      linear-gradient(to top, var(--dl-bg) 6%, rgb(12 12 12 / 0.78) 38%, transparent 78%),
      linear-gradient(to right, rgb(12 12 12 / 0.72), transparent 62%);
  }
</style>
