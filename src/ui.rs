//! Pantallas de la aplicación.
use crate::{graficas as g, mapa, motor::*, Aviso};
use base64::Engine as _;
use egui::{pos2, vec2, Align, Align2, Button, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Frame, Label, Layout, Margin, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextureHandle, UiBuilder, Vec2};
use egui_extras::{Column, TableBuilder};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::mpsc::{channel, Receiver, Sender},
    time::{Duration, Instant},
};
use winit::event_loop::EventLoopProxy;

// Colores de Fluent 2 (@fluentui/tokens, MIT).
#[derive(Clone, Copy)]
pub struct Color {
    pub dark: bool,
    pub bg: Color32,
    pub side: Color32,
    pub pan: Color32,
    pub line: Color32,
    pub edge: Color32,
    pub ink: Color32,
    pub dim: Color32,
    pub hov: Color32,
    pub brand: Color32,
    pub down: Color32,
    pub up: Color32,
    pub tele: Color32,
    pub cut: Color32,
    pub aviso: Color32,
    pub escala: Color32, // tono de los países con tráfico
}
const fn c(h: u32) -> Color32 {
    Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8)
}
const OSCURO: Color = Color { dark: true, bg: c(0x141414), side: c(0x0a0a0a), pan: c(0x292929), line: c(0x3d3d3d), edge: c(0x666666), ink: c(0xffffff), dim: c(0xadadad), hov: c(0x3d3d3d), brand: c(0x115ea3), down: c(0x479ef5), up: c(0x4cb4b7), tele: c(0xe9835e), cut: c(0xe37d80), aviso: c(0x4a1e04), escala: c(0x479ef5) };
const CLARO: Color = Color { dark: false, bg: c(0xf5f5f5), side: c(0xf0f0f0), pan: c(0xffffff), line: c(0xe0e0e0), edge: c(0xc7c7c7), ink: c(0x242424), dim: c(0x616161), hov: c(0xebebeb), brand: c(0x0f6cbd), down: c(0x0f6cbd), up: c(0x038387), tele: c(0xda3b01), cut: c(0xc4262e), aviso: c(0xfff4ce), escala: c(0x0f6cbd) };

pub fn bytes(n: u64) -> String {
    let u = ["B", "KB", "MB", "GB", "TB"];
    let (mut v, mut i) = (n as f64, 0);
    while v >= 999.5 && i < 4 {
        v /= 1000.0;
        i += 1;
    }
    let s = if v < 9.95 && i > 0 { format!("{v:.1}").replace('.', ",").trim_end_matches(",0").to_string() } else { format!("{v:.0}") };
    format!("{s} {}", u[i])
}
pub fn ps(n: u64) -> String {
    bytes(n) + "/s"
}
fn num(n: u64) -> String {
    let s = n.to_string();
    let mut o = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && s.len() > 4 && (s.len() - i) % 3 == 0 {
            o.push('.');
        }
        o.push(ch);
    }
    o
}
pub fn rastreador(c: &str) -> bool {
    matches!(c, "tele" | "ads" | "ana")
}
fn tipo(c: &str) -> &'static str {
    match c {
        "tele" => "Telemetría",
        "ads" => "Publicidad",
        "ana" => "Analítica",
        "lan" => "Red local",
        _ => "Normal",
    }
}
fn coincide(q: &str, v: &[&str]) -> bool {
    let q = q.trim().to_lowercase();
    q.is_empty() || v.iter().any(|x| x.to_lowercase().contains(&q))
}

#[derive(PartialEq, Clone, Copy)]
enum Vista {
    Panel,
    Conexiones,
    Dominios,
    Mapa,
    Consejos,
    Historial,
    Casa,
    Proteccion,
}

enum Fin {
    Nada(String),
    Exportado,
    Texto,
    Revertido,
    Casa,
    Lan,
    Recargar,
}

struct Pregunta {
    texto: String,
    boton: &'static str,
    acc: Acc,
}
#[derive(Clone)]
enum Acc {
    Pedir(&'static str, Value, String),
    Revertir,
    Salir,
}

pub struct Memoria {
    dark: bool,
    rango: f64,
}

struct Tabla {
    col: usize,
    desc: bool,
}

pub struct Ui {
    pub salir: bool,
    k: Color,
    ctx: egui::Context,
    proxy: EventLoopProxy<Aviso>,
    tx: Sender<(Fin, Result<Value, String>)>,
    rx: Receiver<(Fin, Result<Value, String>)>,
    s: Snap,
    hist: Vec<[f64; 4]>,
    sm: HashMap<String, [f64; 4]>, // bajada, subida, rastreo suavizados y rastreo actual
    spark: HashMap<String, Vec<[f64; 4]>>,
    iconos: HashMap<String, Option<TextureHandle>>,
    flujo: g::Flujo,
    semana: Week,
    histo: Hist,
    flows: Vec<Flow>,
    doms: Vec<Domain>,
    prot: Prot,
    casa: Home,
    casa_err: String,
    lan: Option<Vec<Lan>>,
    dev: String,
    form: [String; 3],
    vista: Vista,
    sel: Option<String>,
    q: [String; 3],
    nuevo: String,
    fc: usize,
    dc: usize,
    t: [Tabla; 3],
    rango: f64,
    dias: u32,
    n: u64,
    ocupado: u32,
    buscando: bool,
    aviso: Option<(String, Instant)>,
    preg: Option<Pregunta>,
    mapa: Option<mapa::Mapa>,
    zonas: Vec<Zona>,
    gdias: u32,
    gtrk: bool,
    consejos: Vec<Consejo>,
    mdl: bool,
}

const PAUSA: &str = "\u{E769}";
const SEGUIR: &str = "\u{E768}";
const CORTE: &str = "\u{E8CD}";
const TEMA: &str = "\u{E793}";
const APAGAR: &str = "\u{E7E8}";
const CERRAR: &str = "\u{E8BB}";
const BAJAR: &str = "\u{E896}";
const DESHACER: &str = "\u{E7A7}";

fn icono_f() -> FontFamily {
    FontFamily::Name("iconos".into())
}

/// Usa las fuentes del propio Windows: Segoe UI para el texto y Segoe Fluent Icons para los iconos.
fn fuentes(ctx: &egui::Context) -> bool {
    let dir = std::env::var("WINDIR").unwrap_or_default() + "\\Fonts\\";
    let mut f = egui::FontDefinitions::default();
    let mut pon = |arch: &[&str], nom: &str| -> bool {
        for a in arch {
            if let Ok(b) = std::fs::read(format!("{dir}{a}")) {
                f.font_data.insert(nom.into(), std::sync::Arc::new(egui::FontData::from_owned(b)));
                return true;
            }
        }
        false
    };
    let (n, b, i) = (pon(&["segoeui.ttf"], "ui"), pon(&["seguisb.ttf", "segoeuib.ttf"], "uib"), pon(&["SegoeIcons.ttf", "segmdl2.ttf"], "ico"));
    let base = f.families[&FontFamily::Proportional].clone();
    let con = |x: bool, nom: &str| -> Vec<String> { x.then(|| nom.to_string()).into_iter().chain(base.iter().cloned()).collect() };
    let (p, q, r) = (con(n, "ui"), con(b, "uib"), con(i, "ico"));
    f.families.insert(FontFamily::Proportional, p);
    f.families.insert(FontFamily::Name("negrita".into()), q);
    f.families.insert(icono_f(), r);
    ctx.set_fonts(f);
    i
}
fn neg(t: impl Into<String>, s: f32) -> RichText {
    RichText::new(t).font(FontId::new(s, FontFamily::Name("negrita".into())))
}

impl Ui {
    pub fn new(ctx: &egui::Context, proxy: EventLoopProxy<Aviso>, dark: bool, m: Option<Memoria>) -> Self {
        let (tx, rx) = channel();
        let mdl = fuentes(ctx);
        let m = m.unwrap_or(Memoria { dark, rango: 300.0 });
        let h: Vec<[u64; 4]> = leer("hist", Value::Null);
        let mut s = Self {
            salir: false,
            k: if m.dark { OSCURO } else { CLARO },
            ctx: ctx.clone(),
            proxy,
            tx,
            rx,
            s: Snap::default(),
            hist: h.iter().map(|p| [p[0] as f64 / 1000.0, p[1] as f64, p[2] as f64, p[3] as f64]).collect(),
            sm: HashMap::new(),
            spark: HashMap::new(),
            iconos: HashMap::new(),
            flujo: Default::default(),
            semana: Week::default(),
            histo: Hist::default(),
            flows: vec![],
            doms: vec![],
            prot: Prot::default(),
            casa: Home::default(),
            casa_err: String::new(),
            lan: None,
            dev: String::new(),
            form: Default::default(),
            vista: Vista::Panel,
            sel: None,
            q: Default::default(),
            nuevo: String::new(),
            fc: 0,
            dc: 0,
            t: [Tabla { col: 1, desc: true }, Tabla { col: 8, desc: true }, Tabla { col: 6, desc: true }],
            rango: m.rango,
            dias: 1,
            n: 0,
            ocupado: 0,
            buscando: false,
            aviso: None,
            preg: None,
            mapa: None,
            zonas: vec![],
            gdias: 7,
            gtrk: false,
            consejos: vec![],
            mdl,
        };
        s.estilo();
        s
    }
    pub fn memoria(&self) -> Memoria {
        Memoria { dark: self.k.dark, rango: self.rango }
    }
    pub fn segundo_plano(&self) -> bool {
        self.s.background
    }

