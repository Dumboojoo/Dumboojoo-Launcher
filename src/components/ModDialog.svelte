<script lang="ts">
  import { t } from "../lib/i18n.svelte";
  import { mods } from "../lib/mods.svelte";
  import type { ModInfo } from "../lib/types";
  import Dialog from "./Dialog.svelte";
  import Icon from "./Icon.svelte";

  let { mod }: { mod: ModInfo } = $props();

  function close() {
    mods.asking = undefined;
  }
</script>

<Dialog title={t("mods.enableTitle", { mod: mod.name })} onclose={close}>
  <p>{t("mods.enableText", { maker: mod.author })}</p>
  {#if mod.permissions.length > 0}
    <h3>{t("mods.wants")}</h3>
    <ul>
      {#each mod.permissions as permission (permission)}
        <li><Icon name="check" size={18} />{t(`mods.permissions.${permission}`)}</li>
      {/each}
    </ul>
  {:else}
    <p class="gap">{t("mods.wantsNothing")}</p>
  {/if}
  <p class="dim">{t("mods.limits")}</p>
  <footer>
    <button class="button" data-autofocus onclick={close}>{t("actions.cancel")}</button>
    <button
      class="button primary"
      onclick={() => {
        void mods.enable(mod);
        close();
      }}
    >
      {t("mods.enable")}
    </button>
  </footer>
</Dialog>

<style>
  h3 {
    margin: 18px 0 8px;
    font-size: 15px;
  }

  ul {
    display: grid;
    gap: 8px;
    margin-bottom: 18px;
  }

  li {
    display: flex;
    gap: 10px;
  }

  .gap {
    margin: 12px 0;
  }

  footer {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
    margin-top: 24px;
  }
</style>
