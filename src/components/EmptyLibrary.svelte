<script lang="ts">
  import { backup } from "../lib/backup.svelte";
  import { t } from "../lib/i18n.svelte";
  import AddOptions from "./AddOptions.svelte";
</script>

<main>
  <h1>{t("home.empty")}</h1>
  <p class="dim">{t("home.emptyText")}</p>
  <div class="options"><AddOptions /></div>
  <button class="button" disabled={!!backup.busy} onclick={() => backup.choose()}>
    {t("backup.restore")}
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

  .options {
    width: 100%;
    margin-top: 18px;
  }
</style>
