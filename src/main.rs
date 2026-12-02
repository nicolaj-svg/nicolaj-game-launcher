#![windows_subsystem = "windows"]

mod data;
mod imgs;
mod web;

use data::{Game, Settings, Sort, Store};
use eframe::egui::{
    self, Align2, Color32, ColorImage, CornerRadius, FontData, FontDefinitions, FontFamily, FontId,
    Galley, Id, Key, Modifiers, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, TextFormat,
    TextureHandle, TextureOptions, Ui, Vec2, pos2, text::LayoutJob, vec2,
};
use eframe::epaint::{RectShape, Shadow, text::TextWrapping};
use imgs::{Imgs, Look, Src};
use std::collections::HashMap;
use std::f32::consts::PI;
use std::sync::Arc;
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

#[derive(Clone, Copy, PartialEq)]
enum View {
    All,
    Fav,
    Recent,
    Store(Store),
}

enum Action {
    Play(String),
    Fav(String),
    NextImg(String, Kind),
    PickFile(String, Kind),
    ResetImg(String),
    Rename(String),
    Remove(String),
}

struct Toast {
    text: String,
    err: bool,
    until: f64,
}

struct App {
    games: Vec<Game>,
    selected: Option<String>,
    view: View,
    search: String,
    settings: Settings,
    imgs: Imgs,
    grads: HashMap<Store, TextureHandle>,
    toast: Option<Toast>,
    actions: Vec<Action>,
    settings_open: bool,
    cache_bytes: u64,
    rename: Option<(String, String)>,
    cols: usize,
    scroll_to_sel: bool,
    hero_cur: Option<TextureHandle>,
    hero_prev: Option<TextureHandle>,
    hero_t0: f64,
    launching: Option<(String, f64)>,
}

fn load_icon() -> egui::IconData {
    let img = image::load_from_memory(include_bytes!("../assets/icon.png"))
        .expect("icon")
        .to_rgba8();
    egui::IconData {
        width: img.width(),
        height: img.height(),
        rgba: img.into_raw(),
    }
}

