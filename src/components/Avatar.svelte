<script lang="ts">
  import Icon from "./Icon.svelte";

  /** `url` is a complete address, so a picture that was just chosen works too. */
  let { url, name, size }: { url: string | null; name: string; size: number } = $props();

  let broken = $state<string>();
  const letter = $derived([...name.trim()][0]?.toLocaleUpperCase());
</script>

<span
  style:width="{size}px"
  style:height="{size}px"
  style:font-size="{size * 0.46}px"
  aria-hidden="true"
>
  {#if url && url !== broken}
    <img src={url} alt="" draggable="false" onerror={() => (broken = url)} />
  {:else if letter}
    {letter}
  {:else}
    <Icon name="user" size={size * 0.62} />
  {/if}
</span>

<style>
  span {
    display: grid;
    flex-shrink: 0;
    place-items: center;
    overflow: hidden;
    border-radius: 50%;
    background: var(--dl-surface-raised);
    color: var(--dl-text);
    font-weight: 650;
    line-height: 1;
  }

  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
</style>
