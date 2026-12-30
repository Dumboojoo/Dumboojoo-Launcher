<script lang="ts">
  import { api } from "../lib/api";
  import { big } from "../lib/big.svelte";
  import { errors } from "../lib/errors.svelte";
  import { t } from "../lib/i18n.svelte";
</script>

<div class="shade">
  <section data-scope aria-label={t("big.menu")}>
    <button class="button large" onclick={() => (big.layer = undefined)}>
      {t("big.continue")}
    </button>
    <button class="button large" onclick={() => big.leave()}>{t("big.leave")}</button>
    <button class="button large" onclick={() => api.quit().catch((error) => errors.show(error))}>
      {t("big.quit")}
    </button>
  </section>
</div>

<style>
  .shade {
    position: absolute;
    inset: 0;
    z-index: 2;
    display: grid;
    place-items: center;
    background: rgb(0 0 0 / 0.78);
  }

  section {
    display: grid;
    gap: 0.9em;
    width: 24em;
  }
</style>
