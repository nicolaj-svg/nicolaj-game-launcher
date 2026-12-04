//! Bilder laden: lokale Dateien, Steam-CDN, Steam-API und Backup-Bilder aus der
//! Google-Bildersuche. Alles läuft im Hintergrund und wird auf der Platte gecacht,
//! damit jedes Bild nur einmal aus dem Netz geholt wird.

use crate::web::{self, Engine, Fail, Kind, Res};
use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, SystemTime};

/// Eine Bildquelle in der Fallback-Kette.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Clone, Hash, PartialEq, Eq, Debug)]
pub enum Src {
    File(String),
    Url(String),
    /// Bilder über die Steam-App-Details (für neuere Spiele mit gehashten Pfaden)
    SteamApp {
        id: String,
        kind: Kind,
    },
    /// Spiel per Name im Steam-Store suchen (Epic/Riot/eigene Spiele)
    SteamSearch {
        name: String,
        kind: Kind,
    },
    /// Bildersuche; `skip` = n-tes gültiges Ergebnis (für „Anderes Bild“)
    Web {
        engine: Engine,
        query: String,
        kind: Kind,
        skip: u32,
    },
}

impl Src {
    fn cache_key(&self) -> Option<String> {
        match self {
            Src::File(_) => None,
            Src::Url(u) => Some(format!("url|{u}")),
            Src::SteamApp { id, kind } => Some(format!("steamapp|{id}|{kind:?}")),
            Src::SteamSearch { name, kind } => Some(format!("steamsearch|{}|{kind:?}", web::norm(name))),
            Src::Web { engine, query, kind, skip } => Some(format!("web|{engine:?}|{query}|{kind:?}|{skip}")),
        }
    }
}

pub enum Look {
    Ready(TextureHandle),
    Loading,
    Missing,
}

enum St {
    Loading,
    Ready(TextureHandle, Option<[u8; 3]>),
    Failed,
}

fn hsl(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let l = (mx + mn) / 2.0;
    if mx == mn {
        return (0.0, 0.0, l);
    }
    let d = mx - mn;
    let s = if l > 0.5 { d / (2.0 - mx - mn) } else { d / (mx + mn) };
    let h = if mx == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if mx == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h * 60.0, s, l)
}

fn from_hsl(h: f32, s: f32, l: f32) -> [u8; 3] {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match (h / 60.0) as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [((r + m) * 255.0).round() as u8, ((g + m) * 255.0).round() as u8, ((b + m) * 255.0).round() as u8]
}

/// Kräftigste Farbe eines Bildes, aufbereitet als Knopffarbe (weiße Schrift bleibt lesbar)
pub fn accent_of(im: &image::DynamicImage) -> Option<[u8; 3]> {
    let small = im.resize_exact(40, 40, image::imageops::FilterType::Triangle).to_rgb8();
    let mut buckets = [(0f32, 0f32, 0f32, 0f32); 12];
    for p in small.pixels() {
        let (r, g, b) = (p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0);
        let (h, s, l) = hsl(r, g, b);
        if s < 0.28 || !(0.18..=0.85).contains(&l) {
            continue;
        }
        let w = s * (1.0 - (l - 0.5).abs() * 1.4).max(0.1);
        let k = ((h / 30.0) as usize) % 12;
        buckets[k].0 += w;
        buckets[k].1 += r * w;
        buckets[k].2 += g * w;
        buckets[k].3 += b * w;
    }
    let best = buckets.iter().copied().fold((0f32, 0f32, 0f32, 0f32), |a, b| if b.0 > a.0 { b } else { a });
    if best.0 < 8.0 {
        return None;
    }
    let (h, s, _) = hsl(best.1 / best.0, best.2 / best.0, best.3 / best.0);
    // Gelb/Grün sind bei gleicher Helligkeit heller → etwas dunkler setzen
    let l = if (40.0..170.0).contains(&h) { 0.42 } else { 0.55 };
    Some(from_hsl(h, s.clamp(0.55, 0.85), l))
}

struct Job {
    src: Src,
    max_w: u32,
}

