//! Interfaz estilo "centro de control" oscuro, ventana sin marco.
use crate::hidpp::{self, Kind, Profile};
use crate::sys;
use crate::worker::{Cmd, Effect, State};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontFamily, FontId, Pos2, Rect, Rounding, Sense, Shape, Stroke, Ui, Vec2};
use std::sync::mpsc::Sender;
use std::time::Instant;

// paleta
const BG: Color32 = Color32::from_rgb(6, 7, 9);
const PANEL: Color32 = Color32::from_rgb(20, 22, 27);
const PANEL2: Color32 = Color32::from_rgb(29, 32, 39);
const LINE: Color32 = Color32::from_rgb(40, 44, 53);
const TXT: Color32 = Color32::from_rgb(236, 238, 242);
const MUTED: Color32 = Color32::from_rgb(132, 138, 150);
const ACC: Color32 = Color32::from_rgb(0, 168, 255);
const ACC_D: Color32 = Color32::from_rgb(0, 120, 200);
const RED: Color32 = Color32::from_rgb(255, 92, 92);

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Home,
    Lights,
    Buttons,
    Dpi,
    Settings,
    Kb,
}

#[derive(PartialEq, Clone, Copy)]
enum ActTab {
    Mouse,
    Keys,
    Media,
    System,
}

pub struct LumenApp {
    state: State,
    tx: Sender<Cmd>,
    page: Page,
    edit: Option<Profile>,
    base: Option<Profile>,
    sel_btn: usize,
    act_tab: ActTab,
    capturing: bool,
    cfg_dirty_at: Option<Instant>,
    toast: Option<(String, bool, Instant)>,
    installer: bool,
    kb_edit: Option<crate::via::KbLight>,
    kb_base: Option<crate::via::KbLight>,
    kb_changed: Option<Instant>,
    kb_group: usize,
    install_auto: bool,
    install_err: Option<String>,
    _tray: Option<tray_icon::TrayIcon>,
}

fn icon_font() -> FontId {
    FontId::new(18.0, FontFamily::Name("icons".into()))
}
fn semi(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semi".into()))
}
fn light(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("light".into()))
}

/// Traduce los glifos de Segoe MDL2 a Nerd Font en Linux.
fn ic(g: &'static str) -> &'static str {
    if cfg!(windows) {
        return g;
    }
    match g {
        "\u{E8BB}" => "\u{F0156}",
        "\u{E921}" => "\u{F05B0}",
        "\u{E72B}" => "\u{F060}",
        "\u{E781}" => "\u{F0EB}",
        "\u{E962}" => "\u{F037D}",
        "\u{E9D9}" => "\u{F04C5}",
        "\u{E713}" => "\u{F013}",
        "Personalizar  \u{E76C}" => "Personalizar  \u{F054}",
        x => x,
    }
}

fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    #[cfg(windows)]
    let load = |name: &str| std::fs::read(format!(r"C:\Windows\Fonts\{name}")).ok();
    #[cfg(target_os = "linux")]
    let load = |name: &str| {
        let alt: &[&str] = match name {
            "segoeui.ttf" => &["/usr/share/fonts/noto/NotoSans-Regular.ttf", "/usr/share/fonts/TTF/DejaVuSans.ttf"],
            "seguisb.ttf" => &["/usr/share/fonts/noto/NotoSans-SemiBold.ttf", "/usr/share/fonts/noto/NotoSans-Medium.ttf"],
            "segoeuil.ttf" => &["/usr/share/fonts/noto/NotoSans-Light.ttf"],
            "segmdl2.ttf" => &["/usr/share/fonts/TTF/JetBrainsMonoNerdFont-Regular.ttf", "/usr/share/fonts/TTF/SymbolsNerdFont-Regular.ttf"],
            "seguisym.ttf" => &["/usr/share/fonts/noto/NotoSansSymbols2-Regular.ttf"],
            _ => &[],
        };
        alt.iter().find_map(|p| std::fs::read(p).ok())
    };
    let mut add = |key: &str, file: &str, fam: Option<&str>| {
        if let Some(b) = load(file) {
            fonts.font_data.insert(key.into(), egui::FontData::from_owned(b));
            match fam {
                None => fonts.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, key.into()),
                Some(f) => {
                    fonts.families.entry(FontFamily::Name(f.into())).or_default().push(key.into());
                }
            }
        }
    };
    add("segoe", "segoeui.ttf", None);
    add("segoe-semi", "seguisb.ttf", Some("semi"));
    add("segoe-light", "segoeuil.ttf", Some("light"));
    add("mdl2", "segmdl2.ttf", Some("icons"));
    add("symbol", "seguisym.ttf", None);
    for f in ["semi", "light", "icons"] {
        let fam = fonts.families.entry(FontFamily::Name(f.into())).or_default();
        if !fam.iter().any(|x| x == "segoe") {
            fam.push("segoe".into());
        }
        fam.push("symbol".into());
        if let Some(v) = fonts.families.get(&FontFamily::Proportional).cloned() {
            let fam = fonts.families.get_mut(&FontFamily::Name(f.into())).unwrap();
            for x in v {
                if !fam.contains(&x) {
                    fam.push(x);
                }
            }
        }
    }
    // En Linux la fuente de iconos (Nerd Font) trae letras monoespaciadas: el texto va primero.
    #[cfg(target_os = "linux")]
    if let Some(fam) = fonts.families.get_mut(&FontFamily::Name("icons".into())) {
        if let Some(i) = fam.iter().position(|x| x == "mdl2") {
            let m = fam.remove(i);
            fam.push(m);
        }
    }
    ctx.set_fonts(fonts);

    let mut st = (*ctx.style()).clone();
    st.spacing.item_spacing = vec2(10.0, 10.0);
    st.spacing.slider_width = 240.0;
    st.spacing.button_padding = vec2(14.0, 8.0);
    let v = &mut st.visuals;
    *v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = PANEL;
    v.extreme_bg_color = PANEL2;
    v.override_text_color = Some(TXT);
    v.selection.bg_fill = ACC;
    v.slider_trailing_fill = true;
    v.widgets.inactive.bg_fill = PANEL2;
    v.widgets.inactive.weak_bg_fill = PANEL2;
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.inactive.rounding = Rounding::same(8.0);
    v.widgets.hovered.bg_fill = Color32::from_rgb(40, 45, 55);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(40, 45, 55);
    v.widgets.hovered.bg_stroke = Stroke::NONE;
    v.widgets.hovered.rounding = Rounding::same(8.0);
    v.widgets.active.bg_fill = ACC_D;
    v.widgets.active.weak_bg_fill = ACC_D;
    v.widgets.active.rounding = Rounding::same(8.0);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    v.window_rounding = Rounding::same(12.0);
    st.text_styles.insert(egui::TextStyle::Body, FontId::proportional(14.5));
    st.text_styles.insert(egui::TextStyle::Button, FontId::proportional(14.5));
    ctx.set_style(st);
}

impl LumenApp {
    pub fn new(cc: &eframe::CreationContext, state: State, tx: Sender<Cmd>, installer: bool, hidden: bool) -> Self {
        setup_fonts(&cc.egui_ctx);
        state.lock().unwrap().ctx = Some(cc.egui_ctx.clone());
        sys::set_ctx(&cc.egui_ctx);
        let tray = if installer { None } else { make_tray(&cc.egui_ctx) };
        if hidden {
            sys::hide_window();
        }
        LumenApp {
            state,
            tx,
            page: Page::Home,
            edit: None,
            base: None,
            sel_btn: 3,
            act_tab: ActTab::Keys,
            capturing: false,
            cfg_dirty_at: None,
            toast: None,
            installer,
            kb_edit: None,
            kb_base: None,
            kb_changed: None,
            kb_group: 0,
            install_auto: true,
            install_err: None,
            _tray: tray,
        }
    }
}

#[cfg(target_os = "linux")]
fn make_tray(ctx: &egui::Context) -> Option<tray_icon::TrayIcon> {
    // tray-icon en Linux necesita GTK con su propio bucle de eventos.
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        if gtk::init().is_err() {
            return;
        }
        if let Some(t) = build_tray(&ctx) {
            std::mem::forget(t);
            gtk::main();
        }
    });
    None
}

#[cfg(windows)]
fn make_tray(ctx: &egui::Context) -> Option<tray_icon::TrayIcon> {
    build_tray(ctx)
}

