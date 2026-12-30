<script lang="ts" module>
  export interface Bar {
    key: string;
    /** Below the bar. */
    label: string;
    /** In the tooltip, for example the whole date. */
    title: string;
    seconds: number;
    detail?: string;
  }
</script>

<script lang="ts">
  import { hasLabel, timeTicks } from "../lib/chart";
  import { formatSeconds } from "../lib/format";
  import { i18n } from "../lib/i18n.svelte";

  let { bars, label, height = 220 }: { bars: Bar[]; label: string; height?: number } = $props();

  let active = $state<number>();
  const ticks = $derived(timeTicks(Math.max(0, ...bars.map(({ seconds }) => seconds))));
  const top = $derived(ticks.at(-1) ?? 1);
  const bar = $derived(active === undefined ? undefined : bars[active]);
  /** The tooltip stays inside: it leans away from the nearer edge. */
  const place = $derived(((active ?? 0) + 0.5) / bars.length);

  function onkeydown(event: KeyboardEvent) {
    const last = bars.length - 1;
    const now = active ?? last;
    const next = { ArrowLeft: now - 1, ArrowRight: now + 1, Home: 0, End: last }[event.key];
    if (next === undefined) return;
    event.preventDefault();
    active = Math.min(last, Math.max(0, next));
  }
</script>

<div class="chart" style:height="{height}px">
  {#each ticks as tick (tick)}
    <div class="tick" style:bottom="{(tick / top) * 100}%">
      <span>{tick === 0 ? "0" : formatSeconds(tick, i18n.locale)}</span>
    </div>
  {/each}
  <!-- One stop for the keyboard, the arrow keys move between the bars. -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div
    class="bars"
    role="img"
    aria-label={label}
    tabindex="0"
    {onkeydown}
    onfocus={() => (active ??= bars.length - 1)}
    onblur={() => (active = undefined)}
    onpointerleave={() => (active = undefined)}
  >
    {#each bars as { key, label: text, seconds }, index (key)}
      <!-- The whole column reacts, because small bars are hard to hit. -->
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class={["column", { active: active === index }]} onpointerenter={() => (active = index)}>
        {#if seconds > 0}<div class="bar" style:height="{(seconds / top) * 100}%"></div>{/if}
        {#if hasLabel(index, bars.length)}<span class="name">{text}</span>{/if}
      </div>
    {/each}
  </div>
  {#if bar}
    <div class="tooltip" style:left="{place * 100}%" style:transform="translateX({-place * 100}%)">
      <strong>{formatSeconds(bar.seconds, i18n.locale)}</strong>
      <span>{bar.title}</span>
      {#if bar.detail}<span class="dim">{bar.detail}</span>{/if}
    </div>
  {/if}
</div>
<p class="visually-hidden" aria-live="polite">
  {bar ? `${bar.title}: ${formatSeconds(bar.seconds, i18n.locale)}` : ""}
</p>

<style>
  .chart {
    position: relative;
    margin: 14px 0 30px 72px;
  }

  .tick {
    position: absolute;
    inset: auto 0 0;
    border-top: 1px solid var(--dl-line);
  }

  .tick span {
    position: absolute;
    right: calc(100% + 10px);
    transform: translateY(-50%);
    color: var(--dl-text-dim);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    line-height: 1;
    white-space: nowrap;
  }

  .bars {
    position: absolute;
    inset: 0;
    display: flex;
  }

  .column {
    position: relative;
    display: flex;
    flex: 1 1 0;
    align-items: flex-end;
    justify-content: center;
    min-width: 0;
    padding: 0 1px;
  }

  .column.active {
    background: color-mix(in srgb, var(--dl-text) 5%, transparent);
  }

  .bar {
    width: 100%;
    max-width: 24px;
    min-height: 2px;
    border-radius: 4px 4px 0 0;
    background: var(--dl-accent);
    opacity: 0.82;
  }

  .active .bar {
    opacity: 1;
  }

  .name {
    position: absolute;
    top: calc(100% + 9px);
    color: var(--dl-text-dim);
    font-size: 12px;
    line-height: 1;
    white-space: nowrap;
  }

  .tooltip {
    position: absolute;
    bottom: calc(100% + 6px);
    z-index: 2;
    display: grid;
    width: max-content;
    max-width: 320px;
    padding: 8px 12px;
    border: 1px solid var(--dl-line);
    border-radius: 9px;
    background: var(--dl-surface-raised);
    box-shadow: 0 8px 28px rgb(0 0 0 / 0.45);
    font-size: 13px;
    pointer-events: none;
  }

  .tooltip strong {
    font-size: 16px;
  }
</style>
