<script lang="ts">
  import { artworkUrl } from "../lib/api";
  import { pictureOf } from "../lib/artwork";
  import type { Game } from "../lib/types";

  /** The logo of the game, or its name if there is none. */
  let { game, tag }: { game: Game; tag: "h1" | "h2" } = $props();

  let broken = $state<string>();
  const logo = $derived(pictureOf(game, "logo"));
  const image = $derived(logo !== broken ? logo : null);
</script>

<svelte:element this={tag} class={["title", { logo: image }]}>
  {#if image}
    <img
      src={artworkUrl(image)}
      alt={game.name}
      draggable="false"
      onerror={() => (broken = image)}
    />
  {:else}
    {game.name}
  {/if}
</svelte:element>

<style>
  .logo {
    display: block;
    padding: 0;
    line-height: 0;
  }

  img {
    display: block;
    max-width: min(100%, 460px);
    max-height: clamp(84px, 19vh, 170px);
    object-fit: contain;
    object-position: 0 100%;
    /* Dark logos need an edge on dark pictures. */
    filter: drop-shadow(0 0 1px rgb(255 255 255 / 0.35)) drop-shadow(0 3px 14px rgb(0 0 0 / 0.55));
  }
</style>