fn build_tray(ctx: &egui::Context) -> Option<tray_icon::TrayIcon> {
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    let menu = Menu::new();
    let open = MenuItem::with_id("open", "Abrir Lumen", true, None);
    let quit = MenuItem::with_id("quit", "Salir", true, None);
    menu.append_items(&[&open, &PredefinedMenuItem::separator(), &quit]).ok()?;
    let icon = tray_icon::Icon::from_rgba(sys::icon_rgba(32), 32, 32).ok()?;
    let c1 = ctx.clone();
    MenuEvent::set_event_handler(Some(move |e: MenuEvent| match e.id.0.as_str() {
        "open" => {
            sys::show_window();
            c1.request_repaint();
        }
        "quit" => std::process::exit(0),
        _ => {}
    }));
    let c2 = ctx.clone();
    tray_icon::TrayIconEvent::set_event_handler(Some(move |e: tray_icon::TrayIconEvent| {
        if let tray_icon::TrayIconEvent::Click { button: tray_icon::MouseButton::Left, button_state: tray_icon::MouseButtonState::Up, .. } = e {
            sys::show_window();
            c2.request_repaint();
        }
    }));
    tray_icon::TrayIconBuilder::new().with_menu(Box::new(menu)).with_tooltip("Lumen — G203 LIGHTSYNC").with_icon(icon).build().ok()
}

// ---------------- widgets ----------------
fn toggle(ui: &mut Ui, on: &mut bool) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(42.0, 22.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, 0.15);
    let bg = lerp_col(Color32::from_rgb(60, 65, 76), ACC, t);
    ui.painter().rect_filled(rect, Rounding::same(11.0), bg);
    let x = egui::lerp(rect.left() + 11.0..=rect.right() - 11.0, t);
    ui.painter().circle_filled(pos2(x, rect.center().y), 8.0, Color32::WHITE);
    resp
}

fn lerp_col(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

fn section(ui: &mut Ui, title: &str) {
    ui.add_space(6.0);
    ui.label(egui::RichText::new(title.to_uppercase()).font(semi(11.5)).color(MUTED).extra_letter_spacing(1.2));
    ui.add_space(2.0);
}

fn pill(ui: &mut Ui, text: &str, selected: bool) -> egui::Response {
    let font = semi(13.0);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, TXT);
    let size = vec2(galley.size().x + 26.0, 32.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let t = ui.ctx().animate_bool_with_time(resp.id, selected, 0.12);
    let hov = resp.hovered() as u8 as f32;
    let bg = lerp_col(lerp_col(PANEL2, Color32::from_rgb(40, 45, 55), hov), ACC, t);
    ui.painter().rect_filled(rect, Rounding::same(16.0), bg);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, if selected { Color32::WHITE } else { TXT });
    resp
}

fn primary(ui: &mut Ui, text: &str) -> egui::Response {
    ui.add(egui::Button::new(egui::RichText::new(text).font(semi(14.0)).color(Color32::WHITE)).fill(ACC).rounding(Rounding::same(8.0)).min_size(vec2(0.0, 36.0)))
}
fn secondary(ui: &mut Ui, text: &str) -> egui::Response {
    ui.add(egui::Button::new(egui::RichText::new(text).font(semi(14.0))).fill(PANEL2).rounding(Rounding::same(8.0)).min_size(vec2(0.0, 36.0)))
}

fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::none().fill(PANEL).rounding(Rounding::same(12.0)).inner_margin(egui::Margin::same(18.0)).show(ui, add).inner
}

// ---------------- dibujo del mouse ----------------
fn body_points(c: Pos2, s: f32) -> Vec<Pos2> {
    let n = 96;
    (0..n)
        .map(|i| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            let (ca, sa) = (a.cos(), a.sin());
            let y = sa.signum() * sa.abs().powf(0.85);
            let widen = 0.86 + 0.14 * ((y + 1.0) / 2.0);
            let x = ca.signum() * ca.abs().powf(0.78) * widen;
            pos2(c.x + x * 0.56 * s, c.y + y * s)
        })
        .collect()
}

/// Mouse visto desde arriba con su banda de luz. Devuelve posiciones de cada botón.
fn draw_mouse(p: &egui::Painter, c: Pos2, s: f32, cols: [[u8; 3]; 3], highlight: Option<usize>) -> [Pos2; 6] {
    let pts = body_points(c, s);
    let col = |z: usize| Color32::from_rgb(cols[z][0], cols[z][1], cols[z][2]);
    // halo de luz bajo el mouse
    for k in (0..28).rev() {
        let f = k as f32 / 28.0;
        for (z, ang) in [(0usize, 0.38f32), (1, 0.25), (2, 0.12)] {
            let a = ang * std::f32::consts::TAU;
            let pc = pos2(c.x + a.cos() * 0.5 * s, c.y + a.sin() * 0.85 * s);
            let cc = col(z);
            let alpha = ((1.0 - f).powf(2.2) * 9.0) as u8;
            p.circle_filled(pc, s * (0.15 + f * 0.95), Color32::from_rgba_unmultiplied(cc.r(), cc.g(), cc.b(), alpha));
        }
    }
    // banda de luz (mitad inferior del contorno, 3 zonas)
    let n = pts.len();
    for i in 0..n {
        let a = i as f32 / n as f32;
        if !(0.03..=0.47).contains(&a) {
            continue;
        }
        let z = if a > 0.32 { 0 } else if a > 0.18 { 1 } else { 2 };
        let cc = col(z);
        let seg = [pts[i], pts[(i + 1) % n]];
        p.line_segment(seg, Stroke::new(s * 0.09, Color32::from_rgba_unmultiplied(cc.r(), cc.g(), cc.b(), 70)));
        p.line_segment(seg, Stroke::new(s * 0.035, cc));
    }
    // cuerpo
    {
        let mut mesh = egui::Mesh::default();
        let shade = |q: Pos2| {
            let t = ((q.y - (c.y - s)) / (2.0 * s)).clamp(0.0, 1.0);
            let side = ((q.x - c.x).abs() / (0.56 * s)).clamp(0.0, 1.0);
            let v = 44.0 - 26.0 * t - 10.0 * side * side;
            Color32::from_rgb(v as u8, (v + 2.0) as u8, (v + 7.0) as u8)
        };
        let center = pos2(c.x - s * 0.05, c.y - s * 0.35);
        mesh.colored_vertex(center, shade(center));
        for q in &pts {
            mesh.colored_vertex(*q, shade(*q));
        }
        let n = pts.len() as u32;
        for i in 0..n {
            mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
        }
        p.add(Shape::mesh(mesh));
        p.add(Shape::closed_line(pts.clone(), Stroke::new(1.2, Color32::from_rgb(70, 75, 88))));
        // reflejo especular
        let hl: Vec<Pos2> = (0..=20)
            .map(|i| {
                let t = i as f32 / 20.0;
                let a = std::f32::consts::PI * (1.12 + t * 0.34);
                pos2(c.x + a.cos() * 0.42 * s, c.y - s * 0.2 + a.sin() * 0.7 * s)
            })
            .collect();
        p.add(Shape::line(hl, Stroke::new(s * 0.012, Color32::from_rgba_unmultiplied(255, 255, 255, 26))));
    }
    // separación de botones
    let split_y = c.y - s * 0.22;
    p.line_segment([pos2(c.x, c.y - s * 0.98), pos2(c.x, split_y)], Stroke::new(2.0, Color32::from_rgb(10, 11, 13)));
    let arc: Vec<Pos2> = (0..=24)
        .map(|i| {
            let t = i as f32 / 24.0 * 2.0 - 1.0;
            pos2(c.x + t * s * 0.5, split_y + (1.0 - t * t) * s * 0.06)
        })
        .collect();
    p.add(Shape::line(arc, Stroke::new(2.0, Color32::from_rgb(10, 11, 13))));
    // rueda
    let wheel = Rect::from_center_size(pos2(c.x, c.y - s * 0.62), vec2(s * 0.1, s * 0.26));
    p.rect_filled(wheel, Rounding::same(s * 0.05), Color32::from_rgb(12, 13, 16));
    for k in 0..6 {
        let y = wheel.top() + 4.0 + k as f32 * (wheel.height() - 8.0) / 5.0;
        p.line_segment([pos2(wheel.left() + 3.0, y), pos2(wheel.right() - 3.0, y)], Stroke::new(1.0, Color32::from_rgb(52, 56, 64)));
    }
    // botón DPI
    let dpi = Rect::from_center_size(pos2(c.x, c.y - s * 0.36), vec2(s * 0.07, s * 0.1));
    p.rect_filled(dpi, Rounding::same(s * 0.03), Color32::from_rgb(14, 15, 18));
    // logotipo luminoso (anillo)
    let lc = col(1);
    p.circle_filled(pos2(c.x, c.y + s * 0.55), s * 0.11, Color32::from_rgba_unmultiplied(lc.r(), lc.g(), lc.b(), 40));
    p.circle_stroke(pos2(c.x, c.y + s * 0.55), s * 0.06, Stroke::new(s * 0.022, lc));
    // botones laterales (lado izquierdo)
    let side = [pos2(c.x - s * 0.585, c.y - s * 0.28), pos2(c.x - s * 0.585, c.y - s * 0.05)];
    for q in side {
        p.rect_filled(Rect::from_center_size(q, vec2(s * 0.05, s * 0.18)), Rounding::same(s * 0.025), Color32::from_rgb(44, 48, 56));
    }
    let anchors = [
        pos2(c.x - s * 0.25, c.y - s * 0.6),
        pos2(c.x + s * 0.25, c.y - s * 0.6),
        wheel.center(),
        side[1],
        side[0],
        dpi.center(),
    ];
    if let Some(h) = highlight {
        p.circle_filled(anchors[h], s * 0.045, ACC);
        p.circle_stroke(anchors[h], s * 0.08, Stroke::new(2.0, Color32::from_rgba_unmultiplied(0, 168, 255, 120)));
    }
    anchors
}

