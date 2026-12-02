# Allet wat man brocht

> nicolaj▍ Launcher

Ein Game-Launcher für alle Spiele an einem Ort: **Steam, Epic Games und Riot Games** (VALORANT, League of Legends, Legends of Runeterra) plus eigene `.exe`-Spiele. Geschrieben in **Rust** (egui). Rahmenloses Fenster, Seitenleiste mit Bibliothek und Plattformen, großes Hero-Artwork und ein Cover-Raster. Branding: nicolaj (dunkel, Akzent `#6574ff`).

## Features
- Findet installierte Spiele automatisch: **Steam, Epic Games, Riot Games, GOG, Ubisoft Connect, EA app, Battle.net, Xbox/Game Pass** plus eigene `.exe`-Spiele (Scan läuft im Hintergrund)
- **Spielzeit:** misst, welche Spiele laufen (auch wenn sie nicht über den Launcher gestartet wurden), übernimmt die Steam-Spielzeit und zeigt „Läuft gerade“
- **Statistik-Seite:** Gesamtspielzeit, letzte 7 Tage als Diagramm, meistgespielte Spiele, Spielzeit pro Plattform
- **Backup-Bilder:** fehlt ein Cover oder Hintergrund, sucht der Launcher automatisch:
  lokaler Steam-Cache → Steam-CDN → Steam-Store-API → (für Nicht-Steam-Spiele) Steam-Store-Suche → **Google-Bildersuche** → Bing → Farbverlauf.
  Alles wird unter `%LocalAppData%\NicolajLauncher\cache` gespeichert
- **Farbe aus dem Cover:** SPIELEN-Knopf und Auswahl übernehmen die Hauptfarbe des Spielbilds
- **Neuigkeiten:** aktuelle Patchnotes/News für Steam-Spiele direkt im Hero
- **Sammlungen:** eigene Listen wie „Mit Freunden“ oder „Durchgespielt“
- **Rechtsklick:** Zu Sammlung, anderes Cover/Hintergrund suchen, eigenes Bild, Spielordner öffnen, Desktop-Verknüpfung, im Store öffnen, umbenennen
- **Tray & Hotkey:** Schließen versteckt den Launcher im Tray (Rechtsklick: zuletzt gespielte Spiele direkt starten), `Strg+Alt+G` holt ihn nach vorne, optional Autostart mit Windows
- **Auto-Update:** prüft GitHub-Releases und tauscht die exe selbst aus (dafür muss das Repo bzw. ein Release-Repo öffentlich sein, siehe `src/update.rs`)
- Ansichten: Alle, Favoriten, Zuletzt gespielt, pro Plattform, pro Sammlung; Sortierung A–Z / zuletzt / Spielzeit
- Tastatur: `Strg+F` Suche, Pfeiltasten wählen, `Enter` startet, `F5` scannt neu, `Esc` leert die Suche
- Einstellungen unter `%AppData%\NicolajLauncher\settings.json`

## Bauen
```
cargo build --release
```
Voraussetzung: Rust (MSVC-Toolchain) unter Windows. Ergebnis: `target\release\nicolaj-launcher.exe`

Jeder Push baut die exe automatisch über GitHub Actions (Tab **Actions** → Lauf → Artefakt *Allet-wat-man-brocht*). Ein Tag `v*` erstellt zusätzlich ein Release.

Testmodus ohne installierte Spiele: `NICOLAJ_DEMO=1` setzen.

## Download
Fertige `Allet wat man brocht.exe` unter [Releases](../../releases/latest).
