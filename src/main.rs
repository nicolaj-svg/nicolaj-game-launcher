#![windows_subsystem = "windows"]

mod data;
mod imgs;

use data::{Game, Settings, Store};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use imgs::Imgs;

const BG: Color32 = Color32::from_rgb(14, 16, 20);
const SURFACE: Color32 = Color32::from_rgb(22, 25, 31);
const SURFACE2: Color32 = Color32::from_rgb(28, 32, 39);
const BORDER: Color32 = Color32::from_rgb(38, 43, 52);
const TEXT: Color32 = Color32::from_rgb(233, 235, 240);
const MUTED: Color32 = Color32::from_rgb(160, 167, 179);
const FAINT: Color32 = Color32::from_rgb(111, 118, 130);
const ACCENT: Color32 = Color32::from_rgb(101, 116, 255);
const ACCENT_HI: Color32 = Color32::from_rgb(131, 143, 255);

fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

#[derive(Clone, Copy, PartialEq)]
enum Filter {
    All,
    Fav,
    Store(Store),
}

struct App {
    games: Vec<Game>,
    selected: Option<String>,
    filter: Filter,
    search: String,
    settings: Settings,
    imgs: Imgs,
    error: Option<String>,
}

fn load_icon() -> egui::IconData {
    let img = image::load_from_memory(include_bytes!("../assets/icon.png")).expect("icon").to_rgba8();
    egui::IconData { width: img.width(), height: img.height(), rgba: img.into_raw() }
}

fn main() -> eframe::Result {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Allet wat man brocht")
            .with_inner_size([1200.0, 740.0])
            .with_min_inner_size([900.0, 560.0])
            .with_decorations(false)
            .with_icon(load_icon()),
        ..Default::default()
    };
    eframe::run_native("Allet wat man brocht", opts, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_style(&cc.egui_ctx);
        let settings = Settings::load();
        let games = data::scan_all(&settings);
        let selected = games.first().map(|g| g.id.clone());
        Self { games, selected, filter: Filter::All, search: String::new(), settings, imgs: Imgs::new(&cc.egui_ctx), error: None }
    }

    fn rescan(&mut self) {
        self.games = data::scan_all(&self.settings);
        if self.selected.as_ref().map(|s| !self.games.iter().any(|g| &g.id == s)).unwrap_or(true) {
            self.selected = self.games.first().map(|g| g.id.clone());
        }
    }

    fn visible(&self) -> Vec<usize> {
        let q = self.search.trim().to_lowercase();
        self.games
            .iter()
            .enumerate()
            .filter(|(_, g)| match self.filter {
                Filter::All => true,
                Filter::Fav => self.settings.favorites.contains(&g.id),
                Filter::Store(s) => g.store == s,
            })
            .filter(|(_, g)| q.is_empty() || g.name.to_lowercase().contains(&q))
            .map(|(i, _)| i)
            .collect()
    }

    fn toggle_fav(&mut self, id: &str) {
        if let Some(p) = self.settings.favorites.iter().position(|f| f == id) {
            self.settings.favorites.remove(p);
        } else {
            self.settings.favorites.push(id.to_string());
        }
        self.settings.save();
    }

    fn play(&mut self, g: &Game) {
        match data::launch(g) {
            Ok(()) => {
                self.settings.last_played.insert(g.id.clone(), chrono::Local::now().to_rfc3339());
                self.settings.save();
                self.error = None;
            }
            Err(e) => self.error = Some(format!("{} konnte nicht gestartet werden: {e}", g.name)),
        }
    }

    fn add_custom(&mut self) {
        if let Some(p) = rfd::FileDialog::new().add_filter("Programme", &["exe"]).set_title("Spiel auswählen").pick_file() {
            let name = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            self.settings.custom.push(data::CustomGame { name, exe: p.to_string_lossy().to_string() });
            self.settings.save();
            self.rescan();
        }
    }

    fn last_text(&self, id: &str) -> String {
        self.settings
            .last_played
            .get(id)
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
            .map(|d| format!("Zuletzt gespielt am {}", d.format("%d.%m.%Y")))
            .unwrap_or_else(|| "Noch nie gespielt".into())
    }
}