// ---------------- mapeo de teclas ----------------
fn hid_of(k: egui::Key) -> Option<u8> {
    use egui::Key::*;
    let letters = [A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z];
    if let Some(i) = letters.iter().position(|&x| x == k) {
        return Some(4 + i as u8);
    }
    let nums = [Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8, Num9, Num0];
    if let Some(i) = nums.iter().position(|&x| x == k) {
        return Some(30 + i as u8);
    }
    let fk = [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12];
    if let Some(i) = fk.iter().position(|&x| x == k) {
        return Some(58 + i as u8);
    }
    let fk2 = [F13, F14, F15, F16, F17, F18, F19, F20];
    if let Some(i) = fk2.iter().position(|&x| x == k) {
        return Some(104 + i as u8);
    }
    Some(match k {
        Enter => 40,
        Escape => 41,
        Backspace => 42,
        Tab => 43,
        Space => 44,
        Minus => 45,
        Equals => 46,
        OpenBracket => 47,
        CloseBracket => 48,
        Backslash => 49,
        Semicolon => 51,
        Quote => 52,
        Backtick => 53,
        Comma => 54,
        Period => 55,
        Slash => 56,
        Insert => 73,
        Home => 74,
        PageUp => 75,
        Delete => 76,
        End => 77,
        PageDown => 78,
        ArrowRight => 79,
        ArrowLeft => 80,
        ArrowDown => 81,
        ArrowUp => 82,
        _ => return None,
    })
}

// ---------------- app ----------------
impl eframe::App for LumenApp {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // cerrar = ocultar a la bandeja
        if ctx.input(|i| i.viewport().close_requested()) && !self.installer {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            sys::hide_window();
        }
        // sincroniza perfil leído
        {
            let mut st = self.state.lock().unwrap();
            if st.profile != self.base {
                self.base = st.profile.clone();
                self.edit = st.profile.clone();
            }
            if st.kb != self.kb_base {
                self.kb_base = st.kb;
                if self.kb_changed.is_none() {
                    self.kb_edit = st.kb;
                }
            }
            if let Some((m, err)) = st.message.take() {
                self.toast = Some((m, err, Instant::now()));
            }
        }
        if let Some(t) = self.kb_changed {
            if t.elapsed().as_millis() > 700 && !ctx.input(|i| i.pointer.any_down()) {
                if let Some(k) = self.kb_edit {
                    let _ = self.tx.send(Cmd::KbApply(k));
                }
                self.kb_changed = None;
            }
        }
        if let Some(t) = self.cfg_dirty_at {
            if t.elapsed().as_millis() > 600 {
                sys::save_config(&self.state.lock().unwrap().cfg);
                self.cfg_dirty_at = None;
            }
        }

        let frame = egui::Frame::none().fill(BG).rounding(Rounding::same(10.0)).stroke(Stroke::new(1.0, Color32::from_rgb(30, 33, 40)));
        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            self.title_bar(ui, ctx);
            if self.installer {
                self.installer_page(ui, ctx);
            } else {
                match self.page {
                    Page::Home => self.home(ui),
                    Page::Kb => self.kb_page(ui, ctx),
                    _ => self.device(ui, ctx),
                }
            }
            self.draw_toast(ui);
        });
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    }
}

impl LumenApp {
    fn title_bar(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let rect = Rect::from_min_size(ui.max_rect().min, vec2(ui.max_rect().width(), 64.0));
        let resp = ui.interact(rect, ui.id().with("drag"), Sense::click_and_drag());
        if resp.drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        let p = ui.painter();
        // logo
        let lr = Rect::from_min_size(rect.min + vec2(26.0, 18.0), vec2(28.0, 28.0));
        let t = ctx.input(|i| i.time) as f32;
        for k in 0..3 {
            let a = t * 0.8 + k as f32 * 2.09;
            let hue_c = Color32::from_rgb(
                (128.0 + 127.0 * a.sin()) as u8,
                (128.0 + 127.0 * (a + 2.09).sin()) as u8,
                (128.0 + 127.0 * (a + 4.18).sin()) as u8,
            );
            p.circle_stroke(lr.center(), 8.0 + k as f32 * 3.5, Stroke::new(2.0, hue_c.gamma_multiply(1.0 - k as f32 * 0.3)));
        }
        p.text(pos2(lr.right() + 12.0, lr.center().y), Align2::LEFT_CENTER, "LUMEN", semi(17.0), TXT);

        if !self.installer && self.page != Page::Home {
            let back = Rect::from_center_size(pos2(rect.left() + 170.0, rect.center().y), vec2(36.0, 36.0));
            let r = ui.interact(back, ui.id().with("back"), Sense::click());
            if r.hovered() {
                ui.painter().rect_filled(back, Rounding::same(8.0), PANEL2);
            }
            ui.painter().text(back.center(), Align2::CENTER_CENTER, ic("\u{E72B}"), icon_font(), TXT);
            if r.clicked() {
                self.page = Page::Home;
            }
            let title = if self.page == Page::Kb { self.state.lock().unwrap().kb_name.clone() } else { "G203 LIGHTSYNC".to_string() };
            ui.painter().text(pos2(back.right() + 14.0, rect.center().y), Align2::LEFT_CENTER, title, semi(20.0), TXT);
        }

        // controles de ventana
        let mut x = rect.right() - 8.0;
        for (glyph, id) in [("\u{E8BB}", "close"), ("\u{E921}", "min")] {
            let r = Rect::from_min_size(pos2(x - 46.0, rect.top()), vec2(46.0, 34.0));
            let resp = ui.interact(r, ui.id().with(id), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(r, Rounding::same(6.0), if id == "close" { Color32::from_rgb(196, 43, 28) } else { PANEL2 });
            }
            ui.painter().text(r.center(), Align2::CENTER_CENTER, ic(glyph), FontId::new(10.0, FontFamily::Name("icons".into())), TXT);
            if resp.clicked() {
                if id == "close" {
                    if self.installer {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    } else {
                        sys::hide_window();
                    }
                } else {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
            }
            x -= 46.0;
        }
        ui.allocate_rect(rect, Sense::hover());
    }

    fn home(&mut self, ui: &mut Ui) {
        let (connected, cols, kbc, kbn, kbl) = {
            let s = self.state.lock().unwrap();
            (s.connected, s.colors, s.kb_connected, s.kb_name.clone(), s.kb)
        };
        let (kb_lumen, kb_live) = {
            let s = self.state.lock().unwrap();
            (s.kb_lumen, if s.kb_streaming { s.kb_live.clone() } else { Vec::new() })
        };
        let area = ui.available_rect_before_wrap();
        let t = ui.ctx().input(|i| i.time) as f32;
        let c = area.center() - vec2(0.0, 10.0);
        let cards = [Rect::from_center_size(c - vec2(250.0, 0.0), vec2(300.0, 390.0)), Rect::from_center_size(c + vec2(190.0, 0.0), vec2(420.0, 390.0))];
        for (k, card) in cards.iter().enumerate() {
            let resp = ui.interact(*card, ui.id().with(("devcard", k)), Sense::click());
            let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.15);
            let p = ui.painter();
            p.rect_filled(card.expand(hov * 4.0), Rounding::same(16.0), lerp_col(PANEL, PANEL2, hov));
            p.rect_stroke(card.expand(hov * 4.0), Rounding::same(16.0), Stroke::new(1.0, lerp_col(LINE, ACC, hov)));
            let (name, ok, st) = if k == 0 {
                ("G203 LIGHTSYNC".to_string(), connected, if connected { "Conectado · memoria integrada" } else { "Desconectado" })
            } else {
                (if kbn.is_empty() { "RK R65".to_string() } else { kbn.clone() }, kbc, if !kbc { "Conéctalo por cable USB" } else if !kb_live.is_empty() { "Conectado · sigue la pantalla" } else if kb_lumen { "Conectado · firmware Lumen" } else { "Conectado · QMK/VIA" })
            };
            p.text(card.left_top() + vec2(22.0, 24.0), Align2::LEFT_TOP, name, semi(19.0), TXT);
            p.circle_filled(card.left_top() + vec2(27.0, 62.0), 4.0, if ok { Color32::from_rgb(60, 210, 120) } else { RED });
            p.text(card.left_top() + vec2(38.0, 62.0), Align2::LEFT_CENTER, st, FontId::proportional(13.0), MUTED);
            if k == 0 {
                draw_mouse(p, card.center() + vec2(0.0, 40.0), 118.0, cols, None);
            } else {
                let kr = Rect::from_center_size(card.center() + vec2(0.0, 20.0), vec2(380.0, 130.0));
                draw_keyboard(p, kr, kbl.unwrap_or_default(), t, kbc, &kb_live);
            }
            p.text(card.center_bottom() - vec2(0.0, 22.0), Align2::CENTER_CENTER, ic("Personalizar  \u{E76C}"), FontId::new(13.0, FontFamily::Name("icons".into())), lerp_col(MUTED, ACC, hov));
            if resp.clicked() {
                self.page = if k == 0 { Page::Lights } else { Page::Kb };
            }
        }
        ui.painter().text(area.center_bottom() - vec2(0.0, 18.0), Align2::CENTER_CENTER, "Todo se guarda en la memoria de cada dispositivo", FontId::proportional(12.5), MUTED);
    }

