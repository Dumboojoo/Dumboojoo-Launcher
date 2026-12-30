<script lang="ts">
  import { errors } from "../lib/errors.svelte";
  import { selectGames } from "../lib/filter";
  import { sameShown } from "../lib/goals";
  import { goals } from "../lib/goals.svelte";
  import { i18n, t } from "../lib/i18n.svelte";
  import { library } from "../lib/library.svelte";
  import { PLACES, profile } from "../lib/profile.svelte";
  import type { PictureChange, Shown } from "../lib/types";
  import Dialog from "./Dialog.svelte";
  import GameIcon from "./GameIcon.svelte";
  import Icon from "./Icon.svelte";
  import ProfilePicture from "./ProfilePicture.svelte";

  const { data } = profile;
  let name = $state(data.name);
  let bio = $state(data.bio);
  let avatar = $state<PictureChange | null>(null);
  let banner = $state<PictureChange | null>(null);
  let favorites = $state(data.games.filter((id) => library.game(id)));
  let showcase = $state<Shown[]>(data.showcase.filter((one) => goals.shown(one)));
  let search = $state("");
  let saving = $state(false);

  const games = $derived(
    selectGames(library.games, { search, scope: "all", sort: "name" }, i18n.locale),
  );
  /** Only what was reached can be displayed. */
  const reached = $derived<Shown[]>([
    ...goals.goals
      .filter(({ unlockedAt }) => unlockedAt !== null)
      .map(({ id }) => ({ kind: "goal" as const, id })),
    ...goals.milestones
      .filter(({ unlockedAt }) => unlockedAt !== null)
      .map(({ id }) => ({ kind: "milestone" as const, id })),
  ]);
  const isShown = (one: Shown) => showcase.some((other) => sameShown(one, other));

  function toggleGame(id: number) {
    favorites = favorites.includes(id)
      ? favorites.filter((other) => other !== id)
      : [...favorites, id];
  }

  function toggleShown(one: Shown) {
    showcase = isShown(one)
      ? showcase.filter((other) => !sameShown(one, other))
      : [...showcase, one];
  }

  function close() {
    if (!saving) profile.editing = false;
  }

  async function save(event?: SubmitEvent) {
    event?.preventDefault();
    if (saving) return;
    saving = true;
    try {
      const form = { name, bio, avatar, banner, games: favorites, showcase };
      await profile.save($state.snapshot(form));
      profile.editing = false;
    } catch (error) {
      errors.showWithRetry(error, () => save());
    } finally {
      saving = false;
    }
  }
</script>

<Dialog title={t("profile.edit")} width={680} onclose={close}>
  <form onsubmit={save}>
    <div class="pictures">
      <ProfilePicture kind="avatar" stored={data.avatar} {name} bind:change={avatar} />
      <ProfilePicture kind="banner" stored={data.banner} {name} bind:change={banner} />
    </div>
    <label>
      <span class="label">{t("profile.name")}</span>
      <input class="field" bind:value={name} maxlength="40" autocomplete="off" data-autofocus />
    </label>
    <label>
      <span class="label">{t("profile.bio")}</span>
      <textarea class="field" bind:value={bio} maxlength="400" rows="3"></textarea>
    </label>

    {#if library.games.length > 0}
      <fieldset>
        <legend class="label">
          {t("profile.favorites")}
          <span class="dim">
            {t("profile.chosen", { count: favorites.length, max: PLACES })}
          </span>
        </legend>
        {#if library.games.length > 8}
          <input
            class="field"
            type="search"
            bind:value={search}
            onkeydown={(event) => event.key === "Enter" && event.preventDefault()}
            placeholder={t("library.search")}
            aria-label={t("library.search")}
          />
        {/if}
        <ul>
          {#each games as game (game.id)}
            {const chosen = $derived(favorites.includes(game.id))}
            <li>
              <button
                type="button"
                aria-pressed={chosen}
                disabled={!chosen && favorites.length >= PLACES}
                onclick={() => toggleGame(game.id)}
              >
                <GameIcon {game} />
                <span>{game.name}</span>
                {#if chosen}<Icon name="check" size={18} />{/if}
              </button>
            </li>
          {/each}
        </ul>
      </fieldset>
    {/if}

    <fieldset>
      <legend class="label">
        {t("profile.showcase")}
        <span class="dim">{t("profile.chosen", { count: showcase.length, max: PLACES })}</span>
      </legend>
      {#if reached.length === 0}<p class="dim">{t("profile.showcaseNone")}</p>{/if}
      <ul>
        {#each reached as one (`${one.kind}:${one.id}`)}
          {const chosen = $derived(isShown(one))}
          {const shown = $derived(goals.shown(one))}
          {#if shown}
            <li>
              <button
                type="button"
                aria-pressed={chosen}
                disabled={!chosen && showcase.length >= PLACES}
                onclick={() => toggleShown(one)}
              >
                <Icon name={shown.icon} />
                <span>{shown.title}</span>
                {#if chosen}<Icon name="check" size={18} />{/if}
              </button>
            </li>
          {/if}
        {/each}
      </ul>
    </fieldset>

    <footer>
      <button type="button" class="button" onclick={close} disabled={saving}>
        {t("actions.cancel")}
      </button>
      <button class="button primary" disabled={saving}>{t("actions.save")}</button>
    </footer>
  </form>
</Dialog>

<style>
  form {
    display: grid;
    gap: 20px;
  }

  .pictures {
    display: flex;
    flex-wrap: wrap;
    gap: 20px 36px;
  }

  .label {
    display: block;
    margin-bottom: 6px;
    padding: 0;
    font-weight: 550;
  }

  .label .dim {
    margin-left: 8px;
    font-size: 13px;
    font-weight: 400;
  }

  textarea {
    display: block;
    padding: 10px 12px;
    resize: none;
    font: inherit;
    color: inherit;
  }

  fieldset {
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }

  ul {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(190px, 1fr));
    gap: 4px;
    max-height: 176px;
    margin-top: 8px;
    padding: 2px;
    overflow-y: auto;
  }

  li button {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: 40px;
    padding: 0 10px;
    border-radius: 8px;
    text-align: left;
  }

  li button:hover:not(:disabled) {
    background: color-mix(in srgb, var(--dl-text) 7%, transparent);
  }

  li button[aria-pressed="true"] {
    background: var(--dl-surface-raised);
    font-weight: 550;
  }

  li button:disabled {
    opacity: 0.45;
  }

  li span {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  footer {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
  }
</style>
