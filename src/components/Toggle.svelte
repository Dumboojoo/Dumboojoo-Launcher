<script lang="ts">
  let {
    label,
    text,
    checked,
    onchange,
  }: {
    label: string;
    text?: string;
    checked: boolean;
    onchange: (checked: boolean) => void;
  } = $props();
</script>

<label>
  <input
    type="checkbox"
    role="switch"
    {checked}
    onchange={(event) => onchange(event.currentTarget.checked)}
  />
  <span>
    {label}
    {#if text}<span class="dim">{text}</span>{/if}
  </span>
</label>

<style>
  label {
    display: flex;
    gap: 14px;
    cursor: pointer;
  }

  .dim {
    display: block;
    font-size: 14px;
  }

  input {
    position: relative;
    flex-shrink: 0;
    width: 42px;
    height: 24px;
    margin: 0;
    appearance: none;
    border: 1px solid var(--dl-line-strong);
    border-radius: 12px;
    cursor: pointer;
    transition: background 140ms var(--dl-ease);
  }

  input::before {
    content: "";
    position: absolute;
    top: 3px;
    left: 3px;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: var(--dl-text-dim);
    transition: transform 140ms var(--dl-ease);
  }

  input:checked {
    border-color: var(--dl-accent);
    background: var(--dl-accent);
  }

  input:checked::before {
    transform: translateX(18px);
    background: var(--dl-on-accent);
  }
</style>
