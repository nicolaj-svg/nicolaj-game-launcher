#![windows_subsystem = "windows"]

mod data;
mod imgs;
mod news;
mod track;
mod tray;
mod update;
mod web;

use data::{Game, Scan, Settings, Sort, Store};
use eframe::egui::{
    self, Align2, Color32, ColorImage, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Galley, Id, Key, Modifiers, Painter, Pos2, Rect,
    Sense, Shape, Stroke, StrokeKind, TextFormat, TextureHandle, TextureOptions, Ui, Vec2, pos2, text::LayoutJob, vec2,
};
use eframe::epaint::{RectShape, Shadow, text::TextWrapping};
use imgs::{Imgs, Look, Src};
use std::collections::{HashMap, HashSet};
use std::f32::consts::PI;
use std::sync::{Arc, mpsc};
use track::fmt_dur;
use web::{Engine, Kind};

const VERSION: &str = env!("CARGO_PKG_VERSION");

const BG: Color32 = Color32::from_rgb(13, 15, 19);
const SURFACE: Color32 = Color32::from_rgb(19, 22, 27);
const SURFACE2: Color32 = Color32::from_rgb(28, 32, 40);
const SURFACE3: Color32 = Color32::from_rgb(38, 43, 53);
const BORDER: Color32 = Color32::from_rgb(35, 40, 49);
const TEXT: Color32 = Color32::from_rgb(236, 238, 243);
const MUTED: Color32 = Color32::from_rgb(160, 167, 180);
const FAINT: Color32 = Color32::from_rgb(105, 112, 126);
const ACCENT: Color32 = Color32::from_rgb(101, 116, 255);
const ACCENT_HI: Color32 = Color32::from_rgb(132, 144, 255);
const DANGER: Color32 = Color32::from_rgb(255, 112, 112);
const LIVE: Color32 = Color32::from_rgb(70, 210, 120);

const SIDE_W: f32 = 248.0;
const TILE_W: u32 = 420;
const HERO_W: u32 = 1920;

fn reg(size: f32) -> FontId {
    FontId::proportional(size)
}
fn semi(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semi".into()))
}
fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

fn day_key(d: chrono::NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}
fn today() -> chrono::NaiveDate {
    chrono::Local::now().date_naive()
}

#[derive(Clone, Copy, PartialEq)]
enum View {
    All,
    Fav,
    Recent,
    Stats,
    Store(Store),
    Collection(usize),
}

enum Action {
    Play(String),
    Fav(String),
    NextImg(String, Kind),
    PickFile(String, Kind),
    ResetImg(String),
    Rename(String),
    Remove(String),
    OpenFolder(String),
    Shortcut(String),
    StorePage(String),
    ToggleCollection(String, usize),
    NewCollection(Option<String>),
    RenameCollection(usize),
    DeleteCollection(usize),
    OpenUrl(String),
}

#[derive(Clone)]
enum Prompt {
    RenameGame(String),
    NewCollection(Option<String>),
    RenameCollection(usize),
}

enum Upd {
    Idle,
    Checking,
    UpToDate,
    Available(update::Release),
    Failed(String),
}

struct Toast {
    text: String,
    err: bool,
    until: f64,
}

struct App {
    games: Vec<Game>,
    scanning: bool,
    scan_tx: mpsc::Sender<Scan>,
    scan_rx: mpsc::Receiver<Scan>,
    steam_minutes: HashMap<String, u64>,
    selected: Option<String>,
    view: View,
    search: String,
    settings: Settings,
    imgs: Imgs,
    news: news::News,
    grads: HashMap<Store, TextureHandle>,
    toast: Option<Toast>,
    actions: Vec<Action>,
    settings_open: bool,
    cache_bytes: u64,
    prompt: Option<(Prompt, String)>,
    cols: usize,
    scroll_to_sel: bool,
    hero_cur: Option<TextureHandle>,
    hero_prev: Option<TextureHandle>,
    hero_t0: f64,
    launching: Option<(String, f64)>,
    accent: Color32,
    tracker: track::Tracker,
    running: HashSet<String>,
    dirty_since: Option<f64>,
    tray: Option<tray::Tray>,
    quitting: bool,
    upd: Upd,
    upd_tx: mpsc::Sender<Upd>,
    upd_rx: mpsc::Receiver<Upd>,
}

fn load_icon() -> egui::IconData {
    let img = image::load_from_memory(include_bytes!("../assets/icon.png")).expect("icon").to_rgba8();
    egui::IconData { width: img.width(), height: img.height(), rgba: img.into_raw() }
}

fn main() -> eframe::Result {
    update::cleanup();
    let hidden = cfg!(windows) && std::env::args().any(|a| a == "--tray");
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Allet wat man brocht")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([980.0, 620.0])
            .with_decorations(false)
            .with_resizable(true)
            .with_visible(!hidden)
            .with_icon(load_icon()),
        ..Default::default()
    };
    eframe::run_native("Allet wat man brocht", opts, Box::new(move |cc| Ok(Box::new(App::new(cc, hidden)))))
}

// ---------------------------------------------------------------- Zustand

