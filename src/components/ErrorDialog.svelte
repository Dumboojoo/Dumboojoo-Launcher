<script lang="ts">
  import { app } from "../lib/app.svelte";
  import { describeError, errors, technicalDetails, type ErrorAction } from "../lib/errors.svelte";
  import { t, tCount } from "../lib/i18n.svelte";
  import Dialog from "./Dialog.svelte";

  const shown = $derived(errors.current);
  const text = $derived(shown && describeError(shown.error));
  const details = $derived(
    shown &&
      technicalDetails(shown.error, app.info?.version ?? "?", app.info?.platform ?? "unknown"),
  );
  let copied = $state(false);

  function run(action: ErrorAction) {
    close();
    action.run();
  }

  function close() {
    copied = false;
    errors.dismiss();
  }

  async function copy() {
    if (!details) return;
    try {
      await navigator.clipboard.writeText(details);
      copied = true;
    } catch {
      // Selecting the text lets the user copy it by hand.
      const element = document.getElementById("error-details");
      if (element) getSelection()?.selectAllChildren(element);
    }
  }
</script>

{#if shown && text}
  {#key shown.id}
    <Dialog title={t("errors.title")} width={560} alert onclose={close}>
      <div class="text selectable">
        <p class="message">{text.message}</p>
        {#if shown.affected}<p>{t("errors.affected", { name: shown.affected })}</p>{/if}
        {#if text.cause}<p>{text.cause}</p>{/if}
        <p class="dim">{text.hint}</p>
      </div>

      <details>
        <summary>{t("errors.details")}</summary>
        <pre id="error-details" class="selectable">{details}</pre>
        <button class="button" onclick={copy}>
          {t(copied ? "actions.copied" : "actions.copy")}
        </button>
      </details>

      <footer>
        <p class="dim code">
          {t("errors.code")}: <span class="selectable">{shown.error.code}</span>
          {#if errors.queue.length > 1}<br />{tCount("errors.more", errors.queue.length - 1)}{/if}
        </p>
        <button
          class="button"
          onclick={close}
          data-autofocus={shown.actions.length === 0 || undefined}
        >
          {t("actions.close")}
        </button>
        {#each [...shown.actions].reverse() as action, index (action.label)}
          <button
            class={["button", index === shown.actions.length - 1 && "primary"]}
            data-autofocus={index === shown.actions.length - 1 || undefined}
            onclick={() => run(action)}
          >
            {t(action.label)}
          </button>
        {/each}
      </footer>
    </Dialog>
  {/key}
{/if}

<style>
  .text {
    display: grid;
    gap: 8px;
    overflow-wrap: anywhere;
  }

  .message {
    font-size: 17px;
    font-weight: 550;
  }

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

  footer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: 10px;
    margin-top: 24px;
  }

  .code {
    flex: 1 1 100%;
    font-size: 13px;
  }
</style>