fn main() -> eframe::Result {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Allet wat man brocht")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([980.0, 620.0])
            .with_decorations(false)
            .with_resizable(true)
            .with_icon(load_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "Allet wat man brocht",
        opts,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}

// ---------------------------------------------------------------- Zustand

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_style(&cc.egui_ctx);
        let settings = Settings::load();
        let games = data::scan_all(&settings);
        let selected =
            most_recent(&settings, &games).or_else(|| games.first().map(|g| g.id.clone()));
        let grads = Store::ALL
            .iter()
            .map(|&s| {
                let (a, b) = s.colors();
                let n = 64;
                let mut px = Vec::with_capacity(n * 2);
                for y in 0..n {
                    let t = y as f32 / (n - 1) as f32;
                    let c = Color32::from_rgb(
                        lerp_u8(a[0], b[0], t),
                        lerp_u8(a[1], b[1], t),
                        lerp_u8(a[2], b[2], t),
                    );
                    px.push(c);
                    px.push(c);
                }
                let img = ColorImage::new([2, n], px);
                (
                    s,
                    cc.egui_ctx
                        .load_texture(format!("grad{s:?}"), img, TextureOptions::LINEAR),
                )
            })
            .collect();
        Self {
            games,
            selected,
            view: View::All,
            search: String::new(),
            settings,
            imgs: Imgs::new(&cc.egui_ctx),
            grads,
            toast: None,
            actions: vec![],
            settings_open: false,
            cache_bytes: 0,
            rename: None,
            cols: 1,
            scroll_to_sel: false,
            hero_cur: None,
            hero_prev: None,
            hero_t0: 0.0,
            launching: None,
        }
    }

    fn rescan(&mut self) {
        self.games = data::scan_all(&self.settings);
        if self
            .selected
            .as_ref()
            .map(|s| !self.games.iter().any(|g| &g.id == s))
            .unwrap_or(true)
        {
            self.selected = self.games.first().map(|g| g.id.clone());
        }
    }

    fn game(&self, id: &str) -> Option<Game> {
        self.games.iter().find(|g| g.id == id).cloned()
    }

    fn count(&self, v: View) -> usize {
        self.games.iter().filter(|g| self.in_view(g, v)).count()
    }

    fn in_view(&self, g: &Game, v: View) -> bool {
        match v {
            View::All => true,
            View::Fav => self.settings.favorites.contains(&g.id),
            View::Recent => self.settings.last_played.contains_key(&g.id),
            View::Store(s) => g.store == s,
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
        if self.view == View::Recent || self.settings.sort == Sort::Recent {
            let lp = &self.settings.last_played;
            v.sort_by(|&a, &b| {
                let (ga, gb) = (&self.games[a], &self.games[b]);
                lp.get(&gb.id)
                    .cmp(&lp.get(&ga.id))
                    .then_with(|| ga.name.to_lowercase().cmp(&gb.name.to_lowercase()))
            });
        }
        v
    }

    /// Fallback-Kette eines Bildes: eigenes Bild → (anderes Suchergebnis) → lokal/Steam → Steam-Suche → Google → Bing → Notlösung
    fn chain(&self, g: &Game, kind: Kind) -> Vec<Src> {
        let s = &self.settings;
        let (file, pick, pre, last) = match kind {
            Kind::Tile => (
                s.cover_file.get(&g.id),
                s.cover_pick.get(&g.id),
                &g.tile,
                &g.tile_last,
            ),
            Kind::Hero => (
                s.hero_file.get(&g.id),
                s.hero_pick.get(&g.id),
                &g.hero,
                &g.hero_last,
            ),
        };
        let mut v = Vec::new();
        if let Some(f) = file {
            v.push(Src::File(f.clone()));
        }
        let query = web::query_for(&g.name, kind);
        let pick = pick.copied().unwrap_or(0);
        if s.web_images && pick > 0 {
            v.push(Src::Web {
                engine: Engine::Google,
                query: query.clone(),
                kind,
                skip: pick - 1,
            });
            v.push(Src::Web {
                engine: Engine::Bing,
                query: query.clone(),
                kind,
                skip: pick - 1,
            });
        }
        v.extend(pre.iter().cloned());
        if s.web_images {
            if g.store != Store::Steam && g.steam_id.is_none() {
                v.push(Src::SteamSearch {
                    name: g.name.clone(),
                    kind,
                });
            }
            v.push(Src::Web {
                engine: Engine::Google,
                query: query.clone(),
                kind,
                skip: 0,
            });
            v.push(Src::Web {
                engine: Engine::Bing,
                query,
                kind,
                skip: 0,
            });
        }
        v.extend(last.iter().cloned());
        v
    }

    fn toast(&mut self, ctx: &egui::Context, text: impl Into<String>, err: bool) {
        let now = ctx.input(|i| i.time);
        self.toast = Some(Toast {
            text: text.into(),
            err,
            until: now + if err { 6.0 } else { 3.0 },
        });
    }

    fn play(&mut self, ctx: &egui::Context, g: &Game) {
        match data::launch(g) {
            Ok(()) => {
                self.settings
                    .last_played
                    .insert(g.id.clone(), chrono::Local::now().to_rfc3339());
                *self.settings.launch_count.entry(g.id.clone()).or_default() += 1;
                self.settings.save();
                self.launching = Some((g.id.clone(), ctx.input(|i| i.time)));
                self.toast(ctx, format!("{} wird gestartet …", g.name), false);
                if self.settings.minimize_on_launch {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
            }
            Err(e) => self.toast(
                ctx,
                format!("{} konnte nicht gestartet werden: {e}", g.name),
                true,
            ),
        }
    }

    fn add_custom(&mut self, ctx: &egui::Context) {
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("Programme", &["exe"])
            .set_title("Spiel auswählen")
            .pick_file()
        {
            let name = web::clean_name(
                &p.file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default(),
            );
            let exe = p.to_string_lossy().to_string();
            if !self.settings.custom.iter().any(|c| c.exe == exe) {
                self.settings.custom.push(data::CustomGame {
                    name: name.clone(),
                    exe: exe.clone(),
                });
                self.settings.save();
            }
            self.rescan();
            self.selected = Some(format!("custom:{exe}"));
            self.scroll_to_sel = true;
            self.toast(
                ctx,
                format!("{name} hinzugefügt – Rechtsklick zum Umbenennen"),
                false,
            );
        }
    }

    fn meta_text(&self, id: &str) -> String {
        let last = self
            .settings
            .last_played
            .get(id)
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
            .map(|d| {
                let days = (chrono::Local::now().date_naive()
                    - d.with_timezone(&chrono::Local).date_naive())
                .num_days();
                match days {
                    0 => "Heute gespielt".to_string(),
                    1 => "Gestern gespielt".to_string(),
                    2..=6 => format!("Vor {days} Tagen gespielt"),
                    _ => format!("Zuletzt gespielt am {}", d.format("%d.%m.%Y")),
                }
            });
        let n = self.settings.launch_count.get(id).copied().unwrap_or(0);
        match (last, n) {
            (Some(l), n) if n > 0 => format!("{l}  ·  {n}× gestartet"),
            (Some(l), _) => l,
            (None, _) => "Noch nie gespielt".into(),
        }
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
                    let what = if kind == Kind::Tile {
                        "Cover"
                    } else {
                        "Hintergrundbild"
                    };
                    self.toast(ctx, format!("Suche ein anderes {what} …"), false);
                }
                Action::PickFile(id, kind) => {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("Bilder", &["png", "jpg", "jpeg", "webp"])
                        .set_title("Bild auswählen")
                        .pick_file()
                    {
                        self.settings
                            .file_map(kind)
                            .insert(id, p.to_string_lossy().to_string());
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
                        self.rename = Some((id, g.name));
                    }
                }
                Action::Remove(id) => {
                    self.settings
                        .custom
                        .retain(|c| format!("custom:{}", c.exe) != id);
                    self.settings.favorites.retain(|f| *f != id);
                    self.settings.save();
                    self.rescan();
                }
            }
        }
    }

    fn has_custom_img(&self, id: &str) -> bool {
        let s = &self.settings;
        s.cover_file.contains_key(id)
            || s.hero_file.contains_key(id)
            || s.cover_pick.contains_key(id)
            || s.hero_pick.contains_key(id)
    }

    fn menu_items(&mut self, ui: &mut Ui, g: &Game) {
        let fav = self.settings.favorites.contains(&g.id);
        let custom_img = self.has_custom_img(&g.id);
        let item = |ui: &mut Ui, label: &str, a: Action, actions: &mut Vec<Action>| {
            if ui.button(label).clicked() {
                actions.push(a);
                ui.close();
            }
        };
        let id = g.id.clone();
        let acts = &mut self.actions;
        item(ui, "Spielen", Action::Play(id.clone()), acts);
        item(
            ui,
            if fav {
                "Aus Favoriten entfernen"
            } else {
                "Zu Favoriten"
            },
            Action::Fav(id.clone()),
            acts,
        );
        ui.separator();
        if self.settings.web_images {
            item(
                ui,
                "Anderes Cover suchen",
                Action::NextImg(id.clone(), Kind::Tile),
                acts,
            );
            item(
                ui,
                "Anderes Hintergrundbild suchen",
                Action::NextImg(id.clone(), Kind::Hero),
                acts,
            );
        }
        item(
            ui,
            "Eigenes Cover wählen …",
            Action::PickFile(id.clone(), Kind::Tile),
            acts,
        );
        item(
            ui,
            "Eigenes Hintergrundbild wählen …",
            Action::PickFile(id.clone(), Kind::Hero),
            acts,
        );
        if custom_img {
            item(
                ui,
                "Bilder zurücksetzen",
                Action::ResetImg(id.clone()),
                acts,
            );
        }
        ui.separator();
        item(ui, "Umbenennen …", Action::Rename(id.clone()), acts);
        if g.store == Store::Custom {
            item(ui, "Aus dem Launcher entfernen", Action::Remove(id), acts);
        }
    }
}

fn most_recent(s: &Settings, games: &[Game]) -> Option<String> {
    s.last_played
        .iter()
        .filter(|(id, _)| games.iter().any(|g| &g.id == *id))
        .max_by(|a, b| a.1.cmp(b.1))
        .map(|(id, _)| id.clone())
}

// ---------------------------------------------------------------- Stil

fn setup_style(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let mut load = |name: &str, paths: &[&str]| -> bool {
        for p in paths {
            if let Ok(b) = std::fs::read(p) {
                fonts
                    .font_data
                    .insert(name.into(), Arc::new(FontData::from_owned(b)));
                return true;
            }
        }
        false
    };
    let r = load(
        "r",
        &[
            "C:\\Windows\\Fonts\\segoeui.ttf",
            "/usr/share/fonts/opentype/inter/Inter-Regular.otf",
        ],
    );
    let s = load(
        "s",
        &[
            "C:\\Windows\\Fonts\\seguisb.ttf",
            "/usr/share/fonts/opentype/inter/Inter-SemiBold.otf",
        ],
    );
    let b = load(
        "b",
        &[
            "C:\\Windows\\Fonts\\segoeuib.ttf",
            "/usr/share/fonts/opentype/inter/Inter-Bold.otf",
        ],
    );
    let sym = load("sym", &["C:\\Windows\\Fonts\\seguisym.ttf"]);
    let base = fonts.families[&FontFamily::Proportional].clone();
    let fam = |first: &[(&str, bool)]| -> Vec<String> {
        let mut v: Vec<String> = first
            .iter()
            .filter(|(_, ok)| *ok)
            .map(|(n, _)| n.to_string())
            .collect();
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
    fonts
        .families
        .insert(FontFamily::Name("semi".into()), semi_f);
    fonts
        .families
        .insert(FontFamily::Name("bold".into()), bold_f);
    ctx.set_fonts(fonts);

    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = SURFACE2;
    v.window_stroke = Stroke::new(1.0, SURFACE3);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(8);
    v.window_shadow = Shadow {
        offset: [0, 10],
        blur: 30,
        spread: 0,
        color: Color32::from_black_alpha(120),
    };
    v.popup_shadow = Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(110),
    };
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
    for w in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
    ] {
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
    Color32::from_rgba_unmultiplied(
        lerp_u8(a.r(), b.r(), t),
        lerp_u8(a.g(), b.g(), t),
        lerp_u8(a.b(), b.b(), t),
        lerp_u8(a.a(), b.a(), t),
    )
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
    j.append(
        text,
        0.0,
        TextFormat {
            font_id: font,
            color,
            extra_letter_spacing: spacing,
            ..Default::default()
        },
    );
    j
}