impl App {
    fn new(cc: &eframe::CreationContext<'_>, hidden: bool) -> Self {
        let ctx = &cc.egui_ctx;
        setup_style(ctx);
        let settings = Settings::load();
        let grads = Store::ALL
            .iter()
            .map(|&s| {
                let (a, b) = s.colors();
                let n = 64;
                let mut px = Vec::with_capacity(n * 2);
                for y in 0..n {
                    let t = y as f32 / (n - 1) as f32;
                    let c = Color32::from_rgb(lerp_u8(a[0], b[0], t), lerp_u8(a[1], b[1], t), lerp_u8(a[2], b[2], t));
                    px.push(c);
                    px.push(c);
                }
                (s, ctx.load_texture(format!("grad{s:?}"), ColorImage::new([2, n], px), TextureOptions::LINEAR))
            })
            .collect();
        let (scan_tx, scan_rx) = mpsc::channel();
        let (upd_tx, upd_rx) = mpsc::channel();
        let mut app = Self {
            games: vec![],
            scanning: false,
            scan_tx,
            scan_rx,
            steam_minutes: HashMap::new(),
            selected: None,
            view: View::All,
            search: String::new(),
            settings,
            imgs: Imgs::new(ctx),
            news: news::News::new(),
            grads,
            toast: None,
            actions: vec![],
            settings_open: false,
            cache_bytes: 0,
            prompt: None,
            cols: 1,
            scroll_to_sel: false,
            hero_cur: None,
            hero_prev: None,
            hero_t0: 0.0,
            launching: None,
            accent: ACCENT,
            tracker: track::Tracker::start(ctx),
            running: HashSet::new(),
            dirty_since: None,
            tray: None,
            quitting: false,
            upd: Upd::Idle,
            upd_tx,
            upd_rx,
        };
        app.tray = tray::create(ctx, &app.recent_list());
        if hidden && app.tray.is_none() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        }
        app.start_scan(ctx);
        if app.settings.auto_update {
            app.check_update(ctx, 4);
        }
        app
    }

    fn start_scan(&mut self, ctx: &egui::Context) {
        if self.scanning {
            return;
        }
        self.scanning = true;
        let (s, tx, ctx) = (self.settings.clone(), self.scan_tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let r = data::scan_all(&s);
            let _ = tx.send(r);
            ctx.request_repaint();
        });
    }

    fn apply_scan(&mut self, scan: Scan, ctx: &egui::Context, announce: bool) {
        self.scanning = false;
        self.games = scan.games;
        self.steam_minutes = scan.steam_minutes;
        // Steam kennt „zuletzt gespielt“ auch für Starts außerhalb des Launchers
        for (id, ts) in scan.steam_last {
            if ts <= 0 {
                continue;
            }
            let Some(dt) = chrono::DateTime::from_timestamp(ts, 0) else { continue };
            let dt = dt.with_timezone(&chrono::Local);
            let ours = self.settings.last_played.get(&id).and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok());
            if ours.map(|o| dt > o).unwrap_or(true) {
                self.settings.last_played.insert(id, dt.to_rfc3339());
            }
        }
        self.tracker.set_targets(
            self.games
                .iter()
                .filter_map(|g| {
                    let dir = g.install_dir.as_deref().and_then(track::norm_dir);
                    (dir.is_some() || !g.proc_names.is_empty()).then(|| track::Target { id: g.id.clone(), dir, names: g.proc_names.clone() })
                })
                .collect(),
        );
        if self.selected.as_ref().map(|s| !self.games.iter().any(|g| &g.id == s)).unwrap_or(true) {
            self.selected = most_recent(&self.settings, &self.games).or_else(|| self.games.first().map(|g| g.id.clone()));
        }
        self.refresh_tray();
        if announce {
            self.toast(ctx, format!("{} Spiele gefunden", self.games.len()), false);
        }
    }

    fn recent_list(&self) -> Vec<(String, String)> {
        let mut v: Vec<(&String, &String)> = self.settings.last_played.iter().collect();
        v.sort_by(|a, b| b.1.cmp(a.1));
        v.iter().filter_map(|(id, _)| self.games.iter().find(|g| &g.id == *id).map(|g| (g.id.clone(), g.name.clone()))).take(5).collect()
    }

    fn refresh_tray(&self) {
        if let Some(t) = &self.tray {
            t.set_recent(&self.recent_list());
        }
    }

    fn check_update(&mut self, ctx: &egui::Context, delay: u64) {
        self.upd = Upd::Checking;
        let (tx, ctx) = (self.upd_tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(delay));
            let r = match update::check(VERSION) {
                update::Check::UpToDate => Upd::UpToDate,
                update::Check::Available(r) => Upd::Available(r),
                update::Check::Failed(e) => Upd::Failed(e),
            };
            let _ = tx.send(r);
            ctx.request_repaint();
        });
    }

    /// Öffnet die Release-Seite, dort liegt die neue exe zum Herunterladen
    fn install_update(&mut self, ctx: &egui::Context) {
        let Upd::Available(r) = &self.upd else { return };
        if let Err(e) = data::open_uri(&r.page) {
            self.toast(ctx, format!("Release-Seite konnte nicht geöffnet werden: {e}"), true);
        }
    }

    fn mark_dirty(&mut self, now: f64) {
        if self.dirty_since.is_none() {
            self.dirty_since = Some(now);
        }
    }

    fn game(&self, id: &str) -> Option<Game> {
        self.games.iter().find(|g| g.id == id).cloned()
    }

    fn playtime(&self, id: &str) -> u64 {
        let own = self.settings.playtime.get(id).copied().unwrap_or(0);
        let steam = self.steam_minutes.get(id).copied().unwrap_or(0) * 60;
        own.max(steam)
    }

    fn count(&self, v: View) -> usize {
        self.games.iter().filter(|g| self.in_view(g, v)).count()
    }

    fn in_view(&self, g: &Game, v: View) -> bool {
        match v {
            View::All | View::Stats => true,
            View::Fav => self.settings.favorites.contains(&g.id),
            View::Recent => self.settings.last_played.contains_key(&g.id),
            View::Store(s) => g.store == s,
            View::Collection(i) => self.settings.collections.get(i).is_some_and(|c| c.games.contains(&g.id)),
        }
    }

    fn visible(&self) -> Vec<usize> {
        let q = self.search.trim().to_lowercase();
        let mut v: Vec<usize> = self
            .games
            .iter()
            .enumerate()
            .filter(|(_, g)| self.in_view(g, self.view))
            .filter(|(_, g)| q.is_empty() || g.name.to_lowercase().contains(&q))
            .map(|(i, _)| i)
            .collect();
        let sort = if self.view == View::Recent { Sort::Recent } else { self.settings.sort };
        let name = |i: usize| self.games[i].name.to_lowercase();
        match sort {
            Sort::Name => {}
            Sort::Recent => {
                let lp = &self.settings.last_played;
                v.sort_by(|&a, &b| lp.get(&self.games[b].id).cmp(&lp.get(&self.games[a].id)).then_with(|| name(a).cmp(&name(b))));
            }
            Sort::Playtime => {
                v.sort_by(|&a, &b| self.playtime(&self.games[b].id).cmp(&self.playtime(&self.games[a].id)).then_with(|| name(a).cmp(&name(b))));
            }
        }
        v
    }

    /// Fallback-Kette eines Bildes: eigenes Bild → (anderes Suchergebnis) → lokal/Steam → Steam-Suche → Google → Bing → Notlösung
    fn chain(&self, g: &Game, kind: Kind) -> Vec<Src> {
        let s = &self.settings;
        let (file, pick, pre, last) = match kind {
            Kind::Tile => (s.cover_file.get(&g.id), s.cover_pick.get(&g.id), &g.tile, &g.tile_last),
            Kind::Hero => (s.hero_file.get(&g.id), s.hero_pick.get(&g.id), &g.hero, &g.hero_last),
        };
        let mut v = Vec::new();
        if let Some(f) = file {
            v.push(Src::File(f.clone()));
        }
        let query = web::query_for(&g.name, kind);
        let pick = pick.copied().unwrap_or(0);
        if s.web_images && pick > 0 {
            v.push(Src::Web { engine: Engine::Google, query: query.clone(), kind, skip: pick - 1 });
            v.push(Src::Web { engine: Engine::Bing, query: query.clone(), kind, skip: pick - 1 });
        }
        v.extend(pre.iter().cloned());
        if s.web_images {
            if g.store != Store::Steam && g.steam_id.is_none() {
                v.push(Src::SteamSearch { name: g.name.clone(), kind });
            }
            v.push(Src::Web { engine: Engine::Google, query: query.clone(), kind, skip: 0 });
            v.push(Src::Web { engine: Engine::Bing, query, kind, skip: 0 });
        }
        v.extend(last.iter().cloned());
        v
    }

    fn toast(&mut self, ctx: &egui::Context, text: impl Into<String>, err: bool) {
        let now = ctx.input(|i| i.time);
        self.toast = Some(Toast { text: text.into(), err, until: now + if err { 6.0 } else { 3.0 } });
    }

    fn play(&mut self, ctx: &egui::Context, g: &Game) {
        if self.running.contains(&g.id) {
            self.toast(ctx, format!("{} läuft bereits", g.name), false);
            return;
        }
        match data::launch(g) {
            Ok(()) => {
                self.settings.last_played.insert(g.id.clone(), chrono::Local::now().to_rfc3339());
                *self.settings.launch_count.entry(g.id.clone()).or_default() += 1;
                self.settings.save();
                self.launching = Some((g.id.clone(), ctx.input(|i| i.time)));
                self.toast(ctx, format!("{} wird gestartet …", g.name), false);
                self.refresh_tray();
                if self.settings.minimize_on_launch {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
            }
            Err(e) => self.toast(ctx, format!("{} konnte nicht gestartet werden: {e}", g.name), true),
        }
    }

    fn add_custom(&mut self, ctx: &egui::Context) {
        let ext: &[&str] = if cfg!(target_os = "macos") { &["app"] } else { &["exe"] };
        if let Some(p) = rfd::FileDialog::new().add_filter("Programme", ext).set_title("Spiel auswählen").pick_file() {
            let name = web::clean_name(&p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default());
            let exe = p.to_string_lossy().to_string();
            if !self.settings.custom.iter().any(|c| c.exe == exe) {
                self.settings.custom.push(data::CustomGame { name: name.clone(), exe: exe.clone() });
                self.settings.save();
            }
            self.selected = Some(format!("custom:{exe}"));
            self.scroll_to_sel = true;
            self.start_scan(ctx);
            self.toast(ctx, format!("{name} hinzugefügt – Rechtsklick zum Umbenennen"), false);
        }
    }

    fn last_text(&self, id: &str) -> Option<String> {
        self.settings.last_played.get(id).and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok()).map(|d| {
            let days = (today() - d.with_timezone(&chrono::Local).date_naive()).num_days();
            match days {
                0 => "Heute gespielt".to_string(),
                1 => "Gestern gespielt".to_string(),
                2..=6 => format!("Vor {days} Tagen gespielt"),
                _ => format!("Zuletzt gespielt am {}", d.format("%d.%m.%Y")),
            }
        })
    }

    fn meta_text(&self, id: &str) -> String {
        let mut parts = vec![self.last_text(id).unwrap_or_else(|| "Noch nie gespielt".into())];
        let pt = self.playtime(id);
        if pt >= 60 {
            parts.push(format!("{} Spielzeit", fmt_dur(pt)));
        }
        parts.join("  ·  ")
    }

    fn run_actions(&mut self, ctx: &egui::Context) {
        for a in std::mem::take(&mut self.actions) {
            match a {
                Action::Play(id) => {
                    if let Some(g) = self.game(&id) {
                        self.play(ctx, &g);
                    }
                }
                Action::Fav(id) => {
                    if let Some(p) = self.settings.favorites.iter().position(|f| *f == id) {
                        self.settings.favorites.remove(p);
                    } else {
                        self.settings.favorites.push(id);
                    }
                    self.settings.save();
                }
                Action::NextImg(id, kind) => {
                    *self.settings.pick_map(kind).entry(id.clone()).or_default() += 1;
                    self.settings.file_map(kind).remove(&id);
                    self.settings.save();
                    let what = if kind == Kind::Tile { "Cover" } else { "Hintergrundbild" };
                    self.toast(ctx, format!("Suche ein anderes {what} …"), false);
                }
                Action::PickFile(id, kind) => {
                    if let Some(p) =
                        rfd::FileDialog::new().add_filter("Bilder", &["png", "jpg", "jpeg", "webp"]).set_title("Bild auswählen").pick_file()
                    {
                        self.settings.file_map(kind).insert(id, p.to_string_lossy().to_string());
                        self.settings.save();
                    }
                }
                Action::ResetImg(id) => {
                    for k in [Kind::Tile, Kind::Hero] {
                        self.settings.file_map(k).remove(&id);
                        self.settings.pick_map(k).remove(&id);
                    }
                    self.settings.save();
                }
                Action::Rename(id) => {
                    if let Some(g) = self.game(&id) {
                        self.prompt = Some((Prompt::RenameGame(id), g.name));
                    }
                }
                Action::Remove(id) => {
                    self.settings.custom.retain(|c| format!("custom:{}", c.exe) != id);
                    self.settings.favorites.retain(|f| *f != id);
                    self.settings.save();
                    self.games.retain(|g| g.id != id);
                }
                Action::OpenFolder(id) => {
                    if let Some(d) = self.game(&id).and_then(|g| g.install_dir) {
                        if let Err(e) = data::open_folder(&d) {
                            self.toast(ctx, format!("Ordner konnte nicht geöffnet werden: {e}"), true);
                        }
                    }
                }
                Action::Shortcut(id) => {
                    if let Some(g) = self.game(&id) {
                        match data::desktop_shortcut(&g) {
                            Ok(f) => self.toast(ctx, format!("Verknüpfung „{f}“ liegt auf dem Desktop"), false),
                            Err(e) => self.toast(ctx, format!("Verknüpfung fehlgeschlagen: {e}"), true),
                        }
                    }
                }
                Action::StorePage(id) => {
                    if let Some(u) = self.game(&id).as_ref().and_then(data::store_page) {
                        let _ = data::open_uri(&u);
                    }
                }
                Action::OpenUrl(u) => {
                    let _ = data::open_uri(&u);
                }
                Action::ToggleCollection(id, i) => {
                    if let Some(c) = self.settings.collections.get_mut(i) {
                        if let Some(p) = c.games.iter().position(|g| *g == id) {
                            c.games.remove(p);
                        } else {
                            c.games.push(id);
                        }
                        self.settings.save();
                    }
                }
                Action::NewCollection(game) => self.prompt = Some((Prompt::NewCollection(game), String::new())),
                Action::RenameCollection(i) => {
                    if let Some(c) = self.settings.collections.get(i) {
                        self.prompt = Some((Prompt::RenameCollection(i), c.name.clone()));
                    }
                }
                Action::DeleteCollection(i) => {
                    if i < self.settings.collections.len() {
                        let c = self.settings.collections.remove(i);
                        self.settings.save();
                        self.view = match self.view {
                            View::Collection(j) if j == i => View::All,
                            View::Collection(j) if j > i => View::Collection(j - 1),
                            v => v,
                        };
                        self.toast(ctx, format!("Sammlung „{}“ gelöscht", c.name), false);
                    }
                }
            }
        }
    }

    fn has_custom_img(&self, id: &str) -> bool {
        let s = &self.settings;
        s.cover_file.contains_key(id) || s.hero_file.contains_key(id) || s.cover_pick.contains_key(id) || s.hero_pick.contains_key(id)
    }

    fn menu_items(&mut self, ui: &mut Ui, g: &Game) {
        let fav = self.settings.favorites.contains(&g.id);
        let custom_img = self.has_custom_img(&g.id);
        let web_on = self.settings.web_images;
        let running = self.running.contains(&g.id);
        let cols: Vec<(String, bool)> = self.settings.collections.iter().map(|c| (c.name.clone(), c.games.contains(&g.id))).collect();
        let item = |ui: &mut Ui, label: &str, a: Action, actions: &mut Vec<Action>| {
            if ui.button(label).clicked() {
                actions.push(a);
                ui.close();
            }
        };
        let id = g.id.clone();
        let acts = &mut self.actions;
        item(ui, if running { "Läuft gerade" } else { "Spielen" }, Action::Play(id.clone()), acts);
        item(ui, if fav { "Aus Favoriten entfernen" } else { "Zu Favoriten" }, Action::Fav(id.clone()), acts);
        ui.menu_button("Zu Sammlung", |ui| {
            for (i, (name, on)) in cols.iter().enumerate() {
                let label = if *on { format!("✓  {name}") } else { format!("     {name}") };
                if ui.button(label).clicked() {
                    acts.push(Action::ToggleCollection(id.clone(), i));
                    ui.close();
                }
            }
            if !cols.is_empty() {
                ui.separator();
            }
            if ui.button("Neue Sammlung …").clicked() {
                acts.push(Action::NewCollection(Some(id.clone())));
                ui.close();
            }
        });
        ui.separator();
        if web_on {
            item(ui, "Anderes Cover suchen", Action::NextImg(id.clone(), Kind::Tile), acts);
            item(ui, "Anderes Hintergrundbild suchen", Action::NextImg(id.clone(), Kind::Hero), acts);
        }
        item(ui, "Eigenes Cover wählen …", Action::PickFile(id.clone(), Kind::Tile), acts);
        item(ui, "Eigenes Hintergrundbild wählen …", Action::PickFile(id.clone(), Kind::Hero), acts);
        if custom_img {
            item(ui, "Bilder zurücksetzen", Action::ResetImg(id.clone()), acts);
        }
        ui.separator();
        if g.install_dir.is_some() {
            item(ui, "Spielordner öffnen", Action::OpenFolder(id.clone()), acts);
        }
        if cfg!(windows) && !g.target.is_empty() {
            item(ui, "Desktop-Verknüpfung erstellen", Action::Shortcut(id.clone()), acts);
        }
        if data::store_page(g).is_some() {
            item(ui, "Im Store öffnen", Action::StorePage(id.clone()), acts);
        }
        item(ui, "Umbenennen …", Action::Rename(id.clone()), acts);
        if g.store == Store::Custom {
            item(ui, "Aus dem Launcher entfernen", Action::Remove(id), acts);
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.settings.save();
    }
}

fn most_recent(s: &Settings, games: &[Game]) -> Option<String> {
    s.last_played.iter().filter(|(id, _)| games.iter().any(|g| &g.id == *id)).max_by(|a, b| a.1.cmp(b.1)).map(|(id, _)| id.clone())
}

// ---------------------------------------------------------------- Stil

fn setup_style(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let mut load = |name: &str, paths: &[&str]| -> bool {
        for p in paths {
            if let Ok(b) = std::fs::read(p) {
                fonts.font_data.insert(name.into(), Arc::new(FontData::from_owned(b)));
                return true;
            }
        }
        false
    };
    let r = load(
        "r",
        &["C:\\Windows\\Fonts\\segoeui.ttf", "/System/Library/Fonts/Supplemental/Arial.ttf", "/usr/share/fonts/opentype/inter/Inter-Regular.otf"],
    );
    let s = load(
        "s",
        &[
            "C:\\Windows\\Fonts\\seguisb.ttf",
            "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
            "/usr/share/fonts/opentype/inter/Inter-SemiBold.otf",
        ],
    );
    let b = load(
        "b",
        &["C:\\Windows\\Fonts\\segoeuib.ttf", "/System/Library/Fonts/Supplemental/Arial Black.ttf", "/usr/share/fonts/opentype/inter/Inter-Bold.otf"],
    );
    let sym = load("sym", &["C:\\Windows\\Fonts\\seguisym.ttf", "/System/Library/Fonts/Apple Symbols.ttf"]);
    let base = fonts.families[&FontFamily::Proportional].clone();
    let fam = |first: &[(&str, bool)]| -> Vec<String> {
        let mut v: Vec<String> = first.iter().filter(|(_, ok)| *ok).map(|(n, _)| n.to_string()).collect();
        if sym {
            v.push("sym".into());
        }
        v.extend(base.iter().cloned());
        v
    };
    let prop = fam(&[("r", r)]);
    let semi_f = fam(&[("s", s), ("b", b), ("r", r)]);
    let bold_f = fam(&[("b", b), ("s", s), ("r", r)]);
    fonts.families.insert(FontFamily::Proportional, prop);
    fonts.families.insert(FontFamily::Name("semi".into()), semi_f);
    fonts.families.insert(FontFamily::Name("bold".into()), bold_f);
    ctx.set_fonts(fonts);

    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = SURFACE2;
    v.window_stroke = Stroke::new(1.0, SURFACE3);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(8);
    v.window_shadow = Shadow { offset: [0, 10], blur: 30, spread: 0, color: Color32::from_black_alpha(120) };
    v.popup_shadow = Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(110) };
    v.extreme_bg_color = BG;
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = ACCENT.gamma_multiply(0.6);
    v.selection.stroke = Stroke::new(1.0, TEXT);
    v.text_cursor.stroke = Stroke::new(2.0, ACCENT_HI);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, MUTED);
    v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    v.widgets.inactive.bg_fill = SURFACE3;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.hovered.weak_bg_fill = SURFACE3;
    v.widgets.hovered.bg_fill = SURFACE3;
    v.widgets.hovered.bg_stroke = Stroke::NONE;
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.active.weak_bg_fill = ACCENT;
    v.widgets.active.bg_fill = ACCENT;
    v.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    v.widgets.open.weak_bg_fill = SURFACE3;
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = CornerRadius::same(5);
    }
    ctx.set_visuals(v);
    ctx.all_styles_mut(|st| {
        st.spacing.button_padding = vec2(12.0, 7.0);
        st.spacing.item_spacing = vec2(8.0, 4.0);
        st.spacing.menu_margin = egui::Margin::same(6);
        st.text_styles.insert(egui::TextStyle::Button, reg(14.0));
        st.text_styles.insert(egui::TextStyle::Body, reg(14.0));
    });
}

