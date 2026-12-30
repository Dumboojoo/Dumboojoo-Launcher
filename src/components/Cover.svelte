<script lang="ts">
  import { artworkUrl } from "../lib/api";
  import { pictureOf } from "../lib/artwork";
  import { placeholderLook } from "../lib/placeholder";
  import type { Game } from "../lib/types";

  let { game }: { game: Pick<Game, "name" | "pictures" | "sourcePictures"> } = $props();

  let broken = $state<string>();
  const look = $derived(placeholderLook(game.name));
  const cover = $derived(pictureOf(game, "cover"));
  const image = $derived(cover !== broken ? cover : null);
</script>

<div class="cover">
  {#if image}
    <img
      src={artworkUrl(image)}
      alt=""
      draggable="false"
      decoding="async"
      onerror={() => (broken = image)}
    />
  {:else}
    <div class="placeholder" style:--from={look.from} style:--to={look.to} style:--mark={look.mark}>
      <span class="letter" aria-hidden="true">{look.letter}</span>
      <span class="name" aria-hidden="true">{game.name}</span>
    </div>
  {/if}
</div>

<style>
  .cover {
    container-type: inline-size;
    position: relative;
    width: 100%;
    aspect-ratio: 2 / 3;
    overflow: hidden;
    border-radius: var(--dl-radius-cover);
    background: var(--dl-surface);
    text-align: left;
  }

  img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .placeholder {
    position: relative;
    height: 100%;
    background: linear-gradient(160deg, var(--from), var(--to));
  }

  .letter {
    position: absolute;
    top: -14cqw;
    right: -10cqw;
    color: var(--mark);
    font-size: 122cqw;
    font-weight: 700;
    line-height: 1;
  }

  .name {
    position: absolute;
    inset: auto 9cqw 9cqw;
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 4;
    line-clamp: 4;
    overflow: hidden;
    /* The colours below it are always dark, whatever the theme. */
    color: #f5f5f5;
    font-size: clamp(11px, 12.5cqw, 34px);
    font-stretch: 82%;
    font-weight: 680;
    line-height: 1.08;
    overflow-wrap: anywhere;
    hyphens: auto;
  }
</style>
