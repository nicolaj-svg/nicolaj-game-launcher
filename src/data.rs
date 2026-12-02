use crate::imgs::Src;
#[cfg(windows)]
use crate::web;
use crate::web::Kind;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Store {
    Steam,
    Epic,
    Riot,
    Custom,
}

impl Store {
    pub const ALL: [Store; 4] = [Store::Steam, Store::Epic, Store::Riot, Store::Custom];

    pub fn label(self) -> &'static str {
        match self {
            Store::Steam => "Steam",
            Store::Epic => "Epic Games",
            Store::Riot => "Riot Games",
            Store::Custom => "Eigene Spiele",
        }
    }
    pub fn short(self) -> &'static str {
        match self {
            Store::Steam => "STEAM",
            Store::Epic => "EPIC GAMES",
            Store::Riot => "RIOT GAMES",
            Store::Custom => "EIGENES SPIEL",
        }
    }
    /// Markenfarbe (Punkt in der Seitenleiste)
    pub fn dot(self) -> [u8; 3] {
        match self {
            Store::Steam => [102, 192, 244],
            Store::Epic => [222, 224, 230],
            Store::Riot => [235, 59, 72],
            Store::Custom => [101, 116, 255],
        }
    }
    /// Farbverlauf (oben, unten) für Spiele ganz ohne Bild
    pub fn colors(self) -> ([u8; 3], [u8; 3]) {
        match self {
            Store::Steam => ([23, 34, 48], [42, 78, 108]),
            Store::Epic => ([26, 28, 33], [60, 64, 74]),
            Store::Riot => ([38, 16, 20], [122, 36, 44]),
            Store::Custom => ([26, 30, 60], [66, 78, 196]),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Game {
    pub id: String,
    pub name: String,
    pub store: Store,
    /// URI (steam://, com.epicgames.launcher://) oder Pfad zu einer .exe
    pub target: String,
    pub args: Option<String>,
    pub steam_id: Option<String>,
    /// Quellen vor der Websuche (lokal, Steam)
    pub tile: Vec<Src>,
    pub hero: Vec<Src>,
    /// Quellen nach der Websuche (letzte Notlösung)
    pub tile_last: Vec<Src>,
    pub hero_last: Vec<Src>,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "PascalCase")]
pub struct CustomGame {
    pub name: String,
    pub exe: String,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sort {
    #[default]
    Name,
    Recent,
}

#[derive(Serialize, Deserialize)]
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
        }
    }
}

impl Settings {
    fn path() -> PathBuf {
        let base = std::env::var("APPDATA")
            .or_else(|_| std::env::var("XDG_CONFIG_HOME"))
            .or_else(|_| std::env::var("HOME").map(|h| format!("{h}/.config")))
            .unwrap_or_else(|_| ".".into());
        Path::new(&base)
            .join("NicolajLauncher")
            .join("settings.json")
    }
    pub fn load() -> Self {
        std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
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
}

pub fn scan_all(s: &Settings) -> Vec<Game> {
    let mut v = Vec::new();
    if std::env::var("NICOLAJ_DEMO").is_ok() {
        v.extend(demo());
    } else {
        v.extend(steam());
        v.extend(epic());
        v.extend(riot());
    }
    for c in &s.custom {
        v.push(Game {
            id: format!("custom:{}", c.exe),
            name: c.name.clone(),
            store: Store::Custom,
            target: c.exe.clone(),
            args: None,
            steam_id: None,
            tile: vec![],
            hero: vec![],
            tile_last: vec![],
            hero_last: vec![],
        });
    }
    let mut seen = HashSet::new();
    v.retain(|g| seen.insert(g.id.clone()));
    for g in &mut v {
        if let Some(n) = s.renamed.get(&g.id) {
            g.name = n.clone();
        }
    }
    v.sort_by_key(|g| g.name.to_lowercase());
    v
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
        ("cyber", "Cyberpunk 2077", Store::Steam),
        ("minecraft", "Minecraft Launcher", Store::Custom),
    ];
    list.iter()
        .map(|(id, name, store)| {
            let f = |k: &str| {
                let p = format!("{art}/{id}_{k}.jpg");
                if Path::new(&p).exists() {
                    vec![Src::File(p)]
                } else {
                    vec![]
                }
            };
            Game {
                id: format!("demo:{id}"),
                name: name.to_string(),
                store: *store,
                target: String::new(),
                args: None,
                steam_id: None,
                tile: f("tile"),
                hero: f("hero"),
                tile_last: vec![],
                hero_last: vec![],
            }
        })
        .collect()
}

