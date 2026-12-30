<script lang="ts">
  import Avatar from "../components/Avatar.svelte";
  import Cover from "../components/Cover.svelte";
  import GoalItem from "../components/GoalItem.svelte";
  import Icon from "../components/Icon.svelte";
  import { artworkUrl } from "../lib/api";
  import { formatPlaytime } from "../lib/format";
  import { goalIcon, milestoneIcon } from "../lib/goals";
  import { goals } from "../lib/goals.svelte";
  import { i18n, t } from "../lib/i18n.svelte";
  import { library } from "../lib/library.svelte";
  import { profile } from "../lib/profile.svelte";
  import { router } from "../lib/router.svelte";
  import type { Milestone } from "../lib/types";

  const data = $derived(profile.data);
  const favorites = $derived(data.games.flatMap((id) => library.game(id) ?? []));
  const showcase = $derived(data.showcase.flatMap((one) => goals.shown(one) ?? []));
  const total = $derived(library.games.reduce((all, game) => all + game.playtimeMinutes, 0));
  const own = $derived(goals.goals.filter(({ unlockedAt }) => unlockedAt !== null));
  const reached = $derived(
    own.length + goals.milestones.filter(({ unlockedAt }) => unlockedAt !== null).length,
  );
  /** Reached ones first, the order of the list stays otherwise. */
  const milestones = $derived(
    [...goals.milestones].sort(
      (a, b) => Number(b.unlockedAt !== null) - Number(a.unlockedAt !== null),
    ),
  );

  /** "0 of 1" says nothing that the description does not say already. */
  const status = ({ current, target }: Milestone) =>
    target > 1 ? t("goals.progress.count", { current, target }) : undefined;
</script>

<main>
  <div class="banner">
    {#if data.banner}<img src={artworkUrl(data.banner)} alt="" draggable="false" />{/if}
  </div>
  <header>
    <div class="avatar">
      <Avatar url={data.avatar ? artworkUrl(data.avatar) : null} name={data.name} size={132} />
    </div>
    <div class="who">
      <h1>{data.name || t("profile.noName")}</h1>
      <p class="dim">{t("profile.local")}</p>
    </div>
    <button class="button" onclick={() => (profile.editing = true)}>
      <Icon name="edit" size={18} />{t("profile.edit")}
    </button>
  </header>
  {#if data.bio}<p class="bio selectable">{data.bio}</p>{/if}

  <dl>
    <div>
      <dt>{t("profile.playtime")}</dt>
      <dd>{formatPlaytime(total, i18n.locale)}</dd>
    </div>
    <div>
      <dt>{t("profile.library")}</dt>
      <dd>{library.games.length}</dd>
    </div>
    <div>
      <dt>{t("profile.goals")}</dt>
      <dd>{reached}</dd>
    </div>
  </dl>

  <section>
    <h2>{t("profile.favorites")}</h2>
    {#if favorites.length === 0}
      <p class="dim">{t("profile.favoritesEmpty")}</p>
    {:else}
      <ul class="games">
        {#each favorites as game (game.id)}
          <li>
            <button aria-label={game.name} onclick={() => router.go({ name: "game", id: game.id })}>
              <Cover {game} />
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </section>

  <section>
    <h2>{t("profile.showcase")}</h2>
    {#if showcase.length === 0}
      <p class="dim">{t("profile.showcaseEmpty")}</p>
    {:else}
      <ul class="showcase">
        {#each showcase as { title, text, icon }, index (index)}
          <li>
            <span class="badge"><Icon name={icon} size={34} /></span>
            <p class="name">{title}</p>
            <p class="dim">{text}</p>
          </li>
        {/each}
      </ul>
    {/if}
  </section>

  {#if own.length > 0}
    <section>
      <h2>{t("goals.title")}</h2>
      <ul class="milestones">
        {#each own as goal (goal.id)}
          <GoalItem
            item={goal}
            icon={goalIcon(goal.icon)}
            name={goal.name}
            description={library.game(goal.gameId)?.name ?? ""}
            status={undefined}
          />
        {/each}
      </ul>
    </section>
  {/if}

  <section>
    <h2>{t("goals.launcher")}</h2>
    <p class="dim">{t("goals.launcherText")}</p>
    <ul class="milestones">
      {#each milestones as one (one.id)}
        <GoalItem
          item={one}
          icon={milestoneIcon(one.id)}
          name={t(`goals.milestones.${one.id}.name`)}
          description={t(`goals.milestones.${one.id}.text`)}
          status={status(one)}
        />
      {/each}
    </ul>
  </section>
</main>

<style>
  main {
    height: calc(100% - var(--dl-titlebar));
    margin-top: var(--dl-titlebar);
    padding: 0 var(--dl-page) 48px;
    overflow-y: auto;
  }

  .banner {
    height: clamp(160px, 30vh, 300px);
    margin: 0 calc(-1 * var(--dl-page));
    overflow: hidden;
    background: linear-gradient(150deg, var(--dl-surface-raised), var(--dl-bg) 80%);
  }

  .banner img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
    mask-image: linear-gradient(to top, transparent, #000 45%);
  }

  header {
    position: relative;
    display: flex;
    align-items: flex-end;
    gap: 24px;
    margin-top: -66px;
  }

  .avatar {
    border-radius: 50%;
    box-shadow: 0 0 0 6px var(--dl-bg);
  }

  .who {
    flex: 1;
    min-width: 0;
    padding-bottom: 6px;
  }

  h1 {
    font-size: 44px;
    font-stretch: 78%;
    font-weight: 700;
    line-height: 1;
    overflow-wrap: anywhere;
  }

  .bio {
    max-width: 70ch;
    margin-top: 22px;
    font-size: 17px;
    white-space: pre-line;
    overflow-wrap: anywhere;
  }

  dl {
    display: flex;
    flex-wrap: wrap;
    gap: 16px 56px;
    margin-top: 26px;
  }

  dt {
    color: var(--dl-text-dim);
    font-size: 13px;
  }

  dd {
    font-size: 28px;
    font-weight: 650;
    line-height: 1.25;
  }

  section {
    margin-top: 40px;
  }

  h2 {
    margin-bottom: 12px;
    font-size: 19px;
  }

  .games {
    display: flex;
    flex-wrap: wrap;
    gap: 16px;
  }

  .games li {
    width: clamp(110px, 12vw, 160px);
  }

  .games button {
    display: block;
    width: 100%;
    border-radius: var(--dl-radius-cover);
    transition: transform 160ms var(--dl-ease);
  }

  .games button:hover {
    transform: translateY(-4px);
  }

  .showcase {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(170px, 1fr));
    gap: 16px;
  }

  .showcase li {
    padding: 22px 16px 18px;
    border: 1px solid var(--dl-line);
    border-radius: 14px;
    background: var(--dl-surface);
    text-align: center;
    overflow-wrap: anywhere;
  }

  .badge {
    display: grid;
    place-items: center;
    width: 72px;
    height: 72px;
    margin: 0 auto 14px;
    border-radius: 18px;
    background: var(--dl-accent);
    color: var(--dl-on-accent);
  }

  .name {
    font-weight: 650;
    line-height: 1.3;
  }

  .showcase .dim {
    font-size: 13px;
  }

  .milestones {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(290px, 1fr));
    gap: 22px 28px;
    margin-top: 20px;
  }
</style>
