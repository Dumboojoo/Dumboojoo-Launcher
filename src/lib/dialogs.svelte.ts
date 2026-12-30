/** Open dialogs, the newest last. Everything below the newest one is inactive. */
class Dialogs {
  stack = $state<string[]>([]);

  get open(): boolean {
    return this.stack.length > 0;
  }

  isTop(id: string): boolean {
    return this.stack.at(-1) === id;
  }

  add(id: string) {
    this.stack.push(id);
  }

  remove(id: string) {
    this.stack = this.stack.filter((other) => other !== id);
  }
}

export const dialogs = new Dialogs();
