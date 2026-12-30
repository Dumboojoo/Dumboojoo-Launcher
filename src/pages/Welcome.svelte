<script lang="ts">
  import { api } from "../lib/api";
  import Icon from "../components/Icon.svelte";
  import Logo from "../components/Logo.svelte";
  import { APP_NAME } from "../lib/brand";
  import { errors } from "../lib/errors.svelte";
  import { i18n, t } from "../lib/i18n.svelte";
  import { library } from "../lib/library.svelte";

  let { ondone }: { ondone: () => void } = $props();

  let step = $state<"language" | "game">("language");

  async function saveLanguage() {
    try {
      await api.setLanguage(i18n.locale);
      step = "game";
    } catch (error) {
      errors.show(error, () => [{ label: "actions.retry", run: saveLanguage }]);
    }
  }

  // Adding the first game ends the welcome.
  $effect(() => {
    if (library.games.length > 0) ondone();
  });
</script>

<main>
  <div class="brand">
    <Logo size={72} />
    <p>{APP_NAME}</p>
  </div>

  {#if step === "language"}
    <section>
      <h1>{t("welcome.language")}</h1>
      <p class="dim">{t("welcome.languageText")}</p>
      <div class="languages">
        {#each i18n.available as language (language.code)}
          <button
            lang={language.code}
            aria-pressed={i18n.locale === language.code}
            onclick={() => i18n.use(language.code)}
          >
            {language.name}
            {#if i18n.locale === language.code}<Icon name="check" />{/if}
          </button>
        {/each}
      </div>
      <button class="button primary large" onclick={saveLanguage}>{t("welcome.continue")}</button>
    </section>
  {:else}
    <section>
      <h1>{t("welcome.firstGame")}</h1>
      <p class="dim">{t("welcome.firstGameText")}</p>
      <div class="actions">
        <button class="button primary large" onclick={() => library.startAdding()}>
          <Icon name="plus" />{t("actions.add")}
        </button>
        <button class="button large" onclick={ondone}>{t("welcome.later")}</button>
      </div>
    </section>
  {/if}
</main>

<style>
  main {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    align-items: center;
    gap: 64px;
    height: 100%;
    padding: 0 max(var(--dl-page), 9vw) var(--dl-titlebar);
  }

  .brand p {
    margin-top: 22px;
    max-width: 8ch;
    font-size: clamp(44px, 6vw, 84px);
    font-stretch: 78%;
    font-weight: 700;
    line-height: 0.96;
  }

  h1 {
    font-size: 30px;
    margin-bottom: 8px;
  }

  .languages {
    display: grid;
    gap: 10px;
    margin: 28px 0;
    max-width: 380px;
  }

  .languages button {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 60px;
    padding: 0 20px;
    border: 1px solid var(--dl-line-strong);
    border-radius: var(--dl-radius);
    font-size: 18px;
    font-weight: 550;
  }

  .languages button:hover {
    background: var(--dl-surface);
  }

  .languages button[aria-pressed="true"] {
    border-color: var(--dl-accent);
    background: var(--dl-surface-raised);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    margin-top: 28px;
  }
</style>
