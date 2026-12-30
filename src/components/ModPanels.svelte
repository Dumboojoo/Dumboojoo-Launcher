<script lang="ts">
  import { untrack } from "svelte";
  import { formatPercent } from "../lib/format";
  import { i18n, t } from "../lib/i18n.svelte";
  import { library } from "../lib/library.svelte";
  import { mods } from "../lib/mods.svelte";
  import type { ModPlace } from "../lib/types";

  let { place, game = null }: { place: ModPlace; game?: number | null } = $props();

  // Again after every game that was played, because the areas may show playtimes.
  $effect(() => {
    void library.activity;
    const [where, which] = [place, game];
    return untrack(() => mods.open(where, which));
  });
</script>

{#each mods.panels as panel (panel.mod)}
  <section class="mod-panel" aria-label={panel.title}>
    <header>
      <h2>{panel.title}</h2>
      <!-- At the top, so that nobody takes it for a part of the app. -->
      <p class="origin dim">{t("mods.from", { mod: panel.name })}</p>
    </header>
    {#each panel.content as element, index (index)}
      {#if element.type === "text"}
        <p>{element.text}</p>
      {:else if element.type === "stat"}
        <dl>
          <dt>{element.label}</dt>
          <dd>{element.value}</dd>
        </dl>
      {:else if element.type === "progress"}
        <div class="progress">
          <span>{element.label}</span>
          <span class="dim">{formatPercent(element.value * 100, i18n.locale)}</span>
          <progress value={element.value} aria-label={element.label}></progress>
        </div>
      {:else if element.type === "list"}
        <ul>
          {#each element.items as item, line (line)}<li>{item}</li>{/each}
        </ul>
      {:else}
        <button class="button" onclick={() => mods.click(panel, element.action)}>
          {element.label}
        </button>
      {/if}
    {/each}
  </section>
{/each}

<style>
  .mod-panel {
    display: grid;
    gap: 12px;
    padding: 20px;
    border: 1px solid var(--dl-line);
    border-radius: 14px;
    background: var(--dl-surface);
    overflow-wrap: anywhere;
  }

  h2 {
    font-size: 17px;
  }

  dl,
  .progress {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 2px 12px;
  }

  dt {
    color: var(--dl-text-dim);
  }

  dd {
    font-weight: 600;
  }

  progress {
    flex-basis: 100%;
    height: 6px;
    margin-top: 4px;
    appearance: none;
    border: 0;
    border-radius: 3px;
    background: color-mix(in srgb, var(--dl-text) 14%, transparent);
    overflow: hidden;
  }

  progress::-webkit-progress-bar {
    background: none;
  }

  progress::-webkit-progress-value {
    border-radius: 3px;
    background: var(--dl-accent);
  }

  li {
    padding: 6px 0;
    border-top: 1px solid var(--dl-line);
  }

  li:first-child {
    border-top: 0;
  }

  .button {
    justify-self: start;
    max-width: 100%;
    white-space: normal;
  }

  .origin {
    font-family: var(--dl-font-default);
    font-size: 12px;
  }
</style>