fn setup_style(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let load = |f: &mut FontDefinitions, name: &str, file: &str| -> bool {
        match std::fs::read(format!("C:\\Windows\\Fonts\\{file}")) {
            Ok(b) => {
                f.font_data.insert(name.into(), std::sync::Arc::new(FontData::from_owned(b)));
                true
            }
            Err(_) => false,
        }
    };
    let reg = load(&mut fonts, "segoe", "segoeui.ttf");
    let sym = load(&mut fonts, "segsym", "seguisym.ttf");
    let bld = load(&mut fonts, "segoeb", "segoeuib.ttf");
    let prop = fonts.families.entry(FontFamily::Proportional).or_default();
    if sym {
        prop.push("segsym".into());
    }
    if reg {
        prop.insert(0, "segoe".into());
    }
    let mut b: Vec<String> = Vec::new();
    if bld {
        b.push("segoeb".into());
    }
    if sym {
        b.push("segsym".into());
    }
    b.extend(fonts.families[&FontFamily::Proportional].clone());
    fonts.families.insert(FontFamily::Name("bold".into()), b);
    ctx.set_fonts(fonts);

    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = SURFACE;
    v.extreme_bg_color = SURFACE;
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = ACCENT;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    ctx.set_visuals(v);
}

fn vgrad(p: &egui::Painter, r: Rect, top: Color32, bottom: Color32) {
    let mut m = egui::Mesh::default();
    m.colored_vertex(r.left_top(), top);
    m.colored_vertex(r.right_top(), top);
    m.colored_vertex(r.right_bottom(), bottom);
    m.colored_vertex(r.left_bottom(), bottom);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(egui::Shape::mesh(m));
}

fn hgrad(p: &egui::Painter, r: Rect, left: Color32, right: Color32) {
    let mut m = egui::Mesh::default();
    m.colored_vertex(r.left_top(), left);
    m.colored_vertex(r.right_top(), right);
    m.colored_vertex(r.right_bottom(), right);
    m.colored_vertex(r.left_bottom(), left);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(egui::Shape::mesh(m));
}

/// Textur "cover"-artig in Rect zeichnen; `anchor_y` 0..1 bestimmt den sichtbaren Ausschnitt.
fn paint_cover(p: &egui::Painter, r: Rect, tex: &egui::TextureHandle, anchor_y: f32) {
    let ts = tex.size_vec2();
    let (ra, ia) = (r.aspect_ratio(), ts.x / ts.y);
    let uv = if ia > ra {
        let w = ra / ia;
        let x0 = (1.0 - w) * 0.5;
        Rect::from_min_max(Pos2::new(x0, 0.0), Pos2::new(x0 + w, 1.0))
    } else {
        let h = ia / ra;
        let y0 = (1.0 - h) * anchor_y;
        Rect::from_min_max(Pos2::new(0.0, y0), Pos2::new(1.0, y0 + h))
    };
    p.image(tex.id(), r, uv, Color32::WHITE);
}

fn tint(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _f: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.imgs.pump(&ctx);
        self.title_bar(ui);
        self.rail(ui);
        self.hero(ui);
    }
}