    fn device(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let area = ui.available_rect_before_wrap();
        // riel de iconos
        let rail = Rect::from_min_size(area.min + vec2(14.0, 6.0), vec2(56.0, area.height() - 20.0));
        let items = [(Page::Lights, "\u{E781}", "Iluminación"), (Page::Buttons, "\u{E962}", "Asignaciones"), (Page::Dpi, "\u{E9D9}", "Sensibilidad"), (Page::Settings, "\u{E713}", "Ajustes")];
        for (i, (pg, glyph, tip)) in items.iter().enumerate() {
            let r = Rect::from_min_size(rail.min + vec2(0.0, i as f32 * 64.0), vec2(56.0, 56.0));
            let resp = ui.interact(r, ui.id().with(("rail", i)), Sense::click()).on_hover_text(*tip);
            let sel = self.page == *pg;
            let t = ui.ctx().animate_bool_with_time(resp.id, sel, 0.15);
            if sel || resp.hovered() {
                ui.painter().rect_filled(r, Rounding::same(12.0), lerp_col(PANEL2, ACC, t));
            }
            ui.painter().text(r.center(), Align2::CENTER_CENTER, ic(glyph), FontId::new(20.0, FontFamily::Name("icons".into())), TXT);
            if resp.clicked() {
                self.page = *pg;
                self.capturing = false;
            }
        }
        // panel izquierdo
        let panel = Rect::from_min_size(pos2(rail.right() + 14.0, area.top() + 6.0), vec2(400.0, area.height() - 20.0));
        ui.painter().rect_filled(panel, Rounding::same(14.0), PANEL);
        let mut pui = ui.new_child(egui::UiBuilder::new().max_rect(panel.shrink(22.0)));
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut pui, |ui| match self.page {
            Page::Lights => self.lights_panel(ui),
            Page::Buttons => self.buttons_panel(ui, ctx),
            Page::Dpi => self.dpi_panel(ui),
            Page::Settings => self.settings_panel(ui),
            Page::Home | Page::Kb => {}
        });
        // vista del mouse
        let view = Rect::from_min_max(pos2(panel.right() + 10.0, area.top()), area.max - vec2(10.0, 70.0));
        let cols = self.state.lock().unwrap().colors;
        let hl = if self.page == Page::Buttons { Some(self.sel_btn) } else { None };
        let s = (view.height() * 0.36).min(view.width() * 0.5).min(230.0);
        let center = view.center() + vec2(0.0, 10.0);
        let anchors = draw_mouse(ui.painter(), center, s, cols, hl);
        if self.page == Page::Buttons {
            if let Some(p) = &self.edit {
                for (i, a) in anchors.iter().enumerate() {
                    let left = i == 0 || i == 3 || i == 4;
                    let lx = if left { center.x - s * 1.05 } else { center.x + s * 1.05 };
                    let ly = a.y + if i == 4 { -14.0 } else if i == 3 { 14.0 } else { 0.0 };
                    let col = if i == self.sel_btn { ACC } else { Color32::from_rgb(70, 76, 88) };
                    ui.painter().line_segment([*a, pos2(lx, ly)], Stroke::new(1.0, col));
                    let txt = hidpp::describe(&p.buttons[i]);
                    let al = if left { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER };
                    let tp = pos2(lx + if left { -8.0 } else { 8.0 }, ly);
                    let g = ui.painter().layout_no_wrap(txt, semi(13.0), if i == self.sel_btn { TXT } else { MUTED });
                    let r = al.anchor_size(tp, g.size()).expand2(vec2(10.0, 6.0));
                    ui.painter().rect_filled(r, Rounding::same(8.0), if i == self.sel_btn { PANEL2 } else { PANEL });
                    let resp = ui.interact(r, ui.id().with(("call", i)), Sense::click());
                    ui.painter().galley(r.min + vec2(10.0, 6.0), g, TXT);
                    if resp.clicked() {
                        self.sel_btn = i;
                        self.capturing = false;
                    }
                }
            }
        }
        self.save_bar(ui, Rect::from_min_max(pos2(panel.right() + 10.0, area.bottom() - 64.0), area.max - vec2(14.0, 14.0)));
    }

    fn dirty(&self) -> bool {
        self.edit.is_some() && self.edit != self.base
    }

    fn save_bar(&mut self, ui: &mut Ui, r: Rect) {
        let busy = self.state.lock().unwrap().busy;
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::right_to_left(egui::Align::Center)));
        if self.dirty() {
            if primary(&mut child, if busy { "Guardando…" } else { "Guardar en el mouse" }).clicked() && !busy {
                if let Some(p) = self.edit.clone() {
                    let _ = self.tx.send(Cmd::WriteProfile(p));
                }
            }
            if secondary(&mut child, "Descartar").clicked() {
                self.edit = self.base.clone();
            }
            child.label(egui::RichText::new("Cambios sin guardar").color(MUTED));
        }
    }

    fn draw_toast(&mut self, ui: &mut Ui) {
        if let Some((msg, err, t)) = &self.toast {
            let age = t.elapsed().as_secs_f32();
            if age > 3.5 {
                self.toast = None;
                return;
            }
            let a = (1.0 - ((age - 3.0) / 0.5).clamp(0.0, 1.0)) * (age / 0.15).clamp(0.0, 1.0);
            let screen = ui.max_rect();
            let g = ui.painter().layout_no_wrap(msg.clone(), semi(13.5), TXT);
            let r = Rect::from_center_size(pos2(screen.center().x, screen.bottom() - 40.0 + (1.0 - a) * 12.0), g.size() + vec2(46.0, 22.0));
            ui.painter().rect_filled(r, Rounding::same(10.0), PANEL2.gamma_multiply(a));
            let dot = if *err { RED } else { Color32::from_rgb(60, 210, 120) };
            ui.painter().circle_filled(pos2(r.left() + 16.0, r.center().y), 4.0, dot.gamma_multiply(a));
            ui.painter().galley(pos2(r.left() + 30.0, r.center().y - g.size().y / 2.0), g, TXT.gamma_multiply(a));
        }
    }

    // ---------- Iluminación ----------
    fn lights_panel(&mut self, ui: &mut Ui) {
        ui.label(egui::RichText::new("Iluminación").font(light(28.0)));
        let mut cfg = self.state.lock().unwrap().cfg.clone();
        let before = format!("{cfg:?}");
        section(ui, "Efecto");
        ui.horizontal_wrapped(|ui| {
            for (e, n) in [(Effect::Screen, "Pantalla"), (Effect::Static, "Fijo"), (Effect::Breathing, "Respiración"), (Effect::Cycle, "Ciclo"), (Effect::Wave, "Ola"), (Effect::Off, "Apagado")] {
                if pill(ui, n, cfg.effect == e).clicked() {
                    cfg.effect = e;
                }
            }
        });
        ui.add_space(8.0);
        match cfg.effect {
            Effect::Screen => {
                ui.label(egui::RichText::new("Los colores siguen lo que ves en la pantalla: videos, juegos y el escritorio.").color(MUTED));
                section(ui, "Intensidad del color");
                ui.add(egui::Slider::new(&mut cfg.boost, 0.0..=1.0).show_value(false));
                section(ui, "Suavizado");
                ui.add(egui::Slider::new(&mut cfg.smoothing, 0.0..=0.95).show_value(false));
                ui.horizontal(|ui| {
                    toggle(ui, &mut cfg.split_zones);
                    ui.label("Tres zonas (izquierda · centro · derecha)");
                });
            }
            Effect::Static | Effect::Breathing => {
                section(ui, "Color");
                ui.horizontal_wrapped(|ui| {
                    for c in [[0, 168, 255], [140, 60, 255], [255, 40, 120], [255, 70, 30], [255, 190, 0], [40, 230, 120], [0, 230, 220], [255, 255, 255]] {
                        let (r, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
                        let col = Color32::from_rgb(c[0], c[1], c[2]);
                        ui.painter().circle_filled(r.center(), 12.0, col);
                        if cfg.color == c {
                            ui.painter().circle_stroke(r.center(), 15.0, Stroke::new(2.0, TXT));
                        }
                        if resp.clicked() {
                            cfg.color = c;
                        }
                    }
                    egui::color_picker::color_edit_button_srgb(ui, &mut cfg.color);
                });
            }
            _ => {}
        }
        if matches!(cfg.effect, Effect::Breathing | Effect::Cycle | Effect::Wave) {
            section(ui, "Velocidad");
            ui.add(egui::Slider::new(&mut cfg.speed, 0.0..=1.0).show_value(false));
        }
        if cfg.effect != Effect::Off {
            section(ui, "Brillo");
            ui.add(egui::Slider::new(&mut cfg.brightness, 0.05..=1.0).show_value(false));
        }
        if format!("{cfg:?}") != before {
            self.state.lock().unwrap().cfg = cfg;
            self.cfg_dirty_at = Some(Instant::now());
        }
    }

    // ---------- Asignaciones ----------
    fn buttons_panel(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        ui.label(egui::RichText::new("Asignaciones").font(light(28.0)));
        let Some(p) = self.edit.as_mut() else {
            ui.label(egui::RichText::new("Conecta el mouse para ver sus botones.").color(MUTED));
            return;
        };
        section(ui, "Botón");
        for (i, name) in hidpp::BUTTON_NAMES.iter().enumerate() {
            let sel = self.sel_btn == i;
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
            let t = ui.ctx().animate_bool_with_time(resp.id, sel, 0.12);
            ui.painter().rect_filled(r, Rounding::same(10.0), lerp_col(if resp.hovered() { PANEL2 } else { PANEL }, PANEL2, t));
            if sel {
                ui.painter().rect_filled(Rect::from_min_size(r.min + vec2(0.0, 10.0), vec2(3.0, 26.0)), Rounding::same(2.0), ACC);
            }
            ui.painter().text(r.left_center() + vec2(16.0, 0.0), Align2::LEFT_CENTER, *name, semi(14.0), TXT);
            ui.painter().text(r.right_center() - vec2(14.0, 0.0), Align2::RIGHT_CENTER, hidpp::describe(&p.buttons[i]), FontId::proportional(13.5), if sel { ACC } else { MUTED });
            if resp.clicked() {
                self.sel_btn = i;
                self.capturing = false;
            }
        }
        let i = self.sel_btn;
        if hidpp::kind(&p.buttons[i]) == Kind::Other {
            ui.label(egui::RichText::new("Este botón tiene una macro grabada; asígnale otra acción para reemplazarla.").color(MUTED));
        }
        section(ui, "Nueva acción");
        ui.horizontal(|ui| {
            for (t, n) in [(ActTab::Keys, "Teclado"), (ActTab::Mouse, "Ratón"), (ActTab::Media, "Multimedia"), (ActTab::System, "DPI")] {
                if pill(ui, n, self.act_tab == t).clicked() {
                    self.act_tab = t;
                    self.capturing = false;
                }
            }
        });
        ui.add_space(4.0);
        let mut set: Option<[u8; 4]> = None;
        match self.act_tab {
            ActTab::Keys => {
                let label = if self.capturing { "Presiona la combinación…" } else { "Grabar atajo de teclado" };
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), Sense::click());
                let pulse = if self.capturing { (ctx.input(|i| i.time) as f32 * 4.0).sin() * 0.5 + 0.5 } else { 0.0 };
                ui.painter().rect_filled(r, Rounding::same(10.0), PANEL2);
                ui.painter().rect_stroke(r, Rounding::same(10.0), Stroke::new(1.5, lerp_col(LINE, ACC, if self.capturing { 0.4 + pulse * 0.6 } else if resp.hovered() { 0.5 } else { 0.0 })));
                ui.painter().text(r.center(), Align2::CENTER_CENTER, label, semi(14.0), if self.capturing { ACC } else { TXT });
                if resp.clicked() {
                    self.capturing = !self.capturing;
                }
                if self.capturing {
                    let evs = ctx.input(|i| i.events.clone());
                    for ev in evs {
                        if let egui::Event::Key { key, pressed: true, modifiers, .. } = ev {
                            if let Some(code) = hid_of(key) {
                                let mut m = 0u8;
                                if modifiers.ctrl {
                                    m |= 1;
                                }
                                if modifiers.shift {
                                    m |= 2;
                                }
                                if modifiers.alt {
                                    m |= 4;
                                }
                                set = Some(hidpp::enc_key(m, code));
                                self.capturing = false;
                            }
                        }
                    }
                }
                ui.label(egui::RichText::new("Atajos rápidos").color(MUTED).size(12.5));
                ui.horizontal_wrapped(|ui| {
                    for (n, m, k) in [("Copiar", 1u8, 6u8), ("Pegar", 1, 25), ("Cortar", 1, 27), ("Deshacer", 1, 29), ("Rehacer", 1, 28), ("Guardar", 1, 22), ("Buscar", 1, 9), ("Nueva pestaña", 1, 23), ("Cerrar pestaña", 1, 26), ("Captura", 0x0A, 22)] {
                        if pill(ui, n, false).clicked() {
                            set = Some(hidpp::enc_key(m, k));
                        }
                    }
                });
            }
            ActTab::Mouse => {
                ui.horizontal_wrapped(|ui| {
                    for (m, n) in hidpp::MOUSE_ACTIONS {
                        if pill(ui, n, p.buttons[i] == hidpp::enc_mouse(m)).clicked() {
                            set = Some(hidpp::enc_mouse(m));
                        }
                    }
                    for (s, n) in &hidpp::SPECIAL_ACTIONS[..2] {
                        if pill(ui, n, p.buttons[i][0] == 0x90 && p.buttons[i][1] == *s).clicked() {
                            set = Some(hidpp::enc_special(*s));
                        }
                    }
                });
            }
            ActTab::Media => {
                ui.horizontal_wrapped(|ui| {
                    for (c, n) in hidpp::MEDIA_ACTIONS {
                        if pill(ui, n, p.buttons[i] == hidpp::enc_media(c)).clicked() {
                            set = Some(hidpp::enc_media(c));
                        }
                    }
                });
            }
            ActTab::System => {
                ui.horizontal_wrapped(|ui| {
                    for (s, n) in &hidpp::SPECIAL_ACTIONS[2..] {
                        if pill(ui, n, p.buttons[i][0] == 0x90 && p.buttons[i][1] == *s).clicked() {
                            set = Some(hidpp::enc_special(*s));
                        }
                    }
                });
            }
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if secondary(ui, "Desactivar botón").clicked() {
                set = Some(hidpp::DISABLED);
            }
            if secondary(ui, "Restaurar").clicked() {
                set = Some(match i {
                    0 => hidpp::enc_mouse(1),
                    1 => hidpp::enc_mouse(2),
                    2 => hidpp::enc_mouse(4),
                    3 => hidpp::enc_mouse(8),
                    4 => hidpp::enc_mouse(16),
                    _ => hidpp::enc_special(5),
                });
            }
        });
        if let Some(b) = set {
            if i == 0 && hidpp::kind(&b) != Kind::Mouse {
                self.toast = Some(("Por seguridad el clic izquierdo debe ser un botón del ratón".into(), true, Instant::now()));
            } else {
                p.buttons[i] = b;
            }
        }
    }

    // ---------- DPI ----------
    fn dpi_panel(&mut self, ui: &mut Ui) {
        ui.label(egui::RichText::new("Sensibilidad").font(light(28.0)));
        let Some(p) = self.edit.as_mut() else {
            ui.label(egui::RichText::new("Conecta el mouse para ver sus DPI.").color(MUTED));
            return;
        };
        section(ui, "Niveles de DPI");
        // pista visual
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
        let track = Rect::from_center_size(r.center(), vec2(r.width() - 16.0, 4.0));
        ui.painter().rect_filled(track, Rounding::same(2.0), PANEL2);
        for (k, &d) in p.dpis.iter().enumerate() {
            if d == 0 {
                continue;
            }
            let up = p.dpis[..k].iter().filter(|&&x| x != 0).count() % 2 == 0;
            let x = egui::lerp(track.left()..=track.right(), (d as f32 - 100.0) / 7900.0);
            let def = k == p.default_dpi;
            ui.painter().circle_filled(pos2(x, track.center().y), if def { 8.0 } else { 6.0 }, if def { ACC } else { TXT });
            ui.painter().text(pos2(x, track.center().y + if up { -16.0 } else { 16.0 }), Align2::CENTER_CENTER, d.to_string(), FontId::proportional(11.5), if def { ACC } else { MUTED });
        }
        for k in 0..5 {
            ui.horizontal(|ui| {
                let enabled = p.dpis[k] != 0;
                let mut on = enabled;
                if toggle(ui, &mut on).changed() {
                    p.dpis[k] = if on { 1600 } else { 0 };
                    if !on && p.default_dpi == k {
                        p.default_dpi = p.dpis.iter().position(|&d| d != 0).unwrap_or(0);
                    }
                }
                if p.dpis[k] != 0 {
                    let mut v = p.dpis[k] as f32;
                    if ui.add(egui::Slider::new(&mut v, 100.0..=8000.0).step_by(50.0).show_value(false)).changed() {
                        p.dpis[k] = v as u16;
                    }
                    ui.label(egui::RichText::new(format!("{}", p.dpis[k])).font(semi(14.0)));
                    let star = if p.default_dpi == k { "\u{E735}" } else { "\u{E734}" };
                    let resp = ui.add(egui::Label::new(egui::RichText::new(star).font(icon_font()).color(if p.default_dpi == k { ACC } else { MUTED })).sense(Sense::click())).on_hover_text("DPI al encender");
                    if resp.clicked() {
                        p.default_dpi = k;
                    }
                } else {
                    ui.label(egui::RichText::new("Nivel desactivado").color(MUTED));
                }
            });
        }
        ui.label(egui::RichText::new("★ = DPI con el que arranca el mouse. El botón DPI recorre los niveles activos.").color(MUTED).size(12.5));
        if p.dpis.iter().all(|&d| d == 0) {
            p.dpis[0] = 800;
        }
        section(ui, "DPI Shift");
        ui.horizontal_wrapped(|ui| {
            for k in 0..5 {
                if p.dpis[k] != 0 && pill(ui, &p.dpis[k].to_string(), p.shift_dpi == k).clicked() {
                    p.shift_dpi = k;
                }
            }
        });
        section(ui, "Frecuencia de respuesta");
        ui.horizontal(|ui| {
            for hz in [125u32, 250, 500, 1000] {
                if pill(ui, &format!("{hz} Hz"), p.rate_hz == hz).clicked() {
                    p.rate_hz = hz;
                }
            }
        });
    }

    // ---------- Ajustes ----------
    fn settings_panel(&mut self, ui: &mut Ui) {
        ui.label(egui::RichText::new("Ajustes").font(light(28.0)));
        let mut cfg = self.state.lock().unwrap().cfg.clone();
        let (a0, h0) = (cfg.autostart, cfg.start_hidden);
        section(ui, "General");
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                toggle(ui, &mut cfg.autostart);
                ui.label(sys::AUTOSTART_LABEL);
            });
            ui.horizontal(|ui| {
                toggle(ui, &mut cfg.start_hidden);
                ui.label("Abrir directo en la bandeja (sin ventana)");
            });
            ui.label(egui::RichText::new("Al cerrar la ventana Lumen sigue en la bandeja para mantener las luces.").color(MUTED).size(12.5));
        });
        if cfg.autostart != a0 || cfg.start_hidden != h0 {
            sys::set_autostart(cfg.autostart);
            self.state.lock().unwrap().cfg = cfg;
            self.cfg_dirty_at = Some(Instant::now());
        }
        section(ui, "Mouse");
        let prof = self.base.clone();
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            match &prof {
                Some(p) => {
                    ui.label(format!("Perfil activo: {}", if p.read_only() { "de fábrica (solo lectura)".to_string() } else { format!("memoria, slot {}", p.sector) }));
                    ui.label(format!("Modo: {}", if p.onboard { "memoria integrada" } else { "software" }));
                }
                None => {
                    ui.label(egui::RichText::new("Sin conexión").color(MUTED));
                }
            }
            if secondary(ui, "Releer del mouse").clicked() {
                let _ = self.tx.send(Cmd::ReadProfile);
            }
        });
        section(ui, "Acerca de");
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(format!("Lumen {}", env!("CARGO_PKG_VERSION")));
            ui.label(egui::RichText::new("Controla el G203 LIGHTSYNC directamente por HID++, sin G HUB ni drivers extra.").color(MUTED).size(12.5));
            if ui.add(egui::Button::new(egui::RichText::new("Desinstalar Lumen").color(RED)).fill(PANEL2)).clicked() {
                sys::uninstall();
                std::process::exit(0);
            }
        });
    }

    // ---------- Instalador ----------
    fn installer_page(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let area = ui.available_rect_before_wrap();
        let t = ctx.input(|i| i.time) as f32;
        let wave = |k: f32| {
            let h = (t * 0.08 + k).rem_euclid(1.0);
            let c = crate::sys::icon_rgba(1);
            let _ = c;
            let a = h * std::f32::consts::TAU;
            [(128.0 + 127.0 * a.sin()) as u8, (128.0 + 127.0 * (a + 2.09).sin()) as u8, (128.0 + 127.0 * (a + 4.18).sin()) as u8]
        };
        draw_mouse(ui.painter(), pos2(area.center().x, area.top() + 190.0), 120.0, [wave(0.0), wave(0.1), wave(0.2)], None);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(area.left() + 200.0, area.top() + 350.0), pos2(area.right() - 200.0, area.bottom() - 20.0))).layout(egui::Layout::top_down(egui::Align::Center)));
        child.label(egui::RichText::new("Instalar Lumen").font(light(34.0)));
        child.label(egui::RichText::new("Luces sincronizadas con tu pantalla, botones y DPI del G203 — todo en una app ligera.").color(MUTED));
        child.add_space(14.0);
        child.horizontal(|ui| {
            ui.add_space((ui.available_width() - 260.0).max(0.0) / 2.0);
            toggle(ui, &mut self.install_auto);
            ui.label(sys::AUTOSTART_LABEL);
        });
        child.add_space(14.0);
        if primary(&mut child, "     Instalar     ").clicked() {
            match sys::install(self.install_auto) {
                Ok(()) => {
                    let mut c = sys::load_config();
                    c.autostart = self.install_auto;
                    sys::save_config(&c);
                    sys::launch_installed();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                Err(e) => self.install_err = Some(e),
            }
        }
        if let Some(e) = &self.install_err {
            child.label(egui::RichText::new(e).color(RED));
        }
        child.add_space(6.0);
        child.label(egui::RichText::new(format!("Se instalará en {}", sys::install_dir().display())).color(MUTED).size(12.0));
        let _: Vec2 = Vec2::ZERO;
    }
}


