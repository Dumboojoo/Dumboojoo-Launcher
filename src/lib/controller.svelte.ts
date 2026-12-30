import { listen } from "@tauri-apps/api/event";
import { api } from "./api";
import { big } from "./big.svelte";
import { t } from "./i18n.svelte";
import { errors } from "./errors.svelte";
import { KEYS, readPad, type PadButton, type PadStyle, type Snapshot } from "./pad";
import { playing } from "./playing.svelte";
import { toasts } from "./toasts.svelte";

/**
 * Rust decides whether a controller may do something: only while the launcher is in
 * front and no game runs. On Windows it asks this page to read the controllers, on
 * other systems it does that itself.
 */
class ControllerStore {
  /** The signs on the last used controller, `undefined` for the keyboard. */
  style = $state<PadStyle>();
  #greeted = false;
  #listening = false;
  #frame: number | undefined;
  #sending = false;
  /** What Rust knows about each controller. */
  #sent = new Map<number, string>();

  async start() {
    await listen<{ button: PadButton; style: PadStyle }>("controller-press", ({ payload }) => {
      this.style = payload.style;
      this.#press(payload.button);
    });
    await listen<PadStyle | null>("controller-status", ({ payload }) => this.#connected(payload));
    await listen<boolean>("controller-listen", ({ payload }) => this.#listen(payload));
    // Before the first press, a browser does not tell that there is a controller.
    window.addEventListener("gamepadconnected", () => {
      if (this.#listening) this.#read();
    });
    const { connected, listening } = await api.controller();
    this.#connected(connected);
    this.#listen(listening);
  }

  #listen(wanted: boolean) {
    this.#listening = wanted;
    this.#sent.clear();
    if (wanted) this.#read();
  }

  #read = () => {
    if (this.#frame !== undefined) cancelAnimationFrame(this.#frame);
    this.#frame = undefined;
    if (!this.#listening) return;
    const pads = navigator.getGamepads().flatMap((pad) => (pad ? (readPad(pad) ?? []) : []));
    const gone = [...this.#sent.keys()]
      .filter((index) => !pads.some((pad) => pad.index === index))
      .map((index) => ({ index, name: "", connected: false, pressed: [], x: 0, y: 0 }));
    for (const one of [...gone, ...pads]) void this.#send(one);
    // Without a controller there is nothing to do until one is connected.
    if (pads.length > 0 || gone.length > 0) this.#frame = requestAnimationFrame(this.#read);
  };

  /** One after the other, because Rust could otherwise see a release before its press. */
  async #send(snapshot: Snapshot) {
    const text = JSON.stringify(snapshot);
    if (this.#sending || this.#sent.get(snapshot.index) === text) return;
    this.#sending = true;
    if (snapshot.connected) this.#sent.set(snapshot.index, text);
    else this.#sent.delete(snapshot.index);
    try {
      await api.controllerInput(snapshot);
    } catch (error) {
      errors.show(error);
    } finally {
      this.#sending = false;
    }
  }

  #connected(style: PadStyle | null) {
    this.style = style ?? undefined;
    if (!style || this.#greeted || big.open) return;
    this.#greeted = true;
    toasts.show(t("big.connected", { button: t(`big.menuButton.${style}`) }));
  }

  #press(button: PadButton) {
    if (playing.current) return;
    if (!big.open) {
      if (button === "menu") void big.enter();
      return;
    }
    big.usePointer(false);
    const target = document.activeElement ?? document.body;
    if (button === "south") {
      if (target instanceof HTMLElement && target !== document.body) target.click();
      return;
    }
    const key = KEYS[button];
    target.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }));
  }
}

export const controller = new ControllerStore();
