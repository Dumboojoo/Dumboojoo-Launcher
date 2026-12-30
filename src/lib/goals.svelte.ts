import type { IconName } from "../components/Icon.svelte";
import { api } from "./api";
import { errors } from "./errors.svelte";
import { goalIcon, milestoneIcon } from "./goals";
import { t, tCount } from "./i18n.svelte";
import { library } from "./library.svelte";
import { profile } from "./profile.svelte";
import type { Game, Goal, GoalBook, GoalForm, Milestone, Shown } from "./types";

export interface Celebration {
  id: number;
  title: string;
  text: string;
  icon: IconName;
  /** The game of the user's own goal. */
  gameId?: number;
}

/** With more at once, one message for all of them is enough. */
const MAX_SINGLE = 2;

/** Goals of the launcher and the user's own ones. Achievements of Steam are not part of it. */
class GoalStore {
  milestones = $state<Milestone[]>([]);
  goals = $state<Goal[]>([]);
  /** What is still to be celebrated, one after the other. */
  celebrations = $state<Celebration[]>([]);
  #next = 0;
  #checking = false;
  #again = false;

  of(game: Game): Goal[] {
    return this.goals.filter(({ gameId }) => gameId === game.id);
  }

  /** What the showcase needs to know about a reached goal. */
  shown(shown: Shown): Omit<Celebration, "id"> | undefined {
    if (shown.kind === "milestone") {
      const known = this.milestones.some(({ id }) => id === shown.id);
      return known
        ? {
            title: t(`goals.milestones.${shown.id}.name`),
            text: t(`goals.milestones.${shown.id}.text`),
            icon: milestoneIcon(shown.id),
          }
        : undefined;
    }
    const goal = this.goals.find(({ id }) => id === shown.id);
    return (
      goal && {
        title: goal.name,
        text: library.game(goal.gameId)?.name ?? "",
        icon: goalIcon(goal.icon),
        gameId: goal.gameId,
      }
    );
  }

  /** Works out all progress again and celebrates what is new. */
  async check() {
    if (this.#checking) {
      this.#again = true;
      return;
    }
    this.#checking = true;
    try {
      do {
        this.#again = false;
        this.#use(await api.goalBook());
        // Games and goals that are gone leave the profile too.
        await profile.load();
      } while (this.#again);
    } catch (error) {
      errors.showWithRetry(error, () => this.check());
    } finally {
      this.#checking = false;
    }
  }

  #use({ milestones, goals, news }: GoalBook) {
    this.milestones = milestones;
    this.goals = goals;
    const reached: Shown[] = [
      ...news.goals.map((id) => ({ kind: "goal" as const, id })),
      ...news.milestones.map((id) => ({ kind: "milestone" as const, id })),
    ];
    if (reached.length > MAX_SINGLE) {
      this.#celebrate({
        title: tCount("goals.reachedMany", reached.length),
        text: t("goals.reachedManyText"),
        icon: "trophy",
      });
      return;
    }
    for (const one of reached) {
      const shown = this.shown(one);
      if (shown) this.#celebrate(shown);
    }
  }

  #celebrate(what: Omit<Celebration, "id">) {
    this.celebrations.push({ id: this.#next++, ...what });
  }

  dismiss() {
    this.celebrations.shift();
  }

  /** Returns whether it was saved. Otherwise the error is already shown. */
  async save(game: Game, goal: Goal | undefined, form: GoalForm): Promise<boolean> {
    try {
      if (goal) await api.updateGoal(goal.id, form);
      else await api.addGoal(game.id, form);
    } catch (error) {
      errors.show(error, () => [], form.name);
      return false;
    }
    await this.check();
    return true;
  }

  async delete(goal: Goal) {
    try {
      await api.deleteGoal(goal.id);
      await this.check();
    } catch (error) {
      errors.showWithRetry(error, () => this.delete(goal), goal.name);
    }
  }

  async setDone(goal: Goal, done: boolean) {
    try {
      await api.setGoalDone(goal.id, done);
      if (done) this.#celebrate(this.shown({ kind: "goal", id: goal.id })!);
      await this.check();
    } catch (error) {
      errors.showWithRetry(error, () => this.setDone(goal, done), goal.name);
    }
  }
}

export const goals = new GoalStore();