impl App {
    fn title_bar(&mut self, root: &mut egui::Ui) {
        let ctx = &root.ctx().clone();
        egui::Panel::top("title")
            .exact_size(48.0)
            .frame(egui::Frame::new().fill(SURFACE).stroke(Stroke::new(1.0, BORDER)))
            .show(root, |ui| {
                let bar = ui.max_rect();
                let drag = ui.interact(bar, ui.id().with("drag"), Sense::click_and_drag());
                if drag.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                if drag.double_clicked() {
                    let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
                }

                // Wortmarke nicolaj▍
                let p = ui.painter();
                let g = p.layout_no_wrap("nicolaj".into(), bold(19.0), TEXT);
                let lx = bar.left() + 20.0;
                let cy = bar.center().y;
                p.galley(Pos2::new(lx, cy - g.size().y / 2.0), g.clone(), TEXT);
                p.rect_filled(
                    Rect::from_min_size(Pos2::new(lx + g.size().x + 3.0, cy - 9.0), Vec2::new(3.0, 19.0)),
                    CornerRadius::same(1),
                    ACCENT,
                );

                // Tabs
                let tabs = [
                    ("ALLE", Filter::All),
                    ("FAVORITEN", Filter::Fav),
                    ("STEAM", Filter::Store(Store::Steam)),
                    ("EPIC", Filter::Store(Store::Epic)),
                    ("RIOT", Filter::Store(Store::Riot)),
                    ("EIGENE", Filter::Store(Store::Custom)),
                ];
                let mut x = lx + g.size().x + 60.0;
                for (label, f) in tabs {
                    let gal = ui.painter().layout_no_wrap(label.into(), bold(13.0), MUTED);
                    let r = Rect::from_min_size(Pos2::new(x, bar.top()), Vec2::new(gal.size().x + 28.0, bar.height()));
                    let resp = ui.interact(r, ui.id().with(label), Sense::click());
                    let on = self.filter == f;
                    let col = if on { TEXT } else if resp.hovered() { Color32::from_rgb(200, 205, 214) } else { MUTED };
                    ui.painter().galley(Pos2::new(r.left() + 14.0, cy - gal.size().y / 2.0), gal.clone(), col);
                    if on {
                        ui.painter().rect_filled(
                            Rect::from_min_size(Pos2::new(r.left() + 14.0, bar.bottom() - 3.0), Vec2::new(gal.size().x, 3.0)),
                            CornerRadius::ZERO,
                            ACCENT,
                        );
                    }
                    if resp.clicked() {
                        self.filter = f;
                    }
                    resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    x += r.width();
                }

                // Fenster-Buttons (rechts)
                let mut rx = bar.right();
                for kind in 0..3 {
                    let r = Rect::from_min_size(Pos2::new(rx - 48.0, bar.top()), Vec2::new(48.0, bar.height() - 1.0));
                    rx -= 48.0;
                    let resp = ui.interact(r, ui.id().with(("wb", kind)), Sense::click());
                    if resp.hovered() {
                        let fill = if kind == 0 { Color32::from_rgb(196, 43, 28) } else { SURFACE2 };
                        ui.painter().rect_filled(r, CornerRadius::ZERO, fill);
                    }
                    let c = r.center();
                    let st = Stroke::new(1.3, TEXT);
                    match kind {
                        0 => {
                            ui.painter().line_segment([c + Vec2::new(-5.0, -5.0), c + Vec2::new(5.0, 5.0)], st);
                            ui.painter().line_segment([c + Vec2::new(-5.0, 5.0), c + Vec2::new(5.0, -5.0)], st);
                        }
                        1 => {
                            ui.painter().rect_stroke(Rect::from_center_size(c, Vec2::splat(10.0)), CornerRadius::ZERO, st, StrokeKind::Middle);
                        }
                        _ => {
                            ui.painter().line_segment([c + Vec2::new(-5.0, 0.0), c + Vec2::new(5.0, 0.0)], st);
                        }
                    }
                    if resp.clicked() {
                        match kind {
                            0 => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                            1 => {
                                let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
                            }
                            _ => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
                        }
                    }
                }

                // Suche
                let sr = Rect::from_min_size(Pos2::new(rx - 24.0 - 250.0, cy - 16.0), Vec2::new(250.0, 32.0));
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(sr));
                egui::Frame::new()
                    .fill(BG)
                    .stroke(Stroke::new(1.0, BORDER))
                    .corner_radius(CornerRadius::same(3))
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(&mut child, |ui| {
                        ui.add_sized(
                            [sr.width() - 22.0, 18.0],
                            egui::TextEdit::singleline(&mut self.search)
                                .frame(egui::Frame::NONE)
                                .hint_text(RichText::new("Suchen").color(FAINT))
                                .text_color(TEXT),
                        );
                    });
            });
    }

    fn rail(&mut self, root: &mut egui::Ui) {
        let ctx = &root.ctx().clone();
        let vis = self.visible();
        egui::Panel::left("rail")
            .exact_size(92.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(SURFACE).stroke(Stroke::new(1.0, BORDER)))
            .show(root, |ui| {
                let h = ui.available_height() - 112.0;
                egui::ScrollArea::vertical().max_height(h).auto_shrink([false, false]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                    ui.add_space(12.0);
                    for &i in &vis {
                        let g = self.games[i].clone();
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(92.0, 72.0), Sense::click());
                        let tile = Rect::from_center_size(r.center(), Vec2::splat(56.0));
                        let sel = self.selected.as_deref() == Some(g.id.as_str());
                        let p = ui.painter();
                        match self.imgs.get(&g.tile, 240) {
                            Some(t) => {
                                // Poster hochkant → oben ausrichten, wirkt wie Riot-Icon
                                let clipped = p.with_clip_rect(tile);
                                paint_cover(&clipped, tile, &t, 0.15);
                            }
                            None => {
                                let (a, b) = g.store.colors();
                                vgrad(p, tile, tint(a), tint(b));
                                p.text(tile.center(), Align2::CENTER_CENTER, g.name.chars().next().unwrap_or('?').to_uppercase().to_string(), bold(24.0), Color32::from_white_alpha(120));
                            }
                        }
                        let fade = ctx.animate_bool(ui.id().with(&g.id), sel || resp.hovered());
                        if !sel {
                            p.rect_filled(tile, CornerRadius::ZERO, Color32::from_black_alpha((110.0 * (1.0 - fade)) as u8));
                        }
                        p.rect_stroke(tile, CornerRadius::ZERO, Stroke::new(if sel { 2.0 } else { 1.0 }, if sel { ACCENT } else { BORDER }), StrokeKind::Inside);
                        if sel {
                            p.rect_filled(Rect::from_min_size(Pos2::new(r.left(), tile.top()), Vec2::new(3.0, tile.height())), CornerRadius::ZERO, ACCENT);
                        }
                        if resp.clicked() {
                            self.selected = Some(g.id.clone());
                        }
                        resp.on_hover_text(&g.name).on_hover_cursor(egui::CursorIcon::PointingHand);
                    }
                });

                ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                    ui.add_space(14.0);
                    if rail_button(ui, "↻", "Neu scannen") {
                        self.rescan();
                    }
                    ui.add_space(8.0);
                    if rail_button(ui, "+", "Spiel hinzufügen") {
                        self.add_custom();
                    }
                });
            });
    }

    fn hero(&mut self, root: &mut egui::Ui) {
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG)).show(root, |ui| {
            let r = ui.max_rect();
            let sel = self.selected.clone().and_then(|id| self.games.iter().find(|g| g.id == id).cloned());
            let Some(g) = sel else {
                ui.painter().text(r.center() - Vec2::new(0.0, 20.0), Align2::CENTER_CENTER, "Keine Spiele gefunden", bold(26.0), TEXT);
                ui.painter().text(r.center() + Vec2::new(0.0, 14.0), Align2::CENTER_CENTER, "Installiere Spiele in Steam, Epic oder Riot – oder füge ein eigenes hinzu.", FontId::proportional(15.0), MUTED);
                let br = Rect::from_center_size(r.center() + Vec2::new(0.0, 70.0), Vec2::new(200.0, 44.0));
                if big_button(ui, br, "SPIEL HINZUFÜGEN", 14.0, true) {
                    self.add_custom();
                }
                return;
            };

            // Hintergrund
            let p = ui.painter().with_clip_rect(r);
            match self.imgs.get(&g.hero, 1600).or_else(|| self.imgs.get(&g.tile, 600)) {
                Some(t) => paint_cover(&p, r, &t, 0.0),
                None => {
                    let (a, b) = g.store.colors();
                    vgrad(&p, r, tint(a), tint(b));
                    p.text(Pos2::new(r.right() - 220.0, r.center().y - 40.0), Align2::CENTER_CENTER, g.name.chars().next().unwrap_or('?').to_uppercase().to_string(), bold(360.0), Color32::from_white_alpha(14));
                }
            }
            // Verläufe für Lesbarkeit: links + unten
            hgrad(&p, Rect::from_min_max(r.left_top(), Pos2::new(r.left() + r.width() * 0.6, r.bottom())), Color32::from_black_alpha(190), Color32::TRANSPARENT);
            vgrad(&p, Rect::from_min_max(Pos2::new(r.left(), r.bottom() - 340.0), r.right_bottom()), Color32::TRANSPARENT, Color32::from_rgba_unmultiplied(14, 16, 20, 245));

            // Texte
            let left = r.left() + 56.0;
            let base = r.bottom() - 70.0;
            p.text(Pos2::new(left, base - 190.0), Align2::LEFT_TOP, g.store.label(), bold(13.0), ACCENT_HI);
            let title = p.layout(g.name.to_uppercase(), bold(56.0), TEXT, (r.width() - 112.0).max(300.0));
            let th = title.size().y;
            p.galley(Pos2::new(left, base - 165.0), title, TEXT);
            p.text(Pos2::new(left, base - 165.0 + th + 8.0), Align2::LEFT_TOP, self.last_text(&g.id), FontId::proportional(14.0), MUTED);

            // Buttons
            let play = Rect::from_min_size(Pos2::new(left, base - 36.0), Vec2::new(230.0, 56.0));
            if big_button(ui, play, "SPIELEN", 19.0, true) {
                self.play(&g);
            }
            let fav = self.settings.favorites.contains(&g.id);
            let fr = Rect::from_min_size(Pos2::new(play.right() + 12.0, play.top()), Vec2::new(150.0, 56.0));
            if big_button(ui, fr, if fav { "★  FAVORIT" } else { "☆  FAVORIT" }, 14.0, false) {
                self.toggle_fav(&g.id);
            }
            if g.store == Store::Custom {
                let rr = Rect::from_min_size(Pos2::new(fr.right() + 12.0, play.top()), Vec2::new(130.0, 56.0));
                if big_button(ui, rr, "ENTFERNEN", 14.0, false) {
                    self.settings.custom.retain(|c| format!("custom:{}", c.exe) != g.id);
                    self.settings.save();
                    self.rescan();
                }
            }
            if let Some(e) = &self.error {
                p.text(Pos2::new(left, play.bottom() + 14.0), Align2::LEFT_TOP, e, FontId::proportional(13.0), Color32::from_rgb(255, 120, 120));
            }
        });
    }
}