// ---------------- teclado ----------------
fn hsv32(h: f32, s: f32, v: f32) -> Color32 {
    let h = h.rem_euclid(1.0) * 6.0;
    let i = h.floor() as i32;
    let f = h - i as f32;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    let (r, g, b) = match i {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
}

const ROWS: [&[(f32, &str)]; 5] = [
    &[(1.0, "Esc"), (1.0, "1"), (1.0, "2"), (1.0, "3"), (1.0, "4"), (1.0, "5"), (1.0, "6"), (1.0, "7"), (1.0, "8"), (1.0, "9"), (1.0, "0"), (1.0, "-"), (1.0, "="), (2.0, "⌫"), (1.0, "Del")],
    &[(1.5, "Tab"), (1.0, "Q"), (1.0, "W"), (1.0, "E"), (1.0, "R"), (1.0, "T"), (1.0, "Y"), (1.0, "U"), (1.0, "I"), (1.0, "O"), (1.0, "P"), (1.0, "["), (1.0, "]"), (1.5, "\\"), (1.0, "PgU")],
    &[(1.75, "Caps"), (1.0, "A"), (1.0, "S"), (1.0, "D"), (1.0, "F"), (1.0, "G"), (1.0, "H"), (1.0, "J"), (1.0, "K"), (1.0, "L"), (1.0, ";"), (1.0, "'"), (2.25, "Enter"), (1.0, "PgD")],
    &[(2.25, "Shift"), (1.0, "Z"), (1.0, "X"), (1.0, "C"), (1.0, "V"), (1.0, "B"), (1.0, "N"), (1.0, "M"), (1.0, ","), (1.0, "."), (1.0, "/"), (1.75, "Shift"), (1.0, "↑"), (1.0, "End")],
    &[(1.25, "Ctrl"), (1.25, "Win"), (1.25, "Alt"), (6.25, ""), (1.0, "Alt"), (1.0, "Fn"), (1.0, "Ctrl"), (1.0, "←"), (1.0, "↓"), (1.0, "→")],
];

fn is_mod(l: &str) -> bool {
    l.len() > 1 && !l.starts_with('F') || matches!(l, "" | "↑" | "↓" | "←" | "→")
}

/// Vista previa aproximada del efecto de firmware sobre un 65 %.
fn key_color(l: KbLightRef, x: f32, y: f32, label: &str, t: f32, idx: usize) -> Color32 {
    let k = l.0;
    let v = k.brightness as f32 / 255.0;
    let spd = 0.2 + k.speed as f32 / 255.0 * 1.6;
    let base_h = k.hue as f32 / 255.0;
    let base_s = k.sat as f32 / 255.0;
    let base = hsv32(base_h, base_s, v);
    let rnd = |n: usize| ((n as f32 * 12.9898 + 78.233).sin() * 43758.547).fract().abs();
    match k.effect {
        0 => Color32::from_rgb(14, 15, 18),
        1 => base,
        2 => if is_mod(label) { hsv32(base_h + 0.5, base_s, v) } else { base },
        3 => hsv32(base_h + y * 0.3, base_s, v),
        4 => hsv32(base_h + x * 0.3, base_s, v),
        5 => hsv32(base_h, base_s, v * (0.25 + 0.75 * (0.5 - 0.5 * (t * spd * 2.0).cos()))),
        6 | 7 | 8 | 9 | 10 | 11 => {
            let a = (y - 0.5).atan2(x - 0.5) / std::f32::consts::TAU;
            let d = (x - (t * spd * 0.3).rem_euclid(1.3) + 0.15).abs();
            let f = if k.effect <= 7 { (1.0 - d * 3.0).max(0.0) } else { ((a + t * spd * 0.3).rem_euclid(1.0) - 0.5).abs() * 2.0 };
            if k.effect % 2 == 0 { hsv32(base_h, base_s * (1.0 - f), v) } else { hsv32(base_h, base_s, v * (0.2 + 0.8 * f)) }
        }
        12 => hsv32(t * spd * 0.1, 1.0, v),
        13 | 15 | 27 => hsv32(x * 0.6 - t * spd * 0.1, 1.0, v),
        14 => hsv32(y * 0.6 - t * spd * 0.1, 1.0, v),
        16 | 17 | 20 | 21 | 22 => {
            let d = ((x - 0.5) * 2.0).hypot(y - 0.5);
            hsv32(d * 0.6 - t * spd * 0.1, 1.0, v)
        }
        18 | 19 => hsv32((y - 0.5).atan2(x - 0.5) / std::f32::consts::TAU + t * spd * 0.1, 1.0, v),
        25 => hsv32(base_h + 0.08 * (t * spd).sin(), base_s, v),
        26 => hsv32(base_h + 0.1 * (t * spd + x * 3.0).sin(), base_s, v),
        23 | 24 | 28 | 29 | 30 => {
            let phase = (t * spd * 0.7 + rnd(idx) * 10.0).rem_euclid(1.0);
            let hh = if k.effect == 23 { base_h + rnd(idx * 7) * 0.15 } else { rnd(idx * 3 + (t * spd * 0.7 + rnd(idx) * 10.0).floor() as usize) };
            hsv32(hh, if k.effect == 23 { base_s } else { 1.0 }, v * (0.15 + 0.85 * (1.0 - phase).powi(2)))
        }
        32 => {
            let col = (x * 15.0) as usize;
            let drop = (t * spd * 0.8 + rnd(col) * 5.0).rem_euclid(1.6);
            let b = (1.0 - ((y - drop + 0.2).abs() * 3.0)).max(0.05);
            Color32::from_rgb(0, (b * 255.0 * v) as u8, (b * 60.0 * v) as u8)
        }
        31 => hsv32(0.66 - rnd(idx) * 0.66 * (0.5 + 0.5 * (t * 0.7 + idx as f32).sin()), 1.0, v * 0.8),
        45 => if matches!(label, "W" | "A" | "S" | "D" | "↑" | "↓" | "←" | "→") { Color32::from_rgb(0, (220.0 * v) as u8, 0) } else { Color32::from_rgb(14, 15, 18) },
        _ => {
            // reactivos: base tenue con pulsos desde una tecla "presionada"
            let n = (t * spd * 0.8).floor() as usize;
            let (cx, cy) = (rnd(n), rnd(n + 99));
            let ph = (t * spd * 0.8).fract();
            let d = (x - cx).hypot((y - cy) * 0.35);
            let ring = (1.0 - ((d - ph * 0.6).abs() * 8.0)).max(0.0) * (1.0 - ph);
            let solid = matches!(k.effect, 43 | 44);
            let bg = if solid { 0.75 } else { 0.08 };
            let c = if solid { hsv32(base_h, base_s, v) } else { hsv32(base_h, base_s, v * (bg + ring * (1.0 - bg))) };
            if solid { lerp_col(c, Color32::from_rgb(14, 15, 18), ring) } else { c }
        }
    }
}

#[derive(Clone, Copy)]
struct KbLightRef(crate::via::KbLight);

fn draw_keyboard(p: &egui::Painter, r: Rect, light: crate::via::KbLight, t: f32, on: bool, live: &[((u8, u8), [u8; 3])]) {
    let u = r.width() / 16.0;
    let h = u.min(r.height() / 5.0);
    let top = r.center().y - h * 2.5;
    let case = Rect::from_min_max(pos2(r.left() - u * 0.35, top - u * 0.35), pos2(r.right() + u * 0.35, top + h * 5.0 + u * 0.35));
    // halo
    let glow = if on && !live.is_empty() {
        let n = live.len() as u32;
        let sum = live.iter().fold([0u32; 3], |a, (_, c)| [a[0] + c[0] as u32, a[1] + c[1] as u32, a[2] + c[2] as u32]);
        Color32::from_rgb((sum[0] / n) as u8, (sum[1] / n) as u8, (sum[2] / n) as u8)
    } else if on && light.effect != 0 {
        hsv32(light.hue as f32 / 255.0, light.sat as f32 / 255.0, 1.0)
    } else {
        Color32::BLACK
    };
    for k in 0..10 {
        let f = k as f32 / 10.0;
        p.rect_filled(case.expand(f * u * 1.4), Rounding::same(u * 0.5 + f * u), Color32::from_rgba_unmultiplied(glow.r(), glow.g(), glow.b(), ((1.0 - f) * 7.0) as u8));
    }
    p.rect_filled(case, Rounding::same(u * 0.45), Color32::from_rgb(22, 24, 29));
    p.rect_stroke(case, Rounding::same(u * 0.45), Stroke::new(1.0, Color32::from_rgb(56, 60, 70)));
    let font = FontId::proportional((u * 0.3).clamp(6.0, 12.0));
    let mut idx = 0;
    for (ri, row) in ROWS.iter().enumerate() {
        let mut x = r.left();
        for (w, label) in row.iter() {
            let kr = Rect::from_min_size(pos2(x, top + ri as f32 * h), vec2(w * u, h)).shrink(u * 0.06);
            let cx = (kr.center().x - r.left()) / r.width();
            let cy = ri as f32 / 4.0;
            let col = if !on {
                Color32::from_rgb(14, 15, 18)
            } else if !live.is_empty() {
                // color real enviado al LED más cercano a esta tecla
                let (kx, ky) = (cx * 224.0, cy * 64.0);
                let c = live
                    .iter()
                    .min_by(|a, b| {
                        let da = (a.0 .0 as f32 - kx).powi(2) + ((a.0 .1 as f32 - ky) * 2.0).powi(2);
                        let db = (b.0 .0 as f32 - kx).powi(2) + ((b.0 .1 as f32 - ky) * 2.0).powi(2);
                        da.total_cmp(&db)
                    })
                    .map(|l| l.1)
                    .unwrap_or([0; 3]);
                Color32::from_rgb(c[0], c[1], c[2])
            } else {
                key_color(KbLightRef(light), cx, cy, label, t, idx)
            };
            // luz bajo la tecla
            p.rect_filled(kr.expand(u * 0.05), Rounding::same(u * 0.16), Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 110));
            p.rect_filled(kr.shrink(u * 0.06), Rounding::same(u * 0.12), Color32::from_rgb(30, 32, 38));
            let cap = kr.shrink(u * 0.06);
            p.rect_filled(Rect::from_min_max(cap.min + vec2(u * 0.08, u * 0.06), cap.max - vec2(u * 0.08, u * 0.16)), Rounding::same(u * 0.1), Color32::from_rgb(38, 41, 48));
            if u > 22.0 && !label.is_empty() {
                let lc = lerp_col(Color32::from_rgb(120, 125, 136), col, 0.75);
                p.text(cap.center() - vec2(0.0, u * 0.05), Align2::CENTER_CENTER, *label, font.clone(), lc);
            }
            x += w * u;
            idx += 1;
        }
    }
}

