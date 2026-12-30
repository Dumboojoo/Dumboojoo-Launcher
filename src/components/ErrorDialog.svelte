<script lang="ts">
  import { app } from "../lib/app.svelte";
  import { big } from "../lib/big.svelte";
  import { describeError, errors, technicalDetails, type ErrorAction } from "../lib/errors.svelte";
  import { t, tCount } from "../lib/i18n.svelte";
  import Dialog from "./Dialog.svelte";
  import TechnicalDetails from "./TechnicalDetails.svelte";

  const shown = $derived(errors.current);
  const text = $derived(shown && describeError(shown.error));
  // Choosing a file or filling in a form does not work with a controller.
  const WITH_CONTROLLER = ["actions.retry", "actions.startAsAdmin", "actions.openDataFolder"];
  const actions = $derived(
    (shown?.actions ?? []).filter(({ label }) => !big.open || WITH_CONTROLLER.includes(label)),
  );
  const details = $derived(
    shown &&
      technicalDetails(shown.error, app.info?.version ?? "?", app.info?.platform ?? "unknown"),
  );

  function run(action: ErrorAction) {
    close();
    action.run();
  }

  function close() {
    errors.dismiss();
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
        {#if actions.length < shown.actions.length}<p>{t("big.needsMouse")}</p>{/if}
      </div>

      <TechnicalDetails text={details ?? ""} />

      <footer>
        <p class="dim code">
          {t("errors.code")}: <span class="selectable">{shown.error.code}</span>
          {#if errors.queue.length > 1}<br />{tCount("errors.more", errors.queue.length - 1)}{/if}
        </p>
        <button class="button" onclick={close} data-autofocus={actions.length === 0 || undefined}>
          {t("actions.close")}
        </button>
        {#each [...actions].reverse() as action, index (action.label)}
          <button
            class={["button", index === actions.length - 1 && "primary"]}
            data-autofocus={index === actions.length - 1 || undefined}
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
