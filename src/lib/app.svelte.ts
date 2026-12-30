import type { AppInfo } from "./types";

class AppStore {
  info = $state<AppInfo>();
}

/** Facts about this installation that never change while it runs. */
export const app = new AppStore();
