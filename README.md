<img src="src-tauri/icons/128x128.png" alt="" width="96" />

# Dumboojoo Launcher

All your games in one library, on macOS, Windows and Linux. No account, no telemetry.

[Deutsche Version](README.de.md)

**[Download](https://github.com/Dumboojoo/Dumboojoo-Launcher/releases/latest)** · [Which file do I need?](#installation)

## Screenshots

![Library](docs/screenshots/library.png)
![Home page](docs/screenshots/home.png)
![Statistics](docs/screenshots/statistics.png)
![Controller mode](docs/screenshots/controller.png)

The games in the pictures are made up.

## What works

- Import installed games from Steam, with pictures and playtime. No Steam key needed, everything is read from local files
- Import installed games from Epic Games, from both the old and the new Epic launcher
- Add single games: `.exe` on Windows, `.app` on macOS, executables and AppImages on Linux
- Name suggestion from the game's folder, which you can change
- Playtime: measured for single games and Epic games, taken from Steam for Steam games. You can enter earlier hours for single games
- Steam achievements, read from local files, with date and rarity
- Your own cover, background, logo and icon, by choosing a file or by drag and drop. Every field tells which size fits best
- Optional: missing pictures and suggestions from [SteamGridDB](https://www.steamgriddb.com), with your own free API key
- The interface takes on the colors of the selected game's cover, which you can switch off
- Launch options, working folder (Windows and Linux), start as administrator (Windows)
- Library with search, favorites, collections, sorting and a filter by source
- Home page with your recently played games
- Statistics: playtime per day, week and month, most played games, sources and a review of your year
- Goals: some for the whole launcher, and your own ones for each game, reached by playing or ticked off by hand
- A local profile with picture, banner, favorite games and a showcase for your goals
- "What should I play?": the dice pick an installed game for you, and never start it on their own
- Storage overview: free space per drive, the size of every game, and large games you have not played for a long time
- Controller mode: a full screen view for Xbox, PlayStation and other controllers. It ignores the controller while a game is running
- Quick start: a keyboard shortcut opens a small search field from any program. Type a game, press Enter, play
- Keeps running in the tray or menu bar if you want
- Mods: themes, more languages and scripts with areas of their own. Scripts run isolated and show you first what they may do. [How to make your own](docs/MODDING.md)
- Backup: save games, playtimes, collections, goals, profile and pictures in one file, and read it on another computer
- Updates: looks for a new version on GitHub, shows what is new and only installs it if you agree. Never while a game is running
- Clear error messages that say what happened and what you can do
- English and German, switchable at any time

## Installation

Downloads appear under [Releases](https://github.com/Dumboojoo/Dumboojoo-Launcher/releases). You need macOS 13.3, Windows 10 or a current Linux distribution, or newer.

| System                            | File                        |
| --------------------------------- | --------------------------- |
| Windows                           | `…_windows-x64-setup.exe`   |
| Mac with Apple chip (M1 or newer) | `…_macos-apple-silicon.dmg` |
| Mac with Intel chip               | `…_macos-intel.dmg`         |
| Linux, any distribution           | `…_linux-x64.AppImage`      |
| Debian, Ubuntu                    | `…_linux-x64.deb`           |

On macOS, open the file and move the app to Applications. On Linux, allow the AppImage to be run as a program in its properties.

Your system may warn you the first time, see [below](#warnings-when-you-open-a-download).

## Updates

The launcher looks for a new version when it starts and then once a day, and shows what is new. "Update now" installs it, your library stays as it is. You can switch the check off in the settings, or start it there yourself.

Some installations cannot replace themselves, for example the `.deb` package. Then the launcher opens the download page instead.

Updates are signed. A file that was changed on the way is not installed.

## Backup

Under Settings → Backup you save your library in one file. The games themselves, settings, mods and your API key are not part of it. Reading a backup replaces the library you have, which is kept as a backup of its own.

## Quick start and controllers on Linux

- **Wayland** does not let programs listen for keyboard shortcuts themselves. Create a shortcut in the settings of your desktop that runs `dumboojoo-launcher --quick`. With the AppImage, use its path instead of the name.
- **GNOME** only shows tray icons with an extension such as AppIndicator. Without it, the launcher does not offer to keep running in the tray.
- **Controllers** need permission to be read. If yours is not found, install the `udev` rules for game controllers from your distribution, for example the package `steam-devices`.

## Starting without mods

If a mod causes trouble, start with `--safe-mode` or pause all mods in the settings. If a start with mods does not finish, the launcher does that on its own the next time.

## Build it yourself

You need [Node.js](https://nodejs.org) 22.13 or newer, [Rust](https://rustup.rs) and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your system. On Linux you also need `libudev-dev`.

```sh
git clone https://github.com/Dumboojoo/Dumboojoo-Launcher.git
cd Dumboojoo-Launcher
npm install
npm run tauri dev      # start it for development
npm run tauri build    # build an installer
```

## Warnings when you open a download

The downloads are not signed with a paid certificate, so your system may warn you.

- **macOS:** move the app to Applications and open it once. If macOS blocks it, go to System Settings → Privacy & Security and choose "Open Anyway".
- **Windows:** in the SmartScreen window choose "More info", then "Run anyway".

Only do this for files from this repository.

## Your data

Your library stays on your device. The launcher never changes or deletes game files.

It goes online for two things only:

- **Updates:** after a start and then once a day it asks GitHub for the newest version. No information about you or your games is sent. You can switch this off.
- **SteamGridDB**, only if you switch it on. Then the names or Steam numbers of your games are sent there to find pictures. Your API key is kept in the key store of your system.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[MIT](LICENSE). The app contains parts made by others, for example the font Instrument Sans. Their licenses are in [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt) and in the settings of the app.
