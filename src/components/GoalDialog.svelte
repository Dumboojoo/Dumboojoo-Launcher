<script lang="ts">
  import { GOAL_ICONS, goalIcon } from "../lib/goals";
  import { goals } from "../lib/goals.svelte";
  import { hoursText, parseHours } from "../lib/format";
  import { i18n, t } from "../lib/i18n.svelte";
  import { CONDITIONS, type Condition, type Game, type Goal } from "../lib/types";
  import Dialog from "./Dialog.svelte";
  import Icon from "./Icon.svelte";

  let { game, goal, onclose }: { game: Game; goal: Goal | undefined; onclose: () => void } =
    $props();

  // The dialog is created anew for every goal, so these start values are final.
  // svelte-ignore state_referenced_locally
  const old = goal;
  let name = $state(old?.name ?? "");
  let description = $state(old?.description ?? "");
  let icon = $state<string>(goalIcon(old?.icon ?? "trophy"));
  let condition = $state<Condition>(old?.condition ?? "manual");
  let hours = $state(
    old && old.condition !== "days" && old.target > 0 ? hoursText(old.target, i18n.locale) : "",
  );
  let days = $state(old?.condition === "days" ? String(old.target) : "");
  let saving = $state(false);
  /** Nothing is marked as wrong before the user had a chance to type. */
  let tried = $state(false);

  const inHours = $derived(condition === "playtime" || condition === "session");
  const target = $derived.by(() => {
    if (condition === "manual") return 0;
    if (inHours) return parseHours(hours) || undefined;
    return /^[1-9]\d{0,4}$/.test(days.trim()) ? Number(days) : undefined;
  });
  const nameMissing = $derived(name.trim() === "");
  const restarts = $derived(
    old && old.unlockedAt !== null && (old.condition !== condition || old.target !== target),
  );

  async function save(event: SubmitEvent) {
    event.preventDefault();
    tried = true;
    if (nameMissing || target === undefined || saving) return;
    saving = true;
    if (await goals.save(game, old, { name, description, icon, condition, target })) onclose();
    saving = false;
  }
</script>

<Dialog title={t(old ? "goals.editTitle" : "goals.addTitle")} width={560} {onclose}>
  <form onsubmit={save}>
    <div>
      <label class="label" for="goal-name">{t("goals.name")}</label>
      <input
        id="goal-name"
        class="field"
        bind:value={name}
        maxlength="80"
        autocomplete="off"
        data-autofocus
        aria-invalid={tried && nameMissing}
      />
      {#if tried && nameMissing}<p class="invalid">{t("goals.nameMissing")}</p>{/if}
    </div>
    <div>
      <label class="label" for="goal-text">{t("goals.description")}</label>
      <input
        id="goal-text"
        class="field"
        bind:value={description}
        maxlength="300"
        autocomplete="off"
      />
    </div>
    <fieldset>
      <legend class="label">{t("goals.icon")}</legend>
      <div class="icons">
        {#each GOAL_ICONS as one, index (one)}
          <button
            type="button"
            aria-label={`${t("goals.icon")} ${index + 1}`}
            aria-pressed={icon === one}
            onclick={() => (icon = one)}
          >
            <Icon name={one} size={22} />
          </button>
        {/each}
      </div>
    </fieldset>
    <div class="condition">
      <div>
        <label class="label" for="goal-condition">{t("goals.condition")}</label>
        <select id="goal-condition" class="field" bind:value={condition}>
          {#each CONDITIONS as one (one)}
            <option value={one}>{t(`goals.conditions.${one}`)}</option>
          {/each}
        </select>
      </div>
      {#if inHours}
        <div class="target">
          <label class="label" for="goal-hours">{t("goals.hours")}</label>
          <input
            id="goal-hours"
            class="field"
            inputmode="decimal"
            bind:value={hours}
            autocomplete="off"
            aria-invalid={tried && target === undefined}
          />
        </div>
      {:else if condition === "days"}
        <div class="target">
          <label class="label" for="goal-days">{t("goals.days")}</label>
          <input
            id="goal-days"
            class="field"
            inputmode="numeric"
            bind:value={days}
            autocomplete="off"
            aria-invalid={tried && target === undefined}
          />
        </div>
      {/if}
    </div>
    {#if tried && target === undefined}
      <p class="invalid">{t(inHours ? "goals.hoursInvalid" : "goals.daysInvalid")}</p>
    {/if}
    {#if condition === "session" || condition === "days"}
      <p class="dim small">{t("goals.measuredOnly")}</p>
    {/if}
    {#if restarts}<p class="dim small">{t("goals.restarts")}</p>{/if}
    <footer>
      <button type="button" class="button" onclick={onclose}>{t("actions.cancel")}</button>
      <button class="button primary" disabled={saving}>
        {t(old ? "actions.save" : "actions.create")}
      </button>
    </footer>
  </form>
</Dialog>

<style>
  form {
    display: grid;
    gap: 18px;
  }

  .label {
    display: block;
    margin-bottom: 6px;
    padding: 0;
    font-weight: 550;
  }

  fieldset {
    margin: 0;
    padding: 0;
    border: 0;
  }

  .icons {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .icons button {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border: 1px solid var(--dl-line);
    border-radius: var(--dl-radius);
  }

  .icons button:hover {
    background: color-mix(in srgb, var(--dl-text) 8%, transparent);
  }

  .icons button[aria-pressed="true"] {
    border-color: var(--dl-accent);
    background: var(--dl-accent);
    color: var(--dl-on-accent);
  }

  .condition {
    display: flex;
    gap: 14px;
  }

  .condition > div:first-child {
    flex: 1;
  }

  .target {
    width: 120px;
  }

  .invalid {
    margin-top: 6px;
    color: var(--dl-danger);
    font-size: 13px;
  }

  .small {
    font-size: 13px;
  }

  footer {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
  }
</style>
