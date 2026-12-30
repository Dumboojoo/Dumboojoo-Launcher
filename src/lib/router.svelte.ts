export type Page =
  | { name: "home" | "library" | "statistics" | "storage" | "profile" | "settings" }
  | { name: "game"; id: number };

class Router {
  page = $state<Page>({ name: "home" });
  #previous: Page = { name: "home" };

  go(page: Page) {
    if (this.page.name !== "game") this.#previous = this.page;
    this.page = page;
  }

  back() {
    this.page = this.#previous;
  }
}

export const router = new Router();
