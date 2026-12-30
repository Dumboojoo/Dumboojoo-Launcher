<img src="src-tauri/icons/128x128.png" alt="" width="96" />

# Dumboojoo Launcher

Alle deine Spiele in einer Bibliothek, auf macOS, Windows und Linux. Ohne Konto und ohne Telemetrie.

[English version](README.md)

**[Herunterladen](https://github.com/Dumboojoo/Dumboojoo-Launcher/releases/latest)** · [Welche Datei brauche ich?](#installation)

## Screenshots

![Bibliothek](docs/screenshots/library.png)
![Startseite](docs/screenshots/home.png)
![Statistik](docs/screenshots/statistics.png)
![Controller-Modus](docs/screenshots/controller.png)

Die Spiele auf den Bildern sind erfunden.

## Was funktioniert

- Installierte Spiele aus Steam importieren, mit Bildern und Spielzeit. Ganz ohne Steam-Key, alles wird aus lokalen Dateien gelesen
- Installierte Spiele von Epic Games importieren, aus dem alten und dem neuen Epic-Launcher
- Einzelne Spiele hinzufügen: `.exe` unter Windows, `.app` unter macOS, ausführbare Dateien und AppImages unter Linux
- Namensvorschlag aus dem Spielordner, den du ändern kannst
- Spielzeit: bei einzelnen Spielen und Epic-Spielen selbst gemessen, bei Steam-Spielen von Steam übernommen. Bei einzelnen Spielen kannst du frühere Stunden eintragen
- Steam-Achievements aus lokalen Dateien, mit Datum und Seltenheit
- Eigenes Cover, Hintergrundbild, Logo und Icon, per Dateiauswahl oder Hineinziehen. Bei jedem Feld steht, welche Größe am besten passt
- Auf Wunsch: fehlende Bilder und Vorschläge von [SteamGridDB](https://www.steamgriddb.com), mit deinem eigenen kostenlosen API-Key
- Die Oberfläche nimmt die Farben vom Cover des gewählten Spiels an, das lässt sich abschalten
- Startparameter, Arbeitsordner (Windows und Linux), Start als Administrator (Windows)
- Bibliothek mit Suche, Favoriten, Sammlungen, Sortierung und Filter nach Quelle
- Startseite mit deinen zuletzt gespielten Spielen
- Statistiken: Spielzeit pro Tag, Woche und Monat, meistgespielte Spiele, Quellen und dein Jahresrückblick
- Erfolge: einige für den ganzen Launcher und eigene pro Spiel, durch Spielen geschafft oder selbst abgehakt
- Lokales Profil mit Bild, Banner, Lieblingsspielen und einer Vitrine für deine Erfolge
- „Was soll ich spielen?“: Der Würfel sucht dir ein installiertes Spiel aus und startet nie etwas von selbst
- Speicherplatz-Übersicht: freier Platz pro Laufwerk, Größe jedes Spiels und große Spiele, die du lange nicht gespielt hast
- Controller-Modus: eine Ansicht im Vollbild für Xbox-, PlayStation- und andere Controller. Während ein Spiel läuft, reagiert sie nicht auf den Controller
- Schnellstart: Ein Tastenkürzel öffnet aus jedem Programm ein kleines Suchfeld. Spiel tippen, Enter, läuft
- Läuft auf Wunsch im Infobereich oder in der Menüleiste weiter
- Mods: Themes, weitere Sprachen und Skripte mit eigenen Bereichen. Skripte laufen abgeschottet und zeigen dir vorher, was sie dürfen. [Anleitung zum Selberbauen](docs/MODDING.md) (auf Englisch)
- Sicherung: Spiele, Spielzeiten, Sammlungen, Erfolge, Profil und Bilder in einer Datei speichern und auf einem anderen Computer einlesen
- Updates: sucht bei GitHub nach einer neuen Version, zeigt, was neu ist, und installiert sie nur, wenn du zustimmst. Nie, während ein Spiel läuft
- Klare Fehlermeldungen, die sagen, was passiert ist und was du tun kannst
- Deutsch und Englisch, jederzeit umschaltbar

## Installation

Downloads erscheinen unter [Releases](https://github.com/Dumboojoo/Dumboojoo-Launcher/releases). Du brauchst mindestens macOS 13.3, Windows 10 oder eine aktuelle Linux-Distribution.

| System                             | Datei                       |
| ---------------------------------- | --------------------------- |
| Windows                            | `…_windows-x64-setup.exe`   |
| Mac mit Apple-Chip (M1 oder neuer) | `…_macos-apple-silicon.dmg` |
| Mac mit Intel-Chip                 | `…_macos-intel.dmg`         |
| Linux, jede Distribution           | `…_linux-x64.AppImage`      |
| Debian, Ubuntu                     | `…_linux-x64.deb`           |

Unter macOS öffnest du die Datei und ziehst die App in den Ordner „Programme“. Unter Linux erlaubst du beim AppImage in den Eigenschaften das Ausführen als Programm.

Beim ersten Mal kann dein System warnen, siehe [unten](#warnungen-beim-öffnen-eines-downloads).

## Updates

Beim Start und danach einmal am Tag sucht der Launcher nach einer neuen Version und zeigt, was neu ist. „Jetzt aktualisieren“ installiert sie, deine Bibliothek bleibt dabei, wie sie ist. In den Einstellungen kannst du die Suche abschalten oder selbst starten.

Manche Installationen können sich nicht selbst ersetzen, zum Beispiel das `.deb`-Paket. Dann öffnet der Launcher stattdessen die Download-Seite.

Updates sind signiert. Eine unterwegs veränderte Datei wird nicht installiert.

## Sicherung

Unter Einstellungen → Sicherung speicherst du deine Bibliothek in einer Datei. Die Spiele selbst, Einstellungen, Mods und dein API-Key sind nicht dabei. Beim Einlesen wird deine jetzige Bibliothek ersetzt und vorher als eigene Sicherung aufgehoben.

## Schnellstart und Controller unter Linux

- **Wayland** lässt Programme nicht selbst auf Tastenkürzel hören. Leg in den Einstellungen deines Desktops ein Kürzel an, das `dumboojoo-launcher --quick` ausführt. Beim AppImage nimmst du statt des Namens den Pfad der Datei.
- **GNOME** zeigt Symbole im Infobereich nur mit einer Erweiterung wie AppIndicator. Ohne sie bietet der Launcher das Weiterlaufen nicht an.
- **Controller** müssen gelesen werden dürfen. Wird deiner nicht gefunden, installiere die `udev`-Regeln für Controller aus deiner Distribution, zum Beispiel das Paket `steam-devices`.

## Start ohne Mods

Macht ein Mod Ärger, starte mit `--safe-mode`, oder pausiere alle Mods in den Einstellungen. Wird ein Start mit Mods nicht fertig, macht der Launcher das beim nächsten Mal von selbst.

## Selbst bauen

Du brauchst [Node.js](https://nodejs.org) ab 22.13, [Rust](https://rustup.rs) und die [Voraussetzungen von Tauri](https://v2.tauri.app/start/prerequisites/) für dein System. Unter Linux brauchst du außerdem `libudev-dev`.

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

Deine Bibliothek bleibt auf deinem Gerät. Der Launcher verändert oder löscht niemals Spieldateien.

Ins Internet geht er nur für zwei Dinge:

- **Updates:** Nach dem Start und danach einmal am Tag fragt er GitHub nach der neuesten Version. Dabei wird nichts über dich oder deine Spiele verschickt. Das kannst du abschalten.
- **SteamGridDB**, nur wenn du es einschaltest. Dann werden die Namen oder Steam-Nummern deiner Spiele dorthin geschickt, um Bilder zu finden. Dein API-Key liegt im Schlüsselspeicher deines Systems.

## Mitmachen

Siehe [CONTRIBUTING.md](CONTRIBUTING.md) (auf Englisch).

## Lizenz

[MIT](LICENSE). Die App enthält Teile von anderen, zum Beispiel die Schrift Instrument Sans. Deren Lizenzen stehen in [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt) und in den Einstellungen der App.
