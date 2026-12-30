interface Toast {
  id: number;
  text: string;
}

const TIME = 4000;

class Toasts {
  items = $state<Toast[]>([]);
  #next = 0;

  /** With `wait` it stays until someone looks, for example after a game. */
  show(text: string, wait = false) {
    const id = this.#next++;
    this.items.push({ id, text });
    const leave = () => {
      setTimeout(() => {
        this.items = this.items.filter((toast) => toast.id !== id);
      }, TIME);
    };
    if (wait && !document.hasFocus()) window.addEventListener("focus", leave, { once: true });
    else leave();
    // Nobody reads twenty of them.
    if (this.items.length > 5) this.items.shift();
  }
}

export const toasts = new Toasts();
