<script lang="ts">
  import type { Snippet } from "svelte";
  import { formatDate } from "../lib/format";
  import { progress } from "../lib/goals";
  import { i18n, t } from "../lib/i18n.svelte";
  import type { Goal, Milestone } from "../lib/types";
  import Icon, { type IconName } from "./Icon.svelte";

  let {
    item,
    icon,
    name,
    description,
    status,
    children,
  }: {
    item: Goal | Milestone;
    icon: IconName;
    name: string;
    description: string;
    /** How far it is, in words. */
    status: string | undefined;
    children?: Snippet;
  } = $props();

  const done = $derived(item.unlockedAt !== null);
</script>

<li class={{ done }}>
  <span class="badge"><Icon name={icon} size={22} /></span>
  <div class="text">
    <p class="name">{name}</p>
    {#if description}<p class="dim">{description}</p>{/if}
    {#if item.unlockedAt !== null}
      <p class="dim small">
        {t("goals.reachedOn", { date: formatDate(item.unlockedAt, i18n.locale) })}
      </p>
    {:else if status}
      <div class="bar" aria-hidden="true"><div style:width="{progress(item)}%"></div></div>
      <p class="dim small">{status}</p>
    {/if}
  </div>
  {#if children}<div class="tools">{@render children()}</div>{/if}
</li>

<style>
  li {
    display: flex;
    gap: 14px;
    min-width: 0;
  }

  .badge {
    display: grid;
    flex-shrink: 0;
    place-items: center;
    width: 46px;
    height: 46px;
    border-radius: 12px;
    background: var(--dl-surface-raised);
    color: var(--dl-text-dim);
  }

  .done .badge {
    background: var(--dl-accent);
    color: var(--dl-on-accent);
  }

  .text {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .name {
    font-weight: 600;
    line-height: 1.35;
  }

  .dim {
    font-size: 14px;
  }

  .small {
    margin-top: 2px;
    font-size: 13px;
  }

  .bar {
    height: 4px;
    margin-top: 8px;
    overflow: hidden;
    border-radius: 2px;
    background: var(--dl-surface-raised);
  }

  .bar div {
    height: 100%;
    border-radius: 2px;
    background: var(--dl-accent);
  }

  .tools {
    display: flex;
    flex-shrink: 0;
    align-items: flex-start;
  }
</style>
