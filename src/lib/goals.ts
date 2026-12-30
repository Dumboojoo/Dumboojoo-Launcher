import type { IconName } from "../components/Icon.svelte";
import type { Goal, Milestone, Shown } from "./types";

/** Symbols the user can choose from for an own goal. */
export const GOAL_ICONS = [
  "trophy",
  "star",
  "flag",
  "crown",
  "heart",
  "flame",
  "bolt",
  "shield",
  "diamond",
  "mountain",
  "moon",
  "clock",
] as const satisfies readonly IconName[];

const MILESTONE_ICONS: Record<string, IconName> = {
  first_session: "play",
  library_10: "collection",
  library_50: "collection",
  played_10: "dice",
  game_10h: "clock",
  game_50h: "flame",
  game_100h: "crown",
  total_100h: "mountain",
  total_500h: "diamond",
  day_5_games: "bolt",
  streak_7: "calendar",
  night: "moon",
  comeback: "heart",
  own_goal: "flag",
};

export function milestoneIcon(id: string): IconName {
  return MILESTONE_ICONS[id] ?? "trophy";
}

/** An icon from a newer version is replaced, so that something is always shown. */
export function goalIcon(name: string): IconName {
  return GOAL_ICONS.find((icon) => icon === name) ?? "trophy";
}

/** From 0 to 100. Never full before it is reached. */
export function progress({ current, target, unlockedAt }: Goal | Milestone): number {
  if (unlockedAt !== null) return 100;
  return target > 0 ? Math.min(99, (current / target) * 100) : 0;
}

export function sameShown(one: Shown, other: Shown): boolean {
  return one.kind === other.kind && one.id === other.id;
}
