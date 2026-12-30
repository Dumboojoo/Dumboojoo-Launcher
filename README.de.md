<img src="src-tauri/icons/128x128.png" alt="" width="96" />

# Dumboojoo Launcher

Alle deine Spiele in einer Bibliothek, auf macOS, Windows und Linux. Ohne Konto und ohne Telemetrie.

[English version](README.md)

> **Frühe Entwicklung.** Es gibt noch keine Veröffentlichung. Die Liste zeigt, was schon funktioniert.

## Screenshots

![Bibliothek](docs/screenshots/library.png)
![Startseite](docs/screenshots/home.png)

Die Spiele auf den Bildern sind erfunden.

## Was funktioniert

- Installierte Spiele aus Steam importieren, mit Bildern und Spielzeit. Ganz ohne Steam-Key, alles wird aus lokalen Dateien gelesen
- Installierte Spiele von Epic Games importieren, aus dem alten und dem neuen Epic-Launcher
- Einzelne Spiele hinzufügen: `.exe` unter Windows, `.app` unter macOS, ausführbare Dateien und AppImages unter Linux
- Namensvorschlag aus dem Spielordner, den du ändern kannst
- Eigenes Cover und Hintergrundbild, Startparameter, Arbeitsordner (Windows und Linux), Start als Administrator (Windows)
- Bibliothek mit Suche, Favoriten, Sammlungen, Sortierung und Filter nach Quelle
- Startseite mit deinen zuletzt gespielten Spielen
- Klare Fehlermeldungen, die sagen, was passiert ist und was du tun kannst
- Deutsch und Englisch, jederzeit umschaltbar

## Geplant

Eigene Spielzeiterfassung, Achievements, Statistiken, Controller-Modus, Schnellstart, Mods, Sicherung und automatische Updates.

## Installation

Es gibt noch keinen Download. Die erste Version erscheint unter [Releases](https://github.com/Dumboojoo/Dumboojoo-Launcher/releases). Sie braucht mindestens macOS 13.3, Windows 10 oder eine aktuelle Linux-Distribution.

## Selbst bauen

Du brauchst [Node.js](https://nodejs.org) ab 22.13, [Rust](https://rustup.rs) und die [Voraussetzungen von Tauri](https://v2.tauri.app/start/prerequisites/) für dein System.

```sh
git clone https://github.com/Dumboojoo/Dumboojoo-Launcher.git
cd Dumboojoo-Launcher
npm install
npm run tauri dev      # zum Entwickeln starten
npm run tauri build    # Installer bauen
```

## Warnungen beim Öffnen eines Downloads

Die Downloads sind nicht mit einem kostenpflichtigen Zertifikat signiert. Dein System kann deshalb warnen.

- **macOS:** Verschiebe die App in den Ordner „Programme“ und öffne sie einmal. Blockiert macOS sie, wähle unter Systemeinstellungen → Datenschutz & Sicherheit „Dennoch öffnen“.
- **Windows:** Wähle im SmartScreen-Fenster „Weitere Informationen“ und dann „Trotzdem ausführen“.

Mach das nur bei Dateien aus diesem Repository.

## Deine Daten

Alles bleibt auf deinem Gerät. Der Launcher verändert oder löscht niemals Spieldateien.

## Mitmachen

Siehe [CONTRIBUTING.md](CONTRIBUTING.md) (auf Englisch).

## Lizenz

[MIT](LICENSE). Die mitgelieferte Schrift Instrument Sans steht unter der SIL Open Font License.