pub fn cache_dir() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|_| std::env::var("XDG_CACHE_HOME").map(PathBuf::from))
        .or_else(|_| std::env::var("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(|_| PathBuf::from("."));
    base.join("NicolajLauncher").join("cache")
}

pub fn cache_size() -> u64 {
    std::fs::read_dir(cache_dir()).map(|rd| rd.flatten().filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum()).unwrap_or(0)
}

/// FNV-1a: stabil über Programmversionen hinweg (anders als DefaultHasher)
fn fnv(s: &str) -> String {
    let mut f: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        f ^= b as u64;
        f = f.wrapping_mul(0x100000001b3);
    }
    format!("{f:016x}")
}

/// Treffer gelten 3 Tage als „fehlt“, danach wird erneut gesucht.
const MISS_TTL: Duration = Duration::from_secs(3 * 24 * 3600);

fn cached(key: &str, f: impl FnOnce() -> Res<Vec<u8>>) -> Res<Vec<u8>> {
    let dir = cache_dir();
    let h = fnv(key);
    let data = dir.join(format!("{h}.img"));
    let miss = dir.join(format!("{h}.miss"));
    if let Ok(b) = std::fs::read(&data) {
        return Ok(b);
    }
    if let Ok(m) = std::fs::metadata(&miss) {
        let age = m.modified().ok().and_then(|t| SystemTime::now().duration_since(t).ok()).unwrap_or(Duration::MAX);
        if age < MISS_TTL {
            return Err(Fail::Missing);
        }
    }
    let r = f();
    let _ = std::fs::create_dir_all(&dir);
    match &r {
        Ok(b) => {
            let _ = std::fs::write(&data, b);
            let _ = std::fs::remove_file(&miss);
        }
        Err(Fail::Missing) => {
            let _ = std::fs::write(&miss, b"");
        }
        Err(Fail::Net) => {}
    }
    r
}

fn dims(b: &[u8]) -> Option<(u32, u32)> {
    image::ImageReader::new(std::io::Cursor::new(b)).with_guessed_format().ok()?.into_dimensions().ok()
}

fn good_for(kind: Kind, (w, h): (u32, u32)) -> bool {
    match kind {
        Kind::Tile => w.min(h) >= 180,
        Kind::Hero => w >= 640 && h >= 300,
    }
}

struct Worker {
    agent: ureq::Agent,
    /// Suchergebnisse pro (Suchmaschine, Begriff) – damit „Anderes Bild“ nicht neu sucht
    searches: Arc<Mutex<HashMap<(Engine, String, Kind), Arc<Vec<String>>>>>,
}

impl Worker {
    fn url(&self, u: &str) -> Res<Vec<u8>> {
        cached(&format!("url|{u}"), || web::get_bytes(&self.agent, u))
    }

    /// Lädt Kandidaten der Reihe nach und liefert das (skip+1)-te brauchbare Bild.
    fn first_good(&self, cands: &[String], kind: Kind, skip: u32) -> Res<Vec<u8>> {
        let mut found = 0;
        let mut net = false;
        for u in cands.iter().take(14 + skip as usize * 2) {
            match self.url(u) {
                Ok(b) => {
                    if dims(&b).is_some_and(|d| good_for(kind, d)) {
                        if found == skip {
                            return Ok(b);
                        }
                        found += 1;
                    }
                }
                Err(Fail::Net) => net = true,
                Err(Fail::Missing) => {}
            }
        }
        if net { Err(Fail::Net) } else { Err(Fail::Missing) }
    }

    fn search(&self, engine: Engine, query: &str, kind: Kind) -> Res<Arc<Vec<String>>> {
        let k = (engine, query.to_string(), kind);
        if let Some(v) = self.searches.lock().unwrap().get(&k) {
            return Ok(v.clone());
        }
        let v = Arc::new(web::search(&self.agent, engine, query, kind)?);
        self.searches.lock().unwrap().insert(k, v.clone());
        Ok(v)
    }

    fn load(&self, src: &Src) -> Res<Vec<u8>> {
        let key = src.cache_key();
        match src {
            Src::File(p) => std::fs::read(p).map_err(|_| Fail::Missing),
            Src::Url(u) => self.url(u),
            Src::SteamApp { id, kind } => cached(key.as_deref().unwrap(), || {
                let c = web::steam_app_cands(&self.agent, id, *kind)?;
                self.first_good(&c, *kind, 0)
            }),
            Src::SteamSearch { name, kind } => cached(key.as_deref().unwrap(), || {
                let id = web::steam_search(&self.agent, name)?;
                let mut c = web::steam_cdn(&id, *kind);
                if let Ok(more) = web::steam_app_cands(&self.agent, &id, *kind) {
                    c.extend(more);
                }
                self.first_good(&c, *kind, 0)
            }),
            Src::Web { engine, query, kind, skip } => cached(key.as_deref().unwrap(), || {
                let c = self.search(*engine, query, *kind)?;
                self.first_good(&c, *kind, *skip)
            }),
        }
    }
}