fn wrapped(
    p: &Painter,
    text: &str,
    font: FontId,
    color: Color32,
    max_w: f32,
    rows: usize,
) -> Arc<Galley> {
    let mut j = job(text, font, color, 0.0);
    j.wrap = TextWrapping {
        max_width: max_w,
        max_rows: rows,
        break_anywhere: rows == 1,
        overflow_character: Some('…'),
    };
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
}

fn icon(p: &Painter, ic: Icon, c: Pos2, s: f32, col: Color32) {
    let st = Stroke::new((s / 11.0).max(1.3), col);
    let h = s / 2.0;
    match ic {
        Icon::Grid => {
            let q = s * 0.36;
            for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let cc = c + vec2(dx * (q / 2.0 + s * 0.06), dy * (q / 2.0 + s * 0.06));
                p.rect_stroke(
                    Rect::from_center_size(cc, Vec2::splat(q)),
                    CornerRadius::same(2),
                    st,
                    StrokeKind::Middle,
                );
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
            p.add(Shape::convex_polygon(
                vec![tip, end + normal * (h * 0.32), end - normal * (h * 0.32)],
                col,
                Stroke::NONE,
            ));
        }
        Icon::Gear => {
            let pts: Vec<Pos2> = (0..48)
                .map(|i| {
                    let a = i as f32 / 48.0 * 2.0 * PI;
                    let tooth = (i / 3) % 2 == 0;
                    let rr = if tooth { h * 0.92 } else { h * 0.68 };
                    c + vec2(a.cos() * rr, a.sin() * rr)
                })
                .collect();
            p.add(Shape::closed_line(pts, st));
            p.circle_stroke(c, h * 0.3, st);
        }
        Icon::Search => {
            let cc = c + vec2(-h * 0.15, -h * 0.15);
            p.circle_stroke(cc, h * 0.55, st);
            p.line_segment(
                [cc + vec2(h * 0.4, h * 0.4), c + vec2(h * 0.8, h * 0.8)],
                st,
            );
        }
        Icon::Play => {
            p.add(Shape::convex_polygon(
                vec![
                    c + vec2(-h * 0.55, -h * 0.75),
                    c + vec2(h * 0.8, 0.0),
                    c + vec2(-h * 0.55, h * 0.75),
                ],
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
            p.line_segment(
                [c + vec2(-h * 0.5, -h * 0.5), c + vec2(h * 0.5, h * 0.5)],
                st,
            );
            p.line_segment(
                [c + vec2(-h * 0.5, h * 0.5), c + vec2(h * 0.5, -h * 0.5)],
                st,
            );
        }
        Icon::Max => {
            p.rect_stroke(
                Rect::from_center_size(c, Vec2::splat(h)),
                CornerRadius::same(1),
                st,
                StrokeKind::Middle,
            );
        }
        Icon::Restore => {
            let q = h * 0.8;
            p.rect_stroke(
                Rect::from_center_size(c + vec2(-h * 0.12, h * 0.12), Vec2::splat(q)),
                CornerRadius::same(1),
                st,
                StrokeKind::Middle,
            );
            p.line_segment(
                [c + vec2(-h * 0.22, -h * 0.5), c + vec2(h * 0.5, -h * 0.5)],
                st,
            );
            p.line_segment(
                [c + vec2(h * 0.5, -h * 0.5), c + vec2(h * 0.5, h * 0.22)],
                st,
            );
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
    }
}

fn wordmark(p: &Painter, left_center: Pos2, size: f32) -> f32 {
    let g = p.layout_no_wrap("nicolaj".into(), bold(size), TEXT);
    let top = left_center.y - g.size().y / 2.0;
    let w = g.size().x;
    p.galley(pos2(left_center.x, top), g, TEXT);
    p.rect_filled(
        Rect::from_min_size(
            pos2(left_center.x + w + size * 0.12, left_center.y - size * 0.44),
            vec2(size * 0.15, size * 0.9),
        ),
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

/// Eckiger Knopf mit optionalem Icon. `primary` = Akzentfläche.
fn button(
    ui: &mut Ui,
    r: Rect,
    id: Id,
    label: &str,
    ic: Option<Icon>,
    primary: bool,
    size: f32,
) -> egui::Response {
    let resp = ui.interact(r, id, Sense::click());
    let hov = ui.ctx().animate_bool_with_time(id, resp.hovered(), 0.12);
    let rr = if resp.is_pointer_button_down_on() {
        r.shrink(1.0)
    } else {
        r
    };
    let p = ui.painter();
    if primary {
        p.rect_filled(
            rr,
            CornerRadius::same(6),
            lerp_color(ACCENT, ACCENT_HI, hov),
        );
    } else {
        p.rect_filled(
            rr,
            CornerRadius::same(6),
            lerp_color(
                Color32::from_rgba_unmultiplied(20, 23, 29, 200),
                Color32::from_rgba_unmultiplied(44, 50, 62, 230),
                hov,
            ),
        );
        p.rect_stroke(
            rr,
            CornerRadius::same(6),
            Stroke::new(1.0, Color32::from_white_alpha(28 + (30.0 * hov) as u8)),
            StrokeKind::Inside,
        );
    }
    let fg = if primary { Color32::WHITE } else { TEXT };
    let g = if label.is_empty() {
        None
    } else {
        Some(spaced(p, label, bold(size), fg, 1.2))
    };
    let isz = size * 1.05;
    let gap = if g.is_some() && ic.is_some() {
        10.0
    } else {
        0.0
    };
    let total =
        g.as_ref().map(|g| g.size().x).unwrap_or(0.0) + ic.map(|_| isz).unwrap_or(0.0) + gap;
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
    fn ui(&mut self, ui: &mut Ui, _f: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.imgs.pump(&ctx);
        let vis = self.visible();
        if let Some(sel) = &self.selected {
            if !vis.is_empty() && !vis.iter().any(|&i| &self.games[i].id == sel) {
                self.selected = Some(self.games[vis[0]].id.clone());
            }
        } else if let Some(&i) = vis.first() {
            self.selected = Some(self.games[i].id.clone());
        }
        self.keys(&ctx, &vis);

        self.sidebar(ui);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG))
            .show(ui, |ui| {
                let r = ui.max_rect();
                if self.games.is_empty() {
                    self.empty_library(ui, r);
                    return;
                }
                let hero_h = (r.height() * 0.5).clamp(320.0, 500.0);
                let hero_r = Rect::from_min_size(r.min, vec2(r.width(), hero_h));
                self.hero(ui, hero_r);
                self.grid(
                    ui,
                    Rect::from_min_max(pos2(r.left(), hero_r.bottom()), r.max),
                    &vis,
                );
            });
        if self.games.is_empty() {
            self.window_buttons(ui, ctx.content_rect());
        }
        self.dialogs(&ctx);
        self.paint_toast(&ctx);
        self.resize_edges(ui);
        self.run_actions(&ctx);
    }
}

impl App {
    fn keys(&mut self, ctx: &egui::Context, vis: &[usize]) {
        let search_id = Id::unique("search");
        let modal = self.settings_open
            || self.rename.is_some()
            || egui::Popup::is_any_open(ctx)
            || ctx.any_popup_open();
        let search_focused = ctx.memory(|m| m.has_focus(search_id));
        let pos = self
            .selected
            .as_ref()
            .and_then(|s| vis.iter().position(|&i| &self.games[i].id == s));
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
                if i.consume_key(Modifiers::NONE, Key::Enter)
                    || i.consume_key(Modifiers::NONE, Key::ArrowDown)
                {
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
            ctx.memory_mut(|m| m.request_focus(search_id));
        }
        if blur_search {
            ctx.memory_mut(|m| m.surrender_focus(search_id));
        }
        if clear_search {
            self.search.clear();
        }
        if f5 {
            self.rescan();
            self.imgs.retry_failed();
            self.toast(ctx, format!("{} Spiele gefunden", self.games.len()), false);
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
        egui::Panel::left("side")
            .exact_size(SIDE_W)
            .resizable(false)
            .frame(egui::Frame::new().fill(SURFACE))
            .show(root, |ui| {
                let full = ui.max_rect();
                let p = ui.painter().clone();
                p.line_segment(
                    [full.right_top(), full.right_bottom()],
                    Stroke::new(1.0, BORDER),
                );
                self.drag_zone(
                    ui,
                    Rect::from_min_size(full.min, vec2(full.width(), 70.0)),
                    "side_drag",
                );

                let x = full.left() + 24.0;
                wordmark(&p, pos2(x, full.top() + 30.0), 23.0);
                let sub = spaced(&p, "ALLET WAT MAN BROCHT", semi(9.5), FAINT, 1.6);
                p.galley(pos2(x + 1.0, full.top() + 48.0), sub, FAINT);

                // Suche
                let sr = Rect::from_min_size(
                    pos2(full.left() + 16.0, full.top() + 78.0),
                    vec2(full.width() - 32.0, 38.0),
                );
                self.search_box(ui, sr);

                let mut y = sr.bottom() + 24.0;
                let label = |p: &Painter, y: f32, t: &str| {
                    let g = spaced(p, t, semi(10.5), FAINT, 1.4);
                    p.galley(pos2(x, y), g, FAINT);
                };
                label(&p, y, "BIBLIOTHEK");
                y += 22.0;
                let lib = [
                    (Icon::Grid, "Alle Spiele", View::All),
                    (Icon::Star(false), "Favoriten", View::Fav),
                    (Icon::Clock, "Zuletzt gespielt", View::Recent),
                ];
                for (ic, name, v) in lib {
                    let n = self.count(v);
                    let r = Rect::from_min_size(
                        pos2(full.left() + 12.0, y),
                        vec2(full.width() - 24.0, 36.0),
                    );
                    if nav_item(
                        ui,
                        r,
                        NavIcon::Icon(ic),
                        name,
                        Some(n),
                        self.view == v,
                        false,
                    )
                    .clicked()
                    {
                        self.view = v;
                        self.scroll_to_sel = true;
                    }
                    y += 38.0;
                }
                y += 16.0;
                label(&p, y, "PLATTFORMEN");
                y += 22.0;
                for s in Store::ALL {
                    let n = self.count(View::Store(s));
                    let r = Rect::from_min_size(
                        pos2(full.left() + 12.0, y),
                        vec2(full.width() - 24.0, 36.0),
                    );
                    if nav_item(
                        ui,
                        r,
                        NavIcon::Dot(rgb(s.dot())),
                        s.label(),
                        Some(n),
                        self.view == View::Store(s),
                        n == 0,
                    )
                    .clicked()
                    {
                        self.view = View::Store(s);
                        self.scroll_to_sel = true;
                    }
                    y += 38.0;
                }

                // unten
                let mut by = full.bottom() - 16.0 - 38.0 * 3.0;
                p.line_segment(
                    [
                        pos2(full.left() + 20.0, by - 10.0),
                        pos2(full.right() - 20.0, by - 10.0),
                    ],
                    Stroke::new(1.0, BORDER),
                );
                let bottom = [
                    (Icon::Plus, "Spiel hinzufügen", 0),
                    (Icon::Refresh, "Neu scannen", 1),
                    (Icon::Gear, "Einstellungen", 2),
                ];
                for (ic, name, k) in bottom {
                    let r = Rect::from_min_size(
                        pos2(full.left() + 12.0, by),
                        vec2(full.width() - 24.0, 36.0),
                    );
                    let resp = nav_item(
                        ui,
                        r,
                        NavIcon::Icon(ic),
                        name,
                        None,
                        k == 2 && self.settings_open,
                        false,
                    );
                    if resp.clicked() {
                        match k {
                            0 => self.add_custom(&ctx),
                            1 => {
                                self.rescan();
                                self.imgs.retry_failed();
                                self.toast(
                                    &ctx,
                                    format!("{} Spiele gefunden", self.games.len()),
                                    false,
                                );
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

    fn search_box(&mut self, ui: &mut Ui, r: Rect) {
        let id = Id::unique("search");
        let focused = ui.ctx().memory(|m| m.has_focus(id));
        let p = ui.painter();
        p.rect_filled(r, CornerRadius::same(7), BG);
        p.rect_stroke(
            r,
            CornerRadius::same(7),
            Stroke::new(1.0, if focused { ACCENT } else { BORDER }),
            StrokeKind::Inside,
        );
        icon(
            p,
            Icon::Search,
            pos2(r.left() + 18.0, r.center().y),
            14.0,
            if focused { TEXT } else { FAINT },
        );
        let reserve = if self.search.is_empty() && !focused {
            66.0
        } else {
            36.0
        };
        let tr = Rect::from_min_max(
            pos2(r.left() + 34.0, r.top() + 9.0),
            pos2(r.right() - reserve, r.bottom() - 9.0),
        );
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(tr));
        child.add_sized(
            tr.size(),
            egui::TextEdit::singleline(&mut self.search)
                .id(id)
                .frame(egui::Frame::NONE)
                .font(reg(14.0))
                .hint_text(egui::RichText::new("Spiel suchen").color(FAINT))
                .text_color(TEXT),
        );
        if !self.search.is_empty() {
            let cr =
                Rect::from_center_size(pos2(r.right() - 18.0, r.center().y), Vec2::splat(22.0));
            let resp = ui.interact(cr, Id::unique("search_clear"), Sense::click());
            if resp.hovered() {
                ui.painter().circle_filled(cr.center(), 10.0, SURFACE3);
            }
            icon(ui.painter(), Icon::Close, cr.center(), 14.0, MUTED);
            if resp
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                self.search.clear();
            }
        } else if !focused {
            let k = ui
                .painter()
                .layout_no_wrap("Strg F".into(), reg(11.0), FAINT);
            let kr = Rect::from_min_size(
                pos2(r.right() - 12.0 - k.size().x - 10.0, r.center().y - 10.0),
                vec2(k.size().x + 10.0, 20.0),
            );
            ui.painter().rect_stroke(
                kr,
                CornerRadius::same(4),
                Stroke::new(1.0, BORDER),
                StrokeKind::Inside,
            );
            ui.painter().galley(
                pos2(kr.left() + 5.0, kr.center().y - k.size().y / 2.0),
                k,
                FAINT,
            );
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
            let p = ui
                .ctx()
                .layer_painter(egui::LayerId::new(egui::Order::Middle, Id::unique("wbl")));
            if resp.hovered() {
                p.rect_filled(
                    r,
                    CornerRadius::ZERO,
                    if kind == 0 {
                        Color32::from_rgb(196, 43, 28)
                    } else {
                        Color32::from_white_alpha(22)
                    },
                );
            }
            let ic = match kind {
                0 => Icon::Close,
                1 if max => Icon::Restore,
                1 => Icon::Max,
                _ => Icon::Min,
            };
            icon(&p, ic, r.center(), 16.0, TEXT);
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
        self.drag_zone(
            ui,
            Rect::from_min_size(r.min, vec2(r.width() - 140.0, 40.0)),
            "hero_drag",
        );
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
            let ch = g
                .name
                .chars()
                .next()
                .unwrap_or('?')
                .to_uppercase()
                .to_string();
            p.text(
                pos2(r.right() - r.width() * 0.2, r.center().y),
                Align2::CENTER_CENTER,
                ch,
                bold(r.height() * 0.9),
                Color32::from_white_alpha(10),
            );
        }
        if t < 1.0 {
            if let Some(pv) = &self.hero_prev {
                let alpha = if self.hero_cur.is_some() {
                    1.0
                } else {
                    1.0 - t
                };
                paint_img(
                    &p,
                    r,
                    pv,
                    0.2,
                    0,
                    Color32::from_white_alpha((alpha * 255.0) as u8),
                );
            }
        }
        if let Some(c) = &self.hero_cur {
            paint_img(
                &p,
                r,
                c,
                0.2,
                0,
                Color32::from_white_alpha((t * 255.0) as u8),
            );
        }

        // Verläufe für Lesbarkeit
        grad(
            &p,
            Rect::from_min_max(r.left_top(), pos2(r.left() + r.width() * 0.7, r.bottom())),
            Color32::from_black_alpha(205),
            Color32::TRANSPARENT,
            false,
        );
        grad(
            &p,
            Rect::from_min_max(
                pos2(r.left(), r.bottom() - r.height() * 0.62),
                r.right_bottom(),
            ),
            Color32::TRANSPARENT,
            BG,
            true,
        );
        grad(
            &p,
            Rect::from_min_max(r.left_top(), pos2(r.right(), r.top() + 90.0)),
            Color32::from_black_alpha(110),
            Color32::TRANSPARENT,
            true,
        );

        // Texte
        let left = r.left() + 48.0;
        let btn_h = 52.0;
        let btn_top = r.bottom() - 36.0 - btn_h;
        let meta = self.meta_text(&g.id);
        let mg = p.layout_no_wrap(meta, reg(14.5), MUTED);
        let meta_y = btn_top - 22.0 - mg.size().y;
        p.galley(pos2(left, meta_y), mg, MUTED);
        let tsize = (r.width() / 17.0).clamp(34.0, 58.0);
        let title = wrapped(
            &p,
            &g.name,
            bold(tsize),
            TEXT,
            (r.width() * 0.62).clamp(320.0, 820.0),
            2,
        );
        let title_y = meta_y - 8.0 - title.size().y;
        p.galley(pos2(left - 2.0, title_y), title, TEXT);
        let chip = spaced(&p, g.store.short(), semi(11.5), MUTED, 1.6);
        let cy = title_y - 14.0 - chip.size().y / 2.0;
        p.circle_filled(pos2(left + 4.0, cy), 4.0, rgb(g.store.dot()));
        p.galley(pos2(left + 16.0, cy - chip.size().y / 2.0), chip, MUTED);

        // Knöpfe
        let launching = self
            .launching
            .as_ref()
            .is_some_and(|(id, t0)| *id == g.id && now - t0 < 4.0);
        if launching {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        let pr = Rect::from_min_size(pos2(left, btn_top), vec2(212.0, btn_h));
        let label = if launching {
            "WIRD GESTARTET"
        } else {
            "SPIELEN"
        };
        if button(
            ui,
            pr,
            Id::unique("play_btn"),
            label,
            (!launching).then_some(Icon::Play),
            true,
            17.0,
        )
        .clicked()
            && !launching
        {
            self.actions.push(Action::Play(g.id.clone()));
        }
        let fav = self.settings.favorites.contains(&g.id);
        let fr = Rect::from_min_size(pos2(pr.right() + 12.0, btn_top), vec2(btn_h, btn_h));
        if button(
            ui,
            fr,
            Id::unique("fav_btn"),
            "",
            Some(Icon::Star(fav)),
            false,
            18.0,
        )
        .on_hover_text(if fav {
            "Aus Favoriten entfernen"
        } else {
            "Zu Favoriten hinzufügen"
        })
        .clicked()
        {
            self.actions.push(Action::Fav(g.id.clone()));
        }
        if fav {
            icon(
                ui.painter(),
                Icon::Star(true),
                fr.center(),
                18.0 * 1.05,
                ACCENT_HI,
            );
        }
        let mr = Rect::from_min_size(pos2(fr.right() + 12.0, btn_top), vec2(btn_h, btn_h));
        let more = button(
            ui,
            mr,
            Id::unique("more_btn"),
            "",
            Some(Icon::Dots),
            false,
            18.0,
        )
        .on_hover_text("Mehr");
        egui::Popup::menu(&more).show(|ui| {
            ui.set_min_width(240.0);
            self.menu_items(ui, &g);
        });

        // Bildquelle-Hinweis, wenn es ein Suchergebnis ist
        if self.settings.web_images
            && g.store != Store::Steam
            && self.hero_cur.is_some()
            && !self.settings.hero_file.contains_key(&g.id)
        {
            let hint_r = Rect::from_min_size(
                pos2(r.right() - 44.0 - 36.0, r.bottom() - 36.0 - 36.0),
                vec2(36.0, 36.0),
            );
            let resp = ui.interact(hint_r, Id::unique("hero_img_btn"), Sense::click());
            let h = ctx.animate_bool_with_time(resp.id, resp.hovered(), 0.12);
            ui.painter().rect_filled(
                hint_r,
                CornerRadius::same(6),
                Color32::from_black_alpha((90.0 + 80.0 * h) as u8),
            );
            icon(
                ui.painter(),
                Icon::Image,
                hint_r.center(),
                16.0,
                lerp_color(MUTED, TEXT, h),
            );
            if resp
                .on_hover_text("Anderes Hintergrundbild suchen")
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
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
            View::Store(s) => s.label().into(),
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
        let cr = Rect::from_min_size(
            pos2(r.left() + pad + tw + 10.0, ty + 3.0),
            vec2(cnt.size().x + 14.0, 20.0),
        );
        p.rect_filled(cr, CornerRadius::same(10), SURFACE2);
        p.galley(
            pos2(cr.left() + 7.0, cr.center().y - cnt.size().y / 2.0),
            cnt,
            MUTED,
        );

        if self.view != View::Recent {
            let opts = [("A–Z", Sort::Name), ("Zuletzt gespielt", Sort::Recent)];
            let gals: Vec<_> = opts
                .iter()
                .map(|(l, _)| p.layout_no_wrap((*l).into(), semi(12.5), MUTED))
                .collect();
            let w: f32 = gals.iter().map(|g| g.size().x + 24.0).sum::<f32>() + 6.0;
            let sr = Rect::from_min_size(pos2(r.right() - pad - w, ty - 2.0), vec2(w, 30.0));
            p.rect_filled(sr, CornerRadius::same(7), SURFACE);
            p.rect_stroke(
                sr,
                CornerRadius::same(7),
                Stroke::new(1.0, BORDER),
                StrokeKind::Inside,
            );
            let mut x = sr.left() + 3.0;
            for ((_, s), g) in opts.iter().zip(gals) {
                let seg =
                    Rect::from_min_size(pos2(x, sr.top() + 3.0), vec2(g.size().x + 24.0, 24.0));
                let resp = ui.interact(seg, Id::unique(("sort", *s as u8)), Sense::click());
                let on = self.settings.sort == *s;
                if on {
                    p.rect_filled(seg, CornerRadius::same(5), SURFACE3);
                }
                let col = if on || resp.hovered() { TEXT } else { MUTED };
                p.galley(
                    pos2(seg.left() + 12.0, seg.center().y - g.size().y / 2.0),
                    g,
                    col,
                );
                if resp
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    self.settings.sort = *s;
                    self.settings.save();
                }
                x += seg.width();
            }
        }

        let area = Rect::from_min_max(pos2(r.left(), r.top() + 44.0), r.max);
        if vis.is_empty() {
            let (head, sub) = if !self.search.trim().is_empty() {
                (
                    "Keine Treffer".to_string(),
                    format!("Kein Spiel passt zu „{}“.", self.search.trim()),
                )
            } else if self.view == View::Fav {
                (
                    "Noch keine Favoriten".into(),
                    "Markiere ein Spiel mit dem Stern, dann landet es hier.".into(),
                )
            } else if self.view == View::Recent {
                (
                    "Noch nichts gespielt".into(),
                    "Gestartete Spiele erscheinen hier.".into(),
                )
            } else {
                (
                    "Hier ist noch nichts".into(),
                    "Keine Spiele dieser Plattform gefunden.".into(),
                )
            };
            let c = area.center() - vec2(0.0, 30.0);
            p.text(c, Align2::CENTER_BOTTOM, head, semi(17.0), TEXT);
            p.text(
                c + vec2(0.0, 8.0),
                Align2::CENTER_TOP,
                sub,
                reg(14.0),
                MUTED,
            );
            return;
        }

        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
        egui::ScrollArea::vertical()
            .id_salt("grid")
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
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
                    let (row_r, _) = ui.allocate_exact_size(
                        vec2(ui.available_width(), ch + name_h),
                        Sense::hover(),
                    );
                    for (k, &gi) in row.iter().enumerate() {
                        let x = row_r.left() + pad + k as f32 * (cw + gap);
                        self.card(
                            ui,
                            Rect::from_min_size(pos2(x, row_r.top()), vec2(cw, ch)),
                            name_h,
                            gi,
                        );
                    }
                    ui.add_space(gap * 0.6);
                }
                ui.add_space(32.0);
            });
        grad(
            &p,
            Rect::from_min_size(area.min, vec2(area.width() - 12.0, 14.0)),
            BG,
            Color32::TRANSPARENT,
            true,
        );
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
                Shadow {
                    offset: [0, 10],
                    blur: 26,
                    spread: 0,
                    color: Color32::from_black_alpha((110.0 * hov) as u8),
                }
                .as_shape(cr, CornerRadius::same(8)),
            );
        }
        match self.imgs.get(&self.chain(&g, Kind::Tile), TILE_W) {
            Look::Ready(t) => paint_img(&p, cr, &t, 0.3, 8, Color32::WHITE),
            Look::Loading => {
                let now = ctx.input(|i| i.time);
                let pulse = ((now * 2.6).sin() as f32 * 0.5 + 0.5) * 0.6;
                p.rect_filled(
                    cr,
                    CornerRadius::same(8),
                    lerp_color(SURFACE, SURFACE2, pulse),
                );
                icon(
                    &p,
                    Icon::Image,
                    cr.center(),
                    22.0,
                    Color32::from_white_alpha(28),
                );
                ctx.request_repaint_after(std::time::Duration::from_millis(33));
            }
            Look::Missing => {
                let tex = &self.grads[&g.store];
                p.add(
                    RectShape::filled(cr, CornerRadius::same(8), Color32::WHITE)
                        .with_texture(tex.id(), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))),
                );
                let ch = g
                    .name
                    .chars()
                    .next()
                    .unwrap_or('?')
                    .to_uppercase()
                    .to_string();
                p.text(
                    cr.center() - vec2(0.0, cr.height() * 0.08),
                    Align2::CENTER_CENTER,
                    ch,
                    bold(cr.width() * 0.5),
                    Color32::from_white_alpha(40),
                );
                let n = wrapped(
                    &p,
                    &g.name.to_uppercase(),
                    bold(13.0),
                    Color32::from_white_alpha(200),
                    cr.width() - 24.0,
                    3,
                );
                p.galley(
                    pos2(cr.left() + 12.0, cr.bottom() - 12.0 - n.size().y),
                    n,
                    TEXT,
                );
            }
        }
        // Rahmen
        if sel {
            p.rect_stroke(
                cr.expand(3.0),
                CornerRadius::same(11),
                Stroke::new(2.0, ACCENT),
                StrokeKind::Middle,
            );
        } else {
            p.rect_stroke(
                cr,
                CornerRadius::same(8),
                Stroke::new(1.0, Color32::from_white_alpha((14.0 + 40.0 * hov) as u8)),
                StrokeKind::Inside,
            );
        }
        // Favorit-Abzeichen
        if self.settings.favorites.contains(&g.id) {
            let c = pos2(cr.right() - 18.0, cr.top() + 18.0);
            p.circle_filled(c, 12.0, Color32::from_rgba_unmultiplied(10, 12, 16, 200));
            icon(&p, Icon::Star(true), c, 13.0, ACCENT_HI);
        }

        // Name + Plattform
        let ng = wrapped(
            &p,
            &g.name,
            semi(14.0),
            if sel || hovered {
                TEXT
            } else {
                lerp_color(MUTED, TEXT, 0.6)
            },
            r.width(),
            1,
        );
        p.galley(pos2(r.left(), r.bottom() + 10.0), ng, TEXT);
        let sg = p.layout_no_wrap(g.store.label().into(), reg(12.0), FAINT);
        p.galley(pos2(r.left(), r.bottom() + 29.0), sg, FAINT);

        // Play-Knopf beim Hover
        let mut played = false;
        if hov > 0.01 {
            let pc = pos2(cr.right() - 26.0, cr.bottom() - 26.0);
            let pr = Rect::from_center_size(pc, Vec2::splat(38.0));
            let presp = ui.interact(pr, id.with("play"), Sense::click());
            let ph = presp.hovered();
            let col = if ph { ACCENT_HI } else { ACCENT };
            p.circle_filled(pc, 19.0 * (0.85 + 0.15 * hov), col.gamma_multiply(hov));
            icon(
                &p,
                Icon::Play,
                pc + vec2(1.5, 0.0),
                14.0,
                Color32::from_white_alpha((255.0 * hov) as u8),
            );
            if presp
                .on_hover_text("Spielen")
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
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
            ui.set_min_width(240.0);
            self.menu_items(ui, &g);
        });
    }

    fn empty_library(&mut self, ui: &mut Ui, r: Rect) {
        self.drag_zone(
            ui,
            Rect::from_min_size(r.min, vec2(r.width() - 140.0, 40.0)),
            "empty_drag",
        );
        let p = ui.painter();
        let c = r.center() - vec2(0.0, 40.0);
        p.text(
            c,
            Align2::CENTER_BOTTOM,
            "Keine Spiele gefunden",
            bold(28.0),
            TEXT,
        );
        p.text(
            c + vec2(0.0, 12.0),
            Align2::CENTER_TOP,
            "Installiere Spiele über Steam, Epic oder Riot – oder füge eine .exe hinzu.",
            reg(15.0),
            MUTED,
        );
        let br = Rect::from_center_size(c + vec2(0.0, 84.0), vec2(240.0, 48.0));
        if button(
            ui,
            br,
            Id::unique("empty_add"),
            "SPIEL HINZUFÜGEN",
            Some(Icon::Plus),
            true,
            14.0,
        )
        .clicked()
        {
            let ctx = ui.ctx().clone();
            self.add_custom(&ctx);
        }
    }

    // ------------------------------------------------ Dialoge

    fn dialogs(&mut self, ctx: &egui::Context) {
        let frame = egui::Frame::new()
            .fill(SURFACE)
            .stroke(Stroke::new(1.0, SURFACE3))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(egui::Margin::same(26))
            .shadow(Shadow {
                offset: [0, 16],
                blur: 40,
                spread: 0,
                color: Color32::from_black_alpha(150),
            });

        if self.settings_open {
            let mut close = false;
            let mut clear = false;
            let mut retry = false;
            let resp = egui::Modal::new(Id::unique("settings")).frame(frame).backdrop_color(Color32::from_black_alpha(150)).show(ctx, |ui| {
                ui.set_width(500.0);
                ui.label(egui::RichText::new("Einstellungen").font(bold(22.0)).color(TEXT));
                ui.add_space(18.0);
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
                    ui.add_space(14.0);
                    let (sep, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().rect_filled(sep, CornerRadius::ZERO, BORDER);
                    ui.add_space(14.0);
                };
                let mut web = self.settings.web_images;
                row(
                    ui,
                    "Backup-Bilder aus dem Internet",
                    "Fehlende Cover und Hintergründe holt der Launcher automatisch aus der Google-Bildersuche. Blockt Google, wird Bing verwendet.",
                    &mut |ui| {
                        toggle(ui, &mut web);
                    },
                );
                let mut mini = self.settings.minimize_on_launch;
                row(ui, "Nach dem Spielstart minimieren", "Der Launcher geht in die Taskleiste, sobald ein Spiel startet.", &mut |ui| {
                    toggle(ui, &mut mini);
                });
                let mb = self.cache_bytes as f64 / 1_048_576.0;
                row(ui, "Bild-Cache", &format!("{mb:.1} MB auf diesem PC. Leeren lädt alle Bilder neu."), &mut |ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(108.0, 34.0), Sense::hover());
                    if button(ui, r, Id::unique("set_clear"), "LEEREN", None, false, 12.0).clicked() {
                        clear = true;
                    }
                });
                row(ui, "Fehlende Bilder", "Bilder, die beim letzten Versuch nicht geladen wurden, erneut suchen.", &mut |ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(108.0, 34.0), Sense::hover());
                    if button(ui, r, Id::unique("set_retry"), "ERNEUT", None, false, 12.0).clicked() {
                        retry = true;
                    }
                });
                if web != self.settings.web_images || mini != self.settings.minimize_on_launch {
                    self.settings.web_images = web;
                    self.settings.minimize_on_launch = mini;
                    self.settings.save();
                }
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(200.0, 32.0), Sense::hover());
                    let w = wordmark(ui.painter(), pos2(r.left(), r.center().y), 15.0);
                    ui.painter().text(pos2(r.left() + w + 8.0, r.center().y), Align2::LEFT_CENTER, format!("Launcher v{VERSION}"), reg(12.5), FAINT);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (br, _) = ui.allocate_exact_size(vec2(120.0, 36.0), Sense::hover());
                        if button(ui, br, Id::unique("settings_close"), "FERTIG", None, true, 13.0).clicked() {
                            close = true;
                        }
                    });
                });
            });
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
            if close || resp.should_close() {
                self.settings_open = false;
            }
        }

        if let Some((id, mut buf)) = self.rename.take() {
            let mut keep = true;
            let mut save = false;
            let resp = egui::Modal::new(Id::unique("rename")).frame(frame).backdrop_color(Color32::from_black_alpha(150)).show(ctx, |ui| {
                ui.set_width(420.0);
                ui.label(egui::RichText::new("Spiel umbenennen").font(bold(20.0)).color(TEXT));
                ui.add_space(4.0);
                ui.label(egui::RichText::new("Der Name wird auch für die Bildersuche verwendet. Leer lassen = Originalname.").font(reg(13.0)).color(MUTED));
                ui.add_space(16.0);
                let te = egui::Frame::new()
                    .fill(BG)
                    .stroke(Stroke::new(1.0, ACCENT))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(egui::Margin::symmetric(12, 10))
                    .show(ui, |ui| {
                        ui.add(egui::TextEdit::singleline(&mut buf).id(Id::unique("rename_edit")).frame(egui::Frame::NONE).font(reg(15.0)).desired_width(f32::INFINITY))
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
                        if button(ui, r1, Id::unique("rn_save"), "SPEICHERN", None, true, 13.0).clicked() {
                            save = true;
                        }
                        let (r2, _) = ui.allocate_exact_size(vec2(120.0, 38.0), Sense::hover());
                        if button(ui, r2, Id::unique("rn_cancel"), "ABBRECHEN", None, false, 13.0).clicked() {
                            keep = false;
                        }
                    });
                });
            });
            if save {
                let name = buf.trim().to_string();
                if name.is_empty() {
                    self.settings.renamed.remove(&id);
                    if let Some(c) = self
                        .settings
                        .custom
                        .iter_mut()
                        .find(|c| format!("custom:{}", c.exe) == id)
                    {
                        c.name = web::clean_name(
                            std::path::Path::new(&c.exe)
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or(""),
                        );
                    }
                } else {
                    self.settings.renamed.insert(id.clone(), name);
                }
                self.settings.save();
                self.rescan();
                keep = false;
            }
            if keep && !resp.should_close() {
                self.rename = Some((id, buf));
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
        let fade_in =
            ((now - (t.until - if t.err { 6.0 } else { 3.0 })) / 0.18).clamp(0.0, 1.0) as f32;
        let fade_out = (1.0 - (now - t.until) / 0.3).clamp(0.0, 1.0) as f32;
        let a = fade_in.min(fade_out);
        let screen = ctx.content_rect();
        let p = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            Id::unique("toast"),
        ));
        let g = wrapped(&p, &t.text, semi(14.0), TEXT, 520.0, 2);
        let size = g.size() + vec2(44.0, 26.0);
        let cx = screen.left() + SIDE_W + (screen.width() - SIDE_W) / 2.0;
        let r = Rect::from_center_size(
            pos2(cx, screen.bottom() - 40.0 - size.y / 2.0 + 10.0 * (1.0 - a)),
            size,
        );
        p.add(
            Shadow {
                offset: [0, 8],
                blur: 24,
                spread: 0,
                color: Color32::from_black_alpha((120.0 * a) as u8),
            }
            .as_shape(r, CornerRadius::same(10)),
        );
        p.rect_filled(r, CornerRadius::same(10), SURFACE2.gamma_multiply(a));
        p.rect_stroke(
            r,
            CornerRadius::same(10),
            Stroke::new(
                1.0,
                (if t.err { DANGER } else { SURFACE3 }).gamma_multiply(a),
            ),
            StrokeKind::Inside,
        );
        p.circle_filled(
            pos2(r.left() + 18.0, r.center().y),
            4.0,
            (if t.err { DANGER } else { ACCENT_HI }).gamma_multiply(a),
        );
        p.galley(
            pos2(r.left() + 30.0, r.center().y - g.size().y / 2.0),
            g,
            TEXT.gamma_multiply(a),
        );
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
            (
                Rect::from_min_max(
                    pos2(r.left() + c, r.top()),
                    pos2(r.right() - c, r.top() + m),
                ),
                D::North,
                C::ResizeVertical,
            ),
            (
                Rect::from_min_max(
                    pos2(r.left() + c, r.bottom() - m),
                    pos2(r.right() - c, r.bottom()),
                ),
                D::South,
                C::ResizeVertical,
            ),
            (
                Rect::from_min_max(
                    pos2(r.left(), r.top() + c),
                    pos2(r.left() + m, r.bottom() - c),
                ),
                D::West,
                C::ResizeHorizontal,
            ),
            (
                Rect::from_min_max(
                    pos2(r.right() - m, r.top() + c),
                    pos2(r.right(), r.bottom() - c),
                ),
                D::East,
                C::ResizeHorizontal,
            ),
            (
                Rect::from_min_size(r.left_top(), Vec2::splat(c)),
                D::NorthWest,
                C::ResizeNwSe,
            ),
            (
                Rect::from_min_size(pos2(r.right() - c, r.top()), Vec2::splat(c)),
                D::NorthEast,
                C::ResizeNeSw,
            ),
            (
                Rect::from_min_size(pos2(r.left(), r.bottom() - c), Vec2::splat(c)),
                D::SouthWest,
                C::ResizeNeSw,
            ),
            (
                Rect::from_min_size(pos2(r.right() - c, r.bottom() - c), Vec2::splat(c)),
                D::SouthEast,
                C::ResizeNwSe,
            ),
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

