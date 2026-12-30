<script lang="ts" module>
  /** What had the focus before the first of several dialogs opened. */
  let origin: HTMLElement | undefined;
</script>

<script lang="ts">
  import { tick, untrack, type Snippet } from "svelte";
  import { dialogs } from "../lib/dialogs.svelte";

  let {
    title,
    width = 480,
    alert = false,
    onclose,
    children,
  }: {
    title: string;
    width?: number;
    alert?: boolean;
    onclose: () => void;
    children: Snippet;
  } = $props();

  const id = $props.id();

  /**
   * A native modal dialog would also block the title bar, and with it moving and
   * closing the window. So the dialog moves to the end of the page, and the app
   * switches off everything except the title bar while one is open.
   */
  function present(element: HTMLElement) {
    const before = document.activeElement;
    document.body.append(element);
    // Without `untrack`, opening a dialog would run this again and again.
    untrack(() => {
      const first = !dialogs.open;
      if (first && before instanceof HTMLElement && before !== document.body) origin = before;
      dialogs.add(id);
    });
    void tick().then(() =>
      (element.querySelector<HTMLElement>("[data-autofocus]:not(:disabled)") ?? element).focus(),
    );
    return () => {
      // Svelte only clears the place where the dialog was before it moved.
      element.remove();
      dialogs.remove(id);
      // The page can only take the focus after it was switched on again.
      void tick().then(() => {
        if (before instanceof HTMLElement && before !== document.body && before.isConnected) {
          before.focus();
        } else if (!dialogs.open && origin?.isConnected) {
          // One dialog led to the next, and the first one is gone by now.
          origin.focus();
        }
      });
    };
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === "Escape" && !event.defaultPrevented && dialogs.isTop(id)) {
      event.preventDefault();
      onclose();
    }
  }
</script>

<svelte:window {onkeydown} />

<div
  class="overlay"
  {@attach present}
  role={alert ? "alertdialog" : "dialog"}
  aria-modal="true"
  aria-labelledby={id}
  tabindex="-1"
  inert={dialogs.open && !dialogs.isTop(id)}
>
  <div class="box" style:width="{width}px">
    <h2 {id}>{title}</h2>
    {@render children()}
  </div>
</div>

<style>
  .overlay {
    position: fixed;
    inset: var(--dl-titlebar) 0 0;
    z-index: 30;
    display: grid;
    place-items: center;
    overflow-y: auto;
    padding: 20px 24px calc(20px + var(--dl-titlebar) / 2);
    background: rgb(0 0 0 / 0.76);
    /* A theme with a broken font must not make this unreadable. */
    font-family: var(--dl-font-default);
    outline: none;
    animation: fade 140ms var(--dl-ease);
  }

  .box {
    max-width: 100%;
    padding: 28px;
    border: 1px solid var(--dl-line);
    border-radius: 14px;
    background: var(--dl-surface);
    box-shadow: 0 24px 80px rgb(0 0 0 / 0.5);
    animation: rise 180ms var(--dl-ease);
  }

  h2 {
    font-size: 22px;
    margin-bottom: 16px;
    overflow-wrap: anywhere;
  }

  @keyframes fade {
    from {
      opacity: 0;
    }
  }

  @keyframes rise {
    from {
      transform: translateY(10px);
    }
  }
</style>
