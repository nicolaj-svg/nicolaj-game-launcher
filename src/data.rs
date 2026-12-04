use crate::imgs::Src;
use crate::web;
use crate::web::Kind;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Store {
    Steam,
    Epic,
    Riot,
    Gog,
    Ubisoft,
    Ea,
    Battlenet,
    Xbox,
    Custom,
}

impl Store {
    pub const ALL: [Store; 9] =
        [Store::Steam, Store::Epic, Store::Riot, Store::Gog, Store::Ubisoft, Store::Ea, Store::Battlenet, Store::Xbox, Store::Custom];

    pub fn label(self) -> &'static str {
        match self {
            Store::Steam => "Steam",
            Store::Epic => "Epic Games",
            Store::Riot => "Riot Games",
            Store::Gog => "GOG",
            Store::Ubisoft => "Ubisoft Connect",
            Store::Ea => "EA app",
            Store::Battlenet => "Battle.net",
            Store::Xbox => "Xbox / Game Pass",
            Store::Custom => "Eigene Spiele",
        }
    }
    pub fn short(self) -> &'static str {
        match self {
            Store::Steam => "STEAM",
            Store::Epic => "EPIC GAMES",
            Store::Riot => "RIOT GAMES",
            Store::Gog => "GOG",
            Store::Ubisoft => "UBISOFT CONNECT",
            Store::Ea => "EA APP",
            Store::Battlenet => "BATTLE.NET",
            Store::Xbox => "XBOX",
            Store::Custom => "EIGENES SPIEL",
        }
    }
    /// Markenfarbe (Punkt in der Seitenleiste)
    pub fn dot(self) -> [u8; 3] {
        match self {
            Store::Steam => [102, 192, 244],
            Store::Epic => [222, 224, 230],
            Store::Riot => [235, 59, 72],
            Store::Gog => [167, 93, 230],
            Store::Ubisoft => [90, 140, 255],
            Store::Ea => [255, 128, 64],
            Store::Battlenet => [0, 174, 255],
            Store::Xbox => [80, 200, 90],
            Store::Custom => [101, 116, 255],
        }
    }
    /// Farbverlauf (oben, unten) für Spiele ganz ohne Bild
    pub fn colors(self) -> ([u8; 3], [u8; 3]) {
        match self {
            Store::Steam => ([23, 34, 48], [42, 78, 108]),
            Store::Epic => ([26, 28, 33], [60, 64, 74]),
            Store::Riot => ([38, 16, 20], [122, 36, 44]),
            Store::Gog => ([30, 18, 44], [96, 52, 140]),
            Store::Ubisoft => ([16, 24, 50], [44, 70, 150]),
            Store::Ea => ([44, 22, 14], [140, 70, 36]),
            Store::Battlenet => ([10, 26, 44], [20, 96, 150]),
            Store::Xbox => ([14, 34, 18], [40, 110, 50]),
            Store::Custom => ([26, 30, 60], [66, 78, 196]),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Game {
    pub id: String,
    pub name: String,
    pub store: Store,
    /// URI (steam://, uplay:// …), "shell:AppsFolder\…" oder Pfad zu einer .exe
    pub target: String,
    pub args: Vec<String>,
    pub steam_id: Option<String>,
    /// Für Spielzeit-Messung und „Ordner öffnen“
    pub install_dir: Option<String>,
    /// Bekannte Prozessnamen (klein geschrieben), falls kein Ordner bekannt
    pub proc_names: Vec<String>,
    /// Quellen vor der Websuche (lokal, Steam)
    pub tile: Vec<Src>,
    pub hero: Vec<Src>,
    /// Quellen nach der Websuche (letzte Notlösung)
    pub tile_last: Vec<Src>,
    pub hero_last: Vec<Src>,
}

impl Game {
    fn new(id: String, name: String, store: Store, target: String) -> Self {
        Self {
            id,
            name,
            store,
            target,
            args: vec![],
            steam_id: None,
            install_dir: None,
            proc_names: vec![],
            tile: vec![],
            hero: vec![],
            tile_last: vec![],
            hero_last: vec![],
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "PascalCase")]
pub struct CustomGame {
    pub name: String,
    pub exe: String,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "PascalCase")]
pub struct Collection {
    pub name: String,
    pub games: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sort {
    #[default]
    Name,
    Recent,
    Playtime,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "PascalCase", default)]
pub struct Settings {
    pub favorites: Vec<String>,
    pub last_played: HashMap<String, String>,
    pub custom: Vec<CustomGame>,
    pub launch_count: HashMap<String, u32>,
    /// Fehlende Bilder bei Google (Ersatz: Bing) suchen
    pub web_images: bool,
    pub minimize_on_launch: bool,
    pub sort: Sort,
    /// Eigene Bilddateien pro Spiel
    pub cover_file: HashMap<String, String>,
    pub hero_file: HashMap<String, String>,
    /// „Anderes Bild“: n-tes Ergebnis der Bildersuche
    pub cover_pick: HashMap<String, u32>,
    pub hero_pick: HashMap<String, u32>,
    /// Eigene Anzeigenamen
    pub renamed: HashMap<String, String>,
    /// Gemessene Spielzeit in Sekunden
    pub playtime: HashMap<String, u64>,
    /// Spielzeit pro Tag ("2026-12-02" → Spiel → Sekunden)
    pub daily: BTreeMap<String, HashMap<String, u64>>,
    pub collections: Vec<Collection>,
    pub autostart: bool,
    pub close_to_tray: bool,
    pub cover_colors: bool,
    pub auto_update: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            favorites: vec![],
            last_played: HashMap::new(),
            custom: vec![],
            launch_count: HashMap::new(),
            web_images: true,
            minimize_on_launch: false,
            sort: Sort::Name,
            cover_file: HashMap::new(),
            hero_file: HashMap::new(),
            cover_pick: HashMap::new(),
            hero_pick: HashMap::new(),
            renamed: HashMap::new(),
            playtime: HashMap::new(),
            daily: BTreeMap::new(),
            collections: vec![],
            autostart: false,
            close_to_tray: true,
            cover_colors: true,
            auto_update: true,
        }
    }
}

