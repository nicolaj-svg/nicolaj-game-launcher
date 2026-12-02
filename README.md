# Allet wat man brocht

> nicolaj▍ Launcher

Ein Game-Launcher für alle Spiele an einem Ort: **Steam, Epic Games und Riot Games** (VALORANT, League of Legends, Legends of Runeterra) plus eigene `.exe`-Spiele. Geschrieben in **Rust** (egui). Rahmenloses Fenster, Seitenleiste mit Bibliothek und Plattformen, großes Hero-Artwork und ein Cover-Raster. Branding: nicolaj (dunkel, Akzent `#6574ff`).

## Features
- Findet installierte Spiele automatisch (Steam-Bibliotheken, Epic-Manifeste, Riot Client), ohne Duplikate
- **Backup-Bilder:** Fehlt einem Spiel ein Cover oder Hintergrund, sucht der Launcher automatisch:
  1. lokaler Steam-Cache → Steam-CDN → Steam-Store-API
  2. für Epic, Riot und eigene Spiele: passendes Spiel im Steam-Store
  3. **Google-Bildersuche** (Hochformat für Cover, Querformat für Hintergründe, SafeSearch an)
  4. Bing, falls Google blockt
  5. Farbverlauf mit Anfangsbuchstaben
- Alle Bilder werden unter `%LocalAppData%\NicolajLauncher\cache` gespeichert und nur einmal geladen
- Rechtsklick auf ein Spiel: anderes Cover/Hintergrundbild suchen, eigenes Bild wählen, umbenennen (der Name ist auch der Suchbegriff)
- Ansichten: Alle Spiele, Favoriten, Zuletzt gespielt, pro Plattform; Sortierung A–Z oder nach letztem Start
- Merkt sich, wann und wie oft ein Spiel gestartet wurde
- Tastatur: `Strg+F` Suche, Pfeiltasten wählen, `Enter` startet, `F5` scannt neu, `Esc` leert die Suche
- Einstellungen: Backup-Bilder an/aus, nach dem Start minimieren, Bild-Cache leeren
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
