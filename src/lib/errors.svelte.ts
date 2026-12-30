import { toAppError } from "./api";
import { app } from "./app.svelte";
import { i18n, t } from "./i18n.svelte";
import type { AppError } from "./types";

export interface ErrorAction {
  /** Key in the language files. */
  label: string;
  run: () => unknown;
}

interface ShownError {
  id: number;
  error: AppError;
  actions: ErrorAction[];
  /** The game or collection it happened with, if the error does not name it itself. */
  affected: string | undefined;
}

class ErrorStore {
  /** Several problems at once are shown one after the other. */
  queue = $state<ShownError[]>([]);
  #next = 0;

  get current(): ShownError | undefined {
    return this.queue[0];
  }

  /** `actions` gives the buttons that fit the error, the most useful one first. */
  show(raw: unknown, actions: (error: AppError) => ErrorAction[] = () => [], affected?: string) {
    const error = toAppError(raw);
    this.queue.push({ id: this.#next++, error, actions: actions(error), affected });
  }

  /** For actions that can simply be tried again. */
  showWithRetry(raw: unknown, run: () => unknown, affected?: string) {
    // Typing another name helps here, repeating the same one does not.
    const pointless = /_(EMPTY|DUPLICATE|NOT_FOUND|INVALID)$/;
    this.show(
      raw,
      ({ code }) => (pointless.test(code) ? [] : [{ label: "actions.retry", run }]),
      affected,
    );
  }

  dismiss() {
    this.queue.shift();
  }
}

export const errors = new ErrorStore();

export interface ErrorText {
  message: string;
  cause: string | undefined;
  hint: string;
}

export function describeError(error: AppError): ErrorText {
  return {
    message: i18n.find(`errors.codes.${error.code}`, error.params) ?? t("errors.codes.INTERNAL"),
    cause:
      error.cause === "self_explanatory"
        ? undefined
        : (i18n.find(`errors.causes.${error.cause}`, error.params) ?? t("errors.causes.unknown")),
    hint:
      i18n.find(`errors.hints.${error.cause}`, error.params) ??
      i18n.find(`errors.hints.${error.code}`, error.params) ??
      t("errors.hints.unknown"),
  };
}

/** Text for the "Copy" button. Contains no names or paths beyond the technical details. */
export function technicalDetails(error: AppError): string {
  const { version = "?", platform = "unknown" } = app.info ?? {};
  const lines = [`${error.code} / ${error.cause}`, `v${version} (${platform})`];
  if (error.details) lines.push(error.details);
  return lines.join("\n");
}
