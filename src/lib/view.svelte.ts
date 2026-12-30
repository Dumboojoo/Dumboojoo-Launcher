import type { Scope, SortKey } from "./filter";

/** What the library shows. Shared by the sidebar and the grid, and kept while a game is open. */
class LibraryView {
  search = $state("");
  scope = $state<Scope>("all");
  sort = $state<SortKey>("name");
  /** Not reactive: only read when the library opens again. */
  scrollTop = 0;
  /** Sidebar groups the user has folded. */
  folded = $state<string[]>([]);

  toggleGroup(id: string) {
    this.folded = this.folded.includes(id)
      ? this.folded.filter((other) => other !== id)
      : [...this.folded, id];
  }
}

export const view = new LibraryView();
