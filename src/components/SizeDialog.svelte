<script lang="ts">
  import { onMount } from "svelte";
  import { api, pickFolder } from "../lib/api";
  import { describeError, errors, technicalDetails } from "../lib/errors.svelte";
  import { t } from "../lib/i18n.svelte";
  import { library } from "../lib/library.svelte";
  import { sizes } from "../lib/sizes.svelte";
  import type { FolderCheck, Game } from "../lib/types";
  import Dialog from "./Dialog.svelte";
  import Icon from "./Icon.svelte";
  import TechnicalDetails from "./TechnicalDetails.svelte";

  let { game }: { game: Game } = $props();

  let found = $state<FolderCheck>();
  let saving = $state(false);
  const problem = $derived(found?.problem ? describeError(found.problem) : undefined);

  const close = () => (sizes.asking = undefined);

  async function check(folder: string | null) {
    // Closing takes the game away from this dialog.
    const { id, name } = game;
    try {
      found = await api.checkSizeFolder(id, folder);
    } catch (error) {
      close();
      errors.show(error, () => [], name);
    }
  }

  async function choose() {
    try {
      const folder = await pickFolder(t("storage.folderOther"));
      if (folder) await check(folder);
    } catch (error) {
      errors.show(error);
    }
  }

  async function confirm() {
    if (!found || saving) return;
    saving = true;
    const { id, name } = game;
    try {
      const saved = await api.setSizeFolder(id, found.folder);
      library.update(saved);
      close();
      void sizes.measure(saved);
    } catch (error) {
      errors.show(error, () => [], name);
    } finally {
      saving = false;
    }
  }

  onMount(() => void check(null));
</script>

<Dialog title={t("storage.folderTitle", { game: game.name })} width={660} onclose={close}>
  {#if found}
    <p class="folder selectable"><Icon name="folder" />{found.folder}</p>
    {#if problem && found.problem}
      <p class="problem" role="alert">{problem.cause} {problem.hint}</p>
      <TechnicalDetails text={technicalDetails(found.problem)} />
    {:else}
      <p class="dim">{t("storage.folderText")}</p>
      {#if found.others.length > 0}
        <p class="problem">{t("storage.folderOthers", { names: found.others.join(", ") })}</p>
      {/if}
    {/if}
  {/if}
  <footer>
    <button class="button" onclick={close}>{t("actions.cancel")}</button>
    <button class="button" onclick={choose}>{t("storage.folderOther")}</button>
    <button
      class="button primary"
      data-autofocus
      disabled={!found || Boolean(problem) || saving}
      onclick={confirm}
    >
      {t("storage.folderConfirm")}
    </button>
  </footer>
</Dialog>

<style>
  .folder {
    display: flex;
    gap: 10px;
    margin-bottom: 14px;
    font-weight: 550;
    overflow-wrap: anywhere;
  }

  .problem {
    margin-top: 10px;
    color: var(--dl-danger);
  }

  footer {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 10px;
    margin-top: 24px;
  }
</style>
