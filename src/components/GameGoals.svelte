<script lang="ts">
  import { formatPlaytime } from "../lib/format";
  import { goalIcon } from "../lib/goals";
  import { goals } from "../lib/goals.svelte";
  import { i18n, t } from "../lib/i18n.svelte";
  import type { Game, Goal } from "../lib/types";
  import ConfirmDialog from "./ConfirmDialog.svelte";
  import GoalDialog from "./GoalDialog.svelte";
  import GoalItem from "./GoalItem.svelte";
  import Icon from "./Icon.svelte";

  let { game }: { game: Game } = $props();

  let editing = $state<{ goal: Goal | undefined }>();
  let deleting = $state<Goal>();
  const own = $derived(goals.of(game));

  function status({ condition, current, target }: Goal): string | undefined {
    if (condition === "manual") return undefined;
    const show = (value: number) =>
      condition === "days" ? String(value) : formatPlaytime(value, i18n.locale);
    return t(`goals.progress.${condition}`, { current: show(current), target: show(target) });
  }
</script>

<section>
  <header>
    <h2>{t("goals.title")}</h2>
    <button class="button" onclick={() => (editing = { goal: undefined })}>
      <Icon name="plus" size={18} />{t("goals.add")}
    </button>
  </header>
  {#if own.length === 0}
    <p class="dim">{t("goals.empty")}</p>
  {:else}
    <ul>
      {#each own as goal (goal.id)}
        <GoalItem
          item={goal}
          icon={goalIcon(goal.icon)}
          name={goal.name}
          description={goal.description}
          status={status(goal)}
        >
          {#if goal.condition === "manual"}
            <button
              class="icon-button"
              title={t(goal.unlockedAt === null ? "goals.tick" : "goals.untick")}
              aria-label={`${t(goal.unlockedAt === null ? "goals.tick" : "goals.untick")}: ${goal.name}`}
              onclick={() => goals.setDone(goal, goal.unlockedAt === null)}
            >
              <Icon name={goal.unlockedAt === null ? "check" : "close"} />
            </button>
          {/if}
          <button
            class="icon-button"
            title={t("actions.edit")}
            aria-label={`${t("actions.edit")}: ${goal.name}`}
            onclick={() => (editing = { goal })}
          >
            <Icon name="edit" />
          </button>
          <button
            class="icon-button"
            title={t("actions.delete")}
            aria-label={`${t("actions.delete")}: ${goal.name}`}
            onclick={() => (deleting = goal)}
          >
            <Icon name="trash" />
          </button>
        </GoalItem>
      {/each}
    </ul>
  {/if}
</section>

{#if editing}
  <GoalDialog {game} goal={editing.goal} onclose={() => (editing = undefined)} />
{/if}
{#if deleting}
  {const goal = $derived(deleting)}
  <ConfirmDialog
    title={t("goals.deleteTitle", { name: goal.name })}
    text={t("goals.deleteText")}
    confirm={t("actions.delete")}
    onconfirm={() => goals.delete(goal)}
    onclose={() => (deleting = undefined)}
  />
{/if}

<style>
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    margin-bottom: 12px;
  }

  h2 {
    font-size: 17px;
  }

  ul {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(340px, 1fr));
    gap: 18px 28px;
  }
</style>
