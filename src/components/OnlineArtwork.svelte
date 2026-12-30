<script lang="ts">
  import { api } from "../lib/api";
  import { errors } from "../lib/errors.svelte";
  import { t } from "../lib/i18n.svelte";
  import { online } from "../lib/online.svelte";
  import { toasts } from "../lib/toasts.svelte";
  import Icon from "./Icon.svelte";
  import Toggle from "./Toggle.svelte";

  let typed = $state("");
  let busy = $state(false);

  async function setEnabled(enabled: boolean) {
    const previous = online.enabled;
    online.enabled = enabled;
    try {
      await api.setSteamGridDb(enabled);
      if (enabled) {
        await online.loadKey();
        void online.loadMissing();
      }
    } catch (error) {
      online.enabled = previous;
      errors.showWithRetry(error, () => setEnabled(enabled));
    }
  }

  async function run(action: () => Promise<void>) {
    if (busy) return;
    busy = true;
    try {
      await action();
    } catch (error) {
      errors.showWithRetry(error, () => run(action));
    } finally {
      busy = false;
    }
  }

  const test = () =>
    run(async () => {
      await api.testArtworkKey(typed.trim() || null);
      toasts.show(t("settings.keyWorks"));
    });

  const save = () =>
    run(async () => {
      online.key = await api.saveArtworkKey(typed);
      typed = "";
      toasts.show(t("settings.keySaved"));
      void online.loadMissing();
    });

  const remove = () =>
    run(async () => {
      online.key = await api.deleteArtworkKey();
      toasts.show(t("settings.keyDeleted"));
    });
</script>

<div>
  <Toggle
    label={t("settings.artworkSwitch")}
    text={t("settings.artworkText")}
    checked={online.enabled}
    onchange={setEnabled}
  />

  {#if online.enabled}
    <form
      onsubmit={(event) => {
        event.preventDefault();
        if (typed.trim()) void save();
      }}
    >
      <label for="artwork-key">{t("settings.key")}</label>
      <p class="dim">
        {online.key.present
          ? t(online.key.onlyThisSession ? "settings.keySession" : "settings.keyStored")
          : t("settings.keyText")}
      </p>
      <div class="row">
        <input
          id="artwork-key"
          class="field"
          type="password"
          bind:value={typed}
          placeholder={t("settings.keyPlaceholder")}
          autocomplete="off"
          spellcheck="false"
        />
        <button class="button primary" disabled={busy || !typed.trim()}>
          {t("settings.keySave")}
        </button>
      </div>
      <div class="buttons">
        <button
          type="button"
          class="button"
          disabled={busy || (!typed.trim() && !online.key.present)}
          onclick={test}
        >
          <Icon name="check" size={18} />{t(busy ? "settings.keyTesting" : "settings.keyTest")}
        </button>
        <button type="button" class="button" onclick={() => run(api.openArtworkKeyPage)}>
          {t("settings.keyPage")}
        </button>
        {#if online.key.present}
          <button type="button" class="button" disabled={busy} onclick={remove}>
            <Icon name="trash" size={18} />{t("settings.keyDelete")}
          </button>
        {/if}
      </div>
    </form>
  {/if}
</div>

<style>
  form {
    margin-top: 24px;
  }

  label {
    font-weight: 550;
  }

  .row {
    display: flex;
    gap: 10px;
    margin-top: 12px;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 10px;
  }
</style>
