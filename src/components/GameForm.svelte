<script lang="ts">
  import { api, pickFile, pickFolder } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { errors } from "../lib/errors.svelte";
  import { t } from "../lib/i18n.svelte";
  import { library, type Editor } from "../lib/library.svelte";
  import { router } from "../lib/router.svelte";
  import type { Game, ImageChange } from "../lib/types";
  import Dialog from "./Dialog.svelte";
  import Icon from "./Icon.svelte";

  let { editor }: { editor: NonNullable<Editor> } = $props();

  // The dialog is created anew for every game, so these start values are final.
  // svelte-ignore state_referenced_locally
  const game: Game | undefined = editor.mode === "edit" ? editor.game : undefined;
  // svelte-ignore state_referenced_locally
  const file =
    editor.mode === "add"
      ? editor.file.path
      : (editor.game.execPath ?? editor.game.installDir ?? "");

  // svelte-ignore state_referenced_locally
  let name = $state(editor.mode === "add" ? editor.file.name : editor.game.name);
  let launchArgs = $state(game?.launchArgs ?? "");
  let workingDir = $state(game?.workingDir ?? null);
  let runAsAdmin = $state(game?.runAsAdmin ?? false);
  let images = $state<Record<"cover" | "hero", ImageChange>>({
    cover: { action: "keep" },
    hero: { action: "keep" },
  });
  let saving = $state(false);
  /** Steam and Epic start their games themselves, so these options would do nothing. */
  const ownStart = !game || game.source === "manual";

  const nameMissing = $derived(name.trim() === "");

  function close() {
    library.editor = undefined;
  }

  /** Saving cannot be taken back, so the dialog waits for it. */
  function cancel() {
    if (!saving) close();
  }

  function hasImage(kind: "cover" | "hero"): boolean {
    const change = images[kind];
    if (change.action !== "keep") return change.action === "replace";
    return Boolean(kind === "cover" ? game?.coverImage : game?.heroImage);
  }

  function imageState(kind: "cover" | "hero"): string {
    const change = images[kind];
    if (change.action !== "replace") return "";
    return change.path.split(/[\\/]/).at(-1) ?? t("add.willReplace");
  }

  async function chooseImage(kind: "cover" | "hero") {
    try {
      const path = await pickFile(t("add.chooseImage"), t("add.imageType"), [
        "png",
        "jpg",
        "jpeg",
        "webp",
      ]);
      if (path) images[kind] = { action: "replace", path };
    } catch (error) {
      errors.show(error);
    }
  }

  async function chooseFolder() {
    try {
      workingDir = (await pickFolder(t("add.chooseFolder"))) ?? workingDir;
    } catch (error) {
      errors.show(error);
    }
  }

  async function save(event?: SubmitEvent) {
    event?.preventDefault();
    if (nameMissing || saving) return;
    saving = true;
    const form = { name, launchArgs, workingDir, runAsAdmin, ...$state.snapshot(images) };
    try {
      if (game) {
        library.put(await api.updateGame(game.id, form));
      } else {
        const added = await api.addGame(file, form);
        library.put(added);
        library.selectedId = added.id;
        router.go({ name: "game", id: added.id });
      }
      close();
    } catch (error) {
      errors.showWithRetry(error, () => save(), name);
    } finally {
      saving = false;
    }
  }
</script>

{#snippet imageRow(kind: "cover" | "hero")}
  <div class="row">
    <div>
      <p class="label">{t(`add.${kind}`)}</p>
      {#if imageState(kind)}<p class="dim small">{imageState(kind)}</p>{/if}
    </div>
    <div class="buttons">
      {#if hasImage(kind)}
        <button
          type="button"
          class="icon-button"
          title={t("add.removeImage")}
          aria-label="{t(`add.${kind}`)}: {t('add.removeImage')}"
          onclick={() => (images[kind] = { action: "remove" })}
        >
          <Icon name="trash" />
        </button>
      {/if}
      <button type="button" class="button" onclick={() => chooseImage(kind)}>
        <Icon name="image" size={18} />{t("add.chooseImage")}
      </button>
    </div>
  </div>
{/snippet}

<Dialog title={t(game ? "add.editTitle" : "add.addTitle")} width={560} onclose={cancel}>
  <form onsubmit={save}>
    <div>
      <label class="label" for="game-name">{t("add.name")}</label>
      <input
        id="game-name"
        class="field name"
        bind:value={name}
        autocomplete="off"
        spellcheck="false"
        data-autofocus
        aria-invalid={nameMissing}
        aria-describedby="game-name-note"
      />
      <p id="game-name-note" class={["small", nameMissing ? "invalid" : "dim"]}>
        {nameMissing ? t("add.nameMissing") : file}
      </p>
    </div>

    {@render imageRow("cover")}
    {@render imageRow("hero")}

    {#if ownStart}<details open={Boolean(launchArgs || workingDir || runAsAdmin)}>
        <summary>{t("add.more")}</summary>
        <div class="more">
          <div>
            <label class="label" for="game-args">{t("add.args")}</label>
            <input
              id="game-args"
              class="field"
              bind:value={launchArgs}
              placeholder={t("add.argsPlaceholder")}
              autocomplete="off"
              autocapitalize="off"
              spellcheck="false"
            />
          </div>
          {#if app.info?.canSetWorkingDir}<div class="row">
              <div>
                <p class="label">{t("add.workingDir")}</p>
                <p class="dim small">{workingDir ?? t("add.workingDirDefault")}</p>
              </div>
              <div class="buttons">
                {#if workingDir}
                  <button type="button" class="button" onclick={() => (workingDir = null)}>
                    {t("add.resetFolder")}
                  </button>
                {/if}
                <button type="button" class="button" onclick={chooseFolder}>
                  <Icon name="folder" size={18} />{t("add.chooseFolder")}
                </button>
              </div>
            </div>
          {/if}{#if app.info?.canRunAsAdmin}
            <label class="check">
              <input type="checkbox" bind:checked={runAsAdmin} />
              <span>
                {t("add.admin")}
                <span class="dim small">{t("add.adminText")}</span>
              </span>
            </label>
          {/if}
        </div>
      </details>{/if}

    <footer>
      <button type="button" class="button" onclick={cancel} disabled={saving}>
        {t("actions.cancel")}
      </button>
      <button class="button primary" disabled={nameMissing || saving}>
        {t(game ? "actions.save" : "actions.add")}
      </button>
    </footer>
  </form>
</Dialog>

<style>
  form,
  .more {
    display: grid;
    gap: 18px;
  }

  .more {
    margin-top: 16px;
  }

  .label {
    display: block;
    font-weight: 550;
  }

  label.label {
    margin-bottom: 6px;
  }

  .name {
    min-height: 50px;
    font-size: 19px;
    font-weight: 600;
  }

  .small {
    display: block;
    font-size: 13px;
    overflow-wrap: anywhere;
  }

  #game-name-note {
    margin-top: 6px;
  }

  .invalid {
    color: var(--dl-danger);
  }

  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
  }

  .buttons {
    display: flex;
    flex-shrink: 0;
    gap: 6px;
  }

  summary {
    width: fit-content;
    color: var(--dl-text-dim);
    cursor: pointer;
  }

  .check {
    display: flex;
    gap: 12px;
  }

  .check input {
    width: 18px;
    height: 18px;
    margin: 2px 0 0;
    accent-color: var(--dl-accent);
  }

  footer {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
    margin-top: 6px;
  }
</style>