// ---------------------------------------------------------------- Zeichen-Helfer

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t).round() as u8
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(lerp_u8(a.r(), b.r(), t), lerp_u8(a.g(), b.g(), t), lerp_u8(a.b(), b.b(), t), lerp_u8(a.a(), b.a(), t))
}

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn grad(p: &Painter, r: Rect, a: Color32, b: Color32, vertical: bool) {
    let mut m = egui::Mesh::default();
    let (tl, tr, br, bl) = if vertical { (a, a, b, b) } else { (a, b, b, a) };
    m.colored_vertex(r.left_top(), tl);
    m.colored_vertex(r.right_top(), tr);
    m.colored_vertex(r.right_bottom(), br);
    m.colored_vertex(r.left_bottom(), bl);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(Shape::mesh(m));
}

/// UV-Ausschnitt für "object-fit: cover"; `anchor_y` 0 = oben, 1 = unten
fn cover_uv(r: Rect, ts: Vec2, anchor_y: f32) -> Rect {
    let (ra, ia) = (r.aspect_ratio(), ts.x / ts.y);
    if ia > ra {
        let w = ra / ia;
        let x0 = (1.0 - w) * 0.5;
        Rect::from_min_max(pos2(x0, 0.0), pos2(x0 + w, 1.0))
    } else {
        let h = ia / ra;
        let y0 = (1.0 - h) * anchor_y;
        Rect::from_min_max(pos2(0.0, y0), pos2(1.0, y0 + h))
    }
}

fn paint_img(p: &Painter, r: Rect, tex: &TextureHandle, anchor_y: f32, radius: u8, tint: Color32) {
    let uv = cover_uv(r, tex.size_vec2(), anchor_y);
    p.add(RectShape::filled(r, CornerRadius::same(radius), tint).with_texture(tex.id(), uv));
}

fn job(text: &str, font: FontId, color: Color32, spacing: f32) -> LayoutJob {
    let mut j = LayoutJob::default();
    j.append(text, 0.0, TextFormat { font_id: font, color, extra_letter_spacing: spacing, ..Default::default() });
    j
}

fn wrapped(p: &Painter, text: &str, font: FontId, color: Color32, max_w: f32, rows: usize) -> Arc<Galley> {
    let mut j = job(text, font, color, 0.0);
    j.wrap = TextWrapping { max_width: max_w, max_rows: rows, break_anywhere: rows == 1, overflow_character: Some('…') };
    p.layout_job(j)
}

fn spaced(p: &Painter, text: &str, font: FontId, color: Color32, sp: f32) -> Arc<Galley> {
    p.layout_job(job(text, font, color, sp))
}

#[derive(Clone, Copy)]
enum Icon {
    Grid,
    Star(bool),
    Clock,
    Plus,
    Refresh,
    Gear,
    Search,
    Play,
    Dots,
    Close,
    Max,
    Restore,
    Min,
    Image,
    Chart,
    Folder,
    Download,
}

fn icon(p: &Painter, ic: Icon, c: Pos2, s: f32, col: Color32) {
    let st = Stroke::new((s / 11.0).max(1.3), col);
    let h = s / 2.0;
    match ic {
        Icon::Grid => {
            let q = s * 0.36;
            for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let cc = c + vec2(dx * (q / 2.0 + s * 0.06), dy * (q / 2.0 + s * 0.06));
                p.rect_stroke(Rect::from_center_size(cc, Vec2::splat(q)), CornerRadius::same(2), st, StrokeKind::Middle);
            }
        }
        Icon::Star(fill) => {
            let pts: Vec<Pos2> = (0..10)
                .map(|i| {
                    let a = -PI / 2.0 + i as f32 * PI / 5.0;
                    let rr = if i % 2 == 0 { h } else { h * 0.45 };
                    c + vec2(a.cos() * rr, a.sin() * rr + h * 0.06)
                })
                .collect();
            if fill {
                let mut m = egui::Mesh::default();
                m.colored_vertex(c + vec2(0.0, h * 0.06), col);
                for &pt in &pts {
                    m.colored_vertex(pt, col);
                }
                for i in 0..10u32 {
                    m.add_triangle(0, i + 1, (i + 1) % 10 + 1);
                }
                p.add(Shape::mesh(m));
            } else {
                p.add(Shape::closed_line(pts, st));
            }
        }
        Icon::Clock => {
            p.circle_stroke(c, h * 0.9, st);
            p.line_segment([c, c + vec2(0.0, -h * 0.5)], st);
            p.line_segment([c, c + vec2(h * 0.38, h * 0.2)], st);
        }
        Icon::Plus => {
            p.line_segment([c + vec2(-h * 0.75, 0.0), c + vec2(h * 0.75, 0.0)], st);
            p.line_segment([c + vec2(0.0, -h * 0.75), c + vec2(0.0, h * 0.75)], st);
        }
        Icon::Refresh => {
            let r = h * 0.78;
            let pts: Vec<Pos2> = (0..=24)
                .map(|i| {
                    let a = (40.0 + i as f32 * 280.0 / 24.0).to_radians();
                    c + vec2(a.cos() * r, a.sin() * r)
                })
                .collect();
            let end = *pts.last().unwrap();
            p.add(Shape::line(pts, st));
            let a = 320f32.to_radians();
            let tangent = vec2(-a.sin(), a.cos());
            let normal = vec2(a.cos(), a.sin());
            let tip = end + tangent * (h * 0.45);
            p.add(Shape::convex_polygon(vec![tip, end + normal * (h * 0.32), end - normal * (h * 0.32)], col, Stroke::NONE));
        }
        Icon::Gear => {
            let pts: Vec<Pos2> = (0..48)
                .map(|i| {
                    let a = i as f32 / 48.0 * 2.0 * PI;
                    let rr = if (i / 3) % 2 == 0 { h * 0.92 } else { h * 0.68 };
                    c + vec2(a.cos() * rr, a.sin() * rr)
                })
                .collect();
            p.add(Shape::closed_line(pts, st));
            p.circle_stroke(c, h * 0.3, st);
        }
        Icon::Search => {
            let cc = c + vec2(-h * 0.15, -h * 0.15);
            p.circle_stroke(cc, h * 0.55, st);
            p.line_segment([cc + vec2(h * 0.4, h * 0.4), c + vec2(h * 0.8, h * 0.8)], st);
        }
        Icon::Play => {
            p.add(Shape::convex_polygon(
                vec![c + vec2(-h * 0.55, -h * 0.75), c + vec2(h * 0.8, 0.0), c + vec2(-h * 0.55, h * 0.75)],
                col,
                Stroke::NONE,
            ));
        }
        Icon::Dots => {
            for dx in [-1.0, 0.0, 1.0] {
                p.circle_filled(c + vec2(dx * h * 0.6, 0.0), s / 11.0 + 0.6, col);
            }
        }
        Icon::Close => {
            p.line_segment([c + vec2(-h * 0.5, -h * 0.5), c + vec2(h * 0.5, h * 0.5)], st);
            p.line_segment([c + vec2(-h * 0.5, h * 0.5), c + vec2(h * 0.5, -h * 0.5)], st);
        }
        Icon::Max => {
            p.rect_stroke(Rect::from_center_size(c, Vec2::splat(h)), CornerRadius::same(1), st, StrokeKind::Middle);
        }
        Icon::Restore => {
            let q = h * 0.8;
            p.rect_stroke(Rect::from_center_size(c + vec2(-h * 0.12, h * 0.12), Vec2::splat(q)), CornerRadius::same(1), st, StrokeKind::Middle);
            p.line_segment([c + vec2(-h * 0.22, -h * 0.5), c + vec2(h * 0.5, -h * 0.5)], st);
            p.line_segment([c + vec2(h * 0.5, -h * 0.5), c + vec2(h * 0.5, h * 0.22)], st);
        }
        Icon::Min => {
            p.line_segment([c + vec2(-h * 0.5, 0.0), c + vec2(h * 0.5, 0.0)], st);
        }
        Icon::Image => {
            let r = Rect::from_center_size(c, vec2(s * 0.9, s * 0.72));
            p.rect_stroke(r, CornerRadius::same(2), st, StrokeKind::Middle);
            p.circle_filled(r.left_top() + vec2(s * 0.24, s * 0.22), s * 0.08, col);
            p.add(Shape::line(
                vec![
                    r.left_bottom() + vec2(s * 0.08, -s * 0.08),
                    r.center() + vec2(-s * 0.05, s * 0.02),
                    r.right_bottom() + vec2(-s * 0.08, -s * 0.08),
                ],
                st,
            ));
        }
        Icon::Chart => {
            let base = c.y + h * 0.75;
            for (i, hh) in [0.5f32, 1.1, 0.8].iter().enumerate() {
                let x = c.x + (i as f32 - 1.0) * h * 0.62;
                p.line_segment([pos2(x, base), pos2(x, base - h * hh)], Stroke::new(st.width * 1.6, col));
            }
        }
        Icon::Folder => {
            let r = Rect::from_center_size(c + vec2(0.0, h * 0.08), vec2(s * 0.9, s * 0.66));
            p.add(Shape::closed_line(
                vec![
                    r.left_bottom(),
                    r.left_top(),
                    r.left_top() + vec2(s * 0.3, 0.0),
                    r.left_top() + vec2(s * 0.38, s * 0.1),
                    r.right_top() + vec2(0.0, s * 0.1),
                    r.right_bottom(),
                ],
                st,
            ));
        }
        Icon::Download => {
            p.line_segment([c + vec2(0.0, -h * 0.75), c + vec2(0.0, h * 0.35)], st);
            p.line_segment([c + vec2(-h * 0.4, -h * 0.05), c + vec2(0.0, h * 0.35)], st);
            p.line_segment([c + vec2(h * 0.4, -h * 0.05), c + vec2(0.0, h * 0.35)], st);
            p.line_segment([c + vec2(-h * 0.7, h * 0.75), c + vec2(h * 0.7, h * 0.75)], st);
        }
    }
}

fn wordmark(p: &Painter, left_center: Pos2, size: f32) -> f32 {
    let g = p.layout_no_wrap("nicolaj".into(), bold(size), TEXT);
    let top = left_center.y - g.size().y / 2.0;
    let w = g.size().x;
    p.galley(pos2(left_center.x, top), g, TEXT);
    p.rect_filled(
        Rect::from_min_size(pos2(left_center.x + w + size * 0.12, left_center.y - size * 0.44), vec2(size * 0.15, size * 0.9)),
        CornerRadius::same(1),
        ACCENT,
    );
    w + size * 0.3
}

