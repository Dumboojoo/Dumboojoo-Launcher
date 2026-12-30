<script lang="ts">
  import { tick } from "svelte";
  import { app } from "../lib/app.svelte";
  import { describeError, technicalDetails } from "../lib/errors.svelte";
  import { formatPlaytime } from "../lib/format";
  import { i18n, t, tCount } from "../lib/i18n.svelte";
  import { importer } from "../lib/importer.svelte";
  import type { ImportProblem, LauncherId } from "../lib/types";
  import Dialog from "./Dialog.svelte";
  import Icon from "./Icon.svelte";
  import TechnicalDetails from "./TechnicalDetails.svelte";

  let { source }: { source: LauncherId } = $props();

  const launcher = $derived(t(`game.sources.${source}`));
  const preview = $derived(importer.preview);
  const report = $derived(importer.report);
  const count = $derived(importer.selected.size);
  const all = $derived(count > 0 && count === preview?.games.length);
  const found = $derived<ImportProblem[]>(
    report?.problems ?? preview?.problems.map((error) => ({ game: "", error })) ?? [],
  );
  const problems = $derived(
    found.map(({ game, error }) => ({ game, code: error.code, text: describeError(error) })),
  );

  const details = $derived(
    found
      .map(({ error }) =>
        technicalDetails(error, app.info?.version ?? "?", app.info?.platform ?? "unknown"),
      )
      .join("\n\n"),
  );

  /** The dialog changes while it is open, and the focused element can vanish. */
  function takeLostFocus(element: HTMLElement) {
    void tick().then(() => {
      const active = document.activeElement;
      if (active === document.body || active?.contains(element)) element.focus();
    });
  }

  /** An import cannot be stopped halfway, so the dialog waits for it. */
  function close() {
    if (!importer.busy) importer.close();
  }
</script>