    fn estilo(&mut self) {
        let k = self.k;
        self.ctx.set_theme(if k.dark { egui::Theme::Dark } else { egui::Theme::Light });
        let mut v = if k.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.override_text_color = Some(k.ink);
        v.panel_fill = k.bg;
        v.window_fill = k.pan;
        v.window_stroke = Stroke::new(1.0_f32, k.edge);
        v.window_corner_radius = CornerRadius::same(6);
        v.menu_corner_radius = CornerRadius::same(4);
        v.extreme_bg_color = k.pan;
        v.weak_text_color = Some(k.dim);
        v.selection.bg_fill = g::alfa(k.down, 0.35);
        v.selection.stroke = Stroke::new(1.0_f32, k.ink);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, k.line);
        for (w, f, e) in [(&mut v.widgets.inactive, k.pan, k.edge), (&mut v.widgets.hovered, k.hov, k.edge), (&mut v.widgets.active, k.hov, k.dim), (&mut v.widgets.open, k.hov, k.edge)] {
            w.bg_fill = f;
            w.weak_bg_fill = f;
            w.bg_stroke = Stroke::new(1.0_f32, e);
            w.fg_stroke = Stroke::new(1.0_f32, k.ink);
            w.corner_radius = CornerRadius::same(4);
            w.expansion = 0.0;
        }
        self.ctx.all_styles_mut(|s| {
            s.visuals = v.clone();
            s.animation_time = 0.0; // sin animaciones: menos repintados
            s.spacing.button_padding = vec2(12.0, 5.0);
            s.spacing.item_spacing = vec2(8.0, 6.0);
            s.spacing.interact_size.y = 28.0;
            s.interaction.selectable_labels = false;
            s.interaction.tooltip_delay = 0.0;
            use egui::TextStyle::*;
            s.text_styles = [(Small, 12.0), (Body, 13.5), (Button, 13.5), (Heading, 20.0), (Monospace, 13.0)].into_iter().map(|(t, z)| (t, FontId::proportional(z))).collect();
        });
    }

    // ---------- Datos ----------

    pub fn tick(&mut self, visible: bool) {
        self.n += 1;
        self.s = leer("snap", Value::Null);
        crate::bandeja::estado(self.s.paused, self.s.cut);
        let s = &self.s;
        let t = s.t as f64 / 1000.0;
        if !s.paused {
            self.hist.push([t, s.rd as f64, s.ru as f64, s.rt as f64]);
            if self.hist.len() > 3700 {
                self.hist.drain(..100);
            }
        }
        let mut tr: HashMap<&str, f64> = HashMap::new();
        for f in s.flows.iter().filter(|f| rastreador(&f.cat)) {
            *tr.entry(&f.app).or_default() += (f.rd + f.ru) as f64;
        }
        for a in &s.apps {
            let x = tr.get(a.id.as_str()).copied().unwrap_or(0.0);
            let o = self.sm.entry(a.id.clone()).or_default();
            for (i, v) in [a.rd as f64, a.ru as f64, x].into_iter().enumerate() {
                o[i] = o[i] * 0.75 + v * 0.25;
            }
            o[3] = x;
            let p = self.spark.entry(a.id.clone()).or_default();
            p.push([t, a.rd as f64, a.ru as f64, 0.0]);
            if p.len() > 140 {
                p.drain(..20);
            }
        }
        self.flujo.tick(&self.s);
        if visible {
            if self.n % 2 == 0 && matches!(self.vista, Vista::Conexiones | Vista::Dominios) || self.n % 5 == 0 && matches!(self.vista, Vista::Mapa | Vista::Consejos) || self.n % 30 == 1 {
                self.cargar();
            }
            if self.vista == Vista::Casa && self.casa.connected && self.n % 15 == 0 {
                self.pedir("home", Value::Null, Fin::Casa);
            }
        }
    }

    fn cargar(&mut self) {
        match self.vista {
            Vista::Panel => self.semana = leer("week", Value::Null),
            Vista::Conexiones => {
                self.flows = leer("flows", Value::Null);
                self.prot = leer("protect", Value::Null);
                self.doms = leer("domains", Value::Null);
            }
            Vista::Dominios => self.doms = leer("domains", Value::Null),
            Vista::Historial => self.histo = leer("history", json!({"Days": self.dias})),
            Vista::Proteccion => self.prot = leer("protect", Value::Null),
            Vista::Mapa => {
                self.zonas = leer("geo", json!({"Days": self.gdias}));
                self.zonas.sort_by_key(|z| std::cmp::Reverse((if self.gtrk { z.trk } else { z.down + z.up }, z.i)));
            }
            Vista::Consejos => {
                self.consejos = leer("advice", Value::Null);
                self.prot = leer("protect", Value::Null);
            }
            Vista::Casa => {}
        }
    }

    /// Al pulsar un aviso de Windows se abre donde se puede hacer algo.
    pub fn desde_aviso(&mut self) {
        self.s = leer("snap", Value::Null);
        self.ir(if self.s.drift.is_empty() { Vista::Panel } else { Vista::Proteccion });
    }

    fn ir(&mut self, v: Vista) {
        self.sel = None;
        if v != Vista::Mapa {
            self.mapa = None; // la imagen del mapa solo ocupa memoria mientras se ve
            self.zonas.clear();
        }
        self.vista = v;
        self.cargar();
        if v == Vista::Casa {
            self.pedir("home", Value::Null, Fin::Casa);
        }
    }

    fn avisar(&mut self, t: impl Into<String>) {
        let t = t.into();
        let d = if t.len() > 90 { 9 } else { 4 };
        self.aviso = Some((t, Instant::now() + Duration::from_secs(d)));
        self.ctx.request_repaint_after(Duration::from_secs(d));
    }

    /// Lanza una petición en otro hilo, para que la ventana no se congele.
    fn pedir(&mut self, n: &'static str, b: Value, f: Fin) {
        let (tx, p) = (self.tx.clone(), self.proxy.clone());
        self.ocupado += 1;
        std::thread::spawn(move || {
            let r = crate::motor::pedir(n, b);
            tx.send((f, r)).ok();
            p.send_event(Aviso::Resultado).ok();
        });
    }

    fn recibir(&mut self) {
        while let Ok((f, r)) = self.rx.try_recv() {
            self.ocupado -= 1;
            match (f, r) {
                (Fin::Casa, r) => {
                    self.casa_err.clear();
                    match r {
                        Ok(v) => self.casa = serde_json::from_value(v).unwrap_or_default(),
                        Err(e) => self.casa_err = e,
                    }
                }
                (Fin::Lan, r) => {
                    self.buscando = false;
                    match r {
                        Ok(v) => self.lan = serde_json::from_value(v).ok(),
                        Err(e) => self.avisar(e),
                    }
                }
                (_, Err(e)) => self.avisar(e),
                (Fin::Nada(t), _) => {
                    if !t.is_empty() {
                        self.avisar(t);
                    }
                }
                (Fin::Exportado, Ok(v)) => self.avisar(format!("Guardado en {}", v["path"].as_str().unwrap_or(""))),
                (Fin::Texto, Ok(v)) => self.avisar(v["text"].as_str().unwrap_or("").to_string()),
                (Fin::Revertido, Ok(v)) => match v["errors"].as_str().unwrap_or("") {
                    "" => self.avisar("Todo restaurado. Reinicia el PC para completarlo."),
                    e => self.avisar(format!("No se ha podido deshacer todo: {e}")),
                },
                (Fin::Recargar, _) => self.pedir("home", Value::Null, Fin::Casa),
            }
            self.s = leer("snap", Value::Null);
            self.cargar();
        }
    }

    fn hacer(&mut self, a: Acc) {
        match a {
            Acc::Pedir(n, b, t) => self.pedir(n, b, Fin::Nada(t)),
            Acc::Revertir => self.pedir("revert", Value::Null, Fin::Revertido),
            Acc::Salir => self.salir = true,
        }
    }

    fn bloquear(&mut self, kind: &str, v: &str, on: bool) {
        let a = Acc::Pedir("block", json!({"Kind": kind, "Value": v, "On": on}), if on { "Bloqueado" } else { "Permitido" }.into());
        if kind == "app" && on {
            if let Some(p) = self.s.apps.iter().find(|a| a.id == v).filter(|a| a.path.to_lowercase().contains("\\windows\\")) {
                self.preg = Some(Pregunta { texto: format!("{} forma parte de Windows. Si la bloqueas pueden dejar de funcionar las actualizaciones, el antivirus u otras funciones.\n\nPodrás permitirla de nuevo cuando quieras.", p.name), boton: "Bloquear de todas formas", acc: a });
                return;
            }
        }
        self.hacer(a);
    }

    // ---------- Piezas ----------

    fn icono_app(&mut self, ui: &mut egui::Ui, id: &str, nombre: &str) {
        if !self.iconos.contains_key(id) {
            let i: Rgba = leer("icon", json!({"ID": id}));
            let t = base64::engine::general_purpose::STANDARD.decode(&i.pix).ok().filter(|p| i.w > 0 && p.len() == i.w * i.h * 4).map(|p| self.ctx.load_texture(id, egui::ColorImage::from_rgba_unmultiplied([i.w, i.h], &p), egui::TextureOptions::LINEAR));
            self.iconos.insert(id.into(), t);
        }
        let (r, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
        match &self.iconos[id] {
            Some(t) => {
                ui.painter().image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            None => {
                ui.painter().rect(r, 3.0, self.k.side, Stroke::new(1.0_f32, self.k.edge), StrokeKind::Inside);
                let l = nombre.trim_start_matches("Servicio ").chars().next().unwrap_or('?').to_uppercase().to_string();
                ui.painter().text(r.center(), Align2::CENTER_CENTER, l, FontId::proportional(11.0), self.k.dim);
            }
        }
    }

    fn interruptor(&self, ui: &mut egui::Ui, on: bool, nombre: &str) -> bool {
        let (r, resp) = ui.allocate_exact_size(vec2(38.0, 19.0), Sense::click());
        let k = &self.k;
        let p = ui.painter();
        if on {
            p.rect_filled(r, 9.5, k.brand);
            p.circle_filled(pos2(r.right() - 9.5, r.center().y), 5.5, Color32::WHITE);
        } else {
            p.rect(r, 9.5, Color32::TRANSPARENT, Stroke::new(1.0_f32, k.dim), StrokeKind::Inside);
            p.circle_filled(pos2(r.left() + 9.5, r.center().y), 5.5, k.dim);
        }
        if resp.has_focus() {
            p.rect_stroke(r.expand(2.0), 11.0, Stroke::new(1.5_f32, k.ink), StrokeKind::Outside);
        }
        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, nombre));
        resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
    }