impl Settings {
    pub fn dir() -> PathBuf {
        #[cfg(target_os = "macos")]
        if let Some(h) = std::env::var_os("HOME") {
            return PathBuf::from(h).join("Library/Application Support/NicolajLauncher");
        }
        let base = std::env::var("APPDATA")
            .or_else(|_| std::env::var("XDG_CONFIG_HOME"))
            .or_else(|_| std::env::var("HOME").map(|h| format!("{h}/.config")))
            .unwrap_or_else(|_| ".".into());
        Path::new(&base).join("NicolajLauncher")
    }
    fn path() -> PathBuf {
        Self::dir().join("settings.json")
    }
    pub fn load() -> Self {
        std::fs::read_to_string(Self::path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }
    pub fn save(&self) {
        let p = Self::path();
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        if let Ok(t) = serde_json::to_string_pretty(self) {
            let tmp = p.with_extension("json.tmp");
            if std::fs::write(&tmp, t).is_ok() {
                let _ = std::fs::rename(tmp, p);
            }
        }
    }
    pub fn file_map(&mut self, kind: Kind) -> &mut HashMap<String, String> {
        match kind {
            Kind::Tile => &mut self.cover_file,
            Kind::Hero => &mut self.hero_file,
        }
    }
    pub fn pick_map(&mut self, kind: Kind) -> &mut HashMap<String, u32> {
        match kind {
            Kind::Tile => &mut self.cover_pick,
            Kind::Hero => &mut self.hero_pick,
        }
    }
    /// Spielzeit eintragen (gesamt + heutiger Tag); nur die letzten 120 Tage behalten
    pub fn add_playtime(&mut self, id: &str, secs: u64, day: &str) {
        *self.playtime.entry(id.to_string()).or_default() += secs;
        *self.daily.entry(day.to_string()).or_default().entry(id.to_string()).or_default() += secs;
        while self.daily.len() > 120 {
            let first = self.daily.keys().next().cloned().unwrap();
            self.daily.remove(&first);
        }
    }
}

/// Ergebnis eines Scans: Spiele + importierte Steam-Daten (Minuten, zuletzt gespielt als Unix-Zeit)
#[derive(Default)]
pub struct Scan {
    pub games: Vec<Game>,
    pub steam_minutes: HashMap<String, u64>,
    pub steam_last: HashMap<String, i64>,
}

pub fn scan_all(s: &Settings) -> Scan {
    let mut scan = Scan::default();
    if std::env::var("NICOLAJ_DEMO").is_ok() {
        scan.games.extend(demo());
    } else {
        steam(&mut scan);
        let parts: [fn() -> Vec<Game>; 7] = [epic, riot, gog, ubisoft, ea, battlenet, xbox];
        for f in parts {
            scan.games.extend(f());
        }
    }
    for c in &s.custom {
        let mut g = Game::new(format!("custom:{}", c.exe), c.name.clone(), Store::Custom, c.exe.clone());
        g.install_dir = Path::new(&c.exe).parent().map(|p| p.to_string_lossy().to_string());
        scan.games.push(g);
    }
    let mut seen = HashSet::new();
    scan.games.retain(|g| seen.insert(g.id.clone()));
    for g in &mut scan.games {
        if let Some(n) = s.renamed.get(&g.id) {
            g.name = n.clone();
        }
    }
    scan.games.sort_by_key(|g| g.name.to_lowercase());
    scan
}

/// Testdaten (NICOLAJ_DEMO=1): Bilder aus NICOLAJ_DEMO_ART/<id>_tile.jpg bzw. _hero.jpg
fn demo() -> Vec<Game> {
    let art = std::env::var("NICOLAJ_DEMO_ART").unwrap_or_default();
    let list = [
        ("cs2", "Counter-Strike 2", Store::Steam),
        ("rl", "Rocket League", Store::Epic),
        ("val", "VALORANT", Store::Riot),
        ("lol", "League of Legends", Store::Riot),
        ("bg3", "Baldur's Gate 3", Store::Steam),
        ("fn", "Fortnite", Store::Epic),
        ("tarkov", "Escape from Tarkov", Store::Custom),
        ("eldenring", "ELDEN RING", Store::Steam),
        ("hades", "Hades II", Store::Epic),
        ("lor", "Legends of Runeterra", Store::Riot),
        ("cyber", "Cyberpunk 2077", Store::Gog),
        ("ow", "Overwatch 2", Store::Battlenet),
        ("fh5", "Forza Horizon 5", Store::Xbox),
        ("ac", "Assassin's Creed Mirage", Store::Ubisoft),
        ("minecraft", "Minecraft Launcher", Store::Custom),
    ];
    list.iter()
        .map(|(id, name, store)| {
            let f = |k: &str| {
                let p = format!("{art}/{id}_{k}.jpg");
                if Path::new(&p).exists() { vec![Src::File(p)] } else { vec![] }
            };
            let mut g = Game::new(format!("demo:{id}"), name.to_string(), *store, String::new());
            g.tile = f("tile");
            g.hero = f("hero");
            if *store == Store::Steam {
                g.steam_id = Some("730".into());
            }
            g
        })
        .collect()
}

// ---------------------------------------------------------------- Steam

/// Liest "Playtime" (Minuten) und "LastPlayed" pro App aus Steams localconfig.vdf.
pub fn vdf_app_stats(text: &str) -> (HashMap<String, u64>, HashMap<String, i64>) {
    let mut minutes = HashMap::new();
    let mut last = HashMap::new();
    let mut stack: Vec<String> = Vec::new();
    let mut pending: Option<String> = None;
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'"' => {
                let start = i + 1;
                let mut j = start;
                while j < b.len() && b[j] != b'"' {
                    if b[j] == b'\\' {
                        j += 1;
                    }
                    j += 1;
                }
                let tok = String::from_utf8_lossy(&b[start..j.min(b.len())]).to_string();
                i = j + 1;
                match pending.take() {
                    None => pending = Some(tok),
                    Some(key) => {
                        let n = stack.len();
                        if n >= 2 && stack[n - 2].eq_ignore_ascii_case("apps") {
                            let app = &stack[n - 1];
                            if key.eq_ignore_ascii_case("Playtime") {
                                if let Ok(v) = tok.parse() {
                                    minutes.insert(app.clone(), v);
                                }
                            } else if key.eq_ignore_ascii_case("LastPlayed") {
                                if let Ok(v) = tok.parse() {
                                    last.insert(app.clone(), v);
                                }
                            }
                        }
                    }
                }
                continue;
            }
            b'{' => stack.push(pending.take().unwrap_or_default()),
            b'}' => {
                stack.pop();
                pending = None;
            }
            _ => {}
        }
        i += 1;
    }
    (minutes, last)
}