/// Lädt Bilder im Hintergrund und hält sie als Texturen vor.
pub struct Imgs {
    map: HashMap<(Src, u32), St>,
    jobs: mpsc::Sender<Job>,
    done: mpsc::Receiver<((Src, u32), Option<(ColorImage, Option<[u8; 3]>)>)>,
}

impl Imgs {
    pub fn new(ctx: &Context) -> Self {
        let (jtx, jrx) = mpsc::channel::<Job>();
        let (dtx, drx) = mpsc::channel();
        let jrx = Arc::new(Mutex::new(jrx));
        let searches = Arc::new(Mutex::new(HashMap::new()));
        for _ in 0..5 {
            let (jrx, dtx, ctx, searches) = (jrx.clone(), dtx.clone(), ctx.clone(), searches.clone());
            std::thread::spawn(move || {
                let w = Worker { agent: web::agent(), searches };
                loop {
                    let job = match jrx.lock().unwrap().recv() {
                        Ok(j) => j,
                        Err(_) => break,
                    };
                    let img = w.load(&job.src).ok().and_then(|b| image::load_from_memory(&b).ok()).map(|mut im| {
                        if im.width() > job.max_w {
                            im = im.resize(job.max_w, job.max_w * 4, image::imageops::FilterType::Triangle);
                        }
                        let col = accent_of(&im);
                        let rgba = im.to_rgba8();
                        (ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw()), col)
                    });
                    let _ = dtx.send(((job.src, job.max_w), img));
                    ctx.request_repaint();
                }
            });
        }
        Self { map: HashMap::new(), jobs: jtx, done: drx }
    }

    pub fn pump(&mut self, ctx: &Context) {
        while let Ok((k, img)) = self.done.try_recv() {
            let st = match img {
                Some((ci, col)) => St::Ready(ctx.load_texture(format!("{:?}", k.0), ci, TextureOptions::LINEAR), col),
                None => St::Failed,
            };
            self.map.insert(k, st);
        }
    }

    /// Erste verfügbare Quelle der Fallback-Kette.
    pub fn get(&mut self, chain: &[Src], max_w: u32) -> Look {
        for s in chain {
            let k = (s.clone(), max_w);
            match self.map.get(&k) {
                Some(St::Ready(t, _)) => return Look::Ready(t.clone()),
                Some(St::Loading) => return Look::Loading,
                Some(St::Failed) => continue,
                None => {
                    self.map.insert(k, St::Loading);
                    let _ = self.jobs.send(Job { src: s.clone(), max_w });
                    return Look::Loading;
                }
            }
        }
        Look::Missing
    }

    /// Fertige Textur ohne neue Downloads anzustoßen (für Überblendungen).
    pub fn peek(&self, chain: &[Src], max_w: u32) -> Option<TextureHandle> {
        for s in chain {
            match self.map.get(&(s.clone(), max_w)) {
                Some(St::Ready(t, _)) => return Some(t.clone()),
                Some(St::Failed) => continue,
                _ => return None,
            }
        }
        None
    }

    /// Akzentfarbe des ersten fertigen Bildes der Kette
    pub fn color(&self, chain: &[Src], max_w: u32) -> Option<[u8; 3]> {
        for s in chain {
            match self.map.get(&(s.clone(), max_w)) {
                Some(St::Ready(_, c)) => return *c,
                Some(St::Failed) => continue,
                _ => return None,
            }
        }
        None
    }

    /// Fehlgeschlagene Quellen vergessen (z. B. nach Netzwerkproblemen).
    pub fn retry_failed(&mut self) {
        self.map.retain(|_, st| !matches!(st, St::Failed));
    }

    pub fn clear_all(&mut self) {
        self.map.retain(|_, st| matches!(st, St::Loading));
        if let Ok(rd) = std::fs::read_dir(cache_dir()) {
            for e in rd.flatten() {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}
