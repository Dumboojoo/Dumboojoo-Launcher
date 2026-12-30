<script lang="ts">
  import { fly } from "svelte/transition";
  import { big } from "../lib/big.svelte";
  import { dialogs } from "../lib/dialogs.svelte";
  import { goals } from "../lib/goals.svelte";
  import { t } from "../lib/i18n.svelte";
  import { router } from "../lib/router.svelte";
  import Icon from "./Icon.svelte";

  const DURATION = 6500;

  const current = $derived(goals.celebrations[0]);
  let focused = $state(document.hasFocus());

  // While a game is in front, nobody would see it. So it waits for the user.
  $effect(() => {
    if (!current || !focused) return;
    const timer = setTimeout(() => goals.dismiss(), DURATION);
    return () => clearTimeout(timer);
  });

  function open() {
    const id = current?.gameId;
    goals.dismiss();
    // Another page would close the dialog, and with it lose what was typed.
    if (dialogs.open || big.open) return;
    router.go(id === undefined ? { name: "profile" } : { name: "game", id });
  }
</script>

<svelte:window onfocus={() => (focused = true)} onblur={() => (focused = false)} />

<div class="place" role="status">
  {#if current && focused}
    {#key current.id}
      <button in:fly={{ y: -70, duration: 420 }} out:fly={{ y: -40, duration: 200 }} onclick={open}>
        <span class="badge"><Icon name={current.icon} size={30} /></span>
        <span class="text">
          <span class="dim">{t("goals.reached")}</span>
          <strong>{current.title}</strong>
          <span>{current.text}</span>
        </span>
      </button>
    {/key}
  {/if}
</div>

<style>
  .place {
    position: fixed;
    top: calc(var(--dl-titlebar) + 14px);
    left: 50%;
    z-index: 40;
    transform: translateX(-50%);
  }

  button {
    display: flex;
    align-items: center;
    gap: 18px;
    width: max-content;
    max-width: min(520px, 90vw);
    padding: 16px 26px 16px 16px;
    border: 1px solid var(--dl-line-strong);
    border-radius: 16px;
    background: var(--dl-surface-raised);
    box-shadow: 0 18px 60px rgb(0 0 0 / 0.55);
    text-align: left;
  }

  .badge {
    position: relative;
    display: grid;
    flex-shrink: 0;
    place-items: center;
    width: 60px;
    height: 60px;
    overflow: hidden;
    border-radius: 14px;
    background: var(--dl-accent);
    color: var(--dl-on-accent);
    animation: land 520ms var(--dl-ease) 120ms backwards;
  }

  .badge::after {
    content: "";
    position: absolute;
    inset: -20%;
    background: linear-gradient(
      115deg,
      transparent 40%,
      rgb(255 255 255 / 0.75) 50%,
      transparent 60%
    );
    mix-blend-mode: soft-light;
    animation: shine 900ms ease-out 520ms both;
  }

  .text {
    display: grid;
    min-width: 0;
    line-height: 1.35;
    overflow-wrap: anywhere;
  }

  .text .dim {
    font-size: 13px;
  }

  strong {
    font-size: 19px;
    font-weight: 650;
  }

  @keyframes land {
    from {
      transform: scale(0.4) rotate(-14deg);
      opacity: 0;
    }
  }

  @keyframes shine {
    from {
      transform: translateX(-100%);
    }

    to {
      transform: translateX(100%);
    }
  }
</style>