fn find_local(cache: &Path, id: &str, file: &str) -> Option<String> {
    // neues Layout: librarycache/<id>/<hash>/<file>, altes: librarycache/<id>_<file>
    let old = cache.join(format!("{id}_{file}"));
    if old.exists() {
        return Some(old.to_string_lossy().into());
    }
    let mut stack = vec![cache.join(id)];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.file_name().map(|n| n == file).unwrap_or(false) {
                return Some(p.to_string_lossy().into());
            }
        }
    }
    None
}

#[cfg(windows)]
fn steam_root() -> Option<PathBuf> {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Valve\\Steam").ok()?;
    let root: String = key.get_value("SteamPath").ok()?;
    Some(PathBuf::from(root.replace('/', "\\")))
}

#[cfg(target_os = "macos")]
fn steam_root() -> Option<PathBuf> {
    let p = PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support/Steam");
    p.is_dir().then_some(p)
}

#[cfg(not(any(windows, target_os = "macos")))]
fn steam_root() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    [home.join(".local/share/Steam"), home.join(".steam/steam")].into_iter().find(|p| p.is_dir())
}

fn steam(scan: &mut Scan) {
    use regex::Regex;
    let Some(root) = steam_root() else { return };

    // Spielzeit aus dem zuletzt benutzten Steam-Konto
    let mut newest: Option<(std::time::SystemTime, PathBuf)> = None;
    if let Ok(rd) = std::fs::read_dir(root.join("userdata")) {
        for e in rd.flatten() {
            let p = e.path().join("config").join("localconfig.vdf");
            if let Ok(m) = std::fs::metadata(&p).and_then(|m| m.modified()) {
                if newest.as_ref().map(|(t, _)| m > *t).unwrap_or(true) {
                    newest = Some((m, p));
                }
            }
        }
    }
    if let Some((_, p)) = newest {
        if let Ok(t) = std::fs::read_to_string(p) {
            let (m, l) = vdf_app_stats(&t);
            scan.steam_minutes = m.into_iter().map(|(k, v)| (format!("steam:{k}"), v)).collect();
            scan.steam_last = l.into_iter().map(|(k, v)| (format!("steam:{k}"), v)).collect();
        }
    }

    let mut libs = vec![root.join("steamapps")];
    if let Ok(t) = std::fs::read_to_string(root.join("steamapps").join("libraryfolders.vdf")) {
        let re = Regex::new(r#""path"\s+"([^"]+)""#).unwrap();
        for c in re.captures_iter(&t) {
            let p = if cfg!(windows) { c[1].replace("\\\\", "\\") } else { c[1].to_string() };
            libs.push(PathBuf::from(p).join("steamapps"));
        }
    }
    let mut seen_libs = HashSet::new();
    let id_re = Regex::new(r#""appid"\s+"(\d+)""#).unwrap();
    let name_re = Regex::new(r#""name"\s+"([^"]+)""#).unwrap();
    let dir_re = Regex::new(r#""installdir"\s+"([^"]+)""#).unwrap();
    let cache = root.join("appcache").join("librarycache");
    for lib in libs {
        let norm = lib.to_string_lossy().to_lowercase().trim_end_matches(['\\', '/']).to_string();
        if !seen_libs.insert(norm) {
            continue;
        }
        let Ok(rd) = std::fs::read_dir(&lib) else { continue };
        for e in rd.flatten() {
            let fname = e.file_name().to_string_lossy().to_string();
            if !(fname.starts_with("appmanifest_") && fname.ends_with(".acf")) {
                continue;
            }
            let Ok(t) = std::fs::read_to_string(e.path()) else { continue };
            let (Some(id), Some(name)) = (id_re.captures(&t), name_re.captures(&t)) else { continue };
            let (id, name) = (id[1].to_string(), name[1].to_string());
            if id == "228980"
                || name.starts_with("Steamworks")
                || name.starts_with("Proton")
                || name.starts_with("Steam Linux")
                || name.contains("Redistributable")
            {
                continue;
            }
            let mut g = Game::new(format!("steam:{id}"), name, Store::Steam, format!("steam://rungameid/{id}"));
            g.install_dir = dir_re.captures(&t).map(|c| lib.join("common").join(&c[1]).to_string_lossy().to_string());
            g.tile.extend(find_local(&cache, &id, "library_600x900_2x.jpg").map(Src::File));
            g.tile.extend(find_local(&cache, &id, "library_600x900.jpg").map(Src::File));
            g.hero.extend(find_local(&cache, &id, "library_hero.jpg").map(Src::File));
            g.tile.extend(web::steam_cdn(&id, Kind::Tile).into_iter().map(Src::Url));
            g.hero.extend(web::steam_cdn(&id, Kind::Hero).into_iter().map(Src::Url));
            g.tile.push(Src::SteamApp { id: id.clone(), kind: Kind::Tile });
            g.hero.push(Src::SteamApp { id: id.clone(), kind: Kind::Hero });
            let header = format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{id}/header.jpg");
            g.hero_last.extend(find_local(&cache, &id, "header.jpg").map(Src::File));
            g.hero_last.push(Src::Url(format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{id}/page_bg_generated_v6b.jpg")));
            g.hero_last.push(Src::Url(header.clone()));
            g.tile_last.push(Src::Url(header));
            g.steam_id = Some(id);
            scan.games.push(g);
        }
    }
}

// ---------------------------------------------------------------- Epic / Riot

#[cfg(windows)]
fn epic_manifests() -> Option<PathBuf> {
    let pd = std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".into());
    Some(Path::new(&pd).join("Epic").join("EpicGamesLauncher").join("Data").join("Manifests"))
}

#[cfg(target_os = "macos")]
fn epic_manifests() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support/Epic/EpicGamesLauncher/Data/Manifests"))
}

#[cfg(not(any(windows, target_os = "macos")))]
fn epic_manifests() -> Option<PathBuf> {
    None
}

fn epic() -> Vec<Game> {
    let mut out = Vec::new();
    let Some(dir) = epic_manifests() else { return out };
    let Ok(rd) = std::fs::read_dir(dir) else { return out };
    for e in rd.flatten() {
        if e.path().extension().map(|x| x != "item").unwrap_or(true) {
            continue;
        }
        let Ok(t) = std::fs::read_to_string(e.path()) else { continue };
        let Ok(j) = serde_json::from_str::<serde_json::Value>(&t) else { continue };
        let g = |k: &str| j.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let (name, app) = (g("DisplayName"), g("AppName"));
        if name.is_empty() || app.is_empty() {
            continue;
        }
        if !g("MainGameAppName").is_empty() && g("MainGameAppName") != app {
            continue;
        }
        let uri = format!("com.epicgames.launcher://apps/{}%3A{}%3A{}?action=launch&silent=true", g("CatalogNamespace"), g("CatalogItemId"), app);
        let mut game = Game::new(format!("epic:{app}"), name, Store::Epic, uri);
        let loc = g("InstallLocation");
        if !loc.is_empty() {
            game.install_dir = Some(loc);
        }
        out.push(game);
    }
    out
}

#[cfg(windows)]
fn riot() -> Vec<Game> {
    let mut out = Vec::new();
    let pd = std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".into());
    let base = Path::new(&pd).join("Riot Games");
    let Ok(t) = std::fs::read_to_string(base.join("RiotClientInstalls.json")) else { return out };
    let Ok(j) = serde_json::from_str::<serde_json::Value>(&t) else { return out };
    let Some(client) = j.get("rc_default").and_then(|v| v.as_str()) else { return out };
    if !Path::new(client).exists() {
        return out;
    }
    for (id, name, procs) in [
        ("valorant", "VALORANT", &["valorant-win64-shipping.exe"][..]),
        ("league_of_legends", "League of Legends", &["league of legends.exe"][..]),
        ("bacon", "Legends of Runeterra", &["lor.exe"][..]),
    ] {
        if base.join("Metadata").join(format!("{id}.live")).exists() {
            let mut g = Game::new(format!("riot:{id}"), name.into(), Store::Riot, client.into());
            g.args = vec![format!("--launch-product={id}"), "--launch-patchline=live".into()];
            g.proc_names = procs.iter().map(|s| s.to_string()).collect();
            out.push(g);
        }
    }
    out
}

// ---------------------------------------------------------------- weitere Launcher (Registry)

#[cfg(windows)]
struct Uninst {
    key: String,
    name: String,
    publisher: String,
    location: String,
}

#[cfg(windows)]
fn uninstall_entries() -> Vec<Uninst> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    let mut out = Vec::new();
    let roots = [
        (HKEY_LOCAL_MACHINE, "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
        (HKEY_LOCAL_MACHINE, "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
        (HKEY_CURRENT_USER, "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
    ];
    for (hive, path) in roots {
        let Ok(k) = RegKey::predef(hive).open_subkey(path) else { continue };
        for sub in k.enum_keys().flatten() {
            let Ok(e) = k.open_subkey(&sub) else { continue };
            let v = |n: &str| e.get_value::<String, _>(n).unwrap_or_default();
            out.push(Uninst { key: sub.clone(), name: v("DisplayName"), publisher: v("Publisher"), location: v("InstallLocation") });
        }
    }
    out
}

#[cfg(windows)]
fn gog() -> Vec<Game> {
    use winreg::{RegKey, enums::HKEY_LOCAL_MACHINE};
    let mut out = Vec::new();
    for path in ["SOFTWARE\\WOW6432Node\\GOG.com\\Games", "SOFTWARE\\GOG.com\\Games"] {
        let Ok(k) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(path) else { continue };
        for sub in k.enum_keys().flatten() {
            let Ok(e) = k.open_subkey(&sub) else { continue };
            let v = |n: &str| e.get_value::<String, _>(n).unwrap_or_default();
            let (name, exe, dir) = (v("gameName"), v("exe"), v("path"));
            if name.is_empty() || exe.is_empty() || !Path::new(&exe).exists() || !v("dependsOn").is_empty() {
                continue;
            }
            let mut g = Game::new(format!("gog:{sub}"), name, Store::Gog, exe);
            let params = v("launchParam");
            if !params.is_empty() {
                g.args = params.split_whitespace().map(String::from).collect();
            }
            if !dir.is_empty() {
                g.install_dir = Some(dir);
            }
            out.push(g);
        }
    }
    out
}

#[cfg(windows)]
fn ubisoft() -> Vec<Game> {
    use winreg::{RegKey, enums::HKEY_LOCAL_MACHINE};
    let mut out = Vec::new();
    let Ok(k) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey("SOFTWARE\\WOW6432Node\\Ubisoft\\Launcher\\Installs") else {
        return out;
    };
    let unin = uninstall_entries();
    for id in k.enum_keys().flatten() {
        let Ok(e) = k.open_subkey(&id) else { continue };
        let dir: String = e.get_value("InstallDir").unwrap_or_default();
        if dir.is_empty() || !Path::new(&dir).exists() {
            continue;
        }
        let folder = Path::new(dir.trim_end_matches(['/', '\\'])).file_name().map(|f| f.to_string_lossy().to_string());
        let name = unin
            .iter()
            .find(|u| u.key == format!("Uplay Install {id}"))
            .map(|u| u.name.clone())
            .filter(|n| !n.is_empty())
            .or(folder)
            .unwrap_or_else(|| id.clone());
        let mut g = Game::new(format!("ubisoft:{id}"), name, Store::Ubisoft, format!("uplay://launch/{id}/0"));
        g.install_dir = Some(dir);
        out.push(g);
    }
    out
}

#[cfg(windows)]
fn ea() -> Vec<Game> {
    use regex::Regex;
    let re = Regex::new(r"<contentID>([^<]+)</contentID>").unwrap();
    let mut out = Vec::new();
    for u in uninstall_entries() {
        if !u.publisher.contains("Electronic Arts") || u.location.is_empty() || u.name.is_empty() {
            continue;
        }
        let xml = Path::new(&u.location).join("__Installer").join("installerdata.xml");
        let Ok(t) = std::fs::read_to_string(&xml) else { continue };
        let ids: Vec<String> = re.captures_iter(&t).map(|c| c[1].trim().to_string()).collect();
        if ids.is_empty() {
            continue;
        }
        let mut g = Game::new(
            format!("ea:{}", ids[0]),
            u.name.clone(),
            Store::Ea,
            format!("origin2://game/launch?offerIds={}&autoDownload=1", ids.join(",")),
        );
        g.install_dir = Some(u.location.clone());
        out.push(g);
    }
    out
}

#[cfg_attr(not(windows), allow(dead_code))]
/// Battle.net-Produktcodes für `--exec="launch CODE"`
pub fn battlenet_code(name: &str) -> Option<&'static str> {
    let n = name.to_lowercase();
    let table = [
        ("overwatch", "Pro"),
        ("world of warcraft", "WoW"),
        ("hearthstone", "WTCG"),
        ("diablo iv", "Fen"),
        ("diablo iii", "D3"),
        ("diablo ii", "OSI"),
        ("diablo immortal", "ANBS"),
        ("starcraft ii", "S2"),
        ("starcraft", "S1"),
        ("heroes of the storm", "Hero"),
        ("warcraft iii", "W3"),
        ("call of duty", "Auks"),
    ];
    table.iter().find(|(k, _)| n.starts_with(k)).map(|(_, c)| *c)
}

#[cfg(windows)]
fn battlenet() -> Vec<Game> {
    let mut out = Vec::new();
    let pf = std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| "C:\\Program Files (x86)".into());
    let client = Path::new(&pf).join("Battle.net").join("Battle.net.exe");
    if !client.exists() {
        return out;
    }
    for u in uninstall_entries() {
        if !u.publisher.contains("Blizzard") || u.name.is_empty() || u.name.starts_with("Battle.net") {
            continue;
        }
        let Some(code) = battlenet_code(&u.name) else { continue };
        let mut g = Game::new(format!("bnet:{code}"), u.name.clone(), Store::Battlenet, client.to_string_lossy().to_string());
        g.args = vec![format!("--exec=launch {code}")];
        if !u.location.is_empty() {
            g.install_dir = Some(u.location.clone());
        }
        out.push(g);
    }
    out
}

/// "Name_1.2.3.0_x64__8wekyb3d8bbwe" → "Name_8wekyb3d8bbwe"
#[cfg(any(windows, test))]
fn family_from_full(full: &str) -> Option<String> {
    let parts: Vec<&str> = full.split('_').collect();
    (parts.len() >= 5 && !parts[0].is_empty() && !parts[parts.len() - 1].is_empty()).then(|| format!("{}_{}", parts[0], parts[parts.len() - 1]))
}

/// Xbox/Game-Pass-Spiele: installierte App-Pakete stehen in der Registry, Spiele haben eine MicrosoftGame.config
#[cfg(windows)]
fn xbox() -> Vec<Game> {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};
    const PKGS: &str = "Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\CurrentVersion\\AppModel\\Repository\\Packages";
    let Ok(k) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(PKGS) else { return vec![] };
    let name_re = regex::Regex::new(r#"DefaultDisplayName="([^"]+)""#).unwrap();
    let app_re = regex::Regex::new(r#"<Application\s[^>]*?Id="([^"]+)""#).unwrap();
    let disp_re = regex::Regex::new(r"<DisplayName>([^<]+)</DisplayName>").unwrap();
    let mut seen = HashSet::new();
    let mut games = Vec::new();
    for full in k.enum_keys().flatten() {
        let Ok(e) = k.open_subkey(&full) else { continue };
        let dir = e.get_value::<String, _>("PackageRootFolder").unwrap_or_default();
        if dir.is_empty() {
            continue;
        }
        let Ok(cfg) = std::fs::read_to_string(Path::new(&dir).join("MicrosoftGame.config")) else { continue };
        let Some(fam) = family_from_full(&full) else { continue };
        if !seen.insert(fam.clone()) {
            continue;
        }
        let manifest = std::fs::read_to_string(Path::new(&dir).join("AppxManifest.xml")).unwrap_or_default();
        let Some(app) = app_re.captures(&manifest).map(|c| c[1].to_string()) else { continue };
        let mut name = name_re.captures(&cfg).map(|c| c[1].to_string()).unwrap_or_default();
        if name.is_empty() || name.starts_with("ms-resource") {
            name = disp_re.captures(&manifest).map(|c| c[1].trim().to_string()).unwrap_or_default();
        }
        if name.is_empty() || name.starts_with("ms-resource") {
            name = e.get_value::<String, _>("DisplayName").unwrap_or_default();
        }
        if name.is_empty() || name.starts_with("ms-resource") || name.starts_with('@') {
            continue;
        }
        let mut g = Game::new(format!("xbox:{fam}"), name, Store::Xbox, format!("shell:AppsFolder\\{fam}!{app}"));
        g.install_dir = Some(dir);
        games.push(g);
    }
    games
}

#[cfg(not(windows))]
fn riot() -> Vec<Game> {
    vec![]
}
#[cfg(not(windows))]
fn gog() -> Vec<Game> {
    vec![]
}
#[cfg(not(windows))]
fn ubisoft() -> Vec<Game> {
    vec![]
}
#[cfg(not(windows))]
fn ea() -> Vec<Game> {
    vec![]
}
#[cfg(not(windows))]
fn battlenet() -> Vec<Game> {
    vec![]
}
#[cfg(not(windows))]
fn xbox() -> Vec<Game> {
    vec![]
}

// ---------------------------------------------------------------- Aktionen

pub fn launch(g: &Game) -> Result<(), String> {
    use std::process::Command;
    if g.target.is_empty() {
        return Err("kein Startziel (Demo)".into());
    }
    let r = if g.target.contains("://") {
        open_uri(&g.target)
    } else if g.target.starts_with("shell:") {
        open_uri(&g.target)
    } else if cfg!(target_os = "macos") && g.target.trim_end_matches('/').ends_with(".app") {
        let mut c = Command::new("open");
        c.arg(&g.target);
        if !g.args.is_empty() {
            c.arg("--args").args(&g.args);
        }
        c.spawn().map(|_| ())
    } else {
        let mut c = Command::new(&g.target);
        c.args(&g.args);
        if g.store != Store::Riot && g.store != Store::Battlenet {
            if let Some(d) = Path::new(&g.target).parent() {
                c.current_dir(d);
            }
        }
        c.spawn().map(|_| ())
    };
    r.map_err(|e| e.to_string())
}

/// Link, shell:-Ziel oder Ordner mit dem Standardprogramm öffnen (ShellExecuteW, kein Hilfsprozess)
#[cfg(windows)]
pub fn open_uri(u: &str) -> std::io::Result<()> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let w = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (op, file) = (w("open"), w(u));
    let r = unsafe { ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
    if r as isize > 32 { Ok(()) } else { Err(std::io::Error::other(format!("ShellExecute-Fehler {}", r as isize))) }
}

#[cfg(not(windows))]
pub fn open_uri(u: &str) -> std::io::Result<()> {
    let cmd = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    std::process::Command::new(cmd).arg(u).spawn().map(|_| ())
}

pub fn open_folder(dir: &str) -> std::io::Result<()> {
    open_uri(dir)
}

/// Shop-/Infoseite des Spiels
pub fn store_page(g: &Game) -> Option<String> {
    let q = crate::web::urlencode(&crate::web::clean_name(&g.name));
    Some(match g.store {
        Store::Steam => format!("https://store.steampowered.com/app/{}", g.steam_id.clone()?),
        Store::Epic => format!("https://store.epicgames.com/de/browse?q={q}&sortBy=relevancy"),
        Store::Riot => match g.id.as_str() {
            "riot:valorant" => "https://playvalorant.com/de-de/".into(),
            "riot:league_of_legends" => "https://www.leagueoflegends.com/de-de/".into(),
            _ => "https://playruneterra.com/de-de/".into(),
        },
        Store::Gog => format!("https://www.gog.com/de/games?query={q}"),
        Store::Ubisoft => format!("https://store.ubisoft.com/de/search?q={q}"),
        Store::Ea => format!("https://www.ea.com/de-de/search?q={q}"),
        Store::Battlenet => "https://shop.battle.net/de-de".into(),
        Store::Xbox => format!("ms-windows-store://pdp/?PFN={}", g.id.strip_prefix("xbox:")?),
        Store::Custom => return None,
    })
}

#[cfg(windows)]
fn desktop_dir() -> Option<PathBuf> {
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{FOLDERID_Desktop, SHGetKnownFolderPath};
    let mut p: windows_sys::core::PWSTR = std::ptr::null_mut();
    let hr = unsafe { SHGetKnownFolderPath(&FOLDERID_Desktop, 0, std::ptr::null_mut(), &mut p) };
    if hr != 0 || p.is_null() {
        return std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join("Desktop"));
    }
    let len = (0..).take_while(|&i| unsafe { *p.add(i) } != 0).count();
    let s = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, len) });
    unsafe { CoTaskMemFree(p as _) };
    Some(PathBuf::from(s))
}

#[cfg(not(windows))]
fn desktop_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Desktop"))
}

fn safe_file_name(name: &str) -> String {
    name.chars().filter(|c| !"<>:\"/\\|?*".contains(*c) && !c.is_control()).collect::<String>().trim().trim_end_matches('.').to_string()
}

/// Inhalt einer .url-Verknüpfung (Links und shell:-Ziele)
fn url_shortcut(target: &str) -> String {
    format!("[InternetShortcut]\r\nURL={target}\r\n")
}

/// Inhalt einer .webloc-Verknüpfung (macOS)
#[cfg(any(target_os = "macos", test))]
fn webloc(target: &str) -> String {
    let t = target.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n\t<key>URL</key>\n\t<string>{t}</string>\n</dict>\n</plist>\n"
    )
}

