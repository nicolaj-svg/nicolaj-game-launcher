use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Store {
    Steam,
    Epic,
    Riot,
    Custom,
}

impl Store {
    pub fn label(self) -> &'static str {
        match self {
            Store::Steam => "STEAM",
            Store::Epic => "EPIC GAMES",
            Store::Riot => "RIOT GAMES",
            Store::Custom => "EIGENES SPIEL",
        }
    }
    /// Farbverlauf (oben, unten) für Spiele ohne Artwork
    pub fn colors(self) -> ([u8; 3], [u8; 3]) {
        match self {
            Store::Steam => ([27, 40, 56], [47, 88, 120]),
            Store::Epic => ([29, 31, 36], [65, 69, 79]),
            Store::Riot => ([42, 17, 20], [140, 42, 49]),
            Store::Custom => ([30, 34, 68], [74, 87, 214]),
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
    pub tile: Vec<String>,
    pub hero: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "PascalCase")]
pub struct CustomGame {
    pub name: String,
    pub exe: String,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct Settings {
    pub favorites: Vec<String>,
    pub last_played: HashMap<String, String>,
    pub custom: Vec<CustomGame>,
}

impl Settings {
    fn path() -> PathBuf {
        let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
        Path::new(&base).join("NicolajLauncher").join("settings.json")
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
            let _ = std::fs::write(p, t);
        }
    }
}

pub fn scan_all(s: &Settings) -> Vec<Game> {
    let mut v = Vec::new();
    v.extend(steam());
    v.extend(epic());
    v.extend(riot());
    for c in &s.custom {
        v.push(Game {
            id: format!("custom:{}", c.exe),
            name: c.name.clone(),
            store: Store::Custom,
            target: c.exe.clone(),
            args: None,
            tile: vec![],
            hero: vec![],
        });
    }
    let mut seen = HashSet::new();
    v.retain(|g| seen.insert(g.id.clone()));
    v.sort_by_key(|g| g.name.to_lowercase());
    v
}

fn find_local(cache: &Path, id: &str, file: &str) -> Option<String> {
    // neues Layout: librarycache/<id>/<hash>/<file>, altes: librarycache/<id>_<file>
    let old = cache.join(format!("{id}_{file}"));
    if old.exists() {
        return Some(old.to_string_lossy().into());
    }
    let dir = cache.join(id);
    let mut stack = vec![dir];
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

fn steam() -> Vec<Game> {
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
        let norm = lib.to_string_lossy().to_lowercase().trim_end_matches('\\').to_string();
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
            {
                continue;
            }
            let cdn = format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{id}/");
            let mut tile = Vec::new();
            let mut hero = Vec::new();
            tile.extend(find_local(&cache, &id, "library_600x900.jpg"));
            hero.extend(find_local(&cache, &id, "library_hero.jpg"));
            tile.push(format!("{cdn}library_600x900.jpg"));
            tile.push(format!("{cdn}header.jpg"));
            hero.push(format!("{cdn}library_hero.jpg"));
            hero.push(format!("{cdn}page_bg_generated_v6b.jpg"));
            hero.push(format!("{cdn}header.jpg"));
            out.push(Game {
                id: format!("steam:{id}"),
                name,
                store: Store::Steam,
                target: format!("steam://rungameid/{id}"),
                args: None,
                tile,
                hero,
            });
        }
    }
    out
}

fn epic() -> Vec<Game> {
    let mut out = Vec::new();
    let pd = std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".into());
    let dir = Path::new(&pd).join("Epic").join("EpicGamesLauncher").join("Data").join("Manifests");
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
            tile: vec![],
            hero: vec![],
        });
    }
    out
}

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
                tile: vec![],
                hero: vec![],
            });
        }
    }
    out
}

pub fn launch(g: &Game) -> Result<(), String> {
    use std::process::Command;
    let r = match g.store {
        Store::Steam | Store::Epic => Command::new("rundll32").args(["url.dll,FileProtocolHandler", &g.target]).spawn(),
        Store::Riot => {
            let mut c = Command::new(&g.target);
            if let Some(a) = &g.args {
                c.args(a.split_whitespace());
            }
            c.spawn()
        }
        Store::Custom => {
            let mut c = Command::new(&g.target);
            if let Some(d) = Path::new(&g.target).parent() {
                c.current_dir(d);
            }
            c.spawn()
        }
    };
    r.map(|_| ()).map_err(|e| e.to_string())
}
