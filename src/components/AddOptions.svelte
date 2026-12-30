<script lang="ts">
  import { t } from "../lib/i18n.svelte";
  import { importer } from "../lib/importer.svelte";
  import { library } from "../lib/library.svelte";
  import Icon, { type IconName } from "./Icon.svelte";

  const options: { icon: IconName; title: string; text: string; run: () => void }[] = [
    {
      icon: "import",
      title: "import.steam",
      text: "import.steamText",
      run: () => importer.start("steam"),
    },
    {
      icon: "import",
      title: "import.epic",
      text: "import.epicText",
      run: () => importer.start("epic"),
    },
    {
      icon: "plus",
      title: "import.single",
      text: "import.singleText",
      run: () => {
        importer.choosing = false;
        void library.startAdding();
      },
    },
  ];
</script>

<div class="options">
  {#each options as option, index (option.title)}
    <button onclick={option.run} data-autofocus={index === 0 || undefined}>
      <Icon name={option.icon} size={22} />
      <span>
        <span class="title">{t(option.title)}</span>
        <span class="dim">{t(option.text)}</span>
      </span>
    </button>
  {/each}
</div>

<style>
  .options {
    display: grid;
    gap: 10px;
    width: 100%;
    max-width: 480px;
  }

  button {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 14px 18px;
    border: 1px solid var(--dl-line);
    border-radius: var(--dl-radius);
    background: var(--dl-surface-raised);
    text-align: left;
    transition: border-color 140ms var(--dl-ease);
  }

  button:hover {
    border-color: var(--dl-line-strong);
  }

  button > span,
  .title,
  .dim {
    display: block;
  }

  .title {
    font-size: 16px;
    font-weight: 600;
  }

  .dim {
    font-size: 14px;
  }
</style>