/// Verknüpfung auf dem Desktop anlegen (.url für Links/Store-Apps, .lnk für Programme)
pub fn desktop_shortcut(g: &Game) -> Result<String, String> {
    let file = safe_file_name(&g.name);
    if file.is_empty() {
        return Err("ungültiger Name".into());
    }
    let desk = desktop_dir().ok_or("Desktop-Ordner nicht gefunden")?;
    #[cfg(target_os = "macos")]
    {
        if g.target.contains("://") {
            std::fs::write(desk.join(format!("{file}.webloc")), webloc(&g.target)).map_err(|e| e.to_string())?;
        } else {
            std::os::unix::fs::symlink(&g.target, desk.join(&file)).map_err(|e| e.to_string())?;
        }
        return Ok(file);
    }
    #[allow(unreachable_code)]
    if g.target.contains("://") || g.target.starts_with("shell:") {
        std::fs::write(desk.join(format!("{file}.url")), url_shortcut(&g.target)).map_err(|e| e.to_string())?;
        return Ok(file);
    }
    write_lnk(g, &desk.join(format!("{file}.lnk")))?;
    Ok(file)
}

#[cfg(windows)]
fn write_lnk(g: &Game, path: &Path) -> Result<(), String> {
    let mut sl = mslnk::ShellLink::new(&g.target).map_err(|e| e.to_string())?;
    let args = g.args.iter().map(|a| if a.contains(' ') { format!("\"{a}\"") } else { a.clone() }).collect::<Vec<_>>().join(" ");
    if !args.is_empty() {
        sl.set_arguments(Some(args));
    }
    if let Some(d) = Path::new(&g.target).parent() {
        sl.set_working_dir(Some(d.to_string_lossy().to_string()));
    }
    sl.create_lnk(path).map_err(|e| e.to_string())
}

