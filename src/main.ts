import { getCurrentWindow } from "@tauri-apps/api/window";
import { mount } from "svelte";
import App from "./App.svelte";
import { errors } from "./lib/errors.svelte";
import Quick from "./quick/Quick.svelte";
import "./styles/base.css";

// Nothing may fail silently, not even a bug in the interface itself.
window.addEventListener("error", (event) => {
  // Browsers report this harmless notice as an error.
  if (event.message.startsWith("ResizeObserver loop")) return;
  errors.show(event.error ?? event.message);
});
window.addEventListener("unhandledrejection", (event) => errors.show(event.reason));

// The browser menu with "Reload" and "Back" makes no sense in an app. Text fields keep theirs.
window.addEventListener("contextmenu", (event) => {
  const target = event.target as HTMLElement;
  if (!import.meta.env.DEV && !target.closest("input, .selectable")) event.preventDefault();
});

const target = document.getElementById("app");
if (target) mount(getCurrentWindow().label === "quick" ? Quick : App, { target });
