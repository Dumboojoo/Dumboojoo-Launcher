<script lang="ts">
  import { controller } from "../lib/controller.svelte";
  import { t } from "../lib/i18n.svelte";
  import { shoulderName, type PadButton } from "../lib/pad";

  type Hinted = Exclude<PadButton, "up" | "down" | "left" | "right">;

  /** The sign of a button on the controller or keyboard that is in use. */
  let { button }: { button: Hinted } = $props();

  const style = $derived(controller.style);

  const XBOX = { south: "A", east: "B", west: "X", north: "Y" };
  const SHAPES = {
    south: "M7.500 7.500l9 9M16.500 7.500l-9 9",
    east: "M12 6.500a5.500 5.500 0 1 0 0 11 5.500 5.500 0 0 0 0-11Z",
    west: "M7.500 7.500h9v9h-9z",
    north: "M12 6.500l5.500 9.500h-11z",
  };
  const PLACES = { south: [12, 17], east: [17, 12], west: [7, 12], north: [12, 7] } as const;
  const KEYBOARD: Record<Hinted, string> = {
    south: "Enter",
    east: "Esc",
    west: "P",
    north: "R",
    menu: "M",
    leftShoulder: "keys.pageUp",
    rightShoulder: "keys.pageDown",
  };
</script>

{#if !style}
  <span class="key">
    {button === "leftShoulder" || button === "rightShoulder"
      ? t(KEYBOARD[button])
      : KEYBOARD[button]}
  </span>
{:else if button === "leftShoulder" || button === "rightShoulder"}
  <span class="key">{shoulderName(button, style)}</span>
{:else}
  <svg viewBox="0 0 24 24" aria-hidden="true">
    <circle cx="12" cy="12" r="11.200" />
    {#if button === "menu"}
      <path d="M7 8.500h10M7 12h10M7 15.500h10" />
    {:else if style === "xbox"}
      <text x="12" y="16.600">{XBOX[button]}</text>
    {:else if style === "playstation"}
      <path d={SHAPES[button]} />
    {:else}
      {#each Object.entries(PLACES) as [place, [x, y]] (place)}
        <circle class={{ filled: place === button }} cx={x} cy={y} r="2.300" />
      {/each}
    {/if}
  </svg>
{/if}

<style>
  svg {
    flex-shrink: 0;
    width: 1.7em;
    height: 1.7em;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.4;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  text {
    fill: currentColor;
    stroke: none;
    font-size: 13px;
    font-weight: 700;
    text-anchor: middle;
  }

  .filled {
    fill: currentColor;
  }

  .key {
    display: inline-grid;
    flex-shrink: 0;
    place-items: center;
    min-width: 1.9em;
    height: 1.7em;
    padding: 0 0.5em;
    border: 1.5px solid currentColor;
    border-radius: 0.4em;
    font-size: 0.86em;
    font-weight: 650;
    white-space: nowrap;
  }
</style>
