# Allet wat man brocht

> nicolaj▍ Launcher

Ein Game-Launcher für alle Spiele an einem Ort – **Steam, Epic Games und Riot Games** (VALORANT, League of Legends, Legends of Runeterra) plus eigene `.exe`-Spiele. Geschrieben in **Rust** (egui), Optik angelehnt an moderne Client-Launcher: rahmenloses Fenster, Spielleiste links, großes Hero-Artwork, eckiger **SPIELEN**-Button. Branding: nicolaj (dunkel, Akzent `#6574ff`).

## Features
- Findet installierte Spiele automatisch (Steam-Bibliotheken, Epic-Manifeste, Riot Client), ohne Duplikate
- Hero-Artwork aus dem lokalen Steam-Cache, sonst vom Steam-CDN, mit Fallback-Kette; Farbverlauf für Spiele ohne Artwork
- Ein Klick auf **SPIELEN** startet das Spiel über den jeweiligen Launcher
- Tabs (Alle / Favoriten / Steam / Epic / Riot / Eigene), Suche, Favoriten, „Zuletzt gespielt“
- Eigene Spiele per **+** hinzufügen
- Einstellungen unter `%AppData%\NicolajLauncher\settings.json`

## Bauen
```
cargo build --release
```
Voraussetzung: Rust (MSVC-Toolchain) unter Windows. Ergebnis: `target\release\nicolaj-launcher.exe`

## Download
Fertige `Allet wat man brocht.exe` unter [Releases](../../releases/latest).
