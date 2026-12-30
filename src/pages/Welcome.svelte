<script lang="ts">
  import { api } from "../lib/api";
  import AddOptions from "../components/AddOptions.svelte";
  import Icon from "../components/Icon.svelte";
  import Logo from "../components/Logo.svelte";
  import ProfilePicture from "../components/ProfilePicture.svelte";
  import { APP_NAME } from "../lib/brand";
  import { errors } from "../lib/errors.svelte";
  import { i18n, t } from "../lib/i18n.svelte";
  import { library } from "../lib/library.svelte";
  import { profile } from "../lib/profile.svelte";
  import type { PictureChange } from "../lib/types";

  let { resumed, ondone }: { resumed: boolean; ondone: () => void } = $props();

  // Closed in the middle of it: the language is known already.
  // svelte-ignore state_referenced_locally
  let step = $state<"language" | "profile" | "game">(resumed ? "profile" : "language");
  let name = $state(profile.data.name);
  let avatar = $state<PictureChange | null>(null);
  let saving = $state(false);

  async function saveLanguage() {
    try {
      await api.setWelcomeOpen(true);
      await api.setLanguage(i18n.locale);
      step = "profile";
    } catch (error) {
      errors.show(error, () => [{ label: "actions.retry", run: saveLanguage }]);
    }
  }

  async function saveProfile(event?: SubmitEvent) {
    event?.preventDefault();
    if (saving) return;
    saving = true;
    try {
      await profile.save({ ...$state.snapshot(profile.data), name, avatar, banner: null });
      avatar = null;
      step = "game";
    } catch (error) {
      errors.show(error, () => [{ label: "actions.retry", run: () => saveProfile() }]);
    } finally {
      saving = false;
    }
  }

  // Adding the first game ends the welcome.
  $effect(() => {
    if (library.games.length > 0) finish();
  });

  function finish() {
    // If that fails, the steps show up once more. Nothing gets lost.
    api.setWelcomeOpen(false).catch((error) => errors.show(error));
    ondone();
  }
</script>

{#snippet back(to: typeof step)}
  <button class="back dim" onclick={() => (step = to)}>
    <Icon name="back" size={18} />{t("actions.back")}
  </button>
{/snippet}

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
  {:else if step === "profile"}
    <section>
      {@render back("language")}
      <h1>{t("welcome.profile")}</h1>
      <p class="dim">{t("welcome.profileText")}</p>
      <form onsubmit={saveProfile}>
        <input
          class="field"
          bind:value={name}
          maxlength="40"
          autocomplete="off"
          placeholder={t("profile.name")}
          aria-label={t("profile.name")}
        />
        <ProfilePicture kind="avatar" stored={profile.data.avatar} {name} bind:change={avatar} />
        <div class="buttons">
          <button class="button primary large" disabled={saving}>{t("welcome.continue")}</button>
          <button type="button" class="button large" onclick={() => (step = "game")}>
            {t("welcome.skip")}
          </button>
        </div>
      </form>
    </section>
  {:else}
    <section>
      {@render back("profile")}
      <h1>{t("welcome.firstGame")}</h1>
      <p class="dim">{t("welcome.firstGameText")}</p>
      <div class="actions"><AddOptions /></div>
      <button class="button large" onclick={finish}>{t("welcome.later")}</button>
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
    font-family: var(--dl-font-default);
    font-size: clamp(44px, 6vw, 84px);
    font-stretch: 78%;
    font-weight: 700;
    line-height: 0.96;
  }

  h1 {
    font-size: 30px;
    margin-bottom: 8px;
  }

  .back {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 18px;
  }

  .back:hover {
    color: var(--dl-text);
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

  form {
    display: grid;
    gap: 24px;
    max-width: 420px;
    margin-top: 28px;
  }

  form .field {
    min-height: 54px;
    font-size: 19px;
  }

  .buttons {
    display: flex;
    gap: 12px;
  }

  .actions {
    margin: 28px 0 20px;
  }
</style>
