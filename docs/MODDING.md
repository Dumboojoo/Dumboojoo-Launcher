# Making mods

A mod is a folder with a `mod.json` and a few text files. It can contain a theme, more
languages, a script, or all of them. You need nothing but a text editor.

Two complete examples are in [`examples/mods`](../examples/mods). Copy one and change it.

## Getting started

1. In the launcher, open **Settings > Mods > Open mods folder**.
2. Copy the folder `midnight` from the examples into it.
3. The mod appears in the settings. Turn it on.
4. Change a color in `theme.css` and save. You see it at once.

To share a mod, pack its folder as a ZIP file. Others install it with **Install ZIP file**.
Only these files are installed: `json`, `css`, `js`, `jpg`, `png`, `webp`, `woff2`, `woff`,
`ttf`, `otf`, `md`, `txt` and a `LICENSE`. A mod has at most 500 files and 50 MB.

Give your copy an `id` of its own. If two mods have the same one, both stay off. If you change
the `id`, the `author` or the name of the folder, turn the mod on again.

Installing a mod replaces the one with the same `id`, together with your changes. Only if there
are other files in its folder, such as `.git`, the launcher leaves it alone and tells you.

## mod.json

```json
{
  "id": "midnight",
  "name": "Midnight",
  "version": "1.0.0",
  "author": "Your name",
  "description": "A calm dark blue.",
  "apiVersion": 1,
  "theme": "theme.css",
  "languages": ["languages/fr.json"],
  "script": "main.js",
  "permissions": ["events", "notifications"]
}
```

| Field         | Meaning                                                                                     |
| ------------- | ------------------------------------------------------------------------------------------- |
| `id`          | Never change it later. Small letters, numbers and `-`, at most 40 characters                |
| `name`        | At most 60 characters, not the name of the launcher                                         |
| `version`     | At most 20 characters                                                                       |
| `author`      | At most 60 characters                                                                       |
| `description` | Optional, at most 300 characters                                                            |
| `apiVersion`  | Always `1` for now                                                                          |
| `theme`       | Optional, a CSS file                                                                        |
| `languages`   | Optional, a list of up to 20 JSON files                                                     |
| `script`      | Optional, a JavaScript file                                                                 |
| `permissions` | What the script may do. The user sees this list first, so only ask for what you really need |

A mod needs at least a theme, a language or a script.

## Themes

A theme is a CSS file with a single `:root { … }` block. It only sets the variables listed
here. Other rules are not allowed, so a theme can never hide or break anything.

```css
:root {
  --dl-bg: #0b1220;
  --dl-text: #e8eefc;
  --dl-accent: #8ab8ff;
}
```

**Colors** look like `#1a2b3c`. Whatever you leave out is mixed from the others, so background,
text and accent are often enough. Light themes work as well.

| Variable              | Used for                                    |
| --------------------- | ------------------------------------------- |
| `--dl-bg`             | Background                                  |
| `--dl-surface`        | Areas on the background                     |
| `--dl-surface-raised` | Areas on top of those                       |
| `--dl-line`           | Fine lines, may be transparent: `#ffffff1c` |
| `--dl-line-strong`    | Borders of fields, may be transparent       |
| `--dl-text`           | Text                                        |
| `--dl-text-dim`       | Less important text                         |
| `--dl-accent`         | Main buttons, selection                     |
| `--dl-on-accent`      | Text on the accent color                    |
| `--dl-danger`         | Errors and warnings                         |

Text needs a contrast of at least 4.5 to everything it can stand on, and the accent color
one of 3. If a color does not fit, the settings tell you which one.

**Sizes**

| Variable            | Used for                   | Allowed          |
| ------------------- | -------------------------- | ---------------- |
| `--dl-radius`       | Corners of buttons         | `0px` to `24px`  |
| `--dl-radius-cover` | Corners of covers          | `0px` to `32px`  |
| `--dl-gap`          | Space between covers       | `8px` to `48px`  |
| `--dl-page`         | Space at the side of pages | `16px` to `96px` |

**Font and background**

| Variable                | Meaning                                                                                                                                  |
| ----------------------- | ---------------------------------------------------------------------------------------------------------------------------------------- |
| `--dl-font`             | Names of installed fonts: `"Segoe UI", sans-serif`                                                                                       |
| `--dl-font-file`        | A font in your mod: `url("font.woff2")`, at most 5 MB                                                                                    |
| `--dl-background`       | A picture in your mod: `url("background.jpg")`, JPG, PNG or WebP, at most 20 MB, 8192 pixels on each side and 40 million pixels in total |
| `--dl-background-shade` | How much background color lies over the picture, `0%` to `100%`. If text would be hard to read, the launcher uses more                   |
| `--dl-cover-colors`     | `off` switches off the colors taken from game covers. A theme with own colors or a picture always does that                              |