{#snippet problemList()}
  <p class="strong">{t("errors.title")}</p>
  <ul class="problems selectable">
    {#each problems as { game, code, text }, index (index)}
      <li>
        <Icon name="warning" size={18} />
        <div>
          {#if game}<p class="strong">{game}</p>{/if}
          <p>{text.message}</p>
          {#if text.cause}<p>{text.cause}</p>{/if}
          <p class="dim">{text.hint}</p>
          <p class="dim small">{t("errors.code")}: {code}</p>
        </div>
      </li>
    {/each}
  </ul>
  <TechnicalDetails text={details} />
{/snippet}

<Dialog title={t("import.title", { launcher })} width={600} onclose={close}>
  {#if report}
    <p>{tCount("import.problems", problems.length)}</p>
    {@render problemList()}
    <footer>
      <button class="button" onclick={() => importer.start(source, importer.account)}>
        {t("actions.retry")}
      </button>
      <button class="button primary" {@attach takeLostFocus} onclick={close}>
        {t("actions.done")}
      </button>
    </footer>
  {:else if !preview}
    <p class="dim" role="status">{t("import.searching")}</p>
    <footer>
      <button class="button" onclick={close}>{t("actions.cancel")}</button>
    </footer>
  {:else}
    {#if preview.accounts.length > 1}
      <label class="account">
        <span>{t("import.account")}</span>
        <select
          class="field"
          value={importer.account ?? ""}
          disabled={importer.busy}
          onchange={(event) => importer.start(source, event.currentTarget.value)}
        >
          {#if !importer.account}<option value="" disabled>{t("import.chooseAccount")}</option>{/if}
          {#each preview.accounts as account (account.id)}
            <option value={account.id}>{account.name}</option>
          {/each}
        </select>
      </label>
    {/if}

    {#if preview.games.length === 0}
      {#if problems.length > 0}
        {@render problemList()}
      {:else}
        <p>{t("import.none", { launcher })}</p>
      {/if}
    {:else}
      <div class="head">
        <p class="dim">{tCount("import.found", preview.games.length)}</p>
        <button class="button" disabled={importer.busy} onclick={() => importer.toggleAll()}>
          {t(all ? "import.selectNone" : "import.selectAll")}
        </button>
      </div>
      <ul class="games">
        {#each preview.games as game (game.sourceId)}
          <li>
            <label>
              <input
                type="checkbox"
                checked={importer.selected.has(game.sourceId)}
                disabled={importer.busy}
                onchange={() => importer.toggle(game.sourceId)}
              />
              <span class="name">{game.name}</span>
              <span class="dim small">
                {#if game.known}{t("import.known")}{:else if game.playtimeMinutes}{formatPlaytime(
                    game.playtimeMinutes,
                    i18n.locale,
                  )}{/if}
              </span>
            </label>
          </li>
        {/each}
      </ul>
    {/if}
    {#if problems.length > 0 && preview.games.length > 0}
      <details>
        <summary>{tCount("import.problems", problems.length)}</summary>
        {@render problemList()}
      </details>
    {/if}

    {#if importer.progress}
      <progress
        value={importer.progress.done}
        max={importer.progress.total}
        aria-label={t("import.running")}
      ></progress>
    {/if}
    <footer>
      {#if source === "epic" && preview.games.length > 0}
        <p class="dim small">{t("import.epicPlaytime")}</p>
      {/if}
      <button class="button" disabled={importer.busy} onclick={close}>
        {t(preview.games.length === 0 ? "actions.close" : "actions.cancel")}
      </button>
      {#if preview.games.length === 0 && problems.length > 0}
        <button
          class="button primary"
          disabled={importer.scanning}
          {@attach takeLostFocus}
          onclick={() => importer.start(source, importer.account)}
        >
          {t("actions.retry")}
        </button>
      {/if}
      {#if preview.games.length > 0}
        <button
          class="button primary"
          {@attach takeLostFocus}
          disabled={count === 0 || importer.busy || importer.scanning || importer.needsAccount}
          onclick={() => importer.run()}
        >
          {importer.busy
            ? t("import.running")
            : importer.scanning
              ? t("import.searching")
              : tCount("import.run", count)}
        </button>
      {/if}
    </footer>
  {/if}
</Dialog>

<style>
  .account {
    display: grid;
    gap: 6px;
    margin-bottom: 18px;
    font-weight: 550;
  }

  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    margin-bottom: 8px;
  }

  .games {
    max-height: min(46vh, 420px);
    overflow-y: auto;
    border-block: 1px solid var(--dl-line);
  }

  .games li {
    content-visibility: auto;
    contain-intrinsic-height: 44px;
  }

  .games label {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 44px;
    padding: 0 10px;
    border-radius: 8px;
  }

  .games label:hover {
    background: var(--dl-surface-raised);
  }

  input {
    flex-shrink: 0;
    width: 18px;
    height: 18px;
    margin: 0;
    accent-color: var(--dl-accent);
  }

  .name {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .small {
    font-size: 13px;
  }

  .strong {
    font-weight: 600;
  }

  details {
    margin-top: 14px;
  }

  summary {
    width: fit-content;
    cursor: pointer;
  }

  .problems {
    display: grid;
    gap: 14px;
    max-height: 40vh;
    margin-top: 12px;
    overflow-y: auto;
  }

  .problems li {
    display: flex;
    gap: 12px;
    overflow-wrap: anywhere;
  }

  .problems li > :global(svg) {
    margin-top: 2px;
    color: var(--dl-danger);
  }

  progress {
    display: block;
    width: 100%;
    height: 6px;
    margin-top: 18px;
    overflow: hidden;
    appearance: none;
    border: 0;
    border-radius: 3px;
    background: var(--dl-surface-raised);
  }

  progress::-webkit-progress-bar {
    background: var(--dl-surface-raised);
  }

  progress::-webkit-progress-value {
    background: var(--dl-accent);
  }

  footer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: 10px;
    margin-top: 22px;
  }

  footer p {
    flex: 1 1 200px;
  }
</style>
