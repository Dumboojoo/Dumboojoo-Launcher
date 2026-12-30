// Remembers the last sessions and shows them on the home page.

const KEEP = 5;

function sessions() {
  return launcher.storage.get("sessions") ?? [];
}

function time(minutes) {
  if (minutes < 1) return "less than a minute";
  const hours = Math.floor(minutes / 60);
  return hours > 0 ? `${hours} h ${minutes % 60} min` : `${minutes} min`;
}

launcher.on("game-ended", ({ game, minutes }) => {
  const entry = { game: game.name, minutes };
  launcher.storage.set("sessions", [entry, ...sessions()].slice(0, KEEP));
  launcher.notify(`${game.name}, ${time(minutes)}`);
});

launcher.panel("home", "Last sessions", () => {
  const all = sessions();
  if (all.length === 0) return ["Play something, and it appears here."];
  const total = all.reduce((sum, { minutes }) => sum + minutes, 0);
  return [
    { type: "stat", label: "Together", value: time(total) },
    { type: "list", items: all.map(({ game, minutes }) => `${game}, ${time(minutes)}`) },
    { type: "button", label: "Clear", onClick: () => launcher.storage.remove("sessions") },
  ];
});
