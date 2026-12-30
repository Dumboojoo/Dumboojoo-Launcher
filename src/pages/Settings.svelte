<script lang="ts">
  import BackupSettings from "../components/BackupSettings.svelte";
  import Icon from "../components/Icon.svelte";
  import LicensesDialog from "../components/LicensesDialog.svelte";
  import Logo from "../components/Logo.svelte";
  import ModSettings from "../components/ModSettings.svelte";
  import OnlineArtwork from "../components/OnlineArtwork.svelte";
  import QuickStart from "../components/QuickStart.svelte";
  import Toggle from "../components/Toggle.svelte";
  import UpdateSettings from "../components/UpdateSettings.svelte";
  import { api } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { big } from "../lib/big.svelte";
  import { APP_NAME } from "../lib/brand";
  import { errors } from "../lib/errors.svelte";
  import { i18n, t } from "../lib/i18n.svelte";
  import { importer } from "../lib/importer.svelte";
  import { look } from "../lib/look.svelte";
  import { theme } from "../lib/theme.svelte";

  let showLicenses = $state(false);

  async function setLanguage(code: string) {
    const previous = i18n.locale;
    i18n.use(code);
    try {
      await api.setLanguage(code);
    } catch (error) {
      i18n.use(previous);
      errors.show(error, () => [{ label: "actions.retry", run: () => setLanguage(code) }]);
    }
  }

  async function setCoverColors(enabled: boolean) {
    const previous = theme.enabled;
    theme.enabled = enabled;
    try {
      await api.setCoverColors(enabled);
    } catch (error) {
      theme.enabled = previous;
      errors.showWithRetry(error, () => setCoverColors(enabled));
    }
  }

  function attempt(action: () => Promise<void>) {
    action().catch((error) =>
      errors.show(error, () => [{ label: "actions.retry", run: () => attempt(action) }]),
    );
  }
</script>

<main>
  <h1>{t("nav.settings")}</h1>

  <section>
    <h2><label for="language">{t("settings.language")}</label></h2>
    <select
      id="language"
      class="field"
      value={i18n.locale}
      onchange={(event) => setLanguage(event.currentTarget.value)}
    >
      {#each i18n.available as language (language.code)}
        <option value={language.code}>{language.name}</option>
      {/each}
    </select>
  </section>

  <section>
    <h2>{t("settings.appearance")}</h2>
    <Toggle
      label={t("settings.coverColors")}
      text={t(
        look.theme?.coverColors === false ? "mods.colorsFromTheme" : "settings.coverColorsText",
      )}
      checked={theme.enabled}
      onchange={setCoverColors}
    />
  </section>

  <section>
    <h2>{t("settings.quick.title")}</h2>
    <QuickStart />
  </section>

  <section>
    <h2>{t("settings.controller")}</h2>
    <div>
      <p>{t("settings.controllerText")}</p>
      <div class="buttons">
        <button class="button" onclick={() => big.enter()}>
          <Icon name="gamepad" />{t("big.open")}
        </button>
      </div>
    </div>
  </section>

  <section>
    <h2>{t("settings.artwork")}</h2>
    <OnlineArtwork />
  </section>

  <section>
    <h2>{t("settings.import")}</h2>
    <div>
      <p>{t("settings.importText")}</p>
      <div class="buttons">
        <button class="button" onclick={() => importer.start("steam")}>{t("import.steam")}</button>
        <button class="button" onclick={() => importer.start("epic")}>{t("import.epic")}</button>
      </div>
    </div>
  </section>

  <section>
    <h2>{t("mods.title")}</h2>
    <ModSettings />
  </section>

  <section>
    <h2>{t("backup.title")}</h2>
    <BackupSettings />
  </section>

  {#if app.info?.canUpdate}
    <section>
      <h2>{t("updates.settings")}</h2>
      <UpdateSettings />
    </section>
  {/if}

  <section>
    <h2>{t("settings.data")}</h2>
    <div>
      <p>{t("settings.dataText")}</p>
      <p class="dim">{t("settings.logText")}</p>
      <div class="buttons">
        <button class="button" onclick={() => attempt(api.openDataFolder)}>
          <Icon name="folder" size={18} />{t("actions.openDataFolder")}
        </button>
        <button class="button" onclick={() => attempt(api.openLogFile)}>
          {t("actions.openLog")}
        </button>
      </div>
    </div>
  </section>

  <section>
    <h2>{t("settings.about")}</h2>
    <div class="about">
      <Logo size={88} />
      <div>
        <p class="name">{APP_NAME}</p>
        <p>{t("settings.by")}</p>
        <p class="dim">
          {t("settings.version", { version: app.info?.version ?? "" })}<br />
          {t("settings.license")}
        </p>
        <div class="buttons">
          <button class="button" onclick={() => attempt(api.openRepository)}>
            {t("settings.repository")}
          </button>
          <button class="button" onclick={() => (showLicenses = true)}>
            {t("settings.licenses")}
          </button>
        </div>
      </div>
    </div>
  </section>
</main>

{#if showLicenses}<LicensesDialog onclose={() => (showLicenses = false)} />{/if}

<style>
  main {
    height: calc(100% - var(--dl-titlebar));
    margin-top: var(--dl-titlebar);
    overflow-y: auto;
    padding: 32px var(--dl-page) 48px;
  }

  h1 {
    margin-bottom: 20px;
    font-size: 44px;
    font-stretch: 78%;
    font-weight: 700;
  }

  section {
    display: grid;
    grid-template-columns: 220px minmax(0, 560px);
    gap: 32px;
    padding: 28px 0;
    border-top: 1px solid var(--dl-line);
  }

  h2 {
    font-size: 17px;
    line-height: 1.5;
  }

  select {
    width: 260px;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 16px;
  }

  .about {
    display: flex;
    gap: 24px;
  }

  .name {
    font-family: var(--dl-font-default);
    font-size: 26px;
    font-weight: 680;
    line-height: 1.2;
  }
</style>
