// Runs before every script mod and builds the `launcher` object for it.
//
// This is only for convenience. What a mod may do is decided in Rust, behind `host`.
(function (host) {
  "use strict";
  const { parse, stringify } = JSON;
  const now = Date.now;

  function call(name, value) {
    const answer = host(name, stringify(value ?? null));
    return answer === "" ? undefined : parse(answer);
  }

  function needFunction(value, what) {
    if (typeof value !== "function") throw new TypeError(`${what} has to be a function`);
  }

  function needText(value, what) {
    if (typeof value !== "string" || value === "") throw new TypeError(`${what} has to be a text`);
  }

  const handlers = { __proto__: null, "game-started": [], "game-ended": [] };
  const places = ["home", "game", "statistics"];
  const panels = { __proto__: null };
  let timers = [];
  let shown = null;
  let actions = new Map();
  let nextAction = 1;

  function addTimer(minutes, handler, repeat) {
    if (typeof minutes !== "number" || !(minutes >= 1 && minutes <= 1440))
      throw new RangeError("minutes: 1 to 1440");
    needFunction(handler, "the second value");
    if (timers.length >= 20) throw new RangeError("at most 20 timers");
    const pause = minutes * 60_000;
    timers.push({ due: now() + pause, pause, handler, repeat });
  }

  const elements = {
    __proto__: null,
    text: ({ text }) => ({ type: "text", text: String(text) }),
    stat: ({ label, value }) => ({ type: "stat", label: String(label), value: String(value) }),
    progress: ({ label, value }) => ({
      type: "progress",
      label: String(label),
      value: Number.isFinite(value) ? Math.min(1, Math.max(0, value)) : 0,
    }),
    list: ({ items }) => ({ type: "list", items: Array.from(items, String) }),
    button: ({ label, onClick }) => {
      needFunction(onClick, "onClick");
      const action = nextAction++;
      actions.set(action, onClick);
      return { type: "button", label: String(label), action };
    },
  };

  function toElement(element) {
    if (typeof element === "string") return elements.text({ text: element });
    const make = elements[element?.type];
    if (!make) throw new TypeError(`there is no element of the type "${element?.type}"`);
    return make(element);
  }

  function draw() {
    const panel = shown && panels[shown.place];
    if (!panel) return;
    actions = new Map();
    const content = Array.from(panel.render(shown.game ?? undefined) ?? [], toElement);
    call("panel", { place: shown.place, game: shown.game?.id ?? null, title: panel.title, content });
  }

  globalThis.launcher = Object.freeze({
    apiVersion: 1,

    on(event, handler) {
      if (!handlers[event]) throw new TypeError(`there is no event "${event}"`);
      needFunction(handler, "the second value");
      call("need", "events");
      handlers[event].push(handler);
    },

    games: () => call("games"),

    notify: (text) => call("notify", String(text)),

    panel(place, title, render) {
      if (typeof place !== "string" || !places.includes(place))
        throw new TypeError(`there is no place "${place}"`);
      needText(title, "the title");
      needFunction(render, "the third value");
      call("need", "panels");
      if (place === "game") call("need", "games");
      panels[place] = { title, render };
    },

    storage: Object.freeze({
      get(key) {
        needText(key, "the key");
        return call("load", key);
      },
      set(key, value) {
        needText(key, "the key");
        call("save", [key, value ?? null]);
      },
      remove(key) {
        needText(key, "the key");
        call("save", [key, null]);
      },
    }),

    every: (minutes, handler) => addTimer(minutes, handler, true),
    after: (minutes, handler) => addTimer(minutes, handler, false),
  });

  const steps = {
    __proto__: null,
    start() {},
    event({ name, data }) {
      for (const handler of handlers[name]) handler(data);
    },
    show(view) {
      shown = view;
    },
    click(action) {
      actions.get(action)?.();
    },
    tick() {
      const due = timers.filter((timer) => timer.due <= now());
      timers = timers.filter((timer) => timer.repeat || !due.includes(timer));
      for (const timer of due) timer.due = now() + timer.pause;
      for (const timer of due) timer.handler();
    },
  };

  return function step(name, value) {
    steps[name](parse(value));
    draw();
    const next = Math.min(...timers.map((timer) => timer.due));
    call("wait", Number.isFinite(next) ? Math.max(0, next - now()) : null);
  };
});