impl LumenApp {
    fn kb_page(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let area = ui.available_rect_before_wrap();
        let (on, busy, lumen, streaming, live) = {
            let s = self.state.lock().unwrap();
            (s.kb_connected, s.busy, s.kb_lumen, s.kb_streaming, if s.kb_streaming { s.kb_live.clone() } else { Vec::new() })
        };
        let panel = Rect::from_min_size(area.min + vec2(14.0, 6.0), vec2(420.0, area.height() - 20.0));
        ui.painter().rect_filled(panel, Rounding::same(14.0), PANEL);
        let mut pui = ui.new_child(egui::UiBuilder::new().max_rect(panel.shrink(22.0)));
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut pui, |ui| {
            ui.label(egui::RichText::new("Iluminación").font(light(28.0)));
            let Some(mut k) = self.kb_edit else {
                ui.label(egui::RichText::new("Conecta el teclado con el cable USB para gestionarlo. En Bluetooth o 2.4 GHz el teclado no acepta cambios de luz.").color(MUTED));
                return;
            };
            let before = k;
            if lumen {
                let mut cfg = self.state.lock().unwrap().cfg.clone();
                let was = cfg.kb_sync;
                section(ui, "Sincronización");
                ui.horizontal(|ui| {
                    toggle(ui, &mut cfg.kb_sync);
                    ui.label(egui::RichText::new("Seguir la pantalla y el mouse").font(semi(14.0)));
                });
                ui.label(
                    egui::RichText::new("Cada tecla toma el color de su zona de la pantalla, con la misma intensidad y suavizado que el mouse. No escribe nada en la memoria del teclado.")
                        .color(MUTED)
                        .size(12.5),
                );
                if cfg.kb_sync != was {
                    self.state.lock().unwrap().cfg = cfg;
                    self.cfg_dirty_at = Some(Instant::now());
                }
            }
            section(ui, if lumen { "Efecto guardado" } else { "Efecto" });
            ui.horizontal_wrapped(|ui| {
                for (gi, (g, _)) in crate::via::GROUPS.iter().enumerate() {
                    if pill(ui, g, self.kb_group == gi).clicked() {
                        self.kb_group = gi;
                    }
                }
            });
            ui.add_space(4.0);
            egui::Frame::none().fill(PANEL2).rounding(Rounding::same(10.0)).inner_margin(egui::Margin::same(6.0)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                for &e in crate::via::GROUPS[self.kb_group].1 {
                    let sel = k.effect == e;
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
                    if sel || resp.hovered() {
                        ui.painter().rect_filled(r, Rounding::same(8.0), if sel { ACC } else { Color32::from_rgb(40, 45, 55) });
                    }
                    ui.painter().text(r.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, crate::via::effect_name(e, lumen), semi(13.5), TXT);
                    if resp.clicked() {
                        k.effect = e;
                    }
                }
            });
            if crate::via::uses_color(k.effect) {
                section(ui, "Color");
                ui.horizontal_wrapped(|ui| {
                    for (h, s) in [(0u8, 255u8), (21, 255), (43, 255), (85, 255), (128, 255), (155, 255), (170, 255), (200, 255), (230, 255), (0, 0)] {
                        let (r, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
                        ui.painter().circle_filled(r.center(), 12.0, hsv32(h as f32 / 255.0, s as f32 / 255.0, 1.0));
                        if k.hue == h && k.sat == s {
                            ui.painter().circle_stroke(r.center(), 15.0, Stroke::new(2.0, TXT));
                        }
                        if resp.clicked() {
                            k.hue = h;
                            k.sat = s;
                        }
                    }
                });
                ui.label(egui::RichText::new("Tono").color(MUTED).size(12.5));
                ui.add(egui::Slider::new(&mut k.hue, 0..=255).show_value(false));
                ui.label(egui::RichText::new("Saturación").color(MUTED).size(12.5));
                ui.add(egui::Slider::new(&mut k.sat, 0..=255).show_value(false));
            }
            if crate::via::uses_speed(k.effect) {
                section(ui, "Velocidad");
                ui.add(egui::Slider::new(&mut k.speed, 0..=255).show_value(false));
            }
            if k.effect != 0 {
                section(ui, "Brillo");
                ui.add(egui::Slider::new(&mut k.brightness, 0..=255).show_value(false));
            }
            ui.add_space(8.0);
            let note = if lumen {
                "El efecto guardado se usa cuando Lumen está cerrado, con la sincronización apagada o en Bluetooth/2.4 GHz. Se guarda en el teclado al soltar el control."
            } else {
                "Los cambios se guardan en el teclado al soltar el control. Con el firmware de fábrica el teclado no puede seguir la pantalla sin desgastar su memoria."
            };
            ui.label(egui::RichText::new(note).color(MUTED).size(12.5));
            if k != before {
                self.kb_edit = Some(k);
                self.kb_changed = Some(Instant::now());
            }
        });
        // vista previa
        let view = Rect::from_min_max(pos2(panel.right() + 30.0, area.top() + 40.0), area.max - vec2(30.0, 90.0));
        let w = view.width().min(view.height() * 3.0).min(780.0);
        let kr = Rect::from_center_size(view.center(), vec2(w, w / 16.0 * 5.0));
        let t = ctx.input(|i| i.time) as f32;
        draw_keyboard(ui.painter(), kr, self.kb_edit.unwrap_or_default(), t, on, &live);
        let status = if !on {
            "Desconectado"
        } else if busy || self.kb_changed.is_some() {
            "Aplicando…"
        } else if streaming {
            "En vivo · siguiendo la pantalla"
        } else {
            "Sincronizado con el teclado"
        };
        ui.painter().text(pos2(kr.center().x, kr.bottom() + 46.0), Align2::CENTER_CENTER, status, FontId::proportional(13.0), MUTED);
    }
}