fn nav_item(
    ui: &mut Ui,
    r: Rect,
    ic: NavIcon,
    label: &str,
    count: Option<usize>,
    active: bool,
    dim: bool,
) -> egui::Response {
    let id = Id::unique(("nav", label));
    let resp = ui.interact(r, id, Sense::click());
    let hov = ui.ctx().animate_bool_with_time(id, resp.hovered(), 0.1);
    let p = ui.painter();
    if active {
        p.rect_filled(r, CornerRadius::same(7), SURFACE2);
        p.rect_filled(
            Rect::from_min_size(pos2(r.left(), r.top() + 9.0), vec2(3.0, r.height() - 18.0)),
            CornerRadius::same(2),
            ACCENT,
        );
    } else if hov > 0.0 {
        p.rect_filled(
            r,
            CornerRadius::same(7),
            Color32::from_white_alpha((7.0 * hov) as u8),
        );
    }
    let fg = if active {
        TEXT
    } else if dim {
        FAINT
    } else {
        lerp_color(MUTED, TEXT, hov)
    };
    let ic_c = pos2(r.left() + 22.0, r.center().y);
    match ic {
        NavIcon::Icon(i) => icon(p, i, ic_c, 16.0, if active { ACCENT_HI } else { fg }),
        NavIcon::Dot(c) => {
            p.circle_filled(ic_c, 4.5, if dim { c.gamma_multiply(0.4) } else { c });
        }
    }
    p.text(
        pos2(r.left() + 42.0, r.center().y),
        Align2::LEFT_CENTER,
        label,
        if active { semi(14.0) } else { reg(14.0) },
        fg,
    );
    if let Some(n) = count {
        p.text(
            pos2(r.right() - 12.0, r.center().y),
            Align2::RIGHT_CENTER,
            n.to_string(),
            reg(12.5),
            if active { MUTED } else { FAINT },
        );
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}
