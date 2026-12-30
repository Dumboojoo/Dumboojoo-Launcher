<script lang="ts">
  import { artworkUrl } from "../lib/api";
  import { pictureOf } from "../lib/artwork";
  import { placeholderLook } from "../lib/placeholder";
  import type { Game } from "../lib/types";

  let { game }: { game: Game } = $props();

  let broken = $state<string>();
  const look = $derived(placeholderLook(game.name));
  const icon = $derived(pictureOf(game, "icon") ?? pictureOf(game, "cover"));
  const image = $derived(icon !== broken ? icon : null);
</script>

<span class="icon" style:--from={look.from} style:--to={look.to} aria-hidden="true">
  {#if image}
    <img
      src={artworkUrl(image)}
      alt=""
      draggable="false"
      decoding="async"
      onerror={() => (broken = image)}
    />
  {:else}
    {look.letter}
  {/if}
</span>

<style>
  .icon {
    display: grid;
    flex-shrink: 0;
    place-items: center;
    width: 26px;
    height: 26px;
    overflow: hidden;
    border-radius: 6px;
    background: linear-gradient(160deg, var(--from), var(--to));
    color: var(--dl-text);
    font-size: 13px;
    font-weight: 700;
    line-height: 1;
  }

  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
</style>
