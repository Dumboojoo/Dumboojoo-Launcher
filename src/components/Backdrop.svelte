<script lang="ts">
  import { fade } from "svelte/transition";
  import { artworkUrl } from "../lib/api";
  import { pictureOf } from "../lib/artwork";
  import { placeholderLook } from "../lib/placeholder";
  import type { Game } from "../lib/types";

  /**
   * `side` puts the picture to the right of the text, for low and wide places.
   * Pictures from Steam are three times as wide as high, so filling a whole page
   * with one would cut most of it off. A blurred copy fills the rest instead.
   */
  let { game, side = false }: { game: Game; side?: boolean } = $props();

  const look = $derived(placeholderLook(game.name));
  const hero = $derived(pictureOf(game, "hero"));
  const image = $derived(hero ?? pictureOf(game, "cover"));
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
        <img class="fill" src={artworkUrl(image)} alt="" draggable="false" />
      {/if}
      {#if hero}
        <img class={["picture", { side }]} src={artworkUrl(hero)} alt="" draggable="false" />
      {/if}
    </div>
  {/key}
  <div class={["shade", { beside: side }]}></div>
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

  .fill {
    inset: -60px;
    width: calc(100% + 120px);
    height: calc(100% + 120px);
    object-fit: cover;
    filter: blur(36px) saturate(1.2) brightness(0.8);
  }

  .picture {
    bottom: auto;
    width: 100%;
    height: auto;
    max-height: 100%;
    object-fit: cover;
    object-position: 50% 25%;
    mask-image: linear-gradient(to top, transparent, #000 22%);
  }

  .side {
    left: auto;
    width: auto;
    height: 100%;
    max-width: 100%;
    mask-image: linear-gradient(to right, transparent, #000 22%);
  }

  .shade {
    background:
      linear-gradient(
        to bottom,
        color-mix(in srgb, var(--dl-bg) 62%, transparent),
        transparent 100px
      ),
      linear-gradient(
        to top,
        var(--dl-bg) 4%,
        color-mix(in srgb, var(--dl-bg) 70%, transparent) 32%,
        transparent 62%
      ),
      linear-gradient(to right, color-mix(in srgb, var(--dl-bg) 45%, transparent), transparent 55%);
  }

  .beside {
    background: linear-gradient(
      to right,
      color-mix(in srgb, var(--dl-bg) 70%, transparent),
      transparent 50%
    );
  }
</style>
