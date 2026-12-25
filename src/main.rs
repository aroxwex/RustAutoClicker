#![windows_subsystem = "windows"]
#![allow(unknown_lints, clippy::chunks_exact_to_as_chunks)]

mod engine;
mod i18n;
mod input;
mod keys;
mod settings;

use std::collections::HashMap;
use std::sync::atomic::Ordering::{Relaxed, SeqCst};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CursorIcon, FontId, Layout, Pos2, Rect, RichText,
    Rounding, Sense, Shape, Stroke, TextStyle, Vec2,
};
use i18n::{hint_hold, hint_toggle, milliseconds, t, K};
use settings::{combo_name, Lang, Mode, MouseBtn, Settings};

const BG: Color32 = Color32::from_rgb(32, 28, 27);
const LINE: Color32 = Color32::from_rgb(112, 100, 96);
const TEXT: Color32 = Color32::from_rgb(240, 234, 230);
const MUTED: Color32 = Color32::from_rgb(170, 160, 154);
const DISABLED: Color32 = Color32::from_rgb(116, 108, 104);
const INPUT_BG: Color32 = Color32::from_rgb(22, 20, 20);
const INPUT_BORDER: Color32 = Color32::from_rgb(116, 104, 100);
const RUST: Color32 = Color32::from_rgb(206, 66, 43);
const RUST_HOVER: Color32 = Color32::from_rgb(230, 90, 60);
const ROW_SEL: Color32 = Color32::from_rgb(58, 40, 36);
const ROW_HOVER: Color32 = Color32::from_rgb(46, 40, 38);

static LOGO_PNG: &[u8] = include_bytes!("../assets/logo.png");

type WinInfo = (String, String, String);

const PROJECT_URL: &str = "https://github.com/aroxwex/RustAutoClicker";

struct App {
    about_open: bool,
    about_logo: Option<egui::TextureHandle>,
    help_frames: u8,
    cfg: Settings,
    saved: Settings,
    applied: Settings,
    icons: HashMap<String, Option<egui::TextureHandle>>,
    apps_open: bool,
    manual_app: String,
    windows: Vec<WinInfo>,
    start_hidden: bool,

    was_running: bool,
    last_clicks: u64,
    last_t: Instant,
    cps_live: f64,
}

fn apply(s: &Settings) {
    engine::CPS.store(s.cps, Relaxed);
    engine::BUTTON.store(
        match s.button {
            MouseBtn::Left => 0,
            MouseBtn::Middle => 1,
            MouseBtn::Right => 2,
        },
        Relaxed,
    );
    engine::JITTER.store(if s.random { 25 } else { 0 }, Relaxed);
    engine::DUTY.store(s.duty, Relaxed);
    engine::UNLIMITED.store(s.unlimited, Relaxed);
    engine::LIMIT.store(if s.limit_enabled { s.limit as u64 } else { 0 }, Relaxed);
    input::MODE_TOGGLE.store(s.mode == Mode::Toggle, Relaxed);

    input::FILTER_ON.store(s.filter_active(), Relaxed);
    if let Ok(mut a) = input::APPS.lock() {
        *a = s.apps.clone();
    }
    if input::set_combo(&s.hotkey) {
        input::reconfigure();
    }
    input::refresh_target();
}

fn setup_style(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.override_text_color = Some(TEXT);
    v.panel_fill = BG;
    v.window_fill = Color32::from_rgb(40, 35, 33);
    v.window_stroke = Stroke::new(1.0_f32, LINE);
    v.extreme_bg_color = INPUT_BG;
    v.faint_bg_color = BG;
    v.selection.bg_fill = RUST;
    v.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);

    v.widgets.noninteractive.bg_fill = BG;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
    v.widgets.inactive.bg_fill = INPUT_BG;
    v.widgets.inactive.weak_bg_fill = INPUT_BG;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, INPUT_BORDER);
    v.widgets.inactive.fg_stroke = Stroke::new(1.5_f32, TEXT);
    v.widgets.hovered.bg_fill = INPUT_BG;
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(44, 38, 36);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, RUST_HOVER);
    v.widgets.hovered.fg_stroke = Stroke::new(1.5_f32, Color32::WHITE);
    v.widgets.active.bg_fill = INPUT_BG;
    v.widgets.active.weak_bg_fill = Color32::from_rgb(56, 46, 43);
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, RUST_HOVER);
    v.widgets.active.fg_stroke = Stroke::new(1.5_f32, Color32::WHITE);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.rounding = Rounding::same(3.0);
    }
    v.window_rounding = Rounding::same(6.0);
    ctx.set_visuals(v);

    ctx.style_mut(|s| {
        s.spacing.item_spacing = Vec2::new(8.0, 6.0);
        s.spacing.button_padding = Vec2::new(10.0, 3.0);
        s.spacing.interact_size.y = 22.0;
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(13.5));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(13.0));
        s.text_styles
            .insert(TextStyle::Small, FontId::proportional(12.0));
    });
}

fn at<R>(ui: &mut egui::Ui, rect: Rect, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.allocate_new_ui(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::left_to_right(Align::Center)),
        |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            add(ui)
        },
    )
    .inner
}

fn text(ui: &egui::Ui, pos: Pos2, align: Align2, s: &str, size: f32, color: Color32) {
    ui.painter()
        .text(pos, align, s, FontId::proportional(size), color);
}

fn bold(ui: &egui::Ui, pos: Pos2, align: Align2, s: &str, size: f32, color: Color32) {
    text(ui, pos, align, s, size, color);
    text(ui, pos + vec2(0.7, 0.0), align, s, size, color);
}

