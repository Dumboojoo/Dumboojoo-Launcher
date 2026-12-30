import { diceGames, roll, type DiceFilter } from "./dice";
import { library } from "./library.svelte";

/** Long enough to be fun, short enough not to be annoying. */
const DURATION = 1200;

/** "What should I play?" Chooses a game, but never starts it. */
class DiceStore {
  open = $state(false);
  filter = $state<DiceFilter>("all");
  rolling = $state(false);
  resultId = $state<number>();
  /** Pictures that fly past while rolling. */
  passing = $state<number>();
  /** Survives a choice without any game. */
  #last: number | undefined;
  #timer: ReturnType<typeof setTimeout> | undefined;

  readonly games = $derived(diceGames(library.games, this.filter));
  readonly result = $derived(this.rolling ? undefined : library.game(this.resultId));

  start() {
    // The collection can have been deleted since the last time.
    const { filter } = this;
    if (
      typeof filter === "object" &&
      !library.collections.some(({ id }) => id === filter.collection)
    )
      this.filter = "all";
    this.open = true;
    this.roll();
  }

  use(filter: DiceFilter) {
    this.filter = filter;
    this.roll();
  }

  roll() {
    clearTimeout(this.#timer);
    const game = roll(this.games, this.#last);
    this.resultId = game?.id;
    this.#last = game?.id ?? this.#last;
    // With a single game there is nothing to roll.
    if (this.games.length < 2 || matchMedia("(prefers-reduced-motion: reduce)").matches) {
      this.rolling = false;
      return;
    }
    this.rolling = true;
    this.#next(performance.now(), 60);
  }

  /** Shows one game after the other, slower and slower. */
  #next(start: number, pause: number) {
    if (performance.now() - start >= DURATION) {
      this.rolling = false;
      return;
    }
    this.passing = roll(this.games, this.passing)?.id;
    this.#timer = setTimeout(() => this.#next(start, pause * 1.15), pause);
  }

  close() {
    clearTimeout(this.#timer);
    this.rolling = false;
    this.open = false;
  }
}

export const dice = new DiceStore();
