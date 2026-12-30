/** Buttons of a controller, named by position. Same names as in Rust. */
export type PadButton =
  | "up"
  | "down"
  | "left"
  | "right"
  | "south"
  | "east"
  | "west"
  | "north"
  | "leftShoulder"
  | "rightShoulder"
  | "menu";

export type PadStyle = "xbox" | "playstation" | "other";

/**
 * In the controller mode every button stands for a key, so keyboard and controller
 * share one way through the interface. `south` clicks what has the focus.
 */
export const KEYS: Record<PadButton, string> = {
  up: "ArrowUp",
  down: "ArrowDown",
  left: "ArrowLeft",
  right: "ArrowRight",
  south: "Enter",
  east: "Escape",
  west: "p",
  north: "r",
  leftShoulder: "PageUp",
  rightShoulder: "PageDown",
  menu: "m",
};

/** What is printed on the shoulder buttons. */
export function shoulderName(button: "leftShoulder" | "rightShoulder", style: PadStyle): string {
  const side = button === "leftShoulder" ? "L" : "R";
  return style === "xbox" ? `${side}B` : style === "playstation" ? `${side}1` : side;
}

/** Tabs go round in a circle. */
export function turn(index: number, step: number, count: number): number {
  return count === 0 ? 0 : (((index + step) % count) + count) % count;
}

/** Everything that is pressed on one controller. */
export interface Snapshot {
  index: number;
  name: string;
  connected: boolean;
  pressed: PadButton[];
  /** Right and up are positive. */
  x: number;
  y: number;
}

/** Positions in the "standard" layout of browsers. */
const STANDARD: Partial<Record<number, PadButton>> = {
  0: "south",
  1: "east",
  2: "west",
  3: "north",
  4: "leftShoulder",
  5: "rightShoulder",
  9: "menu",
  12: "up",
  13: "down",
  14: "left",
  15: "right",
};

type RawPad = Pick<Gamepad, "index" | "id" | "mapping" | "buttons" | "axes">;

/** `undefined` for devices whose buttons nobody knows, such as steering wheels. */
export function readPad(pad: RawPad): Snapshot | undefined {
  if (pad.mapping !== "standard") return undefined;
  const pressed = pad.buttons.flatMap((button, index) => {
    const known = STANDARD[index];
    return known && button.pressed ? [known] : [];
  });
  // A resting stick is never quite still. Two digits are enough and save messages.
  const axis = (value = 0) => Math.round(value * 20) / 20 || 0;
  return {
    index: pad.index,
    name: pad.id,
    connected: true,
    pressed,
    x: axis(pad.axes[0]),
    y: axis(-(pad.axes[1] ?? 0)),
  };
}
