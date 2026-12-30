<img src="src-tauri/icons/128x128.png" alt="" width="96" />

# Dumboojoo Launcher

All your games in one library, on macOS, Windows and Linux. No account, no telemetry.

[Deutsche Version](README.de.md)

> **Early development.** There is no release yet. The list below shows what already works.

## Screenshots

![Library](docs/screenshots/library.png)
![Home page](docs/screenshots/home.png)

The games in the pictures are made up.

## What works

- Import installed games from Steam, with pictures and playtime. No Steam key needed, everything is read from local files
- Import installed games from Epic Games, from both the old and the new Epic launcher
- Add single games: `.exe` on Windows, `.app` on macOS, executables and AppImages on Linux
- Name suggestion from the game's folder, which you can change
- Your own cover and background, launch options, working folder (Windows and Linux), start as administrator (Windows)
- Library with search, favorites, collections, sorting and a filter by source
- Home page with your recently played games
- Clear error messages that say what happened and what you can do
- English and German, switchable at any time

## Planned

Playtime tracking, achievements, statistics, controller mode, quick start, mods, backup and automatic updates.

## Installation

There is no download yet. The first release will appear under [Releases](https://github.com/Dumboojoo/Dumboojoo-Launcher/releases). It will need macOS 13.3, Windows 10 or a current Linux distribution, or newer.

## Build it yourself

You need [Node.js](https://nodejs.org) 22.13 or newer, [Rust](https://rustup.rs) and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your system.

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

Everything stays on your device. The launcher never changes or deletes game files.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[MIT](LICENSE). The bundled font Instrument Sans is licensed under the SIL Open Font License.