Only one theme can be on at a time. The title bar, the messages of the launcher and the list of
mods keep the original font, so that they can be read with every theme.

## Languages

A language is a JSON file named after its code, for example `fr.json` or `pt-BR.json`.

1. Copy [`src/locales/en.json`](../src/locales/en.json) and give it the new name.
2. Translate the texts, not the names in front of them. `language.name` is the name of the
   language in the language itself, such as `Français`.
3. Keep placeholders such as `{game}` or `{app}` in every text. You can move them, but a text
   without them is ignored.

Texts you leave out appear in English. So do the questions about permissions of mods, because
no mod may reword them. For plural forms, use the ones your language needs:
`zero`, `one`, `two`, `few`, `many` and `other`. German and English come with the launcher
and cannot be replaced. After you turn the mod on, choose the language in the settings.

## Scripts

A script is a single JavaScript file. It runs in a process of its own, separated from the
launcher, and only knows the object `launcher`. There is no `import`, `fetch`, `document` or `setTimeout`. A script
can never reach files, programs, the internet, paths of games or the user's API key.

```js
launcher.on("game-ended", ({ game, minutes }) => {
  launcher.notify(`${game.name}: ${minutes} minutes`);
});
```

### Events

Permission: `events`

| Event          | You get             |
| -------------- | ------------------- |
| `game-started` | `{ game }`          |
| `game-ended`   | `{ game, minutes }` |

Events only arrive while the launcher is open. A `game` looks like this:

```js
{
  id: 7,
  name: "Pong",
  source: "manual", // or "steam", "epic"
  favorite: false,
  playtimeMinutes: 90,
  lastPlayedAt: 1767052800 // seconds since 1970, or null
}
```

### Games

`launcher.games()` returns all games as a list. Permission: `games`

### Areas in the launcher

`launcher.panel(place, title, render)` shows an area of your own. Permission: `panels`

`place` is `"home"`, `"statistics"` or `"game"`. On the page of a game, `render` gets that game,
which also needs the permission `games`. A mod has one area for each place.

`render` returns a list of elements. The launcher calls it again after every event, timer and
click, so you never have to update anything yourself.

```js
let clicks = 0;

launcher.panel("home", "My area", () => [
  "Just a text",
  { type: "stat", label: "Clicks", value: clicks },
  { type: "progress", label: "Goal", value: clicks / 10 }, // 0 to 1
  { type: "list", items: ["One", "Two"] },
  { type: "button", label: "Click me", onClick: () => clicks++ },
]);
```

### Notifications

`launcher.notify(text)` shows a short message with the name of your mod. Permission:
`notifications`

### Storage

Remembers things until the mod is deleted, up to 64 KB. Permission: `storage`

```js
launcher.storage.set("goal", { hours: 5 });
launcher.storage.get("goal"); // undefined if there is nothing
launcher.storage.remove("goal");
```

### Timers

No permission needed. Times are in minutes, from 1 to 1440.

```js
launcher.every(30, () => launcher.notify("Time for a break?"));
launcher.after(5, () => launcher.notify("Five minutes are over"));
```

### Limits

- Every reaction of a script has one second, and a script has 32 MB of memory.
- An area has at most 40 elements and a list 50 entries. Texts are cut after 300 characters.
- At most three notifications a minute, and 20 timers at once.
- If a script throws an error that it does not catch, it is stopped. The user sees a message and
  can restart it. The launcher keeps running.

## If something goes wrong

- The settings show next to each mod what is wrong with it. **Technical details** names the
  place in your file.
- **Settings > Mods > Pause all mods** switches everything off for the moment.
- If a start with mods does not finish, or the launcher shows nothing and you close it, the next
  start pauses all mods on its own.
- You can also start without mods by adding `--safe-mode`:
  - Windows: `"%LOCALAPPDATA%\Dumboojoo Launcher\dumboojoo-launcher.exe" --safe-mode`
  - macOS: `open -a "Dumboojoo Launcher" --args --safe-mode`
  - Linux: `dumboojoo-launcher --safe-mode`

The name of the launcher and its logo cannot be changed by mods.
