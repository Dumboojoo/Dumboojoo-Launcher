<script lang="ts">
  import { t } from "../lib/i18n.svelte";
  import Dialog from "./Dialog.svelte";

  let { onclose }: { onclose: () => void } = $props();

  // Long, and hardly anybody reads it. So it is only loaded here.
  const text = import("../../THIRD-PARTY-LICENSES.txt?raw").then((file) => file.default);
</script>

<Dialog title={t("settings.licenses")} width={820} {onclose}>
  <p class="dim">{t("settings.licensesText")}</p>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <pre
    class="selectable"
    tabindex="0"
    role="region"
    aria-label={t("settings.licenses")}
    data-autofocus>{#await text then loaded}{loaded}{/await}</pre>
  <footer>
    <button class="button primary" onclick={onclose}>{t("actions.close")}</button>
  </footer>
</Dialog>

<style>
  pre {
    height: 46vh;
    margin: 14px 0 0;
    padding: 14px 18px;
    overflow-y: auto;
    border-radius: var(--dl-radius);
    background: var(--dl-bg);
    font-family: ui-monospace, Consolas, monospace;
    font-size: 12.5px;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  footer {
    display: flex;
    justify-content: flex-end;
    margin-top: 24px;
  }
</style>
