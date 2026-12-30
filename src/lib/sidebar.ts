import type { Game } from "./types";

export interface Group {
  id: string;
  label: string;
  games: Game[];
}

export type Row =
  | { kind: "group"; key: string; id: string; label: string; count: number; open: boolean }
  | { kind: "game"; key: string; game: Game };

/** Turns groups into one flat list, so that only the visible rows have to be drawn. */
export function sidebarRows(groups: Group[], folded: string[]): Row[] {
  return groups.flatMap(({ id, label, games }): Row[] => {
    const open = !folded.includes(id);
    const header: Row = { kind: "group", key: id, id, label, count: games.length, open };
    if (!open) return [header];
    // A game can be in several groups, so its id alone is no unique key.
    return [header, ...games.map((game): Row => ({ kind: "game", key: `${id}/${game.id}`, game }))];
  });
}
