<script lang="ts">
  import { t } from "../lib/i18n.svelte";

  let { text }: { text: string } = $props();

  let copied = $state(false);
  let element = $state<HTMLElement>();

  async function copy() {
    try {
      await navigator.clipboard.writeText(text);
      copied = true;
    } catch {
      // Selecting the text lets the user copy it by hand.
      if (element) getSelection()?.selectAllChildren(element);
    }
  }
</script>

<details>
  <summary>{t("errors.details")}</summary>
  <pre bind:this={element} class="selectable">{text}</pre>
  <button class="button" onclick={copy}>{t(copied ? "actions.copied" : "actions.copy")}</button>
</details>

<style>
  details {
    margin-top: 20px;
  }

  summary {
    width: fit-content;
    color: var(--dl-text-dim);
    cursor: pointer;
  }

  pre {
    margin: 10px 0;
    padding: 12px;
    max-height: 180px;
    overflow: auto;
    border-radius: var(--dl-radius);
    background: var(--dl-bg);
    font:
      13px/1.5 ui-monospace,
      Consolas,
      monospace;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
