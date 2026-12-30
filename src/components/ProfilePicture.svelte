<script lang="ts">
  import { api, artworkUrl, pickFile, pickUrl } from "../lib/api";
  import { PICTURE_SIZES } from "../lib/artwork";
  import { errors } from "../lib/errors.svelte";
  import { t } from "../lib/i18n.svelte";
  import type { PictureChange } from "../lib/types";
  import Avatar from "./Avatar.svelte";
  import Icon from "./Icon.svelte";

  let {
    kind,
    stored,
    name,
    change = $bindable(),
  }: {
    kind: "avatar" | "banner";
    stored: string | null;
    name: string;
    change: PictureChange | null;
  } = $props();

  const url = $derived.by(() => {
    if (change?.action === "replace") return pickUrl(change.pick);
    return change === null && stored ? artworkUrl(stored) : null;
  });

  async function choose() {
    try {
      const types = ["png", "jpg", "jpeg", "webp"];
      const path = await pickFile(t("add.chooseImage"), t("add.imageType"), types);
      if (path) change = { action: "replace", pick: await api.pickPicture(path) };
    } catch (error) {
      errors.show(error, () => [{ label: "actions.chooseOtherFile", run: choose }]);
    }
  }
</script>

<div class="row">
  {#if kind === "avatar"}
    <Avatar {url} {name} size={72} />
  {:else}
    <div class="banner">
      {#if url}<img src={url} alt="" draggable="false" />{/if}
    </div>
  {/if}
  <div>
    <p>{t(`profile.${kind}`)}</p>
    <p class="dim size">
      {PICTURE_SIZES[kind].ratio}, {t("add.pixels", PICTURE_SIZES[kind])}
    </p>
    <div class="buttons">
      <button type="button" class="button" onclick={choose}>
        <Icon name="image" size={18} />{t("add.chooseImage")}
      </button>
      {#if url}
        <button
          type="button"
          class="icon-button"
          title={t("add.removeImage")}
          aria-label={t("add.removeImage")}
          onclick={() => (change = stored ? { action: "remove" } : null)}
        >
          <Icon name="trash" size={18} />
        </button>
      {/if}
    </div>
  </div>
</div>

<style>
  .row {
    display: flex;
    align-items: center;
    gap: 16px;
  }

  p {
    margin-bottom: 6px;
    font-weight: 550;
  }

  .size {
    margin-top: -6px;
    font-size: 13px;
    font-weight: 400;
  }

  .buttons {
    display: flex;
    gap: 6px;
  }

  .banner {
    flex-shrink: 0;
    width: 168px;
    height: 72px;
    overflow: hidden;
    border-radius: var(--dl-radius);
    background: var(--dl-surface-raised);
  }

  img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
</style>
