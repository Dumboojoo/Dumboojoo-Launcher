<script lang="ts">
  import { t } from "../lib/i18n.svelte";
  import Dialog from "./Dialog.svelte";

  let {
    title,
    text,
    confirm,
    onconfirm,
    onclose,
  }: {
    title: string;
    text: string;
    confirm: string;
    onconfirm: () => void;
    onclose: () => void;
  } = $props();
</script>

<Dialog {title} {onclose}>
  <p class="dim">{text}</p>
  <footer>
    <button class="button" data-autofocus onclick={onclose}>{t("actions.cancel")}</button>
    <button
      class="button danger"
      onclick={() => {
        onconfirm();
        onclose();
      }}
    >
      {confirm}
    </button>
  </footer>
</Dialog>

<style>
  footer {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
    margin-top: 24px;
  }

  .danger {
    background: var(--dl-danger);
    color: var(--dl-on-danger);
  }

  .danger:hover:not(:disabled) {
    background: color-mix(in srgb, var(--dl-danger) 84%, white);
  }
</style>
