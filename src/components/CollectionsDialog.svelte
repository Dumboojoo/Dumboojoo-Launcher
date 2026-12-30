<script lang="ts">
  import { t } from "../lib/i18n.svelte";
  import { library } from "../lib/library.svelte";
  import type { Collection, Game } from "../lib/types";
  import ConfirmDialog from "./ConfirmDialog.svelte";
  import Dialog from "./Dialog.svelte";
  import Icon from "./Icon.svelte";

  /** With a game: choose its collections. Without one: rename and delete them. */
  let { game, onclose }: { game?: Game; onclose: () => void } = $props();

  let newName = $state("");
  let renaming = $state<{ id: number; name: string }>();
  let deleting = $state<Collection>();

  async function create(event: SubmitEvent) {
    event.preventDefault();
    const created = await library.createCollection(newName);
    if (!created) return;
    newName = "";
    if (game) await library.setCollections(game, [...game.collections, created.id]);
  }

  async function rename(event: SubmitEvent) {
    event.preventDefault();
    if (renaming && (await library.renameCollection(renaming.id, renaming.name))) {
      renaming = undefined;
    }
  }

  /** Escape only ends the renaming, not the whole dialog. */
  function stopRenaming(event: KeyboardEvent) {
    if (event.key !== "Escape") return;
    event.preventDefault();
    renaming = undefined;
  }

  function confirmDelete() {
    if (deleting) library.deleteCollection(deleting.id);
    deleting = undefined;
  }

  function toggle(target: Game, id: number) {
    const collections = target.collections.includes(id)
      ? target.collections.filter((other) => other !== id)
      : [...target.collections, id];
    library.setCollections(target, collections);
  }
</script>

<Dialog title={t(game ? "library.collections" : "library.manageCollections")} {onclose}>
  {#if library.collections.length === 0}
    <p class="dim">{t("library.noCollections")}</p>
  {/if}
  <ul>
    {#each library.collections as collection (collection.id)}
      <li>
        {#if game}
          <label>
            <input
              type="checkbox"
              checked={game.collections.includes(collection.id)}
              onchange={() => toggle(game, collection.id)}
            />
            {collection.name}
          </label>
        {:else if renaming?.id === collection.id}
          <form onsubmit={rename}>
            <!-- svelte-ignore a11y_autofocus -->
            <input
              class="field"
              bind:value={renaming.name}
              aria-label={t("add.name")}
              maxlength="60"
              autofocus
              onkeydown={stopRenaming}
            />
            <button type="button" class="button" onclick={() => (renaming = undefined)}>
              {t("actions.cancel")}
            </button>
            <button class="button primary" disabled={!renaming.name.trim()}>
              {t("actions.save")}
            </button>
          </form>
        {:else}
          <span>{collection.name}</span>
          <button
            class="icon-button"
            aria-label="{collection.name}: {t('actions.rename')}"
            title={t("actions.rename")}
            onclick={() => (renaming = { ...collection })}
          >
            <Icon name="edit" />
          </button>
          <button
            class="icon-button"
            aria-label="{collection.name}: {t('actions.delete')}"
            title={t("actions.delete")}
            onclick={() => (deleting = collection)}
          >
            <Icon name="trash" />
          </button>
        {/if}
      </li>
    {/each}
  </ul>

  <form onsubmit={create}>
    <input
      class="field"
      bind:value={newName}
      placeholder={t("library.newCollection")}
      aria-label={t("library.newCollection")}
      maxlength="60"
    />
    <button class="button" disabled={!newName.trim()}>{t("library.newCollectionAdd")}</button>
  </form>

  <footer>
    <button class="button primary" data-autofocus onclick={onclose}>{t("actions.done")}</button>
  </footer>
</Dialog>

{#if deleting}
  <ConfirmDialog
    title={t("library.deleteCollection", { collection: deleting.name })}
    text={t("library.deleteCollectionText")}
    confirm={t("actions.delete")}
    onconfirm={confirmDelete}
    onclose={() => (deleting = undefined)}
  />
{/if}

<style>
  ul {
    max-height: 300px;
    overflow-y: auto;
    margin-bottom: 16px;
  }

  li {
    display: flex;
    align-items: center;
    min-height: 46px;
    border-bottom: 1px solid var(--dl-line);
  }

  li span,
  label {
    flex: 1;
    overflow-wrap: anywhere;
  }

  label {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 46px;
  }

  input[type="checkbox"] {
    width: 18px;
    height: 18px;
    accent-color: var(--dl-accent);
  }

  form {
    display: flex;
    flex: 1;
    gap: 8px;
  }

  footer {
    display: flex;
    justify-content: flex-end;
    margin-top: 24px;
  }
</style>