    fn segmento(&self, ui: &mut egui::Ui, ops: &[&str], act: usize) -> Option<usize> {
        let mut r = None;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.spacing_mut().button_padding = vec2(10.0, 4.0);
            for (i, o) in ops.iter().enumerate() {
                let on = i == act;
                let t = RichText::new(*o).size(13.0).color(if on { Color32::WHITE } else { self.k.ink });
                let f = if on { self.k.brand } else { self.k.pan };
                let (a, b) = ((i == 0) as u8 * 4, (i + 1 == ops.len()) as u8 * 4);
                if ui.add(Button::new(t).fill(f).corner_radius(CornerRadius { nw: a, sw: a, ne: b, se: b })).clicked() {
                    r = Some(i);
                }
            }
        });
        r
    }

    fn con_icono(&self, ico: &str, t: &str, col: Color32) -> egui::WidgetText {
        let mut j = egui::text::LayoutJob::default();
        let f = |c, fam, s| egui::TextFormat { font_id: FontId::new(s, fam), color: c, valign: Align::Center, ..Default::default() };
        if self.mdl {
            j.append(ico, 0.0, f(col, icono_f(), 13.0));
        }
        if !t.is_empty() {
            j.append(t, if self.mdl { 8.0 } else { 0.0 }, f(col, FontFamily::Proportional, 13.5));
        } else if !self.mdl {
            j.append(match ico { TEMA => "Tema", APAGAR => "Salir", _ => "X" }, 0.0, f(col, FontFamily::Proportional, 13.5));
        }
        j.into()
    }

    fn marco(&self) -> Frame {
        Frame::new().fill(self.k.pan).stroke(Stroke::new(1.0_f32, self.k.line)).corner_radius(4.0).inner_margin(Margin::symmetric(14, 10))
    }

    /// Panel con título en una zona fija.
    fn caja(&self, ui: &mut egui::Ui, r: Rect, m: Margin, f: impl FnOnce(&mut egui::Ui)) {
        ui.painter().rect(r, 4.0, self.k.pan, Stroke::new(1.0_f32, self.k.line), StrokeKind::Inside);
        let mut u = ui.new_child(UiBuilder::new().max_rect(r - m).id_salt((r.min.x as i32, r.min.y as i32)));
        u.set_clip_rect(r.intersect(ui.clip_rect()));
        f(&mut u);
    }

    fn titulo(&self, ui: &mut egui::Ui, t: &str, der: impl FnOnce(&mut egui::Ui)) {
        ui.horizontal(|ui| {
            ui.set_height(24.0);
            ui.label(neg(t, 14.0));
            ui.with_layout(Layout::right_to_left(Align::Center), der);
        });
        ui.add_space(2.0);
    }

    fn buscar(ui: &mut egui::Ui, q: &mut String, pista: &str, w: f32) {
        ui.add(egui::TextEdit::singleline(q).hint_text(pista).desired_width(w).margin(Margin::symmetric(9, 5)));
    }

    /// Tabla ordenable y virtualizada: solo se dibujan las filas visibles.
    fn tabla(&mut self, ui: &mut egui::Ui, cual: usize, cols: &[(&str, f32, bool)], n: usize, alto: f32, mut celda: impl FnMut(&mut Self, &mut egui::Ui, usize, usize)) -> Option<usize> {
        let k = self.k;
        let mut clic = None;
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        let total: f32 = cols.iter().map(|c| c.1).sum();
        let w = ui.available_width() - 2.0;
        let esc = |x: f32| (x * w / total).floor();
        let mut b = TableBuilder::new(ui).id_salt(cual).sense(Sense::click()).cell_layout(Layout::left_to_right(Align::Center)).auto_shrink([false, false]).min_scrolled_height(60.0);
        for c in cols {
            b = b.column(Column::exact(esc(c.1)).clip(true));
        }
        b.header(30.0, |mut h| {
            for (i, (t, _, der)) in cols.iter().enumerate() {
                h.col(|ui| {
                    let r = ui.max_rect();
                    ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0_f32, k.edge));
                    if t.is_empty() {
                        return;
                    }
                    let resp = ui.interact(r, ui.id().with(("cab", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                    let o = &self.t[cual];
                    let (act, desc) = (o.col == i, o.desc);
                    let (p, a) = if *der { (r.right_center() - vec2(12.0, 0.0), Align2::RIGHT_CENTER) } else { (r.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER) };
                    let p = if act && *der { p - vec2(13.0, 0.0) } else { p };
                    let q = ui.painter().text(p, a, *t, FontId::new(13.0, FontFamily::Name("negrita".into())), k.ink);
                    if act {
                        let (m, d) = (pos2(q.right() + 8.5, r.center().y), if desc { 2.5 } else { -2.5 });
                        ui.painter().add(egui::Shape::convex_polygon(vec![m + vec2(-4.0, -d), m + vec2(4.0, -d), m + vec2(0.0, d)], k.dim, Stroke::NONE));
                    }
                    if resp.clicked() {
                        let o = &mut self.t[cual];
                        o.desc = if o.col == i { !o.desc } else { *der };
                        o.col = i;
                    }
                });
            }
        })
        .body(|b| {
            b.rows(alto, n, |mut f| {
                let i = f.index();
                for (c, x) in cols.iter().enumerate() {
                    f.col(|ui| {
                        if x.2 {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.add_space(12.0);
                                celda(self, ui, i, c)
                            });
                        } else {
                            ui.add_space(12.0);
                            celda(self, ui, i, c);
                        }
                    });
                }
                if f.response().clicked() {
                    clic = Some(i);
                }
            })
        });
        clic
    }

    // ---------- Marco general ----------

    pub fn dibujar(&mut self, ui: &mut egui::Ui) {
        self.recibir();
        let k = self.k;
        egui::Panel::top("barra").frame(Frame::new().fill(k.side).inner_margin(Margin { left: 16, right: 12, top: 0, bottom: 0 })).show_inside(ui, |ui| self.barra(ui));
        egui::Panel::bottom("estado").frame(Frame::new().fill(k.side).inner_margin(Margin::symmetric(20, 5))).show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 26.0;
                ui.style_mut().visuals.override_text_color = Some(k.dim);
                let s = &self.s;
                ui.small(format!("{} aplicaciones con conexión", s.apps.iter().filter(|a| a.conns > 0).count()));
                ui.small(format!("{} conexiones", s.apps.iter().map(|a| a.conns).sum::<u32>()));
                ui.small(format!("Intentos bloqueados: {}", num(s.ncut)));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.small(if self.ocupado > 0 { "Aplicando…" } else if !s.err.is_empty() { "Captura con errores" } else if s.paused { "En pausa" } else { "Capturando" }));
            });
        });
        if let Some(a) = self.sel.clone().and_then(|i| self.s.apps.iter().find(|a| a.id == i).cloned()) {
            egui::Panel::right("detalle").exact_size(350.0).resizable(false).frame(Frame::new().fill(k.pan).stroke(Stroke::new(1.0_f32, k.line)).inner_margin(Margin::symmetric(18, 14))).show_inside(ui, |ui| self.detalle(ui, &a));
        }
        egui::CentralPanel::default().frame(Frame::new().fill(k.bg).inner_margin(Margin::same(10))).show_inside(ui, |ui| {
            let s = &self.s;
            let m = if s.cut {
                "Internet está cortado para todo el PC.".to_string()
            } else if !s.err.is_empty() {
                format!("No se están midiendo los bytes: {}. Mientras tanto se muestran las conexiones abiertas.", s.err)
            } else if s.paused {
                "La captura está en pausa.".into()
            } else if s.demo {
                "Datos de demostración: no es tu tráfico real y los botones no cambian nada en el PC.".into()
            } else {
                String::new()
            };
            if !m.is_empty() {
                let f = if s.demo && !s.cut && !s.paused { k.pan } else { k.aviso };
                Frame::new().fill(f).stroke(Stroke::new(1.0_f32, k.edge)).corner_radius(4.0).inner_margin(Margin::symmetric(12, 6)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(m);
                });
            }
            if !self.s.drift.is_empty() {
                Frame::new().fill(k.aviso).stroke(Stroke::new(1.0_f32, k.edge)).corner_radius(4.0).inner_margin(Margin::symmetric(12, 6)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.add_enabled(self.ocupado == 0, Button::new("Volver a aplicar")).clicked() {
                                self.hacer(Acc::Pedir("repair", Value::Null, "Aplicado de nuevo".into()));
                            }
                            if self.vista != Vista::Proteccion && ui.button("Ver detalle").clicked() {
                                self.ir(Vista::Proteccion);
                            }
                            let t: Vec<&str> = self.s.drift.iter().map(|d| d.title.as_str()).collect();
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(Label::new(format!("Algo ha revertido protecciones que tenías activadas: {}.", t.join(", "))).truncate()));
                        });
                    });
                });
            }
            match self.vista {
                Vista::Panel => self.panel(ui),
                Vista::Conexiones => self.conexiones(ui),
                Vista::Dominios => self.dominios(ui),
                Vista::Mapa => self.mundo(ui),
                Vista::Consejos => self.recomendaciones(ui),
                Vista::Historial => self.historial(ui),
                Vista::Casa => self.red_casa(ui),
                Vista::Proteccion => self.proteccion(ui),
            }
        });
        self.encima();
    }

    fn encima(&mut self) {
        let k = self.k;
        if let Some((t, h)) = &self.aviso {
            if Instant::now() < *h {
                egui::Area::new("aviso".into()).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -44.0)).order(egui::Order::Foreground).show(&self.ctx, |ui| {
                    Frame::new().fill(k.pan).stroke(Stroke::new(1.0_f32, k.edge)).corner_radius(4.0).inner_margin(Margin::symmetric(16, 10)).show(ui, |ui| {
                        ui.set_max_width(620.0);
                        ui.label(t);
                    });
                });
            } else {
                self.aviso = None;
            }
        }
        if let Some(p) = &self.preg {
            let mut r = None;
            let m = egui::Modal::new("pregunta".into()).frame(Frame::new().fill(k.pan).stroke(Stroke::new(1.0_f32, k.edge)).corner_radius(6.0).inner_margin(Margin::same(22))).show(&self.ctx, |ui| {
                ui.set_width(400.0);
                ui.label(&p.texto);
                ui.add_space(16.0);
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    if ui.button(RichText::new(p.boton).color(k.cut)).clicked() {
                        r = Some(true);
                    }
                    if ui.button("Cancelar").clicked() {
                        r = Some(false);
                    }
                });
            });
            if m.should_close() {
                r = Some(false);
            }
            if let Some(si) = r {
                let p = self.preg.take().unwrap();
                if si {
                    self.hacer(p.acc);
                }
                self.ctx.request_repaint();
            }
        } else if self.sel.is_some() && self.ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.sel = None;
            self.ctx.request_repaint();
        }
    }

    fn barra(&mut self, ui: &mut egui::Ui) {
        let k = self.k;
        let ancho = ui.available_width();
        ui.horizontal(|ui| {
            ui.set_height(44.0);
            ui.label(neg("AntiTelemetria", 14.5));
            ui.add_space(12.0);
            ui.spacing_mut().item_spacing.x = 0.0;
            for (v, t) in [(Vista::Panel, "Panel"), (Vista::Conexiones, "Conexiones"), (Vista::Dominios, "Dominios"), (Vista::Mapa, "Mapa"), (Vista::Consejos, "Recomendaciones"), (Vista::Historial, "Historial"), (Vista::Casa, "Red de casa"), (Vista::Proteccion, "Protección")] {
                let on = self.vista == v;
                let t = if v == Vista::Consejos && self.s.tips > 0 { format!("{t} ({})", self.s.tips) } else { t.to_string() };
                let gal = ui.painter().layout_no_wrap(t.clone(), FontId::new(13.5, if on { FontFamily::Name("negrita".into()) } else { FontFamily::Proportional }), k.ink);
                let (r, resp) = ui.allocate_exact_size(vec2(gal.size().x + if ancho < 1260.0 { 13.0 } else { 22.0 }, 44.0), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, on, &t));
                if resp.hovered() || resp.has_focus() {
                    ui.painter().rect_filled(r, 0.0, k.hov);
                }
                ui.painter().galley(r.center() - gal.size() / 2.0, gal, k.ink);
                if on {
                    ui.painter().rect_filled(Rect::from_min_max(pos2(r.left(), r.bottom() - 3.0), r.max), 0.0, k.down);
                }
                if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    self.ir(v);
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if ui.add(Button::new(self.con_icono(APAGAR, "", k.ink)).frame_when_inactive(false)).on_hover_text("Cerrar programa").clicked() {
                    self.preg = Some(Pregunta { texto: "Dejará de registrarse el tráfico. Los bloqueos que hayas puesto siguen activos.".into(), boton: "Cerrar programa", acc: Acc::Salir });
                }
                if ui.add(Button::new(self.con_icono(TEMA, "", k.ink)).frame_when_inactive(false)).on_hover_text("Cambiar tema").clicked() {
                    self.k = if k.dark { CLARO } else { OSCURO };
                    self.estilo();
                    ui.ctx().request_repaint();
                }
                let b = if self.s.cut { Button::new(self.con_icono(CORTE, if ancho < 1260.0 { "Restablecer" } else { "Restablecer internet" }, Color32::WHITE)).fill(c(0xb3262d)) } else { Button::new(self.con_icono(CORTE, "Cortar internet", k.cut)) };
                if ui.add(b).clicked() {
                    if self.s.cut {
                        self.hacer(Acc::Pedir("cut", json!({"On": false}), String::new()));
                    } else {
                        self.preg = Some(Pregunta { texto: "Todas las aplicaciones se quedarán sin conexión, también las llamadas y descargas en curso. Se restablece al pulsar otra vez o al cerrar el programa.".into(), boton: "Cortar internet", acc: Acc::Pedir("cut", json!({"On": true}), String::new()) });
                    }
                }
                let (i, t) = if self.s.paused { (SEGUIR, "Reanudar") } else { (PAUSA, "Pausar") };
                if ui.button(self.con_icono(i, t, k.ink)).clicked() {
                    self.hacer(Acc::Pedir("pause", json!({"On": !self.s.paused}), String::new()));
                }
                if self.vista == Vista::Panel && ui.available_width() > 230.0 {
                    ui.add_space(8.0);
                    let v = [60.0, 300.0, 900.0, 3600.0];
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add_space((ui.available_width() - 212.0).max(0.0));
                        if let Some(i) = self.segmento(ui, &["1 min", "5 min", "15 min", "1 h"], v.iter().position(|x| *x == self.rango).unwrap_or(1)) {
                            self.rango = v[i];
                        }
                    });
                }
            });
        });
    }

    // ---------- Panel ----------

    fn panel(&mut self, ui: &mut egui::Ui) {
        let alto = ui.available_height();
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let k = self.k;
            let w = ui.available_width();
            let estrecho = w < 960.0;
            let (h1, h3) = (118.0, 218.0);
            let h2 = if estrecho { 330.0 } else { (alto - h1 - h3 - 16.0).max(300.0) };
            let total = if estrecho { h1 + h2 * 2.0 + h3 * 3.0 + 40.0 } else { h1 + h2 + h3 + 16.0 };
            let (r, _) = ui.allocate_exact_size(vec2(w, total), Sense::hover());
            let zona = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(r.min + vec2(x, y), vec2(w, h));

            ui.painter().rect(zona(0.0, 0.0, w, h1), 4.0, k.pan, Stroke::new(1.0_f32, k.line), StrokeKind::Inside);
            for (i, (n, v, c)) in [("Bajada", self.s.rd, k.down), ("Subida", self.s.ru, k.up), ("Rastreadores", self.s.rt, k.tele)].into_iter().enumerate() {
                let q = zona(w / 3.0 * i as f32, 0.0, w / 3.0, h1);
                if i > 0 {
                    ui.painter().vline(q.left(), (q.top() + 1.0)..=(q.bottom() - 1.0), Stroke::new(1.0_f32, k.line));
                }
                let p = ui.painter();
                p.text(q.left_top() + vec2(16.0, 24.0), Align2::LEFT_CENTER, n, FontId::proportional(13.5), k.ink);
                p.text(q.right_top() + vec2(-16.0, 23.0), Align2::RIGHT_CENTER, ps(v), FontId::new(19.0, FontFamily::Name("negrita".into())), k.ink);
                let mut u = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(q.min + vec2(16.0, 40.0), q.max - vec2(16.0, 10.0))).id_salt(("mini", i)));
                g::linea(&mut u, n, n, &self.hist, i + 1, self.rango, c, &self.s, &k);
            }

            let y2 = h1 + 8.0;
            let wa = if estrecho { w } else { ((w - 8.0) * 0.575).floor() };
            let ra = zona(0.0, y2, wa, h2);
            let rf = if estrecho { zona(0.0, y2 + h2 + 8.0, w, h2) } else { zona(wa + 8.0, y2, w - wa - 8.0, h2) };
            ui.painter().rect(ra, 4.0, k.pan, Stroke::new(1.0_f32, k.line), StrokeKind::Inside);
            let mut u = ui.new_child(UiBuilder::new().max_rect(ra.shrink(1.0)).id_salt("apps"));
            self.aplicaciones(&mut u);

            ui.painter().rect(rf, 4.0, k.pan, Stroke::new(1.0_f32, k.line), StrokeKind::Inside);
            let mut u = ui.new_child(UiBuilder::new().max_rect(rf - Margin::symmetric(14, 10)).id_salt("flujo"));
            self.titulo(&mut u, "Quién habla con quién", |ui| {
                for (t, c) in [("Bloqueado", k.cut), ("Rastreador", k.tele), ("Normal", k.down)] {
                    ui.label(RichText::new(t).small().color(k.dim));
                    let (r, _) = ui.allocate_exact_size(vec2(10.0, 3.0), Sense::hover());
                    ui.painter().rect_filled(r, 0.0, c);
                    ui.add_space(4.0);
                }
            });
            match self.flujo.dibujar(&mut u, &k, if self.s.paused { "La captura está en pausa" } else { "Esperando tráfico…" }) {
                Some(g::Pulsado::App(a)) => self.sel = Some(a),
                Some(g::Pulsado::Destino('x', _)) => {
                    self.dc = 2;
                    self.q[2].clear();
                    self.ir(Vista::Dominios);
                }
                Some(g::Pulsado::Destino(c, q)) => {
                    self.fc = match c { 't' => 1, 'l' => 2, _ => 0 };
                    self.q[1] = q;
                    self.ir(Vista::Conexiones);
                }
                None => {}
            }

            let y3 = if estrecho { y2 + h2 * 2.0 + 16.0 } else { y2 + h2 + 8.0 };
            let wc = if estrecho { w } else { ((w - 16.0) * 0.365).floor() };
            let z = |i: usize| if estrecho { zona(0.0, y3 + (h3 + 8.0) * i as f32, w, h3) } else if i < 2 { zona((wc + 8.0) * i as f32, y3, wc, h3) } else { zona((wc + 8.0) * 2.0, y3, w - (wc + 8.0) * 2.0, h3) };
            let m = Margin::symmetric(14, 10);
            let siete = |ui: &mut egui::Ui| { ui.label(RichText::new("últimos 7 días").small().color(k.dim)); };
            self.caja(ui, z(0), m, |u| {
                self.titulo(u, "Cuándo te rastrean", siete);
                g::calor(u, &self.semana, &k);
            });
            let mut emp = None;
            self.caja(ui, z(1), m, |u| {
                self.titulo(u, "Empresas que más datos reciben", siete);
                emp = g::empresas(u, &self.semana, &k);
            });
            self.caja(ui, z(2), m, |u| {
                self.titulo(u, "Actividad", |_| {});
                if self.s.events.is_empty() {
                    u.colored_label(k.dim, "Aquí verás las aplicaciones que se conectan por primera vez y lo que bloquees.");
                }
                ScrollArea::vertical().auto_shrink([false, false]).show(u, |ui| {
                    for e in &self.s.events {
                        ui.horizontal(|ui| {
                            ui.colored_label(k.dim, &e.h);
                            ui.add(Label::new(&e.text).truncate());
                        });
                    }
                });
            });
            if let Some(e) = emp {
                self.q[2] = e;
                self.dc = 1;
                self.ir(Vista::Dominios);
            }
        });
    }

    fn aplicaciones(&mut self, ui: &mut egui::Ui) {
        let k = self.k;
        ui.add_space(7.0);
        ui.horizontal(|ui| {
            ui.set_height(28.0);
            ui.add_space(13.0);
            ui.label(neg("Aplicaciones", 14.0));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(12.0);
                Self::buscar(ui, &mut self.q[0], "Buscar aplicación", 170.0);
            });
        });
        let (col, desc) = (self.t[0].col, self.t[0].desc);
        let mut l: Vec<App> = self.s.apps.iter().filter(|a| (a.down + a.up > 0 || a.conns > 0 || a.blocked) && coincide(&self.q[0], &[&a.name, &a.path])).cloned().collect();
        let cero = [0.0; 4];
        let sm = |a: &App| *self.sm.get(&a.id).unwrap_or(&cero);
        l.sort_by(|a, b| {
            let o = match col {
                0 => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                c @ 1..=3 => sm(a)[c - 1].total_cmp(&sm(b)[c - 1]),
                4 => a.conns.cmp(&b.conns),
                5 => (a.down + a.up).cmp(&(b.down + b.up)),
                _ => b.blocked.cmp(&a.blocked),
            };
            (if desc { o.reverse() } else { o }).then_with(|| a.id.cmp(&b.id))
        });
        if l.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(60.0);
                ui.colored_label(k.dim, if self.q[0].is_empty() { "Esperando tráfico…" } else { "Ninguna aplicación coincide." });
            });
            return;
        }
        let cols = [("Nombre", 210.0, false), ("Bajada", 92.0, true), ("Subida", 92.0, true), ("Rastreadores", 112.0, true), ("Conexiones", 104.0, true), ("Total", 82.0, true), ("Internet", 82.0, false)];
        let mut cambio = None;
        let clic = self.tabla(ui, 0, &cols, l.len(), 31.0, |s, ui, i, c| {
            let a = &l[i];
            let r = ui.max_rect();
            match c {
                0 => {
                    s.icono_app(ui, &a.id, &a.name);
                    ui.add_space(9.0);
                    ui.add(Label::new(&a.name).truncate());
                }
                1..=3 => {
                    let (v, col, b) = match c { 1 => (a.rd as f64, k.down, 300.0), 2 => (a.ru as f64, k.down, 100.0), _ => (s.sm.get(&a.id).map_or(0.0, |x| x[3]), k.tele, 5.0) };
                    if v > 0.0 {
                        let t = ((v / b).ln_1p() / 20000f64.ln_1p()).min(1.0) as f32 * 0.46 + 0.04;
                        ui.painter().rect_filled(r, 0.0, g::alfa(col, t));
                    }
                    ui.label(ps(v as u64));
                }
                4 => {
                    ui.label(num(a.conns as u64));
                }
                5 => {
                    ui.label(bytes(a.down + a.up));
                }
                _ => {
                    if s.interruptor(ui, !a.blocked, &format!("Internet para {}", a.name)) {
                        cambio = Some((a.id.clone(), !a.blocked));
                    }
                }
            }
            if c < 6 {
                ui.painter().vline(r.right() - 0.5, r.y_range(), Stroke::new(1.0_f32, k.line));
            }
        });
        if let Some((id, on)) = cambio {
            self.bloquear("app", &id, on);
        } else if let Some(i) = clic {
            self.sel = Some(l[i].id.clone());
            self.flows = leer("flows", Value::Null);
        }
    }

    fn detalle(&mut self, ui: &mut egui::Ui, a: &App) {
        let k = self.k;
        ui.horizontal(|ui| {
            self.icono_app(ui, &a.id, &a.name);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(Button::new(self.con_icono(CERRAR, "", k.ink)).frame_when_inactive(false)).on_hover_text("Cerrar detalle").clicked() {
                    self.sel = None;
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(Label::new(neg(&a.name, 16.0)).truncate()));
            });
        });
        ui.add_space(4.0);
        if ui.button(if a.blocked { RichText::new("Permitir internet") } else { RichText::new("Bloquear internet").color(k.cut) }).clicked() {
            self.bloquear("app", &a.id, !a.blocked);
        }
        ui.add_space(8.0);
        ui.small("Bajada, últimos 2 minutos");
        let vacio = vec![];
        ui.allocate_ui(vec2(ui.available_width(), 84.0), |ui| g::linea(ui, "detalle_linea", "Bajada", self.spark.get(&a.id).unwrap_or(&vacio), 1, 120.0, k.down, &self.s, &k));
        ui.add_space(8.0);
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let t = (a.first / 1000 + self.s.tz).max(0);
            let hoy = (self.s.t / 1000 + self.s.tz) / 86400;
            let dia = match hoy - t / 86400 { 0 => "hoy".to_string(), 1 => "ayer".into(), n => format!("hace {n} días") };
            egui::Grid::new("datos").num_columns(2).spacing(vec2(14.0, 7.0)).show(ui, |ui| {
                for (n, v) in [
                    ("Bajada", format!("{}, {} en total", ps(a.rd), bytes(a.down))),
                    ("Subida", format!("{}, {} en total", ps(a.ru), bytes(a.up))),
                    ("A rastreadores", bytes(a.trk)),
                    ("Vista desde", format!("{dia}, {:02}:{:02}", t / 3600 % 24, t / 60 % 60)),
                    ("Archivo", a.path.clone()),
                ] {
                    ui.vertical(|ui| {
                        ui.set_min_width(92.0);
                        ui.add(Label::new(RichText::new(n).color(k.dim)).extend())
                    });
                    ui.vertical(|ui| ui.add(Label::new(v).wrap()));
                    ui.end_row();
                }
            });
            ui.add_space(12.0);
            ui.label(neg("Con quién se comunica", 14.0));
            let mut m: HashMap<&str, (u64, &str)> = HashMap::new();
            for f in self.flows.iter().filter(|f| f.app == a.id) {
                let e = m.entry(if f.dom.is_empty() { &f.ip } else { &f.dom }).or_insert((0, &f.cat));
                e.0 += f.down + f.up;
            }
            let mut v: Vec<_> = m.into_iter().collect();
            v.sort_by(|a, b| rastreador(b.1 .1).cmp(&rastreador(a.1 .1)).then(b.1 .0.cmp(&a.1 .0)));
            if v.is_empty() {
                ui.colored_label(k.dim, "Sin conexiones recientes.");
            }
            for (d, (b, cat)) in v.into_iter().take(40) {
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.small(RichText::new(bytes(b)).color(k.dim));
                        if rastreador(cat) {
                            ui.colored_label(k.tele, tipo(cat));
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(Label::new(d).truncate()));
                    });
                });
                ui.separator();
            }
        });
    }

    // ---------- Conexiones y dominios ----------

    fn hace(&self, t: i64) -> String {
        let s = (self.s.t - t).max(0) / 1000;
        if s < 5 {
            "ahora".into()
        } else if s < 60 {
            format!("hace {s} s")
        } else if s < 3600 {
            format!("hace {} min", s / 60)
        } else {
            let h = (t / 1000 + self.s.tz).rem_euclid(86400);
            format!("{:02}:{:02}", h / 3600, h / 60 % 60)
        }
    }

    fn en_tabla(&mut self, ui: &mut egui::Ui, f: impl FnOnce(&mut Self, &mut egui::Ui)) {
        let r = ui.available_rect_before_wrap();
        ui.painter().rect(r, 4.0, self.k.pan, Stroke::new(1.0_f32, self.k.line), StrokeKind::Inside);
        let mut u = ui.new_child(UiBuilder::new().max_rect(r.shrink(1.0)).id_salt("tabla"));
        f(self, &mut u);
    }

    fn conexiones(&mut self, ui: &mut egui::Ui) {
        let k = self.k;
        ui.horizontal(|ui| {
            ui.label(neg("Conexiones", 19.0));
            Self::buscar(ui, &mut self.q[1], "Aplicación, dominio, IP o puerto", 240.0);
            if let Some(i) = self.segmento(ui, &["Todas", "Rastreadores", "Red local", "Abiertas"], self.fc) {
                self.fc = i;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(self.con_icono(BAJAR, "Exportar CSV", k.ink)).clicked() {
                    self.pedir("export", Value::Null, Fin::Exportado);
                }
            });
        });
        let nom: HashMap<String, String> = self.s.apps.iter().map(|a| (a.id.clone(), a.name.clone())).collect();
        let n = |f: &Flow| nom.get(&f.app).cloned().unwrap_or_else(|| f.app.clone());
        let (col, desc, fc) = (self.t[1].col, self.t[1].desc, self.fc);
        let mut l: Vec<(String, Flow)> = self
            .flows
            .iter()
            .filter(|f| match fc { 1 => rastreador(&f.cat), 2 => f.cat == "lan", 3 => f.open, _ => true })
            .map(|f| (n(f), f.clone()))
            .filter(|(n, f)| coincide(&self.q[1], &[n, &f.dom, &f.ip, &f.port.to_string(), &f.owner, mapa::nombre(f.geo)]))
            .collect();
        l.sort_by(|(na, a), (nb, b)| {
            let o = match col {
                0 => na.to_lowercase().cmp(&nb.to_lowercase()),
                1 => a.dom.cmp(&b.dom),
                2 => mapa::nombre(a.geo).cmp(mapa::nombre(b.geo)),
                3 => a.cat.cmp(&b.cat),
                4 => a.port.cmp(&b.port),
                5 => (a.rd + a.ru).cmp(&(b.rd + b.ru)),
                6 => a.down.cmp(&b.down),
                7 => a.up.cmp(&b.up),
                _ => a.last.cmp(&b.last),
            };
            if desc { o.reverse() } else { o }
        });
        let bl: std::collections::HashSet<String> = self.doms.iter().filter(|d| d.blocked).map(|d| d.dom.clone()).chain(self.prot.ips.iter().cloned()).collect();
        let cols = [("Aplicación", 190.0, false), ("Destino", 300.0, false), ("País", 104.0, false), ("Tipo", 90.0, false), ("Puerto", 92.0, false), ("Ahora", 92.0, true), ("Bajada", 88.0, true), ("Subida", 88.0, true), ("Última vez", 104.0, true), ("", 100.0, false)];
        self.en_tabla(ui, |s, ui| {
            if l.is_empty() {
                ui.centered_and_justified(|ui| ui.colored_label(k.dim, "Ninguna conexión coincide con el filtro."));
                return;
            }
            let mut acc = None;
            let clic = s.tabla(ui, 1, &cols, l.len(), 33.0, |s, ui, i, c| {
                let (n, f) = &l[i];
                match c {
                    0 => {
                        s.icono_app(ui, &f.app, n);
                        ui.add_space(9.0);
                        ui.add(Label::new(n).truncate());
                    }
                    1 => {
                        let t = if f.dom.is_empty() { f.ip.clone() } else { format!("{}   {}", f.dom, f.ip) };
                        ui.add(Label::new(t).truncate());
                    }
                    2 => {
                        if f.geo > 0 {
                            ui.add(Label::new(mapa::nombre(f.geo)).truncate());
                        }
                    }
                    3 => {
                        ui.colored_label(if rastreador(&f.cat) { k.tele } else { k.dim }, tipo(&f.cat));
                    }
                    4 => {
                        ui.label(format!("{} {}", f.port, f.proto));
                    }
                    5 => {
                        if f.rd + f.ru > 0 { ui.label(ps(f.rd + f.ru)) } else { ui.colored_label(k.dim, "0 B/s") };
                    }
                    6 => {
                        ui.label(bytes(f.down));
                    }
                    7 => {
                        ui.label(bytes(f.up));
                    }
                    8 => {
                        ui.label(s.hace(f.last));
                    }
                    _ => {
                        let (kd, v) = if !f.dom.is_empty() && !f.ptr && f.cat != "lan" { ("domain", &f.dom) } else { ("ip", &f.ip) };
                        let b = bl.contains(v);
                        if s.boton_bloqueo(ui, b) {
                            acc = Some((kd, v.clone(), !b));
                        }
                    }
                }
                s.raya(ui);
            });
            if let Some((a, b, c)) = acc {
                s.bloquear(a, &b, c);
            } else if let Some(i) = clic {
                s.sel = Some(l[i].1.app.clone());
            }
        });
    }

    fn raya(&self, ui: &egui::Ui) {
        let r = ui.max_rect();
        ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0_f32, self.k.line));
    }
    fn boton_bloqueo(&self, ui: &mut egui::Ui, bloqueado: bool) -> bool {
        ui.scope(|ui| {
            ui.spacing_mut().button_padding = vec2(10.0, 2.0);
            ui.spacing_mut().interact_size.y = 23.0;
            ui.button(RichText::new(if bloqueado { "Permitir" } else { "Bloquear" }).size(12.5)).clicked()
        })
        .inner
    }

    fn dominios(&mut self, ui: &mut egui::Ui) {
        let k = self.k;
        ui.horizontal(|ui| {
            ui.label(neg("Dominios", 19.0));
            Self::buscar(ui, &mut self.q[2], "Buscar dominio o empresa", 210.0);
            if let Some(i) = self.segmento(ui, &["Todos", "Rastreadores", "Bloqueados"], self.dc) {
                self.dc = i;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let b = ui.button("Bloquear dominio").clicked();
                let r = ui.add(egui::TextEdit::singleline(&mut self.nuevo).hint_text("ejemplo.com").desired_width(170.0).margin(Margin::symmetric(9, 5)));
                if (b || r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) && !self.nuevo.trim().is_empty() {
                    let d = std::mem::take(&mut self.nuevo);
                    self.bloquear("domain", &d, true);
                }
            });
        });
        let (col, desc, dc) = (self.t[2].col, self.t[2].desc, self.dc);
        let mut ds = std::mem::take(&mut self.doms);
        ds.sort_by(|a, b| {
            let o = match col {
                0 => a.dom.cmp(&b.dom),
                1 => a.cat.cmp(&b.cat),
                2 => a.owner.cmp(&b.owner),
                3 => a.apps.cmp(&b.apps),
                4 => a.n.cmp(&b.n),
                5 => a.cut.cmp(&b.cut),
                _ => a.last.cmp(&b.last),
            };
            if desc { o.reverse() } else { o }
        });
        let cols = [("Dominio", 330.0, false), ("Tipo", 96.0, false), ("Empresa", 120.0, false), ("Lo consulta", 230.0, false), ("Consultas", 96.0, true), ("Bloqueadas", 104.0, true), ("Última vez", 104.0, true), ("", 100.0, false)];
        self.en_tabla(ui, |s, ui| {
            let l: Vec<&Domain> = ds.iter().filter(|d| match dc { 1 => rastreador(&d.cat), 2 => d.blocked || d.cut > 0, _ => true } && coincide(&s.q[2], &[&d.dom, &d.owner])).collect();
            if l.is_empty() {
                ui.centered_and_justified(|ui| ui.colored_label(k.dim, if dc == 2 { "Todavía no se ha bloqueado ninguna consulta." } else { "Ningún dominio todavía. Si solo faltan los del navegador, activa «Que los navegadores usen el DNS de Windows» en Protección." }));
                return;
            }
            let mut acc = None;
            s.tabla(ui, 2, &cols, l.len(), 33.0, |s, ui, i, c| {
                let d = l[i];
                match c {
                    0 => {
                        ui.add(Label::new(&d.dom).truncate());
                    }
                    1 => {
                        ui.colored_label(if rastreador(&d.cat) { k.tele } else { k.dim }, tipo(&d.cat));
                    }
                    2 => {
                        ui.add(Label::new(&d.owner).truncate());
                    }
                    3 => {
                        ui.add(Label::new(d.apps.join(", ")).truncate());
                    }
                    4 => {
                        ui.label(num(d.n as u64));
                    }
                    5 => {
                        ui.colored_label(if d.cut > 0 { k.cut } else { k.dim }, num(d.cut as u64));
                    }
                    6 => {
                        ui.label(s.hace(d.last));
                    }
                    _ => {
                        if s.boton_bloqueo(ui, d.blocked) {
                            acc = Some((d.dom.clone(), !d.blocked));
                        }
                    }
                }
                s.raya(ui);
            });
            if let Some((d, on)) = acc {
                s.bloquear("domain", &d, on);
            }
        });
        if self.doms.is_empty() {
            self.doms = ds;
        }
    }

    // ---------- Historial ----------

    fn historial(&mut self, ui: &mut egui::Ui) {
        let k = self.k;
        ui.horizontal(|ui| {
            ui.label(neg("Historial", 19.0));
            let v = [1, 7, 30];
            if let Some(i) = self.segmento(ui, &["24 horas", "7 días", "30 días"], v.iter().position(|x| *x == self.dias).unwrap_or(0)) {
                self.dias = v[i];
                self.cargar();
            }
        });
        let h = &self.histo;
        let t = |f: fn(&Bar) -> u64| h.bars.iter().map(f).sum::<u64>();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 36.0;
            for (n, v) in [("Bajada", bytes(t(|b| b.down))), ("Subida", bytes(t(|b| b.up))), ("Tráfico con rastreadores", bytes(t(|b| b.trk))), ("Intentos bloqueados", num(t(|b| b.cut)))] {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.small(RichText::new(n).color(k.dim));
                    ui.label(neg(v, 18.0));
                });
            }
        });
        let r = ui.available_rect_before_wrap();
        let h1 = (r.height() - 300.0).max(180.0);
        let w = (r.width() - 8.0) / 2.0;
        let m = Margin::symmetric(14, 10);
        self.caja(ui, Rect::from_min_size(r.min, vec2(r.width(), h1)), m, |u| {
            self.titulo(u, "Tráfico", |_| {});
            g::barras(u, h, &k);
        });
        self.caja(ui, Rect::from_min_size(r.min + vec2(0.0, h1 + 8.0), vec2(w, r.height() - h1 - 8.0)), m, |u| {
            self.titulo(u, "Aplicaciones que más usan la red", |_| {});
            u.spacing_mut().item_spacing.y = 2.0;
            g::lista(u, &h.apps, k.down, "Todavía no hay datos de este periodo.", &k);
        });
        self.caja(ui, Rect::from_min_size(r.min + vec2(w + 8.0, h1 + 8.0), vec2(w, r.height() - h1 - 8.0)), m, |u| {
            self.titulo(u, "Rastreadores que más reciben", |_| {});
            u.spacing_mut().item_spacing.y = 2.0;
            g::lista(u, &h.trk, k.tele, "Ningún rastreador detectado en este periodo.", &k);
        });
    }

    // ---------- Red de casa ----------

    fn red_casa(&mut self, ui: &mut egui::Ui) {
        let k = self.k;
        ui.horizontal(|ui| {
            ui.label(neg("Red de casa", 19.0));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add_enabled(!self.buscando, Button::new(if self.buscando { "Buscando…" } else { "Buscar aparatos" })).clicked() {
                    self.buscando = true;
                    self.pedir("lan", Value::Null, Fin::Lan);
                }
                if (self.casa.connected || !self.casa_err.is_empty()) && ui.button("Desconectar").clicked() {
                    self.casa = Home::default();
                    self.casa_err.clear();
                    self.pedir("homeforget", Value::Null, Fin::Nada("Desconectado".into()));
                }
            });
        });
        if let Some(l) = &self.lan {
            self.marco().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(neg("Aparatos conectados ahora", 14.0));
                if l.is_empty() {
                    ui.colored_label(k.dim, "No ha respondido ningún aparato.");
                }
                ScrollArea::vertical().id_salt("lan").max_height(170.0).show(ui, |ui| {
                    egui::Grid::new("lan").num_columns(3).spacing(vec2(40.0, 7.0)).show(ui, |ui| {
                        for d in l {
                            ui.label(if d.name.is_empty() { "Sin nombre" } else { &d.name });
                            ui.colored_label(k.dim, &d.ip);
                            ui.colored_label(k.dim, &d.mac);
                            ui.end_row();
                        }
                    });
                });
            });
        }
        if self.casa.connected && self.casa_err.is_empty() {
            if self.casa.devices.is_empty() {
                ui.colored_label(k.dim, "AdGuard Home todavía no ha recibido consultas. Comprueba que el router lo reparte como DNS.");
                return;
            }
            if !self.casa.devices.iter().any(|d| d.ip == self.dev) {
                self.dev = self.casa.devices[0].ip.clone();
            }
            let mut acc = None;
            ui.horizontal_top(|ui| {
                let h = ui.available_height();
                ui.allocate_ui(vec2(270.0, h), |ui| {
                    ScrollArea::vertical().id_salt("devs").show(ui, |ui| {
                        for d in &self.casa.devices {
                            let n = if !d.name.is_empty() { &d.name } else { self.lan.iter().flatten().find(|l| l.ip == d.ip && !l.name.is_empty()).map_or(&d.ip, |l| &l.name) };
                            let on = d.ip == self.dev;
                            let r = Frame::new().fill(if on { k.pan } else { Color32::TRANSPARENT }).stroke(Stroke::new(1.0_f32, if on { k.edge } else { Color32::TRANSPARENT })).corner_radius(4.0).inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| {
                                ui.set_width(236.0);
                                ui.label(neg(n, 13.5));
                                ui.small(RichText::new(format!("{} consultas, {} a rastreadores, {} bloqueadas", d.n, d.trk, d.cut)).color(k.dim));
                            });
                            if r.response.interact(Sense::click()).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                self.dev = d.ip.clone();
                            }
                        }
                    });
                });
                let Some(d) = self.casa.devices.iter().find(|d| d.ip == self.dev) else { return };
                let mut o: Vec<&HomeDom> = d.doms.iter().collect();
                o.sort_by_key(|x| (!rastreador(&x.cat), std::cmp::Reverse(x.n)));
                self.marco().show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    ScrollArea::vertical().id_salt("hd").auto_shrink([false, false]).show_rows(ui, 27.0, o.len(), |ui, ran| {
                        for x in &o[ran] {
                            ui.horizontal(|ui| {
                                ui.set_height(27.0);
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if self.boton_bloqueo(ui, x.blocked) {
                                        acc = Some((x.dom.clone(), !x.blocked));
                                    }
                                    ui.colored_label(k.dim, format!("{} consultas, {} bloqueadas", x.n, x.cut));
                                    if rastreador(&x.cat) {
                                        ui.colored_label(k.tele, format!("{} de {}", tipo(&x.cat), x.owner));
                                    }
                                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(Label::new(&x.dom).truncate()));
                                });
                            });
                        }
                    });
                });
            });
            if let Some((d, on)) = acc {
                let c = self.dev.clone();
                self.pedir("homeblock", json!({"Client": c, "Value": d, "On": on}), Fin::Recargar);
            }
            return;
        }
        self.marco().show(ui, |ui| {
            ui.set_width(ui.available_width());
            if self.casa_err.is_empty() {
                ui.scope(|ui| {
                    ui.set_max_width(760.0);
                    ui.label("Tu PC no recibe el tráfico de los demás aparatos, así que para verlo hace falta algo siempre encendido que haga de DNS de la casa, como una Raspberry Pi con AdGuard Home. Cuando lo tengas, conéctalo aquí: verás qué consulta cada aparato y podrás bloquearlo.");
                });
            } else {
                ui.label(neg(format!("{}.", self.casa_err), 13.5));
            }
            ui.add_space(6.0);
            for (i, (n, p)) in [("Dirección de AdGuard Home", "192.168.1.5:3000"), ("Usuario", ""), ("Contraseña", "")].iter().enumerate() {
                let l = ui.label(*n);
                ui.add(egui::TextEdit::singleline(&mut self.form[i]).hint_text(*p).password(i == 2).desired_width(380.0).margin(Margin::symmetric(9, 6))).labelled_by(l.id);
            }
            ui.add_space(4.0);
            if ui.add(Button::new(RichText::new("Conectar").color(Color32::WHITE)).fill(k.brand)).clicked() && !self.form[0].trim().is_empty() {
                let b = json!({"URL": self.form[0], "User": self.form[1], "Pass": std::mem::take(&mut self.form[2])});
                self.pedir("homeconnect", b, Fin::Recargar);
            }
        });
    }

    // ---------- Protección ----------

    fn proteccion(&mut self, ui: &mut egui::Ui) {
        let k = self.k;
        ui.horizontal(|ui| {
            ui.label(neg("Protección", 19.0));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(self.con_icono(DESHACER, "Deshacer todos los cambios", k.ink)).clicked() {
                    self.preg = Some(Pregunta { texto: "Se quitarán todos los bloqueos y Windows volverá a los valores que tenía antes de usar el programa. El historial se conserva.".into(), boton: "Deshacer todo", acc: Acc::Revertir });
                }
            });
        });
        let p = std::mem::take(&mut self.prot);
        let mut acc: Vec<Acc> = vec![];
        let mut blq = None;
        let mut compr = false;
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let w = ui.available_width() - 12.0; // sitio para la barra de desplazamiento
            ui.set_max_width(w);
            let izq = if w < 820.0 { w } else { (w * 0.62).floor() };
            let fila = |ui: &mut egui::Ui, t: &str, d: &str, n: &str, on: bool| -> bool {
                let mut r = false;
                ui.horizontal_top(|ui| {
                    let a = ui.available_width() - 56.0;
                    ui.vertical(|ui| {
                        ui.set_width(a);
                        ui.spacing_mut().item_spacing.y = 3.0;
                        ui.label(neg(t, 14.0));
                        if !d.is_empty() {
                            ui.label(d);
                        }
                        if !n.is_empty() {
                            ui.small(RichText::new(n).color(k.dim));
                        }
                    });
                    ui.with_layout(Layout::right_to_left(Align::Min), |ui| r = self.interruptor(ui, on, t));
                });
                r
            };
            let hecho = |on: bool| if on { "Desactivado y restaurado" } else { "Activado" }.to_string();
            let a = |ui: &mut egui::Ui, acc: &mut Vec<Acc>| {
                if p.old {
                    ui.label("Se han detectado cambios hechos con el script anterior. Ábrelo y elige «Revertir todo» antes de activar nada aquí, para que las copias de seguridad guarden los valores originales.");
                    ui.separator();
                }
                for (i, x) in p.items.iter().enumerate() {
                    if i > 0 {
                        ui.separator();
                    }
                    if fila(ui, &x.title, &x.desc, &x.note, x.on) {
                        acc.push(Acc::Pedir("setprotect", json!({"ID": x.id, "On": !x.on}), hecho(x.on)));
                    }
                    egui::CollapsingHeader::new(RichText::new("Qué cambia exactamente").small().color(k.dim)).id_salt(&x.id).show(ui, |ui| {
                        for d in &x.details {
                            ui.small(RichText::new(d).color(k.dim));
                        }
                    });
                }
            };
            let mut b = |ui: &mut egui::Ui, acc: &mut Vec<Acc>| {
                ui.label(neg("Bloqueos activos", 14.0));
                self.marco().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let l: Vec<(&str, &String, &String)> = p.apps.iter().map(|(a, n)| ("app", a, n)).chain(p.doms.iter().map(|d| ("domain", d, d))).chain(p.ips.iter().map(|d| ("ip", d, d))).collect();
                    if l.is_empty() {
                        ui.colored_label(k.dim, "No has bloqueado nada a mano. Puedes hacerlo desde el Panel, Conexiones o Dominios.");
                    }
                    let mut f = |ui: &mut egui::Ui, kd: &'static str, v: &str, n: &str, bl: bool| {
                        ui.horizontal(|ui| {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if self.boton_bloqueo(ui, bl) {
                                    blq = Some((kd, v.to_string(), !bl));
                                }
                                ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(Label::new(n).truncate()));
                            });
                        });
                    };
                    for (kd, v, n) in l {
                        f(ui, match kd { "app" => "app", "ip" => "ip", _ => "domain" }, v, n, true);
                    }
                    if !p.allow.is_empty() {
                        ui.colored_label(k.dim, "Rastreadores que permites:");
                        for d in &p.allow {
                            f(ui, "domain", d, d, false);
                        }
                    }
                });
                ui.add_space(12.0);
                ui.label(neg("Vigilancia", 14.0));
                self.marco().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    for d in &self.s.drift {
                        ui.colored_label(k.tele, format!("Revertido: {}", d.title));
                        for i in &d.items {
                            ui.small(RichText::new(i).color(k.dim));
                        }
                    }
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            compr = ui.add_enabled(self.ocupado == 0, Button::new("Comprobar ahora")).clicked();
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                ui.add(Label::new(RichText::new(if p.checked > 0 { format!("Última comprobación: {}", self.hace(p.checked)) } else { "Se comprueba al arrancar y cada 6 horas".into() }).color(k.dim)).truncate())
                            });
                        });
                    });
                    ui.separator();
                    if fila(ui, "Volver a aplicar automáticamente", "", "Si una actualización de Windows deshace una protección, se activa de nuevo sola.", p.autofix) {
                        acc.push(Acc::Pedir("setting", json!({"ID": "autofix", "On": !p.autofix}), if p.autofix { "Desactivado" } else { "Activado" }.into()));
                    }
                });
                ui.add_space(12.0);
                ui.label(neg("Programa", 14.0));
                self.marco().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    for (i, t, d, on) in [
                        ("notify", "Avisos de Windows", "Cuando una aplicación se conecta por primera vez o algo revierte tus protecciones.", p.notify),
                        ("background", "Seguir vigilando al cerrar la ventana", "La ventana libera su memoria y solo queda la captura. Para volver a verla, pulsa el icono junto al reloj.", p.background),
                        ("autostart", "Arrancar con Windows", "Copia el programa a Archivos de programa y lo inicia sin ventana.", p.autostart),
                    ] {
                        if fila(ui, t, "", d, on) {
                            acc.push(Acc::Pedir("setting", json!({"ID": i, "On": !on}), if on { "Desactivado" } else { "Activado" }.into()));
                        }
                    }
                });
            };
            if izq < w {
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(vec2(izq, 0.0), Layout::top_down(Align::Min), |ui| {
                        self.marco().show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            a(ui, &mut acc)
                        });
                    });
                    ui.add_space(8.0);
                    ui.vertical(|ui| b(ui, &mut acc));
                });
            } else {
                self.marco().show(ui, |ui| a(ui, &mut acc));
                b(ui, &mut acc);
            }
        });
        self.prot = p;
        if compr {
            self.pedir("check", Value::Null, Fin::Texto);
        }
        for x in acc {
            self.hacer(x);
        }
        if let Some((a, b, c)) = blq {
            self.bloquear(a, &b, c);
        }
    }

    // ---------- Mapa ----------

    fn mundo(&mut self, ui: &mut egui::Ui) {
        let k = self.k;
        ui.horizontal(|ui| {
            ui.label(neg("Mapa", 19.0));
            let v = [1, 7, 30];
            if let Some(i) = self.segmento(ui, &["Hoy", "7 días", "30 días"], v.iter().position(|x| *x == self.gdias).unwrap_or(1)) {
                self.gdias = v[i];
                self.cargar();
            }
            ui.add_space(6.0);
            if let Some(i) = self.segmento(ui, &["Todo el tráfico", "Solo rastreadores"], self.gtrk as usize) {
                self.gtrk = i == 1;
                self.cargar();
            }
        });
        let k2 = Color { escala: if self.gtrk { k.tele } else { k.escala }, ..k };
        let val = |z: &Zona| if self.gtrk { z.trk } else { z.down + z.up };
        let max = self.zonas.first().map_or(0, val).max(1) as f64;
        // Siete niveles de color: el mapa solo se vuelve a dibujar cuando un país cambia de nivel.
        let mut nivel = vec![0u8; 256];
        for z in self.zonas.iter().filter(|z| val(z) > 0) {
            nivel[z.i as usize] = (6.0 + (val(z) as f64 / max).log10() * 1.5).round().clamp(1.0, 6.0) as u8;
        }
        let r = ui.available_rect_before_wrap();
        let ancha = r.width() > 860.0;
        let wl = if ancha { 320.0 } else { 0.0 };
        let rm = Rect::from_min_max(r.min, pos2(r.right() - if ancha { wl + 8.0 } else { 0.0 }, r.bottom()));
        ui.painter().rect(rm, 4.0, k.pan, Stroke::new(1.0_f32, k.line), StrokeKind::Inside);
        let z = Rect::from_min_max(rm.min + vec2(12.0, 12.0), rm.max - vec2(12.0, 46.0));
        let w = z.width().min(z.height() * mapa::ASPECTO);
        let q = Rect::from_center_size(z.center(), vec2(w, w / mapa::ASPECTO));
        let resp = ui.interact(q, ui.id().with("mapa"), Sense::click());
        let m = self.mapa.get_or_insert_with(mapa::Mapa::new);
        let sobre = m.dibujar(ui, q, nivel, &k2, resp.hover_pos());
        ui.painter().text(pos2(rm.left() + 14.0, rm.bottom() - 28.0), Align2::LEFT_CENTER, "Cuanto más intenso el color, más datos. El país es el de registro de la dirección IP: con redes como Cloudflare", FontId::proportional(12.0), k.dim);
        ui.painter().text(pos2(rm.left() + 14.0, rm.bottom() - 13.0), Align2::LEFT_CENTER, "o Google puede no coincidir con dónde está el servidor. Se calcula en tu PC, sin consultar a nadie.", FontId::proportional(12.0), k.dim);
        let mut abre = None;
        if let Some(i) = sobre {
            let t = match self.zonas.iter().find(|z| z.i == i) {
                Some(z) => {
                    let mut t = format!("{}\nBajada {}\nSubida {}\nRastreadores {}", z.name, bytes(z.down), bytes(z.up), bytes(z.trk));
                    if !z.apps.is_empty() {
                        t += &format!("\nAhora: {}", z.apps.iter().map(|a| a.n.as_str()).collect::<Vec<_>>().join(", "));
                    }
                    if resp.clicked() {
                        abre = Some(z.name.clone());
                    }
                    t
                }
                None => format!("{}\nSin tráfico", mapa::nombre(i)),
            };
            resp.on_hover_text_at_pointer(t);
        }
        if ancha {
            let rl = Rect::from_min_max(pos2(r.right() - wl, r.top()), r.max);
            self.caja(ui, rl, Margin::symmetric(14, 10), |u| {
                self.titulo(u, "Países", |_| {});
                if self.zonas.is_empty() {
                    u.colored_label(k.dim, "Todavía no hay tráfico de este periodo.");
                }
                u.spacing_mut().item_spacing.y = 0.0;
                ScrollArea::vertical().auto_shrink([false, false]).show_rows(u, 40.0, self.zonas.len(), |ui, ran| {
                    for z in &self.zonas[ran] {
                        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
                        let p = ui.painter_at(r);
                        if resp.hovered() {
                            p.rect_filled(r, 3.0, k.hov);
                        }
                        p.text(r.left_top() + vec2(6.0, 14.0), Align2::LEFT_CENTER, &z.name, FontId::proportional(13.5), k.ink);
                        p.text(r.right_top() + vec2(-6.0, 14.0), Align2::RIGHT_CENTER, bytes(val(z)), FontId::proportional(13.0), k.ink);
                        let f = (val(z) as f64 / max) as f32;
                        p.rect_filled(Rect::from_min_size(r.left_top() + vec2(6.0, 27.0), vec2(((r.width() - 12.0) * f).max(if val(z) > 0 { 2.0 } else { 0.0 }), 4.0)), 0.0, k2.escala);
                        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            abre = Some(z.name.clone());
                        }
                    }
                });
            });
        }
        if let Some(p) = abre {
            self.q[1] = p;
            self.fc = if self.gtrk { 1 } else { 0 };
            self.ir(Vista::Conexiones);
        }
    }

    // ---------- Recomendaciones ----------

    fn recomendaciones(&mut self, ui: &mut egui::Ui) {
        let k = self.k;
        ui.horizontal(|ui| {
            ui.label(neg("Recomendaciones", 19.0));
            ui.colored_label(k.dim, "Según lo que se ha visto en este PC en los últimos 7 días");
            if self.prot.ignored > 0 {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button(format!("Recuperar {} descartadas", self.prot.ignored)).clicked() {
                        self.hacer(Acc::Pedir("unignore", Value::Null, String::new()));
                    }
                });
            }
        });
        if self.consejos.is_empty() {
            self.marco().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(neg("Nada que recomendar por ahora", 14.0));
                ui.colored_label(k.dim, "Cuando una aplicación envíe datos a un rastreador que no tengas bloqueado, aparecerá aquí.");
            });
            return;
        }
        let mut acc = None;
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for x in &self.consejos {
                self.marco().show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        let w = ui.available_width() - 210.0;
                        ui.vertical(|ui| {
                            ui.set_width(w);
                            ui.spacing_mut().item_spacing.y = 3.0;
                            ui.label(neg(&x.title, 14.0));
                            ui.label(&x.why);
                            ui.small(RichText::new(&x.effect).color(if x.safe { k.dim } else { k.tele }));
                            if !x.doms.is_empty() {
                                egui::CollapsingHeader::new(RichText::new(if x.doms.len() == 1 { "Ver el dominio".to_string() } else { format!("Ver los {} dominios", x.doms.len()) }).small().color(k.dim)).id_salt(&x.id).show(ui, |ui| {
                                    for d in &x.doms {
                                        ui.small(RichText::new(d).color(k.dim));
                                    }
                                });
                            }
                        });
                        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                            if ui.add_enabled(self.ocupado == 0, Button::new(RichText::new(&x.button).color(Color32::WHITE)).fill(k.brand)).clicked() {
                                acc = Some(Acc::Pedir("follow", json!({"ID": x.id}), format!("{}: hecho", x.title)));
                            }
                            if ui.button("Descartar").clicked() {
                                acc = Some(Acc::Pedir("ignore", json!({"ID": x.id, "On": true}), String::new()));
                            }
                        });
                    });
                });
            }
        });
        if let Some(a) = acc {
            self.hacer(a);
        }
    }
}
