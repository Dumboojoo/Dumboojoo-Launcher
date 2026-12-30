<script lang="ts">
  import { fly } from "svelte/transition";
  import { toasts } from "../lib/toasts.svelte";
</script>

<div role="status">
  {#each toasts.items as toast (toast.id)}
    <p transition:fly={{ y: 16, duration: 180 }}>{toast.text}</p>
  {/each}
</div>

<style>
  div {
    position: fixed;
    right: 24px;
    bottom: 24px;
    z-index: 35;
    display: grid;
    justify-items: end;
    gap: 8px;
    pointer-events: none;
  }

  p {
    max-width: 420px;
    padding: 12px 16px;
    border: 1px solid var(--dl-line);
    border-radius: var(--dl-radius);
    background: var(--dl-surface-raised);
    box-shadow: 0 8px 28px rgb(0 0 0 / 0.4);
    font-weight: 550;
    overflow-wrap: anywhere;
  }
</style>