fn group(ui: &egui::Ui, rect: Rect, title: &str) {
    ui.painter()
        .rect_stroke(rect, 3.0, Stroke::new(1.0_f32, LINE));
    let galley = ui
        .painter()
        .layout_no_wrap(title.to_string(), FontId::proportional(13.5), TEXT);
    let pos = pos2(rect.left() + 9.0, rect.top() - galley.size().y / 2.0);
    let patch = Rect::from_min_size(pos - vec2(4.0, 0.0), galley.size() + vec2(8.0, 0.0));
    ui.painter().rect_filled(patch, 0.0, BG);
    ui.painter().galley(pos, galley, TEXT);
}

fn button(ui: &mut egui::Ui, rect: Rect, label: &str) -> egui::Response {
    let hovered = ui.rect_contains_pointer(rect);
    let fill = if hovered { RUST_HOVER } else { RUST };
    at(ui, rect, |ui| {
        ui.add(
            egui::Button::new(RichText::new(label).size(13.0).color(Color32::WHITE))
                .fill(fill)
                .stroke(Stroke::NONE)
                .rounding(2.0)
                .min_size(rect.size()),
        )
        .on_hover_cursor(CursorIcon::PointingHand)
    })
}

fn spinner(ui: &mut egui::Ui, rect: Rect, value: &mut f64, min: f64, max: f64, enabled: bool) {
    let arrows_w = 15.0;
    let field = Rect::from_min_size(rect.min, vec2(rect.width() - arrows_w, rect.height()));
    at(ui, field, |ui| {
        ui.spacing_mut().interact_size = field.size();
        ui.add_enabled(
            enabled,
            egui::DragValue::new(value)
                .range(min..=max)
                .fixed_decimals(0)
                .speed(0.5),
        );
    });
    let col = Rect::from_min_max(pos2(rect.right() - arrows_w, rect.top()), rect.max);
    let halves = [
        (
            Rect::from_min_max(col.min, pos2(col.right(), col.center().y)),
            1.0_f64,
        ),
        (
            Rect::from_min_max(pos2(col.left(), col.center().y), col.max),
            -1.0_f64,
        ),
    ];
    for (r, dir) in halves {
        let id = egui::Id::new(("spin", rect.min.x as i32, rect.min.y as i32, dir as i32));
        let resp = ui.interact(
            r,
            id,
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let hovered = enabled && resp.hovered();
        ui.painter().rect(
            r,
            1.0,
            if hovered {
                Color32::from_rgb(58, 50, 47)
            } else {
                Color32::from_rgb(40, 35, 33)
            },
            Stroke::new(1.0_f32, INPUT_BORDER),
        );
        let c = r.center();
        let h = 2.6;
        let tri = if dir > 0.0 {
            vec![
                pos2(c.x - 3.5, c.y + h * 0.6),
                pos2(c.x + 3.5, c.y + h * 0.6),
                pos2(c.x, c.y - h),
            ]
        } else {
            vec![
                pos2(c.x - 3.5, c.y - h * 0.6),
                pos2(c.x + 3.5, c.y - h * 0.6),
                pos2(c.x, c.y + h),
            ]
        };
        ui.painter().add(Shape::convex_polygon(
            tri,
            if enabled { TEXT } else { DISABLED },
            Stroke::NONE,
        ));
        if enabled && resp.clicked() {
            *value = (*value + dir).clamp(min, max);
        }
    }
}

fn link(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Label::new(RichText::new(label).size(12.5).color(MUTED).underline())
            .sense(Sense::click()),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
}

fn text_input(ui: &mut egui::Ui, edit: egui::TextEdit) -> egui::Response {
    ui.scope(|ui| {
        ui.visuals_mut().selection.bg_fill = Color32::from_rgb(150, 70, 50);
        ui.add(edit)
    })
    .inner
}

fn radio_dot(ui: &egui::Ui, c: Pos2, selected: bool, hovered: bool) {
    let ring = if selected || hovered {
        Color32::WHITE
    } else {
        Color32::from_rgb(206, 196, 190)
    };
    ui.painter().circle_filled(c, 6.5, INPUT_BG);
    ui.painter()
        .circle_stroke(c, 6.5, Stroke::new(1.3_f32, ring));
    if selected {
        ui.painter().circle_filled(c, 3.4, RUST_HOVER);
    }
}

#[allow(clippy::too_many_arguments)]
fn mouse_option(
    ui: &mut egui::Ui,
    sel: &mut MouseBtn,
    me: MouseBtn,
    circle: Pos2,
    label: &str,
    label_x: f32,
    label_align: Align2,
    code: &str,
    code_x: f32,
    code_align: Align2,
) {
    let lg = ui
        .painter()
        .layout_no_wrap(label.to_string(), FontId::proportional(13.5), TEXT);
    let w = lg.size().x;
    let (l, r) = if label_align == Align2::RIGHT_CENTER {
        (label_x - w, label_x)
    } else if label_align == Align2::CENTER_CENTER {
        (label_x - w / 2.0, label_x + w / 2.0)
    } else {
        (label_x, label_x + w)
    };
    let hit = Rect::from_min_max(
        pos2(l.min(circle.x - 9.0) - 2.0, circle.y - 10.0),
        pos2(r.max(circle.x + 9.0) + 2.0, circle.y + 28.0),
    );
    let resp = ui
        .interact(hit, egui::Id::new(("mouse_opt", me as u8)), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    if resp.clicked() {
        *sel = me;
    }
    radio_dot(ui, circle, *sel == me, resp.hovered());
    text(ui, pos2(label_x, circle.y), label_align, label, 13.5, TEXT);
    bold(
        ui,
        pos2(code_x, circle.y + 17.0),
        code_align,
        code,
        12.5,
        TEXT,
    );
}

fn clip(poly: &[Pos2], dist: impl Fn(Pos2) -> f32) -> Vec<Pos2> {
    let mut out = Vec::new();
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        let (da, db) = (dist(a), dist(b));
        if da >= 0.0 {
            out.push(a);
        }
        if (da >= 0.0) != (db >= 0.0) {
            let k = da / (da - db);
            out.push(pos2(a.x + (b.x - a.x) * k, a.y + (b.y - a.y) * k));
        }
    }
    out
}

fn draw_mouse(ui: &mut egui::Ui, rect: Rect, sel: &mut MouseBtn) {
    let painter = ui.painter().clone();
    let (cx, cy) = (rect.center().x, rect.center().y);
    let (rx, ry) = (rect.width() / 2.0 - 2.0, rect.height() / 2.0 - 2.0);
    let n = 96;
    let outline: Vec<Pos2> = (0..n)
        .map(|i| {
            let a = std::f32::consts::TAU * i as f32 / n as f32;
            pos2(
                cx + rx * a.cos() * (1.0 + 0.10 * a.sin()),
                cy + ry * a.sin(),
            )
        })
        .collect();

    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(
        pos2(cx - rx * 0.25, cy + ry * 0.15),
        Color32::from_rgb(250, 246, 242),
    );
    for p in &outline {
        mesh.colored_vertex(*p, Color32::from_rgb(172, 160, 154));
    }
    for i in 0..n {
        mesh.add_triangle(0, 1 + i as u32, 1 + ((i + 1) % n) as u32);
    }
    painter.add(Shape::mesh(mesh));

    let split_y = cy - ry * 0.12;
    let gap = 6.0;
    let cap = clip(&outline, |p| split_y - p.y);
    let left = clip(&cap, |p| (cx - gap) - p.x);
    let right = clip(&cap, |p| p.x - (cx + gap));

    let dark = Color32::from_rgb(60, 44, 40);
    let parts: [(MouseBtn, Vec<Pos2>, Rect); 2] = [
        (
            MouseBtn::Left,
            left,
            Rect::from_min_max(rect.min, pos2(cx - gap, split_y)),
        ),
        (
            MouseBtn::Right,
            right,
            Rect::from_min_max(pos2(cx + gap, rect.top()), pos2(rect.right(), split_y)),
        ),
    ];
    for (i, (btn, poly, hit)) in parts.iter().enumerate() {
        let resp = ui
            .interact(*hit, egui::Id::new(("mouse_part", i)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if resp.clicked() {
            *sel = *btn;
        }
        let fill = if *sel == *btn {
            Color32::from_rgb(214, 74, 48)
        } else if resp.hovered() {
            Color32::from_rgb(238, 226, 218)
        } else {
            Color32::from_rgb(226, 216, 210)
        };
        painter.add(Shape::convex_polygon(
            poly.clone(),
            fill,
            Stroke::new(1.0_f32, dark),
        ));
    }

    let wheel = Rect::from_center_size(pos2(cx, rect.top() + 36.0), vec2(12.0, 30.0));
    let wresp = ui
        .interact(
            wheel.expand(3.0),
            egui::Id::new("mouse_wheel"),
            Sense::click(),
        )
        .on_hover_cursor(CursorIcon::PointingHand);
    if wresp.clicked() {
        *sel = MouseBtn::Middle;
    }
    let wfill = if *sel == MouseBtn::Middle {
        Color32::from_rgb(214, 74, 48)
    } else if wresp.hovered() {
        Color32::from_rgb(130, 116, 110)
    } else {
        Color32::from_rgb(96, 84, 80)
    };
    painter.rect(wheel, 5.0, wfill, Stroke::new(1.0_f32, dark));

    painter.add(Shape::closed_line(outline, Stroke::new(1.3_f32, dark)));
}

impl App {
    fn new(cfg: Settings, start_hidden: bool) -> Self {
        apply(&cfg);
        input::LANG_IDX.store(cfg.lang.idx() as u8, Relaxed);
        if cfg.autostart {
            input::set_autostart(true);
        }
        Self {
            about_open: false,
            about_logo: None,
            help_frames: 0,
            saved: cfg.clone(),
            applied: cfg.clone(),
            cfg,
            icons: HashMap::new(),
            apps_open: false,
            manual_app: String::new(),
            windows: Vec::new(),
            start_hidden,
            was_running: false,
            last_clicks: 0,
            last_t: Instant::now(),
            cps_live: 0.0,
        }
    }

    fn icon_for(&mut self, ctx: &egui::Context, exe: &str, path: &str) -> Option<egui::TextureId> {
        if let Some(Some(tex)) = self.icons.get(exe) {
            return Some(tex.id());
        }
        if path.is_empty() || self.icons.contains_key(exe) {
            return None;
        }
        let tex = input::exe_icon(path).map(|(w, h, rgba)| {
            ctx.load_texture(
                format!("icon_{exe}"),
                egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba),
                egui::TextureOptions::LINEAR,
            )
        });
        let id = tex.as_ref().map(|x| x.id());
        self.icons.insert(exe.to_string(), tex);
        id
    }

    fn path_of(&self, exe: &str) -> String {
        self.cfg.app_paths.get(exe).cloned().unwrap_or_default()
    }

    fn backfill_paths(&mut self) {
        let wins = self.windows.clone();
        for a in self.cfg.apps.clone() {
            if let std::collections::btree_map::Entry::Vacant(slot) =
                self.cfg.app_paths.entry(a.clone())
            {
                if let Some((_, _, path)) = wins.iter().find(|(e, _, _)| *e == a) {
                    slot.insert(path.clone());
                }
            }
        }
    }

    fn about_overlay(&mut self, ctx: &egui::Context) {
        let lang = self.cfg.lang;
        if self.about_logo.is_none() {
            if let Ok(img) = image::load_from_memory_with_format(LOGO_PNG, image::ImageFormat::Png)
            {
                let small = image::imageops::resize(
                    &img.to_rgba8(),
                    144,
                    144,
                    image::imageops::FilterType::Lanczos3,
                );
                self.about_logo = Some(ctx.load_texture(
                    "about_logo",
                    egui::ColorImage::from_rgba_unmultiplied([144, 144], small.as_raw()),
                    egui::TextureOptions::LINEAR,
                ));
            }
        }
        let logo = self.about_logo.as_ref().map(|t| t.id());
        let screen = ctx.screen_rect();
        let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));

        egui::Area::new(egui::Id::new("about_overlay"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.allocate_rect(screen, Sense::click_and_drag());
                ui.painter()
                    .rect_filled(screen, 0.0, Color32::from_black_alpha(190));

                let card = Rect::from_center_size(screen.center(), vec2(390.0, 340.0));
                ui.painter().rect(
                    card,
                    8.0,
                    Color32::from_rgb(40, 35, 33),
                    Stroke::new(1.5_f32, RUST),
                );
                let cx = card.center().x;
                let top = card.top();

                if let Some(id) = logo {
                    ui.painter().image(
                        id,
                        Rect::from_center_size(pos2(cx, top + 56.0), vec2(72.0, 72.0)),
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                bold(
                    ui,
                    pos2(cx, top + 112.0),
                    Align2::CENTER_CENTER,
                    "RustAutoClicker",
                    20.0,
                    TEXT,
                );
                let version = format!("{} {}", t(lang, K::Version), env!("APP_VERSION"));
                text(
                    ui,
                    pos2(cx, top + 137.0),
                    Align2::CENTER_CENTER,
                    &version,
                    13.0,
                    MUTED,
                );
                let about = ui.painter().layout(
                    t(lang, K::AboutText).to_string(),
                    FontId::proportional(13.0),
                    TEXT,
                    card.width() - 24.0,
                );
                let pos = pos2(cx - about.size().x / 2.0, top + 160.0);
                ui.painter().galley(pos, about, TEXT);
                text(
                    ui,
                    pos2(cx, top + 196.0),
                    Align2::CENTER_CENTER,
                    t(lang, K::License),
                    13.0,
                    MUTED,
                );

                let link_rect =
                    Rect::from_center_size(pos2(cx, top + 232.0), vec2(card.width() - 30.0, 22.0));
                let link = ui
                    .interact(link_rect, egui::Id::new("project_link"), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                let color = if link.hovered() {
                    Color32::WHITE
                } else {
                    RUST_HOVER
                };
                let url = ui.painter().layout_no_wrap(
                    PROJECT_URL.to_string(),
                    FontId::proportional(13.0),
                    color,
                );
                let start = pos2(cx - url.size().x / 2.0, top + 224.0);
                let under = start.y + url.size().y;
                ui.painter().hline(
                    start.x..=start.x + url.size().x,
                    under,
                    Stroke::new(1.0_f32, color),
                );
                ui.painter().galley(start, url, color);
                if link.clicked() {
                    input::open_url(PROJECT_URL);
                }

                let button_rect =
                    Rect::from_center_size(pos2(cx, card.bottom() - 36.0), vec2(130.0, 28.0));
                if button(ui, button_rect, t(lang, K::Close)).clicked() {
                    close = true;
                }
            });

        if close {
            self.about_open = false;
        }
    }

    fn click_wait_text(&self) -> String {
        let l = self.cfg.lang;
        let s = &self.cfg;
        let head = t(l, K::ClickWait);
        if s.unlimited {
            return format!("{head} {}", t(l, K::MaxRate));
        }
        let interval = 1000.0 / s.cps.max(1) as f64;
        if s.duty > 0 && interval >= 4.0 {
            let click = interval * s.duty as f64 / 100.0;
            format!(
                "{head} {} ms / {} ms",
                milliseconds(l, click),
                milliseconds(l, interval - click)
            )
        } else {
            format!(
                "{head} {} / {} ms",
                t(l, K::Instant),
                milliseconds(l, interval)
            )
        }
    }

    fn main_ui(&mut self, ui: &mut egui::Ui) {
        let o = ui.max_rect().min;
        let r = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(o + vec2(x, y), vec2(w, h));
        let p = |x: f32, y: f32| o + vec2(x, y);
        let lang = self.cfg.lang;
        let capturing = input::CAPTURING.load(SeqCst);
        let mut start_capture = false;
        let mut open_apps = false;
        let mut do_reset = false;
        let mut autostart = self.cfg.autostart;
        let click_wait = self.click_wait_text();
        let n_apps = self.cfg.apps.len();
        let s = &mut self.cfg;

        group(ui, r(7.0, 15.0, 503.0, 78.0), t(lang, K::Activation));
        text(
            ui,
            p(17.0, 38.0),
            Align2::LEFT_CENTER,
            t(lang, K::ActivationKey),
            13.5,
            TEXT,
        );
        let key_box = r(174.0, 25.0, 182.0, 26.0);
        ui.painter().rect(
            key_box,
            2.0,
            Color32::from_rgb(52, 46, 44),
            Stroke::new(1.0_f32, if capturing { RUST_HOVER } else { INPUT_BORDER }),
        );
        let key_text = if capturing {
            "…".to_string()
        } else {
            combo_name(&s.hotkey)
        };
        bold(
            ui,
            key_box.center(),
            Align2::CENTER_CENTER,
            &key_text,
            13.0,
            TEXT,
        );
        if button(ui, r(365.0, 25.0, 141.0, 26.0), t(lang, K::Select))
            .on_hover_text(t(lang, K::SelectTip))
            .clicked()
        {
            start_capture = true;
        }

        text(
            ui,
            p(17.0, 75.0),
            Align2::LEFT_CENTER,
            t(lang, K::ActivationMode),
            13.5,
            TEXT,
        );
        let hold_w = ui
            .painter()
            .layout_no_wrap(
                t(lang, K::Hold).to_string(),
                FontId::proportional(13.5),
                TEXT,
            )
            .size()
            .x;
        at(ui, r(176.0, 64.0, hold_w + 30.0, 22.0), |ui| {
            ui.radio_value(&mut s.mode, Mode::Hold, t(lang, K::Hold));
        });
        let toggle_x = 176.0 + hold_w + 30.0 + 14.0;
        at(ui, r(toggle_x, 64.0, 365.0 - toggle_x - 6.0, 22.0), |ui| {
            ui.radio_value(&mut s.mode, Mode::Toggle, t(lang, K::Toggle));
        });
        let apps_label = if !s.filter_active() {
            t(lang, K::ChooseApps).to_string()
        } else {
            format!("{} ({n_apps})", t(lang, K::ChooseApps))
        };
        if button(ui, r(365.0, 62.0, 141.0, 26.0), &apps_label).clicked() {
            open_apps = true;
        }

        group(ui, r(7.0, 104.0, 503.0, 204.0), t(lang, K::Clicks));
        let mouse = r(207.0, 143.0, 115.0, 150.0);
        draw_mouse(ui, mouse, &mut s.button);
        let mid_label = t(lang, K::MiddleBtn);
        mouse_option(
            ui,
            &mut s.button,
            MouseBtn::Middle,
            p(180.0, 127.0),
            mid_label,
            193.0,
            Align2::LEFT_CENTER,
            "MButton",
            315.0,
            Align2::CENTER_CENTER,
        );
        mouse_option(
            ui,
            &mut s.button,
            MouseBtn::Left,
            p(191.0, 182.0),
            t(lang, K::LeftBtn),
            175.0,
            Align2::RIGHT_CENTER,
            "LButton",
            163.0,
            Align2::RIGHT_CENTER,
        );
        mouse_option(
            ui,
            &mut s.button,
            MouseBtn::Right,
            p(346.0, 182.0),
            t(lang, K::RightBtn),
            359.0,
            Align2::LEFT_CENTER,
            "RButton",
            359.0,
            Align2::LEFT_CENTER,
        );

        group(ui, r(7.0, 321.0, 265.0, 110.0), t(lang, K::ClickRate));
        let mut cps = s.cps as f64;
        spinner(
            ui,
            r(14.0, 333.0, 82.0, 22.0),
            &mut cps,
            1.0,
            5000.0,
            !s.unlimited,
        );
        s.cps = cps.round().clamp(1.0, 5000.0) as u32;
        text(
            ui,
            p(104.0, 344.0),
            Align2::LEFT_CENTER,
            t(lang, K::Cps),
            13.5,
            TEXT,
        );

        at(ui, r(14.0, 363.0, 112.0, 20.0), |ui| {
            ui.checkbox(&mut s.unlimited, t(lang, K::Unlimited))
                .on_hover_text(t(lang, K::UnlimitedTip));
        });
        at(ui, r(134.0, 363.0, 128.0, 20.0), |ui| {
            ui.checkbox(&mut s.random, t(lang, K::Random))
                .on_hover_text(t(lang, K::RandomTip));
        });

        let duty_label = t(lang, K::Duty);
        text(
            ui,
            p(17.0, 407.0),
            Align2::LEFT_CENTER,
            duty_label,
            13.5,
            TEXT,
        );
        let dw = ui
            .painter()
            .layout_no_wrap(duty_label.to_string(), FontId::proportional(13.5), TEXT)
            .size()
            .x;
        let dx = (17.0 + dw + 8.0).max(118.0);
        let mut duty = s.duty as f64;
        let duty_rect = r(dx, 396.0, 70.0, 22.0);
        spinner(ui, duty_rect, &mut duty, 0.0, 99.0, true);
        s.duty = duty.round().clamp(0.0, 99.0) as u32;
        text(
            ui,
            p(dx + 78.0, 407.0),
            Align2::LEFT_CENTER,
            "%",
            13.5,
            TEXT,
        );
        if ui.rect_contains_pointer(Rect::from_min_max(p(14.0, 396.0), p(dx + 90.0, 418.0))) {
            egui::show_tooltip_at_pointer(
                ui.ctx(),
                ui.layer_id(),
                egui::Id::new("duty_tip"),
                |ui| {
                    ui.label(t(lang, K::DutyTip));
                },
            );
        }

        group(ui, r(281.0, 321.0, 229.0, 75.0), t(lang, K::ClickLimit));
        at(ui, r(289.0, 333.0, 216.0, 20.0), |ui| {
            ui.checkbox(&mut s.limit_enabled, t(lang, K::EnableLimit));
        });
        let dim = if s.limit_enabled { TEXT } else { DISABLED };
        text(
            ui,
            p(291.0, 373.0),
            Align2::LEFT_CENTER,
            t(lang, K::Maximum),
            13.5,
            dim,
        );
        let mut limit = s.limit as f64;
        spinner(
            ui,
            r(371.0, 362.0, 76.0, 22.0),
            &mut limit,
            1.0,
            10_000_000.0,
            s.limit_enabled,
        );
        s.limit = limit.round().clamp(1.0, 10_000_000.0) as u32;
        text(
            ui,
            p(455.0, 373.0),
            Align2::LEFT_CENTER,
            t(lang, K::ClicksUnit),
            13.5,
            dim,
        );

        let cw = ui
            .painter()
            .layout_no_wrap(click_wait.clone(), FontId::proportional(12.5), TEXT);
        let half = cw.size().x / 2.0;
        let cx = 395.0_f32.clamp(7.0 + half, 510.0 - half);
        text(
            ui,
            p(cx, 417.0),
            Align2::CENTER_CENTER,
            &click_wait,
            12.5,
            TEXT,
        );

        group(ui, r(7.0, 442.0, 503.0, 82.0), t(lang, K::Misc));
        at(ui, r(17.0, 459.0, 270.0, 20.0), |ui| {
            ui.checkbox(&mut autostart, t(lang, K::Autostart));
        });
        let mut new_lang = s.lang;
        at(ui, r(336.0, 456.0, 170.0, 23.0), |ui| {
            ui.spacing_mut().interact_size.y = 23.0;
            egui::ComboBox::from_id_salt("language")
                .width(160.0)
                .selected_text(new_lang.name())
                .show_ui(ui, |ui| {
                    for l in Lang::ALL {
                        ui.selectable_value(&mut new_lang, l, l.name());
                    }
                });
        });
        s.lang = new_lang;
        if button(ui, r(300.0, 491.0, 206.0, 26.0), t(lang, K::Reset)).clicked() {
            do_reset = true;
        }

        let running = engine::should_run();
        let requested = engine::REQUESTED.load(Relaxed);
        let key = combo_name(&self.cfg.hotkey);
        let status = if running {
            format!(
                "{}  ·  {:.0} {}",
                t(lang, K::Running),
                self.cps_live,
                t(lang, K::PerSec)
            )
        } else if requested {
            t(lang, K::Waiting).to_string()
        } else if self.cfg.hotkey.is_empty() {
            t(lang, K::NoKey).to_string()
        } else if self.cfg.mode == Mode::Hold {
            format!("{}  ·  {}", t(lang, K::Ready), hint_hold(lang, &key))
        } else {
            format!("{}  ·  {}", t(lang, K::Ready), hint_toggle(lang, &key))
        };
        ui.painter()
            .with_clip_rect(Rect::from_min_max(p(0.0, 540.0), p(292.0, 566.0)))
            .text(
                p(12.0, 552.0),
                Align2::LEFT_CENTER,
                &status,
                FontId::proportional(12.5),
                if running { TEXT } else { MUTED },
            );
        if button(ui, r(300.0, 539.0, 100.0, 26.0), t(lang, K::Ok))
            .on_hover_text(t(lang, K::OkTip))
            .clicked()
        {
            if input::tray_available() {
                input::hide_main_window();
            } else {
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
        }
        if button(ui, r(408.0, 539.0, 100.0, 26.0), t(lang, K::Exit)).clicked() {
            self.cfg.save();
            input::quit_app();
        }

        if autostart != self.cfg.autostart {
            self.cfg.autostart = autostart;
            input::set_autostart(autostart);
        }
        if start_capture {
            input::begin_capture();
        }
        if open_apps {
            self.windows = input::list_windows();
            self.backfill_paths();
            self.apps_open = true;
        }
        if do_reset {
            let l = self.cfg.lang;
            self.cfg = Settings::default();
            self.cfg.lang = l;
            engine::REQUESTED.store(false, SeqCst);
            input::set_autostart(false);
        }
        input::LANG_IDX.store(self.cfg.lang.idx() as u8, Relaxed);
    }

    fn capture_overlay(&mut self, ctx: &egui::Context) {
        let lang = self.cfg.lang;
        let live: Vec<u32> = input::CAP_LIVE
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();
        let screen = ctx.screen_rect();
        let mut cancel = false;

        egui::Area::new(egui::Id::new("capture_overlay"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.allocate_rect(screen, Sense::click_and_drag());
                ui.painter()
                    .rect_filled(screen, 0.0, Color32::from_black_alpha(190));

                let card = Rect::from_center_size(screen.center(), vec2(410.0, 212.0));
                ui.painter().rect(
                    card,
                    8.0,
                    Color32::from_rgb(40, 35, 33),
                    Stroke::new(1.5_f32, RUST),
                );

                let title = ui.painter().layout(
                    t(lang, K::CapTitle).to_string(),
                    FontId::proportional(15.0),
                    TEXT,
                    card.width() - 40.0,
                );
                let tp = pos2(card.center().x - title.size().x / 2.0, card.top() + 20.0);
                ui.painter().galley(tp, title, TEXT);

                let pill = Rect::from_center_size(
                    pos2(card.center().x, card.top() + 98.0),
                    vec2(card.width() - 60.0, 44.0),
                );
                ui.painter()
                    .rect(pill, 6.0, INPUT_BG, Stroke::new(1.0_f32, RUST_HOVER));
                let name = if live.is_empty() {
                    "…".to_string()
                } else {
                    combo_name(&live)
                };
                bold(ui, pill.center(), Align2::CENTER_CENTER, &name, 20.0, TEXT);

                let (hint_text, hint_color) = if input::keyboard_available() {
                    (t(lang, K::CapHint), MUTED)
                } else {
                    (t(lang, K::NoKeyboard), RUST_HOVER)
                };
                let hint = ui.painter().layout(
                    hint_text.to_string(),
                    FontId::proportional(12.5),
                    hint_color,
                    card.width() - 40.0,
                );
                let hp = pos2(card.center().x - hint.size().x / 2.0, card.top() + 130.0);
                ui.painter().galley(hp, hint, hint_color);

                let cancel_rect = Rect::from_center_size(
                    pos2(card.center().x, card.bottom() - 24.0),
                    vec2(110.0, 26.0),
                );
                if button(ui, cancel_rect, t(lang, K::Cancel)).clicked() {
                    cancel = true;
                }
            });

        if cancel {
            input::cancel_capture();
        }
    }

    fn apps_window(&mut self, ctx: &egui::Context) {
        if !self.apps_open {
            return;
        }
        let lang = self.cfg.lang;
        let wins = self.windows.clone();

        let mut rows: Vec<(String, String, String, bool)> = Vec::new();
        for a in &self.cfg.apps {
            let found = wins.iter().find(|(e, _, _)| e == a);
            let title = found.map(|f| f.1.clone()).unwrap_or_default();
            let path = found
                .map(|f| f.2.clone())
                .unwrap_or_else(|| self.path_of(a));
            rows.push((a.clone(), title, path, true));
        }
        for (e, ti, pa) in &wins {
            if !self.cfg.apps.contains(e) {
                rows.push((e.clone(), ti.clone(), pa.clone(), false));
            }
        }
        let icon_ids: Vec<Option<egui::TextureId>> = rows
            .iter()
            .map(|(e, _, p, _)| self.icon_for(ctx, e, p))
            .collect();

        let mut open = true;
        let mut refresh = false;
        let cfg = &mut self.cfg;

        egui::Window::new(t(lang, K::AppsTitle))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .fixed_size(vec2(470.0, 470.0))
            .show(ctx, |ui| {
                ui.checkbox(
                    &mut cfg.all_apps,
                    RichText::new(t(lang, K::AllApps)).size(15.0).strong(),
                );
                ui.label(
                    RichText::new(t(lang, K::AllAppsNote))
                        .size(12.5)
                        .color(MUTED),
                );
                ui.add_space(2.0);

                let enabled = !cfg.all_apps;
                egui::ScrollArea::vertical()
                    .id_salt("apps_list")
                    .max_height(290.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for (i, (exe, title, path, selected)) in rows.iter().enumerate() {
                            let sense = if enabled {
                                Sense::click()
                            } else {
                                Sense::hover()
                            };
                            let (rect, resp) =
                                ui.allocate_exact_size(vec2(ui.available_width(), 42.0), sense);
                            let hovered = enabled && resp.hovered();
                            if enabled {
                                resp.clone().on_hover_cursor(CursorIcon::PointingHand);
                            }
                            if *selected && enabled {
                                ui.painter().rect_filled(rect, 4.0, ROW_SEL);
                            } else if hovered {
                                ui.painter().rect_filled(rect, 4.0, ROW_HOVER);
                            }
                            tick_box(
                                ui,
                                Rect::from_min_size(
                                    pos2(rect.left() + 10.0, rect.center().y - 9.0),
                                    vec2(18.0, 18.0),
                                ),
                                *selected,
                                enabled,
                            );

                            let icon_rect = Rect::from_min_size(
                                pos2(rect.left() + 40.0, rect.center().y - 14.0),
                                vec2(28.0, 28.0),
                            );
                            ui.painter().rect_filled(icon_rect, 4.0, INPUT_BG);
                            let tint = if enabled {
                                Color32::WHITE
                            } else {
                                Color32::from_gray(110)
                            };
                            if let Some(id) = icon_ids.get(i).copied().flatten() {
                                ui.painter().image(
                                    id,
                                    icon_rect.shrink(2.5),
                                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                                    tint,
                                );
                            } else {
                                let l = exe
                                    .chars()
                                    .next()
                                    .map(|c| c.to_uppercase().to_string())
                                    .unwrap_or_default();
                                ui.painter().text(
                                    icon_rect.center(),
                                    Align2::CENTER_CENTER,
                                    l,
                                    FontId::proportional(14.0),
                                    if enabled { TEXT } else { DISABLED },
                                );
                            }

                            let sub = if title.is_empty() {
                                t(lang, K::NotRunning).to_string()
                            } else {
                                title.chars().take(40).collect()
                            };
                            ui.painter().text(
                                pos2(rect.left() + 78.0, rect.center().y - 8.0),
                                Align2::LEFT_CENTER,
                                exe,
                                FontId::proportional(13.5),
                                if enabled { TEXT } else { DISABLED },
                            );
                            ui.painter().text(
                                pos2(rect.left() + 78.0, rect.center().y + 9.0),
                                Align2::LEFT_CENTER,
                                sub,
                                FontId::proportional(12.0),
                                if enabled { MUTED } else { DISABLED },
                            );

                            if enabled && resp.clicked() {
                                if *selected {
                                    cfg.apps.retain(|a| a != exe);
                                    cfg.app_paths.remove(exe);
                                } else {
                                    cfg.apps.push(exe.clone());
                                    if !path.is_empty() {
                                        cfg.app_paths.insert(exe.clone(), path.clone());
                                    }
                                }
                            }
                        }
                    });

                ui.separator();
                ui.horizontal(|ui| {
                    let te = text_input(
                        ui,
                        egui::TextEdit::singleline(&mut self.manual_app)
                            .hint_text(t(lang, K::TypeName))
                            .desired_width(ui.available_width() - 90.0),
                    );
                    let enter = te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if ui.button(t(lang, K::Add)).clicked() || enter {
                        let mut name = self.manual_app.trim().to_lowercase();
                        if !name.is_empty() {
                            if !name.ends_with(".exe") {
                                name.push_str(".exe");
                            }
                            if !cfg.apps.contains(&name) {
                                cfg.apps.push(name);
                            }

                            cfg.all_apps = false;
                        }
                        self.manual_app.clear();
                    }
                });
                ui.horizontal(|ui| {
                    if link(ui, t(lang, K::Refresh)).clicked() {
                        refresh = true;
                    }
                    ui.add_space(8.0);
                    if !cfg.apps.is_empty() && link(ui, t(lang, K::ClearAll)).clicked() {
                        cfg.apps.clear();
                        cfg.app_paths.clear();
                    }
                });
            });

        if refresh {
            self.windows = input::list_windows();
        }
        if !open {
            self.apps_open = false;
        }
    }
}

fn tick_box(ui: &egui::Ui, rect: Rect, checked: bool, enabled: bool) {
    let fill = if checked {
        if enabled {
            RUST
        } else {
            Color32::from_rgb(98, 60, 52)
        }
    } else {
        INPUT_BG
    };
    let edge = if checked { fill } else { INPUT_BORDER };
    ui.painter()
        .rect(rect, 3.0, fill, Stroke::new(1.3_f32, edge));
    if checked {
        let (w, h) = (rect.width(), rect.height());
        let a = rect.min + vec2(w * 0.22, h * 0.54);
        let b = rect.min + vec2(w * 0.43, h * 0.74);
        let c = rect.min + vec2(w * 0.79, h * 0.28);
        ui.painter().add(Shape::line(
            vec![a, b, c],
            Stroke::new(
                2.0_f32,
                if enabled {
                    Color32::WHITE
                } else {
                    Color32::from_gray(170)
                },
            ),
        ));
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.start_hidden {
            self.start_hidden = false;
            input::hide_main_window();
        }

        if input::CAPTURING.load(SeqCst) {
            ctx.input_mut(|i| {
                i.events.retain(|e| {
                    !matches!(
                        e,
                        egui::Event::Key { .. }
                            | egui::Event::Text(_)
                            | egui::Event::Copy
                            | egui::Event::Cut
                            | egui::Event::Paste(_)
                    )
                })
            });
        }

        if ctx.input(|i| i.viewport().close_requested()) && input::tray_available() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            input::hide_main_window();
        }

        if !input::CAPTURING.load(SeqCst) {
            if let Some(combo) = input::take_capture_result() {
                if !combo.is_empty() {
                    self.cfg.hotkey = combo;
                }
            }
        }

        let running = engine::should_run();
        let now = Instant::now();
        let clicks = engine::CLICKS.load(Relaxed);
        if !running {
            self.cps_live = 0.0;
        } else {
            if !self.was_running {
                self.last_clicks = clicks;
                self.last_t = now;
            }
            let dt = now.duration_since(self.last_t).as_secs_f64();
            if dt >= 0.25 {
                self.cps_live = (clicks - self.last_clicks) as f64 / dt;
                self.last_clicks = clicks;
                self.last_t = now;
            }
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        self.was_running = running;

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG))
            .show(ctx, |ui| self.main_ui(ui));

        if input::CAPTURING.load(SeqCst) {
            if ctx.input(|i| i.viewport().focused) == Some(false) {
                input::cancel_capture();
            } else {
                self.capture_overlay(ctx);
            }
        }

        self.apps_window(ctx);

        input::ensure_help_button();
        if self.help_frames < 5 {
            self.help_frames += 1;
            ctx.request_repaint();
        }
        if input::take_help_click() {
            self.about_open = true;
        }
        if self.about_open {
            self.about_overlay(ctx);
        }

        if self.cfg != self.applied {
            self.applied = self.cfg.clone();
            apply(&self.applied);
        }

        if self.cfg != self.saved && !ctx.input(|i| i.pointer.any_down()) {
            self.cfg.save();
            self.saved = self.cfg.clone();
        }
    }
}

fn install_crash_log() {
    std::panic::set_hook(Box::new(|info| {
        let dir = settings::config_dir();
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("crash.log"), format!("{info}\n"));
    }));
}

fn main() -> eframe::Result<()> {
    if input::already_running() {
        return Ok(());
    }
    install_crash_log();
    let start_hidden = std::env::args().any(|a| a == "--tray");
    let cfg = Settings::load();
    engine::start();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title(input::WINDOW_TITLE)
        .with_inner_size([517.0, 580.0])
        .with_resizable(false)
        .with_minimize_button(false)
        .with_maximize_button(false);
    if let Ok(img) = image::load_from_memory_with_format(LOGO_PNG, image::ImageFormat::Png) {
        let logo = img.to_rgba8();
        let tray = image::imageops::resize(&logo, 32, 32, image::imageops::FilterType::Lanczos3);
        let _ = input::TRAY_RGBA.set(tray.into_raw());
        let (w, h) = logo.dimensions();
        viewport = viewport.with_icon(Arc::new(egui::IconData {
            rgba: logo.into_raw(),
            width: w,
            height: h,
        }));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "RustAutoClicker",
        options,
        Box::new(move |cc| {
            setup_style(&cc.egui_ctx);
            input::start(cc.egui_ctx.clone());
            Ok(Box::new(App::new(cfg, start_hidden)))
        }),
    )
}