#[cfg(windows)]
fn find_local(cache: &Path, id: &str, file: &str) -> Option<String> {
    // neues Layout: librarycache/<id>/<hash>/<file>, altes: librarycache/<id>_<file>
    let old = cache.join(format!("{id}_{file}"));
    if old.exists() {
        return Some(old.to_string_lossy().into());
    }
    let mut stack = vec![cache.join(id)];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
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

#[cfg(not(windows))]
fn steam() -> Vec<Game> {
    vec![]
}

#[cfg(windows)]
fn steam() -> Vec<Game> {
    use regex::Regex;
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};
    let mut out = Vec::new();
    let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Valve\\Steam") else {
        return out;
    };
    let Ok(root): Result<String, _> = key.get_value("SteamPath") else {
        return out;
    };
    let root = PathBuf::from(root.replace('/', "\\"));
    let mut libs = vec![root.join("steamapps")];
    if let Ok(t) = std::fs::read_to_string(root.join("steamapps").join("libraryfolders.vdf")) {
        let re = Regex::new(r#""path"\s+"([^"]+)""#).unwrap();
        for c in re.captures_iter(&t) {
            libs.push(PathBuf::from(c[1].replace("\\\\", "\\")).join("steamapps"));
        }
    }
    let mut seen_libs = HashSet::new();
    let id_re = Regex::new(r#""appid"\s+"(\d+)""#).unwrap();
    let name_re = Regex::new(r#""name"\s+"([^"]+)""#).unwrap();
    let cache = root.join("appcache").join("librarycache");
    for lib in libs {
        let norm = lib
            .to_string_lossy()
            .to_lowercase()
            .trim_end_matches('\\')
            .to_string();
        if !seen_libs.insert(norm) {
            continue;
        }
        let Ok(rd) = std::fs::read_dir(&lib) else {
            continue;
        };
        for e in rd.flatten() {
            let fname = e.file_name().to_string_lossy().to_string();
            if !(fname.starts_with("appmanifest_") && fname.ends_with(".acf")) {
                continue;
            }
            let Ok(t) = std::fs::read_to_string(e.path()) else {
                continue;
            };
            let (Some(id), Some(name)) = (id_re.captures(&t), name_re.captures(&t)) else {
                continue;
            };
            let (id, name) = (id[1].to_string(), name[1].to_string());
            if id == "228980"
                || name.starts_with("Steamworks")
                || name.starts_with("Proton")
                || name.starts_with("Steam Linux")
                || name.contains("Redistributable")
            {
                continue;
            }
            let mut tile: Vec<Src> = Vec::new();
            let mut hero: Vec<Src> = Vec::new();
            tile.extend(find_local(&cache, &id, "library_600x900_2x.jpg").map(Src::File));
            tile.extend(find_local(&cache, &id, "library_600x900.jpg").map(Src::File));
            hero.extend(find_local(&cache, &id, "library_hero.jpg").map(Src::File));
            tile.extend(web::steam_cdn(&id, Kind::Tile).into_iter().map(Src::Url));
            hero.extend(web::steam_cdn(&id, Kind::Hero).into_iter().map(Src::Url));
            tile.push(Src::SteamApp {
                id: id.clone(),
                kind: Kind::Tile,
            });
            hero.push(Src::SteamApp {
                id: id.clone(),
                kind: Kind::Hero,
            });
            let header =
                format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{id}/header.jpg");
            let mut hero_last: Vec<Src> = find_local(&cache, &id, "header.jpg")
                .map(Src::File)
                .into_iter()
                .collect();
            hero_last.push(Src::Url(format!(
                "https://cdn.cloudflare.steamstatic.com/steam/apps/{id}/page_bg_generated_v6b.jpg"
            )));
            hero_last.push(Src::Url(header.clone()));
            out.push(Game {
                id: format!("steam:{id}"),
                name,
                store: Store::Steam,
                target: format!("steam://rungameid/{id}"),
                args: None,
                steam_id: Some(id),
                tile,
                hero,
                tile_last: vec![Src::Url(header)],
                hero_last,
            });
        }
    }
    out
}

#[cfg(not(windows))]
fn epic() -> Vec<Game> {
    vec![]
}

#[cfg(windows)]
fn epic() -> Vec<Game> {
    let mut out = Vec::new();
    let pd = std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".into());
    let dir = Path::new(&pd)
        .join("Epic")
        .join("EpicGamesLauncher")
        .join("Data")
        .join("Manifests");
    let Ok(rd) = std::fs::read_dir(dir) else {
        return out;
    };
    for e in rd.flatten() {
        if e.path().extension().map(|x| x != "item").unwrap_or(true) {
            continue;
        }
        let Ok(t) = std::fs::read_to_string(e.path()) else {
            continue;
        };
        let Ok(j) = serde_json::from_str::<serde_json::Value>(&t) else {
            continue;
        };
        let g = |k: &str| j.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let (name, app) = (g("DisplayName"), g("AppName"));
        if name.is_empty() || app.is_empty() {
            continue;
        }
        // DLCs/Add-ons haben einen anderen Hauptkatalog-Eintrag
        if !g("MainGameAppName").is_empty() && g("MainGameAppName") != app {
            continue;
        }
        let uri = format!(
            "com.epicgames.launcher://apps/{}%3A{}%3A{}?action=launch&silent=true",
            g("CatalogNamespace"),
            g("CatalogItemId"),
            app
        );
        out.push(Game {
            id: format!("epic:{app}"),
            name,
            store: Store::Epic,
            target: uri,
            args: None,
            steam_id: None,
            tile: vec![],
            hero: vec![],
            tile_last: vec![],
            hero_last: vec![],
        });
    }
    out
}

#[cfg(not(windows))]
fn riot() -> Vec<Game> {
    vec![]
}

#[cfg(windows)]
fn riot() -> Vec<Game> {
    let mut out = Vec::new();
    let pd = std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".into());
    let base = Path::new(&pd).join("Riot Games");
    let Ok(t) = std::fs::read_to_string(base.join("RiotClientInstalls.json")) else {
        return out;
    };
    let Ok(j) = serde_json::from_str::<serde_json::Value>(&t) else {
        return out;
    };
    let Some(client) = j.get("rc_default").and_then(|v| v.as_str()) else {
        return out;
    };
    if !Path::new(client).exists() {
        return out;
    }
    for (id, name) in [
        ("valorant", "VALORANT"),
        ("league_of_legends", "League of Legends"),
        ("bacon", "Legends of Runeterra"),
    ] {
        if base.join("Metadata").join(format!("{id}.live")).exists() {
            out.push(Game {
                id: format!("riot:{id}"),
                name: name.into(),
                store: Store::Riot,
                target: client.into(),
                args: Some(format!("--launch-product={id} --launch-patchline=live")),
                steam_id: None,
                tile: vec![],
                hero: vec![],
                tile_last: vec![],
                hero_last: vec![],
            });
        }
    }
    out
}

pub fn launch(g: &Game) -> Result<(), String> {
    use std::process::Command;
    if g.target.is_empty() {
        return Err("kein Startziel (Demo)".into());
    }
    let r = match g.store {
        Store::Steam | Store::Epic => open_uri(&g.target),
        Store::Riot => {
            let mut c = Command::new(&g.target);
            if let Some(a) = &g.args {
                c.args(a.split_whitespace());
            }
            c.spawn().map(|_| ())
        }
        Store::Custom => {
            let mut c = Command::new(&g.target);
            if let Some(d) = Path::new(&g.target).parent() {
                c.current_dir(d);
            }
            c.spawn().map(|_| ())
        }
    };
    r.map_err(|e| e.to_string())
}

pub fn open_uri(u: &str) -> std::io::Result<()> {
    use std::process::Command;
    #[cfg(windows)]
    let r = Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", u])
        .spawn();
    #[cfg(not(windows))]
    let r = Command::new("xdg-open").arg(u).spawn();
    r.map(|_| ())
}