/// Eigener Schalter (an/aus)
fn toggle(ui: &mut Ui, on: &mut bool) -> egui::Response {
    let (r, mut resp) = ui.allocate_exact_size(vec2(40.0, 22.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, 0.15);
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::same(11), lerp_color(SURFACE3, ACCENT, t));
    let x = egui::lerp(r.left() + 11.0..=r.right() - 11.0, t);
    p.circle_filled(pos2(x, r.center().y), 8.0, Color32::WHITE);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Knopf mit optionalem Icon. `fill` = gefüllt in dieser Farbe, sonst Outline.
fn button(ui: &mut Ui, r: Rect, id: Id, label: &str, ic: Option<Icon>, fill: Option<Color32>, size: f32) -> egui::Response {
    let resp = ui.interact(r, id, Sense::click());
    let hov = ui.ctx().animate_bool_with_time(id, resp.hovered(), 0.12);
    let rr = if resp.is_pointer_button_down_on() { r.shrink(1.0) } else { r };
    let p = ui.painter();
    match fill {
        Some(c) => {
            p.rect_filled(rr, CornerRadius::same(6), lerp_color(c, lerp_color(c, Color32::WHITE, 0.18), hov));
        }
        None => {
            p.rect_filled(
                rr,
                CornerRadius::same(6),
                lerp_color(Color32::from_rgba_unmultiplied(20, 23, 29, 200), Color32::from_rgba_unmultiplied(44, 50, 62, 230), hov),
            );
            p.rect_stroke(rr, CornerRadius::same(6), Stroke::new(1.0, Color32::from_white_alpha(28 + (30.0 * hov) as u8)), StrokeKind::Inside);
        }
    }
    let fg = if fill.is_some() { Color32::WHITE } else { TEXT };
    let g = if label.is_empty() { None } else { Some(spaced(p, label, bold(size), fg, 1.2)) };
    let isz = size * 1.05;
    let gap = if g.is_some() && ic.is_some() { 10.0 } else { 0.0 };
    let total = g.as_ref().map(|g| g.size().x).unwrap_or(0.0) + ic.map(|_| isz).unwrap_or(0.0) + gap;
    let mut x = rr.center().x - total / 2.0;
    if let Some(i) = ic {
        icon(p, i, pos2(x + isz / 2.0, rr.center().y), isz, fg);
        x += isz + gap;
    }
    if let Some(g) = g {
        p.galley(pos2(x, rr.center().y - g.size().y / 2.0), g, fg);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

// ---------------------------------------------------------------- Oberfläche

impl eframe::App for App {
    /// Läuft auch bei verstecktem Fenster (Tray): Spielzeit, Tray-Klicks, Scan- und Update-Ergebnisse
    fn logic(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        let now = ctx.input(|i| i.time);
        if let Ok(scan) = self.scan_rx.try_recv() {
            let announce = !self.games.is_empty();
            self.apply_scan(scan, ctx, announce);
        }
        while let Ok(u) = self.upd_rx.try_recv() {
            self.upd = u;
        }
        self.news.pump();

        // Spielzeit
        let mut changed = false;
        while let Ok(t) = self.tracker.rx.try_recv() {
            let day = day_key(today());
            let stamp = chrono::Local::now().to_rfc3339();
            for id in &t.running {
                self.settings.add_playtime(id, t.secs, &day);
                self.settings.last_played.insert(id.clone(), stamp.clone());
                if !self.running.contains(id) {
                    let by_us = self.launching.as_ref().is_some_and(|(l, t0)| l == id && now - t0 < 180.0);
                    if !by_us {
                        *self.settings.launch_count.entry(id.clone()).or_default() += 1;
                    }
                    changed = true;
                }
            }
            let new: HashSet<String> = t.running.into_iter().collect();
            if new != self.running {
                changed = true;
            }
            if !new.is_empty() {
                self.mark_dirty(now);
            }
            self.running = new;
        }
        if changed {
            self.settings.save();
            self.dirty_since = None;
            self.refresh_tray();
        } else if self.dirty_since.is_some_and(|t| now - t > 60.0) {
            self.settings.save();
            self.dirty_since = None;
        }

        // Tray / Hotkey
        let msgs: Vec<tray::Msg> = self.tray.as_ref().map(|t| t.rx.try_iter().collect()).unwrap_or_default();
        for m in msgs {
            match m {
                tray::Msg::Show => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                tray::Msg::Quit => {
                    self.quitting = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                tray::Msg::Play(id) => self.actions.push(Action::Play(id)),
            }
        }
        // Schließen → in den Tray
        if ctx.input(|i| i.viewport().close_requested()) {
            if !self.quitting && self.tray.is_some() && self.settings.close_to_tray {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            } else {
                self.settings.save();
            }
        }
        self.run_actions(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _f: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.imgs.pump(&ctx);
        let vis = self.visible();
        if self.view != View::Stats {
            if let Some(sel) = &self.selected {
                if !vis.is_empty() && !vis.iter().any(|&i| &self.games[i].id == sel) {
                    self.selected = Some(self.games[vis[0]].id.clone());
                }
            } else if let Some(&i) = vis.first() {
                self.selected = Some(self.games[i].id.clone());
            }
        }
        self.keys(&ctx, &vis);
        self.update_accent(&ctx);

        self.sidebar(ui);
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG)).show(ui, |ui| {
            let r = ui.max_rect();
            if self.view == View::Stats {
                self.stats(ui, r);
                return;
            }
            if self.games.is_empty() {
                self.empty_library(ui, r);
                return;
            }
            let hero_h = (r.height() * 0.5).clamp(320.0, 500.0);
            let hero_r = Rect::from_min_size(r.min, vec2(r.width(), hero_h));
            self.hero(ui, hero_r);
            self.grid(ui, Rect::from_min_max(pos2(r.left(), hero_r.bottom()), r.max), &vis);
        });
        if self.games.is_empty() || self.view == View::Stats {
            let r = ctx.content_rect();
            self.window_buttons(ui, Rect::from_min_max(pos2(r.left() + SIDE_W, r.top()), r.max));
        }
        self.dialogs(&ctx);
        self.paint_toast(&ctx);
        self.resize_edges(ui);
        self.run_actions(&ctx);
    }
}

impl App {
    fn update_accent(&mut self, ctx: &egui::Context) {
        let target = if !self.settings.cover_colors {
            ACCENT
        } else {
            self.selected
                .clone()
                .and_then(|id| self.game(&id))
                .and_then(|g| self.imgs.color(&self.chain(&g, Kind::Hero), HERO_W).or_else(|| self.imgs.color(&self.chain(&g, Kind::Tile), TILE_W)))
                .map(rgb)
                .unwrap_or(ACCENT)
        };
        if target != self.accent {
            let dt = ctx.input(|i| i.stable_dt).min(0.1);
            let k = 1.0 - (-dt * 8.0).exp();
            let next = lerp_color(self.accent, target, k);
            self.accent = if next == self.accent { target } else { next };
            ctx.request_repaint();
        }
    }

    fn keys(&mut self, ctx: &egui::Context, vis: &[usize]) {
        let search_id = Id::unique("search");
        let modal = self.settings_open || self.prompt.is_some() || egui::Popup::is_any_open(ctx) || ctx.any_popup_open();
        let search_focused = ctx.memory(|m| m.has_focus(search_id));
        let pos = self.selected.as_ref().and_then(|s| vis.iter().position(|&i| &self.games[i].id == s));
        let mut mv: i64 = 0;
        let mut play = false;
        let mut f5 = false;
        let mut focus_search = false;
        let mut blur_search = false;
        let mut clear_search = false;
        ctx.input_mut(|i| {
            // Achtung: hier keine ctx.memory_mut-Aufrufe (gleiche Sperre → Hänger)
            if i.consume_key(Modifiers::COMMAND, Key::F) {
                focus_search = true;
            }
            if modal {
                return;
            }
            if i.consume_key(Modifiers::NONE, Key::F5) {
                f5 = true;
            }
            if i.key_pressed(Key::Escape) {
                clear_search = true;
                blur_search = true;
            }
            if search_focused {
                if i.consume_key(Modifiers::NONE, Key::Enter) || i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                    blur_search = true;
                }
                return;
            }
            let cols = self.cols.max(1) as i64;
            if i.consume_key(Modifiers::NONE, Key::ArrowRight) {
                mv = 1;
            }
            if i.consume_key(Modifiers::NONE, Key::ArrowLeft) {
                mv = -1;
            }
            if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                mv = cols;
            }
            if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
                mv = -cols;
            }
            if i.consume_key(Modifiers::NONE, Key::Enter) {
                play = true;
            }
        });
        if focus_search {
            if self.view == View::Stats {
                self.view = View::All;
            }
            ctx.memory_mut(|m| m.request_focus(search_id));
        }
        if blur_search {
            ctx.memory_mut(|m| m.surrender_focus(search_id));
        }
        if clear_search {
            self.search.clear();
        }
        if f5 {
            self.imgs.retry_failed();
            self.start_scan(ctx);
        }
        if self.view == View::Stats {
            return;
        }
        if mv != 0 && !vis.is_empty() {
            let p = pos.map(|p| p as i64).unwrap_or(0);
            let np = (p + mv).clamp(0, vis.len() as i64 - 1) as usize;
            self.selected = Some(self.games[vis[np]].id.clone());
            self.scroll_to_sel = true;
        }
        if play {
            if let Some(id) = self.selected.clone() {
                self.actions.push(Action::Play(id));
            }
        }
    }

    fn drag_zone(&self, ui: &mut Ui, r: Rect, name: &str) {
        let ctx = ui.ctx().clone();
        let resp = ui.interact(r, Id::unique(name), Sense::click_and_drag());
        if resp.drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if resp.double_clicked() {
            let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
        }
    }

    // ------------------------------------------------ Seitenleiste

    fn sidebar(&mut self, root: &mut Ui) {
        let ctx = root.ctx().clone();
        egui::Panel::left("side").exact_size(SIDE_W).resizable(false).frame(egui::Frame::new().fill(SURFACE)).show(root, |ui| {
            let full = ui.max_rect();
            let p = ui.painter().clone();
            p.line_segment([full.right_top(), full.right_bottom()], Stroke::new(1.0, BORDER));
            self.drag_zone(ui, Rect::from_min_size(full.min, vec2(full.width(), 70.0)), "side_drag");

            let x = full.left() + 24.0;
            wordmark(&p, pos2(x, full.top() + 30.0), 23.0);
            let sub = spaced(&p, "ALLET WAT MAN BROCHT", semi(9.5), FAINT, 1.6);
            p.galley(pos2(x + 1.0, full.top() + 48.0), sub, FAINT);

            let sr = Rect::from_min_size(pos2(full.left() + 16.0, full.top() + 78.0), vec2(full.width() - 32.0, 38.0));
            self.search_box(ui, sr);

            // unten: Update-Hinweis + Knöpfe
            let bottom_top = full.bottom() - 16.0 - 38.0 * 3.0;
            let show_banner = matches!(self.upd, Upd::Available(_));
            let banner_h = if show_banner { 62.0 } else { 0.0 };
            if show_banner {
                let br = Rect::from_min_size(pos2(full.left() + 12.0, bottom_top - 12.0 - banner_h + 4.0), vec2(full.width() - 24.0, banner_h - 8.0));
                let resp = ui.interact(br, Id::unique("upd_banner"), Sense::click());
                let h = ctx.animate_bool_with_time(resp.id, resp.hovered(), 0.12);
                p.rect_filled(br, CornerRadius::same(8), lerp_color(ACCENT.gamma_multiply(0.18), ACCENT.gamma_multiply(0.28), h));
                p.rect_stroke(br, CornerRadius::same(8), Stroke::new(1.0, ACCENT.gamma_multiply(0.6)), StrokeKind::Inside);
                icon(&p, Icon::Download, pos2(br.left() + 22.0, br.center().y), 16.0, ACCENT_HI);
                let (t1, t2) = match &self.upd {
                    Upd::Available(r) => (format!("Update v{}", r.version), "Klicken zum Herunterladen".to_string()),
                    _ => (String::new(), String::new()),
                };
                p.text(pos2(br.left() + 42.0, br.center().y - 9.0), Align2::LEFT_CENTER, t1, semi(13.5), TEXT);
                p.text(pos2(br.left() + 42.0, br.center().y + 10.0), Align2::LEFT_CENTER, t2, reg(12.0), MUTED);
                let notes = match &self.upd {
                    Upd::Available(r) if !r.notes.trim().is_empty() => r.notes.chars().take(600).collect::<String>(),
                    _ => "Neue Version herunterladen".to_string(),
                };
                if resp.on_hover_text(notes).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.install_update(&ctx);
                }
            }

            // Mitte (scrollbar)
            let mid = Rect::from_min_max(pos2(full.left(), sr.bottom() + 12.0), pos2(full.right() - 1.0, bottom_top - 12.0 - banner_h));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(mid));
            egui::ScrollArea::vertical()
                .id_salt("side_scroll")
                .auto_shrink([false, false])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                .show(&mut child, |ui| self.side_lists(ui));
            if mid.height() > 0.0 {
                grad(&p, Rect::from_min_size(pos2(mid.left(), mid.bottom() - 16.0), vec2(mid.width(), 16.0)), Color32::TRANSPARENT, SURFACE, true);
            }

            p.line_segment([pos2(full.left() + 20.0, bottom_top - 6.0), pos2(full.right() - 20.0, bottom_top - 6.0)], Stroke::new(1.0, BORDER));
            let mut by = bottom_top;
            let bottom = [(Icon::Plus, "Spiel hinzufügen", 0), (Icon::Refresh, "Neu scannen", 1), (Icon::Gear, "Einstellungen", 2)];
            for (ic, name, k) in bottom {
                let r = Rect::from_min_size(pos2(full.left() + 12.0, by), vec2(full.width() - 24.0, 36.0));
                let label = if k == 1 && self.scanning { "Scanne …" } else { name };
                let resp = nav_item(ui, r, name, NavIcon::Icon(ic), label, None, k == 2 && self.settings_open, false);
                if resp.clicked() {
                    match k {
                        0 => self.add_custom(&ctx),
                        1 => {
                            self.imgs.retry_failed();
                            self.start_scan(&ctx);
                        }
                        _ => {
                            self.settings_open = true;
                            self.cache_bytes = imgs::cache_size();
                        }
                    }
                }
                if k == 1 {
                    resp.on_hover_text("F5");
                }
                by += 38.0;
            }
        });
    }

    fn side_lists(&mut self, ui: &mut Ui) {
        let w = ui.available_width();
        let row = |ui: &mut Ui| -> Rect {
            let (r, _) = ui.allocate_exact_size(vec2(w, 38.0), Sense::hover());
            Rect::from_min_size(pos2(r.left() + 12.0, r.top() + 1.0), vec2(w - 24.0, 36.0))
        };
        let section = |ui: &mut Ui, t: &str| -> Rect {
            let (r, _) = ui.allocate_exact_size(vec2(w, 32.0), Sense::hover());
            let g = spaced(ui.painter(), t, semi(10.5), FAINT, 1.4);
            ui.painter().galley(pos2(r.left() + 24.0, r.bottom() - 8.0 - g.size().y), g, FAINT);
            r
        };
        ui.add_space(4.0);
        section(ui, "BIBLIOTHEK");
        let lib = [
            (Icon::Grid, "Alle Spiele", View::All),
            (Icon::Star(false), "Favoriten", View::Fav),
            (Icon::Clock, "Zuletzt gespielt", View::Recent),
            (Icon::Chart, "Statistik", View::Stats),
        ];
        for (ic, name, v) in lib {
            let n = if v == View::Stats { None } else { Some(self.count(v)) };
            let r = row(ui);
            if nav_item(ui, r, name, NavIcon::Icon(ic), name, n, self.view == v, false).clicked() {
                self.view = v;
                self.scroll_to_sel = true;
            }
        }
        let stores: Vec<(Store, usize)> = Store::ALL.iter().map(|&s| (s, self.count(View::Store(s)))).filter(|(_, n)| *n > 0).collect();
        if !stores.is_empty() {
            ui.add_space(8.0);
            section(ui, "PLATTFORMEN");
            for (s, n) in stores {
                let r = row(ui);
                if nav_item(ui, r, s.label(), NavIcon::Dot(rgb(s.dot())), s.label(), Some(n), self.view == View::Store(s), false).clicked() {
                    self.view = View::Store(s);
                    self.scroll_to_sel = true;
                }
            }
        }
        ui.add_space(8.0);
        let sec = section(ui, "SAMMLUNGEN");
        let pr = Rect::from_center_size(pos2(sec.right() - 26.0, sec.bottom() - 14.0), Vec2::splat(24.0));
        let presp = ui.interact(pr, Id::unique("new_coll"), Sense::click());
        if presp.hovered() {
            ui.painter().rect_filled(pr, CornerRadius::same(5), SURFACE3);
        }
        icon(ui.painter(), Icon::Plus, pr.center(), 13.0, if presp.hovered() { TEXT } else { FAINT });
        if presp.on_hover_text("Neue Sammlung").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.actions.push(Action::NewCollection(None));
        }
        if self.settings.collections.is_empty() {
            let r = row(ui);
            if nav_item(ui, r, "coll_empty", NavIcon::Icon(Icon::Plus), "Neue Sammlung", None, false, true).clicked() {
                self.actions.push(Action::NewCollection(None));
            }
        }
        let cols: Vec<(String, usize)> = self.settings.collections.iter().map(|c| (c.name.clone(), c.games.len())).collect();
        for (i, (name, n)) in cols.iter().enumerate() {
            let r = row(ui);
            let resp = nav_item(ui, r, &format!("coll{i}"), NavIcon::Icon(Icon::Folder), name, Some(*n), self.view == View::Collection(i), false);
            if resp.clicked() {
                self.view = View::Collection(i);
                self.scroll_to_sel = true;
            }
            resp.context_menu(|ui| {
                ui.set_min_width(180.0);
                if ui.button("Umbenennen …").clicked() {
                    self.actions.push(Action::RenameCollection(i));
                    ui.close();
                }
                if ui.button("Löschen").clicked() {
                    self.actions.push(Action::DeleteCollection(i));
                    ui.close();
                }
            });
        }
        ui.add_space(16.0);
    }

    fn search_box(&mut self, ui: &mut Ui, r: Rect) {
        let id = Id::unique("search");
        let focused = ui.ctx().memory(|m| m.has_focus(id));
        let p = ui.painter();
        p.rect_filled(r, CornerRadius::same(7), BG);
        p.rect_stroke(r, CornerRadius::same(7), Stroke::new(1.0, if focused { ACCENT } else { BORDER }), StrokeKind::Inside);
        icon(p, Icon::Search, pos2(r.left() + 18.0, r.center().y), 14.0, if focused { TEXT } else { FAINT });
        let reserve = if self.search.is_empty() && !focused { 66.0 } else { 36.0 };
        let tr = Rect::from_min_max(pos2(r.left() + 34.0, r.top() + 9.0), pos2(r.right() - reserve, r.bottom() - 9.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(tr));
        let resp = child.add_sized(
            tr.size(),
            egui::TextEdit::singleline(&mut self.search)
                .id(id)
                .frame(egui::Frame::NONE)
                .font(reg(14.0))
                .hint_text(egui::RichText::new("Spiel suchen").color(FAINT))
                .text_color(TEXT),
        );
        if resp.changed() && self.view == View::Stats {
            self.view = View::All;
        }
        if !self.search.is_empty() {
            let cr = Rect::from_center_size(pos2(r.right() - 18.0, r.center().y), Vec2::splat(22.0));
            let resp = ui.interact(cr, Id::unique("search_clear"), Sense::click());
            if resp.hovered() {
                ui.painter().circle_filled(cr.center(), 10.0, SURFACE3);
            }
            icon(ui.painter(), Icon::Close, cr.center(), 14.0, MUTED);
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.search.clear();
            }
        } else if !focused {
            let k = ui.painter().layout_no_wrap("Strg F".into(), reg(11.0), FAINT);
            let kr = Rect::from_min_size(pos2(r.right() - 12.0 - k.size().x - 10.0, r.center().y - 10.0), vec2(k.size().x + 10.0, 20.0));
            ui.painter().rect_stroke(kr, CornerRadius::same(4), Stroke::new(1.0, BORDER), StrokeKind::Inside);
            ui.painter().galley(pos2(kr.left() + 5.0, kr.center().y - k.size().y / 2.0), k, FAINT);
        }
    }

    // ------------------------------------------------ Hero

    fn window_buttons(&mut self, ui: &mut Ui, area: Rect) {
        let ctx = ui.ctx().clone();
        let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let mut rx = area.right();
        for kind in 0..3 {
            let r = Rect::from_min_size(pos2(rx - 46.0, area.top()), vec2(46.0, 36.0));
            rx -= 46.0;
            let resp = ui.interact(r, Id::unique(("wb", kind)), Sense::click());
            let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Middle, Id::unique("wbl")));
            if resp.hovered() {
                p.rect_filled(r, CornerRadius::ZERO, if kind == 0 { Color32::from_rgb(196, 43, 28) } else { Color32::from_white_alpha(22) });
            }
            let ic = match kind {
                0 => Icon::Close,
                1 if max => Icon::Restore,
                1 => Icon::Max,
                _ => Icon::Min,
            };
            icon(&p, ic, r.center(), 16.0, TEXT);
            let tip = match kind {
                0 if self.tray.is_some() && self.settings.close_to_tray => "In den Tray (läuft weiter)",
                0 => "Schließen",
                1 => "Maximieren",
                _ => "Minimieren",
            };
            let resp = resp.on_hover_text(tip);
            if resp.clicked() {
                match kind {
                    0 => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                    1 => ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!max)),
                    _ => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
                }
            }
        }
    }

    fn hero(&mut self, ui: &mut Ui, r: Rect) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let g = self.selected.clone().and_then(|id| self.game(&id));
        self.drag_zone(ui, Rect::from_min_size(r.min, vec2(r.width() - 140.0, 40.0)), "hero_drag");
        let p = ui.painter().with_clip_rect(r);
        p.rect_filled(r, CornerRadius::ZERO, BG);

        let Some(g) = g else {
            self.window_buttons(ui, r);
            return;
        };

        // Bild mit Überblendung
        let hero_chain = self.chain(&g, Kind::Hero);
        let tex = match self.imgs.get(&hero_chain, HERO_W) {
            Look::Ready(t) => Some(t),
            Look::Missing => self.imgs.peek(&self.chain(&g, Kind::Tile), TILE_W),
            Look::Loading => None,
        };
        if self.hero_cur.as_ref().map(|t| t.id()) != tex.as_ref().map(|t| t.id()) {
            self.hero_prev = self.hero_cur.take();
            self.hero_cur = tex;
            self.hero_t0 = now;
        }
        let t = (((now - self.hero_t0) / 0.35) as f32).clamp(0.0, 1.0);
        let t = 1.0 - (1.0 - t).powi(3);
        if t < 1.0 {
            ctx.request_repaint();
        }
        let (a, b) = g.store.colors();
        if self.hero_cur.is_none() || t < 1.0 {
            grad(&p, r, rgb(a), rgb(b), true);
            let ch = g.name.chars().next().unwrap_or('?').to_uppercase().to_string();
            p.text(pos2(r.right() - r.width() * 0.2, r.center().y), Align2::CENTER_CENTER, ch, bold(r.height() * 0.9), Color32::from_white_alpha(10));
        }
        if t < 1.0 {
            if let Some(pv) = &self.hero_prev {
                let alpha = if self.hero_cur.is_some() { 1.0 } else { 1.0 - t };
                paint_img(&p, r, pv, 0.2, 0, Color32::from_white_alpha((alpha * 255.0) as u8));
            }
        }
        if let Some(c) = &self.hero_cur {
            paint_img(&p, r, c, 0.2, 0, Color32::from_white_alpha((t * 255.0) as u8));
        }

        // Verläufe für Lesbarkeit
        grad(
            &p,
            Rect::from_min_max(r.left_top(), pos2(r.left() + r.width() * 0.7, r.bottom())),
            Color32::from_black_alpha(205),
            Color32::TRANSPARENT,
            false,
        );
        grad(&p, Rect::from_min_max(pos2(r.left(), r.bottom() - r.height() * 0.62), r.right_bottom()), Color32::TRANSPARENT, BG, true);
        grad(&p, Rect::from_min_max(r.left_top(), pos2(r.right(), r.top() + 90.0)), Color32::from_black_alpha(110), Color32::TRANSPARENT, true);

        // News rechts (nur Steam-Spiele, breites Fenster)
        let news: Vec<news::Item> = match (&g.steam_id, r.width() >= 960.0) {
            (Some(app), true) => self.news.get(app, &ctx).map(|v| v.to_vec()).unwrap_or_default(),
            _ => vec![],
        };
        let news_w = if news.is_empty() { 0.0 } else { 300.0 };

        // Texte
        let left = r.left() + 48.0;
        let btn_h = 52.0;
        let btn_top = r.bottom() - 36.0 - btn_h;
        let meta = self.meta_text(&g.id);
        let mg = p.layout_no_wrap(meta, reg(14.5), MUTED);
        let meta_y = btn_top - 22.0 - mg.size().y;
        p.galley(pos2(left, meta_y), mg, MUTED);
        let tsize = (r.width() / 17.0).clamp(34.0, 58.0);
        let title_w = (r.width() - 96.0 - if news_w > 0.0 { news_w + 48.0 } else { r.width() * 0.3 }).clamp(300.0, 820.0);
        let title = wrapped(&p, &g.name, bold(tsize), TEXT, title_w, 2);
        let title_y = meta_y - 8.0 - title.size().y;
        p.galley(pos2(left - 2.0, title_y), title, TEXT);
        let chip = spaced(&p, g.store.short(), semi(11.5), MUTED, 1.6);
        let cy = title_y - 14.0 - chip.size().y / 2.0;
        p.circle_filled(pos2(left + 4.0, cy), 4.0, rgb(g.store.dot()));
        let chip_w = chip.size().x;
        p.galley(pos2(left + 16.0, cy - chip.size().y / 2.0), chip, MUTED);
        let live = self.running.contains(&g.id);
        if live {
            let lx = left + 16.0 + chip_w + 18.0;
            let pulse = ((now * 3.0).sin() as f32 * 0.5 + 0.5) * 0.5 + 0.5;
            p.circle_filled(pos2(lx, cy), 4.0, LIVE.gamma_multiply(pulse));
            let lg = spaced(&p, "LÄUFT GERADE", semi(11.5), LIVE, 1.6);
            p.galley(pos2(lx + 10.0, cy - lg.size().y / 2.0), lg, LIVE);
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }

        // Knöpfe
        let launching = self.launching.as_ref().is_some_and(|(id, t0)| *id == g.id && now - t0 < 4.0);
        if launching {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        let pr = Rect::from_min_size(pos2(left, btn_top), vec2(212.0, btn_h));
        let (label, ic, fill) = if live {
            ("LÄUFT", None, LIVE.gamma_multiply(0.75))
        } else if launching {
            ("WIRD GESTARTET", None, self.accent)
        } else {
            ("SPIELEN", Some(Icon::Play), self.accent)
        };
        if button(ui, pr, Id::unique("play_btn"), label, ic, Some(fill), 17.0).clicked() && !launching && !live {
            self.actions.push(Action::Play(g.id.clone()));
        }
        let fav = self.settings.favorites.contains(&g.id);
        let fr = Rect::from_min_size(pos2(pr.right() + 12.0, btn_top), vec2(btn_h, btn_h));
        if button(ui, fr, Id::unique("fav_btn"), "", Some(Icon::Star(fav)), None, 18.0)
            .on_hover_text(if fav { "Aus Favoriten entfernen" } else { "Zu Favoriten hinzufügen" })
            .clicked()
        {
            self.actions.push(Action::Fav(g.id.clone()));
        }
        if fav {
            icon(ui.painter(), Icon::Star(true), fr.center(), 18.0 * 1.05, ACCENT_HI);
        }
        let mr = Rect::from_min_size(pos2(fr.right() + 12.0, btn_top), vec2(btn_h, btn_h));
        let more = button(ui, mr, Id::unique("more_btn"), "", Some(Icon::Dots), None, 18.0).on_hover_text("Mehr");
        egui::Popup::menu(&more).show(|ui| {
            ui.set_min_width(250.0);
            self.menu_items(ui, &g);
        });

        // Neuigkeiten
        if !news.is_empty() {
            let x = r.right() - 48.0 - news_w;
            let card_h = 62.0;
            let total = news.len() as f32 * (card_h + 8.0) - 8.0;
            let mut y = r.bottom() - 36.0 - total;
            let hg = spaced(&p, "NEUIGKEITEN", semi(10.5), MUTED, 1.4);
            p.galley(pos2(x, y - 24.0), hg, MUTED);
            for (i, n) in news.iter().enumerate() {
                let cr = Rect::from_min_size(pos2(x, y), vec2(news_w, card_h));
                let resp = ui.interact(cr, Id::unique(("news", i)), Sense::click());
                let h = ctx.animate_bool_with_time(resp.id, resp.hovered(), 0.12);
                ui.painter().rect_filled(cr, CornerRadius::same(8), Color32::from_rgba_unmultiplied(12, 14, 18, (170.0 + 50.0 * h) as u8));
                ui.painter().rect_stroke(
                    cr,
                    CornerRadius::same(8),
                    Stroke::new(1.0, Color32::from_white_alpha((16.0 + 30.0 * h) as u8)),
                    StrokeKind::Inside,
                );
                let tg = wrapped(ui.painter(), &n.title, semi(13.0), TEXT, news_w - 28.0, 1);
                ui.painter().galley(pos2(cr.left() + 14.0, cr.top() + 12.0), tg, TEXT);
                let date = chrono::DateTime::from_timestamp(n.date, 0)
                    .map(|d| d.with_timezone(&chrono::Local).format("%d.%m.%Y").to_string())
                    .unwrap_or_default();
                let sub = if n.feed.is_empty() { date } else { format!("{}  ·  {date}", n.feed) };
                let sg = wrapped(ui.painter(), &sub, reg(12.0), FAINT, news_w - 28.0, 1);
                ui.painter().galley(pos2(cr.left() + 14.0, cr.top() + 34.0), sg, FAINT);
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.actions.push(Action::OpenUrl(n.url.clone()));
                }
                y += card_h + 8.0;
            }
        }

        // Anderes Hintergrundbild (für gesuchte Bilder)
        if self.settings.web_images && g.store != Store::Steam && self.hero_cur.is_some() && !self.settings.hero_file.contains_key(&g.id) {
            let hint_r = Rect::from_min_size(pos2(r.right() - 48.0 - 36.0, r.top() + 50.0), vec2(36.0, 36.0));
            let resp = ui.interact(hint_r, Id::unique("hero_img_btn"), Sense::click());
            let h = ctx.animate_bool_with_time(resp.id, resp.hovered(), 0.12);
            ui.painter().rect_filled(hint_r, CornerRadius::same(6), Color32::from_black_alpha((90.0 + 80.0 * h) as u8));
            icon(ui.painter(), Icon::Image, hint_r.center(), 16.0, lerp_color(MUTED, TEXT, h));
            if resp.on_hover_text("Anderes Hintergrundbild suchen").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.actions.push(Action::NextImg(g.id.clone(), Kind::Hero));
            }
        }

        self.window_buttons(ui, r);
    }

    // ------------------------------------------------ Grid

    fn view_title(&self) -> String {
        if !self.search.trim().is_empty() {
            return format!("Suche: „{}“", self.search.trim());
        }
        match self.view {
            View::All => "Alle Spiele".into(),
            View::Fav => "Favoriten".into(),
            View::Recent => "Zuletzt gespielt".into(),
            View::Stats => "Statistik".into(),
            View::Store(s) => s.label().into(),
            View::Collection(i) => self.settings.collections.get(i).map(|c| c.name.clone()).unwrap_or_default(),
        }
    }

    fn grid(&mut self, ui: &mut Ui, r: Rect, vis: &[usize]) {
        let pad = 48.0;
        let p = ui.painter().clone();
        let title = p.layout_no_wrap(self.view_title(), semi(19.0), TEXT);
        let ty = r.top() + 4.0;
        let tw = title.size().x;
        p.galley(pos2(r.left() + pad, ty), title, TEXT);
        let cnt = p.layout_no_wrap(format!("{}", vis.len()), semi(12.0), MUTED);
        let cr = Rect::from_min_size(pos2(r.left() + pad + tw + 10.0, ty + 3.0), vec2(cnt.size().x + 14.0, 20.0));
        p.rect_filled(cr, CornerRadius::same(10), SURFACE2);
        p.galley(pos2(cr.left() + 7.0, cr.center().y - cnt.size().y / 2.0), cnt, MUTED);

        if self.view != View::Recent {
            let opts = [("A–Z", Sort::Name), ("Zuletzt", Sort::Recent), ("Spielzeit", Sort::Playtime)];
            let gals: Vec<_> = opts.iter().map(|(l, _)| p.layout_no_wrap((*l).into(), semi(12.5), MUTED)).collect();
            let w: f32 = gals.iter().map(|g| g.size().x + 24.0).sum::<f32>() + 6.0;
            let sr = Rect::from_min_size(pos2(r.right() - pad - w, ty - 2.0), vec2(w, 30.0));
            p.rect_filled(sr, CornerRadius::same(7), SURFACE);
            p.rect_stroke(sr, CornerRadius::same(7), Stroke::new(1.0, BORDER), StrokeKind::Inside);
            let mut x = sr.left() + 3.0;
            for ((_, s), g) in opts.iter().zip(gals) {
                let seg = Rect::from_min_size(pos2(x, sr.top() + 3.0), vec2(g.size().x + 24.0, 24.0));
                let resp = ui.interact(seg, Id::unique(("sort", *s as u8)), Sense::click());
                let on = self.settings.sort == *s;
                if on {
                    p.rect_filled(seg, CornerRadius::same(5), SURFACE3);
                }
                let col = if on || resp.hovered() { TEXT } else { MUTED };
                p.galley(pos2(seg.left() + 12.0, seg.center().y - g.size().y / 2.0), g, col);
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.settings.sort = *s;
                    self.settings.save();
                }
                x += seg.width();
            }
        }

        let area = Rect::from_min_max(pos2(r.left(), r.top() + 44.0), r.max);
        if vis.is_empty() {
            let (head, sub) = if !self.search.trim().is_empty() {
                ("Keine Treffer".to_string(), format!("Kein Spiel passt zu „{}“.", self.search.trim()))
            } else if self.view == View::Fav {
                ("Noch keine Favoriten".into(), "Markiere ein Spiel mit dem Stern, dann landet es hier.".into())
            } else if self.view == View::Recent {
                ("Noch nichts gespielt".into(), "Gestartete Spiele erscheinen hier.".into())
            } else if matches!(self.view, View::Collection(_)) {
                ("Sammlung ist leer".into(), "Rechtsklick auf ein Spiel → „Zu Sammlung“.".into())
            } else {
                ("Hier ist noch nichts".into(), "Keine Spiele dieser Plattform gefunden.".into())
            };
            let c = area.center() - vec2(0.0, 30.0);
            p.text(c, Align2::CENTER_BOTTOM, head, semi(17.0), TEXT);
            p.text(c + vec2(0.0, 8.0), Align2::CENTER_TOP, sub, reg(14.0), MUTED);
            return;
        }

        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
        egui::ScrollArea::vertical().id_salt("grid").auto_shrink([false, false]).show(&mut child, |ui| {
            let avail = ui.available_width() - pad * 2.0;
            let gap = 20.0;
            let mut cols = ((avail + gap) / (150.0 + gap)).floor().max(1.0);
            let mut cw = (avail - gap * (cols - 1.0)) / cols;
            while cw > 200.0 {
                cols += 1.0;
                cw = (avail - gap * (cols - 1.0)) / cols;
            }
            self.cols = cols as usize;
            let ch = cw * 1.5;
            let name_h = 46.0;
            ui.add_space(6.0);
            for row in vis.chunks(self.cols) {
                let (row_r, _) = ui.allocate_exact_size(vec2(ui.available_width(), ch + name_h), Sense::hover());
                for (k, &gi) in row.iter().enumerate() {
                    let x = row_r.left() + pad + k as f32 * (cw + gap);
                    self.card(ui, Rect::from_min_size(pos2(x, row_r.top()), vec2(cw, ch)), name_h, gi);
                }
                ui.add_space(gap * 0.6);
            }
            ui.add_space(32.0);
        });
        grad(&p, Rect::from_min_size(area.min, vec2(area.width() - 12.0, 14.0)), BG, Color32::TRANSPARENT, true);
    }

    fn card(&mut self, ui: &mut Ui, r: Rect, name_h: f32, gi: usize) {
        let full = Rect::from_min_max(r.min, pos2(r.right(), r.bottom() + name_h));
        let g = self.games[gi].clone();
        let sel = self.selected.as_deref() == Some(g.id.as_str());
        if sel && self.scroll_to_sel {
            ui.scroll_to_rect(full.expand(12.0), None);
            self.scroll_to_sel = false;
        }
        if !ui.is_rect_visible(full.expand(200.0)) {
            return;
        }
        let ctx = ui.ctx().clone();
        let id = Id::unique(("card", &g.id));
        let resp = ui.interact(full, id, Sense::click());
        let hovered = resp.contains_pointer();
        let hov = ctx.animate_bool_with_time(id, hovered, 0.14);
        let cr = r.translate(vec2(0.0, -4.0 * hov));
        let p = ui.painter().clone();

        if hov > 0.0 {
            p.add(
                Shadow { offset: [0, 10], blur: 26, spread: 0, color: Color32::from_black_alpha((110.0 * hov) as u8) }
                    .as_shape(cr, CornerRadius::same(8)),
            );
        }
        match self.imgs.get(&self.chain(&g, Kind::Tile), TILE_W) {
            Look::Ready(t) => paint_img(&p, cr, &t, 0.3, 8, Color32::WHITE),
            Look::Loading => {
                let now = ctx.input(|i| i.time);
                let pulse = ((now * 2.6).sin() as f32 * 0.5 + 0.5) * 0.6;
                p.rect_filled(cr, CornerRadius::same(8), lerp_color(SURFACE, SURFACE2, pulse));
                icon(&p, Icon::Image, cr.center(), 22.0, Color32::from_white_alpha(28));
                ctx.request_repaint_after(std::time::Duration::from_millis(33));
            }
            Look::Missing => {
                let tex = &self.grads[&g.store];
                p.add(
                    RectShape::filled(cr, CornerRadius::same(8), Color32::WHITE)
                        .with_texture(tex.id(), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))),
                );
                let ch = g.name.chars().next().unwrap_or('?').to_uppercase().to_string();
                p.text(cr.center() - vec2(0.0, cr.height() * 0.08), Align2::CENTER_CENTER, ch, bold(cr.width() * 0.5), Color32::from_white_alpha(40));
                let n = wrapped(&p, &g.name.to_uppercase(), bold(13.0), Color32::from_white_alpha(200), cr.width() - 24.0, 3);
                p.galley(pos2(cr.left() + 12.0, cr.bottom() - 12.0 - n.size().y), n, TEXT);
            }
        }
        if sel {
            p.rect_stroke(cr.expand(3.0), CornerRadius::same(11), Stroke::new(2.0, self.accent), StrokeKind::Middle);
        } else {
            p.rect_stroke(cr, CornerRadius::same(8), Stroke::new(1.0, Color32::from_white_alpha((14.0 + 40.0 * hov) as u8)), StrokeKind::Inside);
        }
        if self.settings.favorites.contains(&g.id) {
            let c = pos2(cr.right() - 18.0, cr.top() + 18.0);
            p.circle_filled(c, 12.0, Color32::from_rgba_unmultiplied(10, 12, 16, 200));
            icon(&p, Icon::Star(true), c, 13.0, ACCENT_HI);
        }
        if self.running.contains(&g.id) {
            let lg = spaced(&p, "LÄUFT", semi(10.5), Color32::WHITE, 1.2);
            let lr = Rect::from_min_size(pos2(cr.left() + 10.0, cr.top() + 10.0), vec2(lg.size().x + 26.0, 22.0));
            p.rect_filled(lr, CornerRadius::same(11), Color32::from_rgba_unmultiplied(10, 12, 16, 210));
            p.circle_filled(pos2(lr.left() + 11.0, lr.center().y), 3.5, LIVE);
            p.galley(pos2(lr.left() + 19.0, lr.center().y - lg.size().y / 2.0), lg, Color32::WHITE);
        }

        // Name + Plattform/Spielzeit
        let ng = wrapped(&p, &g.name, semi(14.0), if sel || hovered { TEXT } else { lerp_color(MUTED, TEXT, 0.6) }, r.width(), 1);
        p.galley(pos2(r.left(), r.bottom() + 10.0), ng, TEXT);
        let pt = self.playtime(&g.id);
        let sub = if pt >= 60 { format!("{}  ·  {}", g.store.label(), fmt_dur(pt)) } else { g.store.label().to_string() };
        let sg = wrapped(&p, &sub, reg(12.0), FAINT, r.width(), 1);
        p.galley(pos2(r.left(), r.bottom() + 29.0), sg, FAINT);

        let mut played = false;
        if hov > 0.01 && !self.running.contains(&g.id) {
            let pc = pos2(cr.right() - 26.0, cr.bottom() - 26.0);
            let pr = Rect::from_center_size(pc, Vec2::splat(38.0));
            let presp = ui.interact(pr, id.with("play"), Sense::click());
            let col = if presp.hovered() { lerp_color(self.accent, Color32::WHITE, 0.18) } else { self.accent };
            p.circle_filled(pc, 19.0 * (0.85 + 0.15 * hov), col.gamma_multiply(hov));
            icon(&p, Icon::Play, pc + vec2(1.5, 0.0), 14.0, Color32::from_white_alpha((255.0 * hov) as u8));
            if presp.on_hover_text("Spielen").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.actions.push(Action::Play(g.id.clone()));
                self.selected = Some(g.id.clone());
                played = true;
            }
        }

        if !played && resp.clicked() {
            self.selected = Some(g.id.clone());
        }
        if resp.double_clicked() {
            self.actions.push(Action::Play(g.id.clone()));
        }
        if resp.secondary_clicked() {
            self.selected = Some(g.id.clone());
        }
        resp.context_menu(|ui| {
            ui.set_min_width(250.0);
            self.menu_items(ui, &g);
        });
    }

    fn empty_library(&mut self, ui: &mut Ui, r: Rect) {
        self.drag_zone(ui, Rect::from_min_size(r.min, vec2(r.width() - 140.0, 40.0)), "empty_drag");
        let p = ui.painter();
        let c = r.center() - vec2(0.0, 40.0);
        if self.scanning {
            p.text(c, Align2::CENTER_CENTER, "Spiele werden gesucht …", semi(18.0), MUTED);
            return;
        }
        p.text(c, Align2::CENTER_BOTTOM, "Keine Spiele gefunden", bold(28.0), TEXT);
        p.text(
            c + vec2(0.0, 12.0),
            Align2::CENTER_TOP,
            "Installiere Spiele über Steam, Epic, Riot, GOG, Ubisoft, EA, Battle.net oder Xbox – oder füge eine .exe hinzu.",
            reg(15.0),
            MUTED,
        );
        let br = Rect::from_center_size(c + vec2(0.0, 84.0), vec2(240.0, 48.0));
        if button(ui, br, Id::unique("empty_add"), "SPIEL HINZUFÜGEN", Some(Icon::Plus), Some(ACCENT), 14.0).clicked() {
            let ctx = ui.ctx().clone();
            self.add_custom(&ctx);
        }
    }

    // ------------------------------------------------ Statistik

    fn stats(&mut self, ui: &mut Ui, r: Rect) {
        self.drag_zone(ui, Rect::from_min_size(r.min, vec2(r.width() - 140.0, 40.0)), "stats_drag");
        let pad = 48.0;
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r));
        egui::ScrollArea::vertical().id_salt("stats").auto_shrink([false, false]).show(&mut child, |ui| {
            let w = ui.available_width() - pad * 2.0;
            let x0 = ui.max_rect().left() + pad;
            let block = |ui: &mut Ui, h: f32| -> Rect {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
                Rect::from_min_size(pos2(x0, r.top()), vec2(w, h))
            };
            ui.add_space(44.0);
            let hr = block(ui, 64.0);
            let p = ui.painter().clone();
            p.text(hr.left_top(), Align2::LEFT_TOP, "Statistik", bold(32.0), TEXT);
            p.text(hr.left_top() + vec2(0.0, 44.0), Align2::LEFT_TOP, "Gemessen auf diesem PC · Steam-Spielzeit wird übernommen", reg(14.0), MUTED);
            ui.add_space(20.0);

            // Kennzahlen
            let total: u64 = self.games.iter().map(|g| self.playtime(&g.id)).sum();
            let days: Vec<chrono::NaiveDate> = (0..7).rev().map(|i| today() - chrono::Duration::days(i)).collect();
            let per_day: Vec<u64> = days.iter().map(|d| self.settings.daily.get(&day_key(*d)).map(|m| m.values().sum()).unwrap_or(0)).collect();
            let week: u64 = per_day.iter().sum();
            let stores = Store::ALL.iter().filter(|&&s| self.count(View::Store(s)) > 0).count();
            let starts: u32 = self.settings.launch_count.values().sum();
            let kpis = [
                ("GESAMTE SPIELZEIT", fmt_dur(total), "alle Spiele".to_string()),
                ("LETZTE 7 TAGE", fmt_dur(week), format!("Ø {} pro Tag", fmt_dur(week / 7))),
                ("SPIELE", self.games.len().to_string(), format!("auf {stores} Plattformen")),
                ("STARTS", starts.to_string(), "über den Launcher und erkannt".to_string()),
            ];
            let kr = block(ui, 108.0);
            let gap = 16.0;
            let kw = (w - gap * 3.0) / 4.0;
            for (i, (label, val, sub)) in kpis.iter().enumerate() {
                let t = Rect::from_min_size(pos2(kr.left() + i as f32 * (kw + gap), kr.top()), vec2(kw, kr.height()));
                p.rect_filled(t, CornerRadius::same(12), SURFACE);
                p.rect_stroke(t, CornerRadius::same(12), Stroke::new(1.0, BORDER), StrokeKind::Inside);
                let lg = spaced(&p, label, semi(10.5), FAINT, 1.4);
                p.galley(t.left_top() + vec2(18.0, 18.0), lg, FAINT);
                p.text(t.left_top() + vec2(18.0, 38.0), Align2::LEFT_TOP, val, bold(28.0), TEXT);
                let sg = wrapped(&p, sub, reg(12.5), MUTED, kw - 36.0, 1);
                p.galley(t.left_top() + vec2(18.0, 78.0), sg, MUTED);
            }
            ui.add_space(gap);

            // Woche
            let cr = block(ui, 240.0);
            p.rect_filled(cr, CornerRadius::same(12), SURFACE);
            p.rect_stroke(cr, CornerRadius::same(12), Stroke::new(1.0, BORDER), StrokeKind::Inside);
            p.text(cr.left_top() + vec2(20.0, 18.0), Align2::LEFT_TOP, "Diese Woche", semi(16.0), TEXT);
            let maxv = per_day.iter().copied().max().unwrap_or(0).max(3600) as f32;
            let area = Rect::from_min_max(cr.left_top() + vec2(20.0, 58.0), cr.right_bottom() - vec2(20.0, 36.0));
            let bw = area.width() / 7.0;
            let wd = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"];
            use chrono::Datelike;
            for (i, (d, v)) in days.iter().zip(&per_day).enumerate() {
                let cx = area.left() + bw * (i as f32 + 0.5);
                let h = (*v as f32 / maxv) * (area.height() - 22.0);
                let bar = Rect::from_min_max(pos2(cx - bw * 0.28, area.bottom() - h.max(3.0)), pos2(cx + bw * 0.28, area.bottom()));
                let is_today = i == 6;
                let col = if *v == 0 {
                    SURFACE3
                } else if is_today {
                    ACCENT_HI
                } else {
                    ACCENT
                };
                p.rect_filled(bar, CornerRadius { nw: 5, ne: 5, sw: 2, se: 2 }, col);
                if *v > 0 {
                    p.text(pos2(cx, bar.top() - 6.0), Align2::CENTER_BOTTOM, fmt_dur(*v), reg(11.5), MUTED);
                }
                let lab = format!("{} {}", wd[d.weekday().num_days_from_monday() as usize], d.format("%d."));
                p.text(
                    pos2(cx, area.bottom() + 12.0),
                    Align2::CENTER_TOP,
                    lab,
                    if is_today { semi(12.0) } else { reg(12.0) },
                    if is_today { TEXT } else { FAINT },
                );
            }
            ui.add_space(gap);

            // Meistgespielt + Plattformen
            let mut top: Vec<(Game, u64)> = self.games.iter().map(|g| (g.clone(), self.playtime(&g.id))).filter(|(_, t)| *t >= 60).collect();
            top.sort_by(|a, b| b.1.cmp(&a.1));
            top.truncate(8);
            let mut per_store: Vec<(Store, u64, usize)> = Store::ALL
                .iter()
                .map(|&s| {
                    let gs: Vec<&Game> = self.games.iter().filter(|g| g.store == s).collect();
                    (s, gs.iter().map(|g| self.playtime(&g.id)).sum(), gs.len())
                })
                .filter(|(_, _, n)| *n > 0)
                .collect();
            per_store.sort_by(|a, b| b.1.cmp(&a.1));
            let two = w >= 820.0;
            let row_h = 58.0;
            let list_h = 64.0 + top.len().max(1) as f32 * row_h + 12.0;
            let store_h = 64.0 + per_store.len().max(1) as f32 * 44.0 + 12.0;
            let (lr, sr) = if two {
                let b = block(ui, list_h.max(store_h));
                let lw = (w - gap) * 0.58;
                (Rect::from_min_size(b.min, vec2(lw, list_h)), Rect::from_min_size(pos2(b.left() + lw + gap, b.top()), vec2(w - lw - gap, store_h)))
            } else {
                let a = block(ui, list_h);
                ui.add_space(gap);
                (a, block(ui, store_h))
            };
            for rr in [lr, sr] {
                p.rect_filled(rr, CornerRadius::same(12), SURFACE);
                p.rect_stroke(rr, CornerRadius::same(12), Stroke::new(1.0, BORDER), StrokeKind::Inside);
            }
            p.text(lr.left_top() + vec2(20.0, 18.0), Align2::LEFT_TOP, "Meistgespielt", semi(16.0), TEXT);
            if top.is_empty() {
                p.text(lr.left_top() + vec2(20.0, 64.0), Align2::LEFT_TOP, "Noch keine Spielzeit gemessen.", reg(14.0), MUTED);
            }
            let tmax = top.first().map(|t| t.1).unwrap_or(1).max(1) as f32;
            for (i, (g, t)) in top.iter().enumerate() {
                let y = lr.top() + 60.0 + i as f32 * row_h;
                let thumb = Rect::from_min_size(pos2(lr.left() + 20.0, y + 4.0), vec2(32.0, 48.0));
                match self.imgs.get(&self.chain(g, Kind::Tile), TILE_W) {
                    Look::Ready(tex) => paint_img(&p, thumb, &tex, 0.3, 4, Color32::WHITE),
                    _ => {
                        p.add(
                            RectShape::filled(thumb, CornerRadius::same(4), Color32::WHITE)
                                .with_texture(self.grads[&g.store].id(), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))),
                        );
                    }
                }
                let tx = thumb.right() + 14.0;
                let tw = lr.right() - 20.0 - tx;
                let ng = wrapped(&p, &g.name, semi(14.0), TEXT, tw - 90.0, 1);
                p.galley(pos2(tx, y + 8.0), ng, TEXT);
                p.text(pos2(lr.right() - 20.0, y + 8.0), Align2::RIGHT_TOP, fmt_dur(*t), semi(13.0), MUTED);
                let track_r = Rect::from_min_size(pos2(tx, y + 34.0), vec2(tw, 6.0));
                p.rect_filled(track_r, CornerRadius::same(3), SURFACE3);
                p.rect_filled(Rect::from_min_size(track_r.min, vec2(tw * (*t as f32 / tmax), 6.0)), CornerRadius::same(3), rgb(g.store.dot()));
            }
            p.text(sr.left_top() + vec2(20.0, 18.0), Align2::LEFT_TOP, "Nach Plattform", semi(16.0), TEXT);
            let smax = per_store.first().map(|s| s.1).unwrap_or(1).max(1) as f32;
            for (i, (s, t, n)) in per_store.iter().enumerate() {
                let y = sr.top() + 62.0 + i as f32 * 44.0;
                p.circle_filled(pos2(sr.left() + 26.0, y + 8.0), 4.5, rgb(s.dot()));
                p.text(pos2(sr.left() + 40.0, y + 8.0), Align2::LEFT_CENTER, format!("{}  ({n})", s.label()), reg(13.5), TEXT);
                p.text(pos2(sr.right() - 20.0, y + 8.0), Align2::RIGHT_CENTER, fmt_dur(*t), semi(13.0), MUTED);
                let bw = sr.width() - 60.0;
                let track_r = Rect::from_min_size(pos2(sr.left() + 40.0, y + 22.0), vec2(bw - 20.0, 5.0));
                p.rect_filled(track_r, CornerRadius::same(3), SURFACE3);
                p.rect_filled(Rect::from_min_size(track_r.min, vec2(track_r.width() * (*t as f32 / smax), 5.0)), CornerRadius::same(3), rgb(s.dot()));
            }
            ui.add_space(40.0);
        });
    }

    // ------------------------------------------------ Dialoge

    fn dialogs(&mut self, ctx: &egui::Context) {
        let frame = egui::Frame::new()
            .fill(SURFACE)
            .stroke(Stroke::new(1.0, SURFACE3))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(egui::Margin::same(26))
            .shadow(Shadow { offset: [0, 16], blur: 40, spread: 0, color: Color32::from_black_alpha(150) });

        if self.settings_open {
            let mut close = false;
            let mut clear = false;
            let mut retry = false;
            let mut check = false;
            let mut install = false;
            let before = self.settings.clone();
            let max_h = (ctx.content_rect().height() - 220.0).max(240.0);
            let upd_text = match &self.upd {
                Upd::Idle => format!("Installiert: v{VERSION}"),
                Upd::Checking => "Suche nach Updates …".into(),
                Upd::UpToDate => format!("v{VERSION} ist aktuell"),
                Upd::Available(r) => format!("v{} ist verfügbar", r.version),
                Upd::Failed(e) => format!("Prüfung fehlgeschlagen: {e}"),
            };
            let can_install = matches!(self.upd, Upd::Available(_));
            let cache_bytes = self.cache_bytes;
            let resp = egui::Modal::new(Id::unique("settings")).frame(frame).backdrop_color(Color32::from_black_alpha(150)).show(ctx, |ui| {
                ui.set_width(520.0);
                ui.label(egui::RichText::new("Einstellungen").font(bold(22.0)).color(TEXT));
                ui.add_space(14.0);
                egui::ScrollArea::vertical().max_height(max_h).auto_shrink([false, true]).show(ui, |ui| {
                    ui.set_width(510.0);
                    let row = |ui: &mut Ui, title: &str, desc: &str, right: &mut dyn FnMut(&mut Ui)| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.set_width(360.0);
                                ui.label(egui::RichText::new(title).font(semi(15.0)).color(TEXT));
                                ui.add_space(2.0);
                                ui.label(egui::RichText::new(desc).font(reg(13.0)).color(MUTED));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| right(ui));
                        });
                        ui.add_space(12.0);
                        let (sep, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                        ui.painter().rect_filled(sep, CornerRadius::ZERO, BORDER);
                        ui.add_space(12.0);
                    };
                    let s = &mut self.settings;
                    row(
                        ui,
                        "Backup-Bilder aus dem Internet",
                        "Fehlende Cover und Hintergründe aus der Google-Bildersuche holen. Blockt Google, wird Bing verwendet.",
                        &mut |ui| {
                            toggle(ui, &mut s.web_images);
                        },
                    );
                    row(ui, "Farbe aus dem Cover", "SPIELEN-Knopf und Auswahl übernehmen die Hauptfarbe des Spielbilds.", &mut |ui| {
                        toggle(ui, &mut s.cover_colors);
                    });
                    if cfg!(windows) {
                        row(ui, "Mit Windows starten", "Startet unsichtbar im Tray. Spielzeit wird so immer gemessen.", &mut |ui| {
                            toggle(ui, &mut s.autostart);
                        });
                        row(
                            ui,
                            "Beim Schließen in den Tray",
                            "Das X versteckt den Launcher nur. Öffnen per Tray-Icon oder Strg+Alt+G.",
                            &mut |ui| {
                                toggle(ui, &mut s.close_to_tray);
                            },
                        );
                    }
                    row(ui, "Nach dem Spielstart minimieren", "Der Launcher geht in die Taskleiste, sobald ein Spiel startet.", &mut |ui| {
                        toggle(ui, &mut s.minimize_on_launch);
                    });
                    row(ui, "Automatisch nach Updates suchen", &upd_text, &mut |ui| {
                        toggle(ui, &mut s.auto_update);
                    });
                    ui.horizontal(|ui| {
                        let (r1, _) = ui.allocate_exact_size(vec2(170.0, 34.0), Sense::hover());
                        if button(ui, r1, Id::unique("set_check"), "JETZT PRÜFEN", None, None, 12.0).clicked() {
                            check = true;
                        }
                        if can_install {
                            let (r2, _) = ui.allocate_exact_size(vec2(150.0, 34.0), Sense::hover());
                            if button(ui, r2, Id::unique("set_install"), "HERUNTERLADEN", Some(Icon::Download), Some(ACCENT), 12.0).clicked() {
                                install = true;
                            }
                        }
                    });
                    ui.add_space(12.0);
                    let (sep, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().rect_filled(sep, CornerRadius::ZERO, BORDER);
                    ui.add_space(12.0);
                    let mb = cache_bytes as f64 / 1_048_576.0;
                    row(ui, "Bild-Cache", &format!("{mb:.1} MB auf diesem PC. Leeren lädt alle Bilder neu."), &mut |ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(108.0, 34.0), Sense::hover());
                        if button(ui, r, Id::unique("set_clear"), "LEEREN", None, None, 12.0).clicked() {
                            clear = true;
                        }
                    });
                    row(ui, "Fehlende Bilder", "Bilder, die beim letzten Versuch nicht geladen wurden, erneut suchen.", &mut |ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(108.0, 34.0), Sense::hover());
                        if button(ui, r, Id::unique("set_retry"), "ERNEUT", None, None, 12.0).clicked() {
                            retry = true;
                        }
                    });
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(200.0, 32.0), Sense::hover());
                    let w = wordmark(ui.painter(), pos2(r.left(), r.center().y), 15.0);
                    ui.painter().text(pos2(r.left() + w + 8.0, r.center().y), Align2::LEFT_CENTER, format!("Launcher v{VERSION}"), reg(12.5), FAINT);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (br, _) = ui.allocate_exact_size(vec2(120.0, 36.0), Sense::hover());
                        if button(ui, br, Id::unique("settings_close"), "FERTIG", None, Some(ACCENT), 13.0).clicked() {
                            close = true;
                        }
                    });
                });
            });
            if self.settings.autostart != before.autostart {
                if let Err(e) = tray::set_autostart(self.settings.autostart) {
                    self.settings.autostart = before.autostart;
                    self.toast(ctx, format!("Autostart nicht möglich: {e}"), true);
                }
            }
            if self.settings.web_images != before.web_images
                || self.settings.cover_colors != before.cover_colors
                || self.settings.autostart != before.autostart
                || self.settings.close_to_tray != before.close_to_tray
                || self.settings.minimize_on_launch != before.minimize_on_launch
                || self.settings.auto_update != before.auto_update
            {
                self.settings.save();
            }
            if clear {
                self.imgs.clear_all();
                self.cache_bytes = imgs::cache_size();
                self.hero_cur = None;
                self.hero_prev = None;
                self.toast(ctx, "Bild-Cache geleert", false);
            }
            if retry {
                self.imgs.retry_failed();
                self.toast(ctx, "Suche fehlende Bilder erneut …", false);
            }
            if check {
                self.check_update(ctx, 0);
            }
            if install {
                self.install_update(ctx);
            }
            if close || resp.should_close() {
                self.settings_open = false;
            }
        }

        if let Some((kind, mut buf)) = self.prompt.take() {
            let mut keep = true;
            let mut save = false;
            let (title, desc) = match &kind {
                Prompt::RenameGame(_) => ("Spiel umbenennen", "Der Name wird auch für die Bildersuche verwendet. Leer lassen = Originalname."),
                Prompt::NewCollection(_) => ("Neue Sammlung", "Zum Beispiel „Mit Freunden“, „Shooter“ oder „Durchgespielt“."),
                Prompt::RenameCollection(_) => ("Sammlung umbenennen", "Neuer Name für die Sammlung."),
            };
            let resp = egui::Modal::new(Id::unique("prompt")).frame(frame).backdrop_color(Color32::from_black_alpha(150)).show(ctx, |ui| {
                ui.set_width(420.0);
                ui.label(egui::RichText::new(title).font(bold(20.0)).color(TEXT));
                ui.add_space(4.0);
                ui.label(egui::RichText::new(desc).font(reg(13.0)).color(MUTED));
                ui.add_space(16.0);
                let te = egui::Frame::new()
                    .fill(BG)
                    .stroke(Stroke::new(1.0, ACCENT))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(egui::Margin::symmetric(12, 10))
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut buf)
                                .id(Id::unique("prompt_edit"))
                                .frame(egui::Frame::NONE)
                                .font(reg(15.0))
                                .desired_width(f32::INFINITY),
                        )
                    })
                    .inner;
                if !te.has_focus() && !te.lost_focus() {
                    te.request_focus();
                }
                if te.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    save = true;
                }
                ui.add_space(20.0);
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (r1, _) = ui.allocate_exact_size(vec2(130.0, 38.0), Sense::hover());
                        if button(ui, r1, Id::unique("pr_save"), "SPEICHERN", None, Some(ACCENT), 13.0).clicked() {
                            save = true;
                        }
                        let (r2, _) = ui.allocate_exact_size(vec2(120.0, 38.0), Sense::hover());
                        if button(ui, r2, Id::unique("pr_cancel"), "ABBRECHEN", None, None, 13.0).clicked() {
                            keep = false;
                        }
                    });
                });
            });
            if save {
                let name = buf.trim().to_string();
                match &kind {
                    Prompt::RenameGame(id) => {
                        if name.is_empty() {
                            self.settings.renamed.remove(id);
                            self.start_scan(ctx);
                        } else {
                            self.settings.renamed.insert(id.clone(), name.clone());
                            if let Some(g) = self.games.iter_mut().find(|g| &g.id == id) {
                                g.name = name;
                            }
                            self.games.sort_by_key(|g| g.name.to_lowercase());
                        }
                    }
                    Prompt::NewCollection(game) => {
                        if !name.is_empty() {
                            self.settings.collections.push(data::Collection { name: name.clone(), games: game.iter().cloned().collect() });
                            self.toast(ctx, format!("Sammlung „{name}“ angelegt"), false);
                        }
                    }
                    Prompt::RenameCollection(i) => {
                        if let (Some(c), false) = (self.settings.collections.get_mut(*i), name.is_empty()) {
                            c.name = name;
                        }
                    }
                }
                self.settings.save();
                keep = false;
            }
            if keep && !resp.should_close() {
                self.prompt = Some((kind, buf));
            }
        }
    }

    fn paint_toast(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let Some(t) = &self.toast else { return };
        if now > t.until + 0.3 {
            self.toast = None;
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(30));
        let fade_in = ((now - (t.until - if t.err { 6.0 } else { 3.0 })) / 0.18).clamp(0.0, 1.0) as f32;
        let fade_out = (1.0 - (now - t.until) / 0.3).clamp(0.0, 1.0) as f32;
        let a = fade_in.min(fade_out);
        let screen = ctx.content_rect();
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("toast")));
        let g = wrapped(&p, &t.text, semi(14.0), TEXT, 520.0, 2);
        let size = g.size() + vec2(44.0, 26.0);
        let cx = screen.left() + SIDE_W + (screen.width() - SIDE_W) / 2.0;
        let r = Rect::from_center_size(pos2(cx, screen.bottom() - 40.0 - size.y / 2.0 + 10.0 * (1.0 - a)), size);
        p.add(
            Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha((120.0 * a) as u8) }.as_shape(r, CornerRadius::same(10)),
        );
        p.rect_filled(r, CornerRadius::same(10), SURFACE2.gamma_multiply(a));
        p.rect_stroke(r, CornerRadius::same(10), Stroke::new(1.0, (if t.err { DANGER } else { SURFACE3 }).gamma_multiply(a)), StrokeKind::Inside);
        p.circle_filled(pos2(r.left() + 18.0, r.center().y), 4.0, (if t.err { DANGER } else { ACCENT_HI }).gamma_multiply(a));
        p.galley(pos2(r.left() + 30.0, r.center().y - g.size().y / 2.0), g, TEXT.gamma_multiply(a));
    }

    fn resize_edges(&self, ui: &mut Ui) {
        use egui::{CursorIcon as C, ResizeDirection as D};
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            return;
        }
        let r = ctx.content_rect();
        let (m, c) = (5.0, 12.0);
        let zones = [
            (Rect::from_min_max(pos2(r.left() + c, r.top()), pos2(r.right() - c, r.top() + m)), D::North, C::ResizeVertical),
            (Rect::from_min_max(pos2(r.left() + c, r.bottom() - m), pos2(r.right() - c, r.bottom())), D::South, C::ResizeVertical),
            (Rect::from_min_max(pos2(r.left(), r.top() + c), pos2(r.left() + m, r.bottom() - c)), D::West, C::ResizeHorizontal),
            (Rect::from_min_max(pos2(r.right() - m, r.top() + c), pos2(r.right(), r.bottom() - c)), D::East, C::ResizeHorizontal),
            (Rect::from_min_size(r.left_top(), Vec2::splat(c)), D::NorthWest, C::ResizeNwSe),
            (Rect::from_min_size(pos2(r.right() - c, r.top()), Vec2::splat(c)), D::NorthEast, C::ResizeNeSw),
            (Rect::from_min_size(pos2(r.left(), r.bottom() - c), Vec2::splat(c)), D::SouthWest, C::ResizeNeSw),
            (Rect::from_min_size(pos2(r.right() - c, r.bottom() - c), Vec2::splat(c)), D::SouthEast, C::ResizeNwSe),
        ];
        for (i, (z, d, cur)) in zones.into_iter().enumerate() {
            let resp = ui.interact(z, Id::unique(("rz", i)), Sense::drag());
            if resp.hovered() || resp.dragged() {
                ctx.set_cursor_icon(cur);
            }
            if resp.drag_started() {
                ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(d));
            }
        }
    }
}