fn rail_button(ui: &mut egui::Ui, glyph: &str, tip: &str) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::click());
    let fill = if resp.hovered() { SURFACE2 } else { BG };
    ui.painter().rect_filled(r, CornerRadius::same(3), fill);
    ui.painter().rect_stroke(r, CornerRadius::same(3), Stroke::new(1.0, if resp.hovered() { ACCENT } else { BORDER }), StrokeKind::Inside);
    ui.painter().text(r.center(), Align2::CENTER_CENTER, glyph, bold(20.0), if resp.hovered() { TEXT } else { MUTED });
    let click = resp.clicked();
    resp.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand);
    click
}

/// Eckiger Riot-Stil-Button. `primary` = Akzentfläche, sonst Outline.
fn big_button(ui: &mut egui::Ui, r: Rect, label: &str, size: f32, primary: bool) -> bool {
    let id = ui.id().with(label).with((r.min.x as i32, r.min.y as i32));
    let resp = ui.interact(r, id, Sense::click());
    let hov = ui.ctx().animate_bool(id, resp.hovered());
    let down = resp.is_pointer_button_down_on();
    let rr = if down { r.shrink(1.5) } else { r };
    if primary {
        let c = lerp_color(ACCENT, ACCENT_HI, hov);
        ui.painter().rect_filled(rr, CornerRadius::same(2), c);
        ui.painter().text(rr.center(), Align2::CENTER_CENTER, label, bold(size), Color32::WHITE);
    } else {
        ui.painter().rect_filled(rr, CornerRadius::same(2), Color32::from_rgba_unmultiplied(14, 16, 20, 190));
        ui.painter().rect_stroke(rr, CornerRadius::same(2), Stroke::new(1.5, lerp_color(Color32::from_rgb(90, 97, 110), TEXT, hov)), StrokeKind::Inside);
        ui.painter().text(rr.center(), Align2::CENTER_CENTER, label, bold(size), TEXT);
    }
    let c = resp.clicked();
    resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    c
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}
