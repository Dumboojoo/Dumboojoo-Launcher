<script lang="ts">
  import { t } from "../lib/i18n.svelte";
  import { library } from "../lib/library.svelte";
  import Icon from "./Icon.svelte";
</script>

<main>
  <h1>{t("home.empty")}</h1>
  <p class="dim">{t("home.emptyText")}</p>
  <button class="button primary large" onclick={() => library.startAdding()}>
    <Icon name="plus" />{t("actions.add")}
  </button>
</main>

<style>
  main {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    justify-content: center;
    gap: 10px;
    height: 100%;
    padding: 0 max(var(--dl-page), 9vw) 80px;
  }

  h1 {
    font-size: clamp(40px, 6vw, 72px);
    font-stretch: 78%;
    font-weight: 700;
  }

  .button {
    margin-top: 18px;
  }
</style>