#[cfg(not(windows))]
fn write_lnk(_: &Game, _: &Path) -> Result<(), String> {
    Err("nur unter Windows".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vdf_playtime() {
        let t = "\"UserLocalConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"apps\"\n\t\t\t\t{\n\t\t\t\t\t\"730\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"cloud\"\n\t\t\t\t\t\t{\n\t\t\t\t\t\t\t\"last_sync_state\"\t\t\"synchronized\"\n\t\t\t\t\t\t}\n\t\t\t\t\t\t\"LastPlayed\"\t\t\"1764600000\"\n\t\t\t\t\t\t\"Playtime\"\t\t\"5321\"\n\t\t\t\t\t\t\"Playtime2wks\"\t\t\"120\"\n\t\t\t\t\t}\n\t\t\t\t\t\"1086940\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"Playtime\"\t\t\"90\"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}";
        let (m, l) = vdf_app_stats(t);
        assert_eq!(m.get("730"), Some(&5321));
        assert_eq!(m.get("1086940"), Some(&90));
        assert_eq!(l.get("730"), Some(&1764600000));
        assert_eq!(m.len(), 2);
    }

    #[test]
    fn xbox_family() {
        assert_eq!(family_from_full("Microsoft.624F8B84B80_1.0.12.0_x64__8wekyb3d8bbwe").as_deref(), Some("Microsoft.624F8B84B80_8wekyb3d8bbwe"));
        assert_eq!(family_from_full("kaputt"), None);
    }

    #[test]
    fn shortcut_helpers() {
        assert_eq!(safe_file_name("Halo: MCC?"), "Halo MCC");
        assert_eq!(safe_file_name(" Spiel. "), "Spiel");
        assert_eq!(url_shortcut("steam://rungameid/730"), "[InternetShortcut]\r\nURL=steam://rungameid/730\r\n");
        assert!(webloc("a://b?x=1&y=2").contains("<string>a://b?x=1&amp;y=2</string>"));
    }

    #[test]
    fn bnet_codes() {
        assert_eq!(battlenet_code("Overwatch"), Some("Pro"));
        assert_eq!(battlenet_code("Diablo IV"), Some("Fen"));
        assert_eq!(battlenet_code("Diablo III"), Some("D3"));
        assert_eq!(battlenet_code("Diablo II: Resurrected"), Some("OSI"));
        assert_eq!(battlenet_code("Diablo Immortal"), Some("ANBS"));
        assert_eq!(battlenet_code("Minecraft"), None);
    }

    #[test]
    fn playtime_daily_cap() {
        let mut s = Settings::default();
        for d in 0..130 {
            s.add_playtime("a", 10, &format!("2026-{d:03}"));
        }
        assert_eq!(s.daily.len(), 120);
        assert_eq!(s.playtime["a"], 1300);
    }
}