enum NavIcon {
    Icon(Icon),
    Dot(Color32),
}

#[allow(clippy::too_many_arguments)]
fn nav_item(ui: &mut Ui, r: Rect, key: &str, ic: NavIcon, label: &str, count: Option<usize>, active: bool, dim: bool) -> egui::Response {
    let id = Id::unique(("nav", key));
    let resp = ui.interact(r, id, Sense::click());
    let hov = ui.ctx().animate_bool_with_time(id, resp.hovered(), 0.1);
    let p = ui.painter();
    if active {
        p.rect_filled(r, CornerRadius::same(7), SURFACE2);
        p.rect_filled(Rect::from_min_size(pos2(r.left(), r.top() + 9.0), vec2(3.0, r.height() - 18.0)), CornerRadius::same(2), ACCENT);
    } else if hov > 0.0 {
        p.rect_filled(r, CornerRadius::same(7), Color32::from_white_alpha((7.0 * hov) as u8));
    }
    let fg = if active {
        TEXT
    } else if dim {
        lerp_color(FAINT, MUTED, hov)
    } else {
        lerp_color(MUTED, TEXT, hov)
    };
    let ic_c = pos2(r.left() + 22.0, r.center().y);
    match ic {
        NavIcon::Icon(i) => icon(p, i, ic_c, 16.0, if active { ACCENT_HI } else { fg }),
        NavIcon::Dot(c) => {
            p.circle_filled(ic_c, 4.5, c);
        }
    }
    let count_w = count.map(|_| 34.0).unwrap_or(0.0);
    let lg = wrapped(p, label, if active { semi(14.0) } else { reg(14.0) }, fg, r.width() - 54.0 - count_w, 1);
    p.galley(pos2(r.left() + 42.0, r.center().y - lg.size().y / 2.0), lg, fg);
    if let Some(n) = count {
        p.text(pos2(r.right() - 12.0, r.center().y), Align2::RIGHT_CENTER, n.to_string(), reg(12.5), if active { MUTED } else { FAINT });
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}
