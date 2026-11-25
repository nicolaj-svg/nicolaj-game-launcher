# nicolaj▍ Launcher

Ein Game-Launcher für alle Spiele an einem Ort – **Steam, Epic Games und Riot Games** (VALORANT, League of Legends, Legends of Runeterra) plus eigene `.exe`-Spiele. Im nicolaj-Look: dunkel, Akzent `#6574ff`.

## Features
- Findet installierte Spiele automatisch (Steam-Bibliotheken, Epic-Manifeste, Riot Client)
- Ein Klick startet das Spiel über den jeweiligen Launcher
- Favoriten, Suche, Filter pro Launcher, „Zuletzt gespielt“
- Eigene Spiele per „Spiel hinzufügen“
- Einstellungen unter `%AppData%\NicolajLauncher\settings.json`

## Bauen
```
dotnet publish -c Release -r win-x64 --self-contained -p:PublishSingleFile=true
```
Voraussetzung: .NET 9 SDK, Windows.
