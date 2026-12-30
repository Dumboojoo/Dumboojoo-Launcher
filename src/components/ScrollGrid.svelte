<script lang="ts" generics="Item">
  import { tick, untrack, type Snippet } from "svelte";
  import { layoutGrid } from "../lib/grid";

  let {
    items,
    key,
    minItemWidth,
    gap,
    itemHeight,
    resetOn,
    label,
    startAt = 0,
    onscrolled,
    header,
    children,
  }: {
    items: Item[];
    key: (item: Item) => number | string;
    minItemWidth: number;
    gap: number;
    itemHeight: (width: number) => number;
    /** Jumps back to the top whenever this value changes. */
    resetOn: string;
    label: string;
    startAt?: number;
    onscrolled?: (top: number) => void;
    /** Scrolls away together with the items. */
    header?: Snippet;
    children: Snippet<[Item]>;
  } = $props();

  let viewport = $state<HTMLElement>();
  let list = $state<HTMLElement>();
  let width = $state(0);
  let height = $state(0);
  let scrollTop = $state(0);
  let headerHeight = $state(0);

  const layout = $derived(
    layoutGrid({
      count: items.length,
      width,
      viewportHeight: height,
      scrollTop: scrollTop - headerHeight,
      minItemWidth,
      gap,
      itemHeight,
      overscan: 2,
    }),
  );
  const visible = $derived(
    items
      .slice(layout.first, layout.end)
      .map((item, offset) => ({ item, index: layout.first + offset })),
  );

  // The first run restores the old position, every later one starts at the top.
  let shown: string | undefined;
  $effect(() => {
    const next = resetOn;
    if (width === 0) return;
    const first = shown === undefined;
    if (shown === next) return;
    shown = next;
    const top = first ? untrack(() => startAt) : 0;
    void tick().then(() => viewport?.scrollTo({ top }));
  });

  /** Arrow keys move through the grid, also to rows that are not drawn yet. */
  function onkeydown(event: KeyboardEvent) {
    const steps: Record<string, number> = {
      ArrowLeft: -1,
      ArrowRight: 1,
      ArrowUp: -layout.columns,
      ArrowDown: layout.columns,
    };
    const step = steps[event.key];
    const cell = (event.target as HTMLElement).closest<HTMLElement>("[data-index]");
    if (step === undefined || !cell || !viewport) return;
    event.preventDefault();
    const next = Number(cell.dataset["index"]) + step;
    if (next < 0 || next >= items.length) return;

    const top = headerHeight + Math.floor(next / layout.columns) * layout.rowHeight;
    if (top < viewport.scrollTop) viewport.scrollTop = top;
    else if (top + layout.rowHeight > viewport.scrollTop + height) {
      viewport.scrollTop = top + layout.rowHeight - height;
    }
    scrollTop = viewport.scrollTop;
    requestAnimationFrame(() => {
      const button = list?.querySelector<HTMLElement>(`[data-index="${next}"] button`);
      button?.focus({ preventScroll: true });
      // Also respects the space that a focus ring needs.
      button?.scrollIntoView({ block: "nearest" });
    });
  }
</script>

<div
  class="viewport"
  bind:this={viewport}
  bind:clientHeight={height}
  onscroll={() => {
    scrollTop = viewport?.scrollTop ?? 0;
    onscrolled?.(scrollTop);
  }}
>
  {#if header}<div bind:offsetHeight={headerHeight}>{@render header()}</div>{/if}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <ul
    bind:this={list}
    bind:clientWidth={width}
    aria-label={label}
    style:height="{layout.totalHeight}px"
    {onkeydown}
  >
    {#each visible as { item, index } (key(item))}
      <li
        data-index={index}
        aria-setsize={items.length}
        aria-posinset={index + 1}
        style:width="{layout.itemWidth}px"
        style:height="{layout.rowHeight - gap}px"
        style:transform="translate({(index % layout.columns) * (layout.itemWidth + gap)}px, {Math.floor(
          index / layout.columns,
        ) * layout.rowHeight}px)"
      >
        {@render children(item)}
      </li>
    {/each}
  </ul>
</div>

<style>
  .viewport {
    height: 100%;
    /* Always visible: a scrollbar that comes and goes would change the item size. */
    overflow-y: scroll;
    padding: var(--grid-padding, 0);
  }

  ul {
    position: relative;
  }

  li {
    position: absolute;
    top: 0;
    left: 0;
    contain: layout;
  }
</style>
