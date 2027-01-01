//! Pantallas de la aplicación.
use crate::{graficas as g, idioma::{ingles, tr}, mapa, motor::*, trf, Aviso};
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
const OSCURO: Color = Color { dark: true, bg: c(0x141414), side: c(0x0a0a0a), pan: c(0x292929), line: c(0x3d3d3d), edge: c(0x666666), ink: c(0xffffff), dim: c(0xadadad), hov: c(0x3d3d3d), brand: c(0x115ea3), down: c(0x479ef5), up: c(0x4cb4b7), tele: c(0xff6b6b), cut: c(0xffffff), aviso: c(0x4a1518), escala: c(0x479ef5) };
const CLARO: Color = Color { dark: false, bg: c(0xf5f5f5), side: c(0xf0f0f0), pan: c(0xffffff), line: c(0xe0e0e0), edge: c(0xc7c7c7), ink: c(0x242424), dim: c(0x616161), hov: c(0xebebeb), brand: c(0x0f6cbd), down: c(0x0f6cbd), up: c(0x038387), tele: c(0xc4262e), cut: c(0x242424), aviso: c(0xfde7e9), escala: c(0x0f6cbd) };

pub fn bytes(n: u64) -> String {
    let u = ["B", "KB", "MB", "GB", "TB"];
    let (mut v, mut i) = (n as f64, 0);
    while v >= 999.5 && i < 4 {
        v /= 1000.0;
        i += 1;
    }
    let s = if v < 9.95 && i > 0 { { let s = format!("{v:.1}"); let s = s.trim_end_matches(".0"); if ingles() { s.to_string() } else { s.replace('.', ",") } } } else { format!("{v:.0}") };
    format!("{s} {}", u[i])
}
pub fn ps(n: u64) -> String {
    bytes(n) + "/s"
}
/// Un error del motor, escrito como frase.
fn frase(e: &str) -> String {
    let mut c = e.chars();
    let p = c.next().map(|x| x.to_uppercase().collect::<String>()).unwrap_or_default() + c.as_str();
    if p.ends_with(['.', '?', '!']) { p } else { p + "." }
}
fn num(n: u64) -> String {
    let s = n.to_string();
    let mut o = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() > 4 || ingles()) && (s.len() - i) % 3 == 0 {
            o.push(if ingles() { ',' } else { '.' });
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
        "tele" => tr("Telemetría"),
        "ads" => tr("Publicidad"),
        "ana" => tr("Analítica"),
        "lan" => tr("Red local"),
        _ => tr("Normal"),
    }
}
fn coincide(q: &str, v: &[&str]) -> bool {
    let q = q.trim().to_lowercase();
    q.is_empty() || v.iter().any(|x| x.to_lowercase().contains(&q))
}

/// "30 % menos que la semana anterior"
fn compara(a: u64, b: u64, dias: u32) -> String {
    if b == 0 {
        return String::new();
    }
    let q = match dias { 1 => tr("el día anterior").to_string(), 7 => tr("la semana anterior").to_string(), n => trf!("los {} días anteriores", n) };
    match ((a as f64 / b as f64 - 1.0) * 100.0).round() as i64 {
        0 => trf!("Igual que {}", q),
        p if p > 999 => trf!("Más de 10 veces {}", q),
        p if p > 0 => trf!("{} % más que {}", p, q),
        p => trf!("{} % menos que {}", -p, q),
    }
}

#[derive(PartialEq, Clone, Copy)]
enum Vista {
    Inicio,
    Conexiones,
    Mapa,
    Historial,
    Proteccion,
    Casa,
    Ajustes,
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
    iconos: HashMap<String, (Option<TextureHandle>, Instant)>,
    semana: Week,
    abierto: String,
    trk: bool,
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
    q: [String; 2],
    nuevo: String,
    t: [Tabla; 1],
    dias: u32,
    n: u64,
    ocupado: u32,
    buscando: bool,
    aviso: Option<(String, Instant)>,
    preg: Option<Pregunta>,
    mapa: Option<mapa::Mapa>,
    zonas: Vec<Zona>,
    pais: Option<u8>,
    destinos: Vec<Destino>,
    consejos: Vec<Consejo>,
    mdl: bool,
}

const CERRAR: &str = "\u{E8BB}";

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
        let m = m.unwrap_or(Memoria { dark });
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
            semana: Week::default(),
            abierto: String::new(),
            trk: false,
            histo: Hist::default(),
            flows: vec![],
            doms: vec![],
            prot: Prot::default(),
            casa: Home::default(),
            casa_err: String::new(),
            lan: None,
            dev: String::new(),
            form: Default::default(),
            vista: Vista::Inicio,
            sel: None,
            q: Default::default(),
            nuevo: String::new(),
            t: [Tabla { col: 3, desc: true }],
            dias: 7,
            n: 0,
            ocupado: 0,
            buscando: false,
            aviso: None,
            preg: None,
            mapa: None,
            zonas: vec![],
            pais: None,
            destinos: vec![],
            consejos: vec![],
            mdl,
        };
        s.estilo();
        s
    }
    pub fn memoria(&self) -> Memoria {
        Memoria { dark: self.k.dark }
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
        if visible {
            if self.n % 2 == 0 && self.vista == Vista::Conexiones || self.n % 5 == 0 && matches!(self.vista, Vista::Mapa | Vista::Proteccion) || self.n % 30 == 1 {
                self.cargar();
            }
            if self.vista == Vista::Casa && self.casa.connected && self.n % 15 == 0 {
                self.pedir("home", Value::Null, Fin::Casa);
            }
        }
    }

    fn cargar(&mut self) {
        match self.vista {
            Vista::Inicio => {
                self.semana = leer("week", Value::Null);
                self.consejos = leer("advice", Value::Null);
            }
            Vista::Conexiones => {
                self.flows = leer("flows", Value::Null);
                self.prot = leer("protect", Value::Null);
                self.doms = leer("domains", Value::Null);
            }
            Vista::Historial => self.histo = leer("history", json!({"Days": self.dias})),
            Vista::Proteccion => {
                self.prot = leer("protect", Value::Null);
                self.doms = leer("domains", Value::Null);
                self.consejos = leer("advice", Value::Null);
            }
            Vista::Ajustes => self.prot = leer("protect", Value::Null),
            Vista::Mapa => {
                self.zonas = leer("geo", json!({"Days": self.dias}));
                self.ver_pais();
                self.zonas.sort_by_key(|z| std::cmp::Reverse((if self.trk { z.trk } else { z.down + z.up }, z.i)));
            }
            Vista::Casa => {}
        }
    }

    fn ver_pais(&mut self) {
        self.destinos = match self.pais {
            Some(i) => leer("country", json!({"N": i, "Days": self.dias})),
            None => vec![],
        };
        if self.trk {
            self.destinos.retain(|d| d.trk > 0);
        }
    }

    /// Al pulsar un aviso de Windows se abre donde se puede hacer algo.
    pub fn desde_aviso(&mut self) {
        self.s = leer("snap", Value::Null);
        self.ir(if self.s.drift.is_empty() { Vista::Inicio } else { Vista::Proteccion });
    }

    fn ir(&mut self, v: Vista) {
        self.sel = None;
        if v != Vista::Mapa {
            self.mapa = None; // la imagen del mapa solo ocupa memoria mientras se ve
            self.zonas.clear();
            self.pais = None;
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
                        Err(e) => self.avisar(frase(&e)),
                    }
                }
                (_, Err(e)) => self.avisar(frase(&e)),
                (Fin::Nada(t), _) => {
                    if !t.is_empty() {
                        self.avisar(t);
                    }
                }
                (Fin::Exportado, Ok(v)) => self.avisar(trf!("Guardado en {}", v["path"].as_str().unwrap_or(""))),
                (Fin::Texto, Ok(v)) => self.avisar(v["text"].as_str().unwrap_or("").to_string()),
                (Fin::Revertido, Ok(v)) => match v["errors"].as_str().unwrap_or("") {
                    "" => self.avisar(tr("Todo restaurado. Reinicia el PC para completarlo.")),
                    e => self.avisar(trf!("No se ha podido deshacer todo: {}", e)),
                },
                (Fin::Recargar, _) => self.pedir("home", Value::Null, Fin::Casa),
            }
            self.s = leer("snap", Value::Null);
            crate::idioma::poner(self.s.english);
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
        let a = Acc::Pedir("block", json!({"Kind": kind, "Value": v, "On": on}), if on { tr("Bloqueado") } else { tr("Desbloqueado") }.into());
        if kind == "app" && on {
            if let Some(p) = self.s.apps.iter().find(|a| a.id == v).filter(|a| a.path.to_lowercase().contains("\\windows\\")) {
                self.preg = Some(Pregunta { texto: trf!("{} forma parte de Windows. Si la bloqueas pueden dejar de funcionar las actualizaciones, el antivirus u otras funciones.\n\nPuedes desbloquearla después.", p.name), boton: tr("Bloquear de todas formas"), acc: a });
                return;
            }
        }
        self.hacer(a);
    }

    /// Permite algo bloqueado durante 10 minutos; después se vuelve a bloquear solo.
    fn un_rato(&mut self, kind: &str, v: &str) {
        self.hacer(Acc::Pedir("allowfor", json!({"Kind": kind, "Value": v}), tr("Desbloqueado 10 minutos. Después se vuelve a bloquear.").into()));
    }

    // ---------- Piezas ----------

    fn icono_app(&mut self, ui: &mut egui::Ui, id: &str, nombre: &str) {
        // Si no se ha podido leer, se vuelve a probar al rato: el programa puede estar actualizándose.
        if self.iconos.get(id).is_none_or(|(t, h)| t.is_none() && h.elapsed().as_secs() > 30) {
            let i: Rgba = leer("icon", json!({"ID": id}));
            let t = base64::engine::general_purpose::STANDARD.decode(&i.pix).ok().filter(|p| i.w > 0 && p.len() == i.w * i.h * 4).map(|p| self.ctx.load_texture(id, egui::ColorImage::from_rgba_unmultiplied([i.w, i.h], &p), egui::TextureOptions::LINEAR));
            self.iconos.insert(id.into(), (t, Instant::now()));
        }
        let (r, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
        match &self.iconos[id].0 {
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
        resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(if on { tr("Encendido") } else { tr("Apagado") }).clicked()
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
            j.append("X", 0.0, f(col, FontFamily::Proportional, 13.5));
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
        egui::Panel::top("barra").frame(Frame::new().fill(k.side).inner_margin(Margin { left: 20, right: 14, top: 0, bottom: 0 })).show_inside(ui, |ui| self.barra(ui));
        if let Some(a) = self.sel.clone().and_then(|i| self.s.apps.iter().find(|a| a.id == i).cloned()) {
            egui::Panel::right("detalle").exact_size(330.0).resizable(false).frame(Frame::new().fill(k.pan).inner_margin(Margin::symmetric(20, 16))).show_inside(ui, |ui| self.detalle(ui, &a));
        }
        egui::CentralPanel::default().frame(Frame::new().fill(k.bg).inner_margin(Margin::symmetric(20, 16))).show_inside(ui, |ui| {
            let s = &self.s;
            // Avisos: solo cuando hay algo que hacer.
            let m = if s.cut {
                Some((tr("Internet está cortado para todo el PC.").to_string(), tr("Restablecer"), "cut", json!({"On": false})))
            } else if !s.drift.is_empty() {
                let t: Vec<&str> = s.drift.iter().map(|d| d.title.as_str()).collect();
                Some((trf!("Se han desactivado protecciones: {}.", t.join(", ")), tr("Volver a activar"), "repair", Value::Null))
            } else if s.paused {
                Some((tr("La vigilancia está en pausa y no se registra el tráfico. Los bloqueos siguen activos.").into(), tr("Reanudar"), "pause", json!({"On": false})))
            } else if !s.err.is_empty() {
                Some((trf!("No se miden los datos: {}. Solo se ven las conexiones abiertas.", s.err), "", "", Value::Null))
            } else {
                None
            };
            if let Some((t, b, n, v)) = m {
                Frame::new().fill(k.aviso).corner_radius(6.0).inner_margin(Margin::symmetric(16, 9)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if !b.is_empty() && ui.add_enabled(self.ocupado == 0, Button::new(b)).clicked() {
                                self.hacer(Acc::Pedir(n, v, String::new()));
                            }
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(Label::new(t).truncate()));
                        });
                    });
                });
                ui.add_space(6.0);
            }
            match self.vista {
                Vista::Inicio => self.inicio(ui),
                Vista::Conexiones => self.conexiones(ui),
                Vista::Mapa => self.mundo(ui),
                Vista::Historial => self.historial(ui),
                Vista::Proteccion => self.proteccion(ui),
                Vista::Casa => self.columna(ui, 760.0, |s, ui| s.red_casa(ui)),
                Vista::Ajustes => self.ajustes(ui),
            }
        });
        self.encima();
    }

    /// Columna centrada: las pantallas de lectura no se estiran con la ventana.
    fn columna(&mut self, ui: &mut egui::Ui, max: f32, f: impl FnOnce(&mut Self, &mut egui::Ui)) {
        let r = ui.available_rect_before_wrap();
        let w = r.width().min(max);
        let q = Rect::from_min_size(pos2((r.center().x - w / 2.0).floor(), r.top()), vec2(w, r.height()));
        let mut u = ui.new_child(UiBuilder::new().max_rect(q).id_salt("columna"));
        f(self, &mut u);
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
                    let b = if p.boton == tr("Activar") || p.boton == tr("Abrir GitHub") { Button::new(RichText::new(p.boton).color(Color32::WHITE)).fill(k.brand) } else { Button::new(RichText::new(p.boton).color(k.cut)) };
                    if ui.add(b).clicked() {
                        r = Some(true);
                    }
                    if ui.button(tr("Cancelar")).clicked() {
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
        ui.horizontal(|ui| {
            ui.set_height(48.0);
            ui.label(neg("Chivato", 15.0));
            ui.add_space(18.0);
            ui.spacing_mut().item_spacing.x = 0.0;
            for (v, t) in [(Vista::Inicio, tr("Inicio")), (Vista::Conexiones, tr("Actividad")), (Vista::Proteccion, tr("Protección"))] {
                let on = self.vista == v || v == Vista::Conexiones && matches!(self.vista, Vista::Mapa | Vista::Historial);
                let gal = ui.painter().layout_no_wrap(t.into(), FontId::new(14.0, if on { FontFamily::Name("negrita".into()) } else { FontFamily::Proportional }), if on { k.ink } else { k.dim });
                let (r, resp) = ui.allocate_exact_size(vec2(gal.size().x + 30.0, 48.0), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, on, t));
                if resp.hovered() || resp.has_focus() {
                    ui.painter().rect_filled(r, 0.0, k.hov);
                }
                let g = r.center() - gal.size() / 2.0;
                ui.painter().galley(g, gal, k.ink);
                if on {
                    ui.painter().rect_filled(Rect::from_min_max(pos2(r.left() + 15.0, r.bottom() - 3.0), pos2(r.right() - 15.0, r.bottom())), 1.5, k.down);
                }
                if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    self.ir(v);
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.menu_button(tr("Más"), |ui| {
                    ui.set_min_width(190.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let mut b = |t: &str, c: Color32| ui.add(Button::new(RichText::new(t).color(c)).frame_when_inactive(false).min_size(vec2(190.0, 30.0)).wrap_mode(egui::TextWrapMode::Extend)).clicked();
                    if b(tr("Red de casa"), k.ink) {
                        self.ir(Vista::Casa);
                    }
                    if b(tr("Ajustes"), k.ink) {
                        self.ir(Vista::Ajustes);
                    }
                    if b(if self.s.paused { tr("Reanudar la vigilancia") } else { tr("Pausar la vigilancia") }, k.ink) {
                        self.hacer(Acc::Pedir("pause", json!({"On": !self.s.paused}), String::new()));
                    }
                    if !self.s.cut && b(tr("Cortar internet"), k.cut) {
                        self.preg = Some(Pregunta { texto: tr("Todas las aplicaciones se quedarán sin conexión, también las llamadas y descargas en curso. Se restablece desde el aviso que aparece arriba o al cerrar el programa.").into(), boton: tr("Cortar internet"), acc: Acc::Pedir("cut", json!({"On": true}), String::new()) });
                    }
                    if b(tr("Cerrar programa"), k.ink) {
                        self.preg = Some(Pregunta { texto: tr("Dejará de registrarse el tráfico. Los bloqueos que hayas puesto siguen activos.").into(), boton: tr("Cerrar programa"), acc: Acc::Salir });
                    }
                });
                if !self.s.update.is_empty() {
                    ui.add_space(8.0);
                    let v = self.s.update.clone();
                    if ui.add(Button::new(RichText::new(trf!("Descargar la {}", v)).color(Color32::WHITE)).fill(k.brand)).on_hover_text(tr("Hay una versión nueva")).clicked() {
                        self.preg = Some(Pregunta { texto: trf!("Se abrirá GitHub para que descargues la versión {}.\n\nAbre el instalador cuando lo tengas: cierra esta versión y pone la nueva. Se conservan los bloqueos, los ajustes y el historial.", v), boton: tr("Abrir GitHub"), acc: Acc::Pedir("getupdate", Value::Null, String::new()) });
                    }
                }
                ui.add_space(14.0);
                let t = if self.ocupado > 0 { tr("Aplicando…") } else if self.s.demo { tr("Demostración: datos inventados") } else { "" };
                ui.label(RichText::new(t).small().color(k.dim));
            });
        });
    }

    // ---------- Inicio ----------

    fn inicio(&mut self, ui: &mut egui::Ui) {
        let w = ui.available_width();
        // Con el detalle de una aplicación abierto, ese panel ocupa el sitio de la columna derecha.
        if self.sel.is_some() || w >= 860.0 {
            self.columna(ui, 1080.0, |s, ui| {
                s.resumen(ui);
                if s.sel.is_some() {
                    s.titulo_apps(ui);
                    s.aplicaciones(ui, None);
                    return;
                }
                let r = ui.available_rect_before_wrap();
                let wl = 350.0;
                let mut a = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(r.min, pos2(r.right() - wl - 36.0, r.bottom()))).id_salt("apps"));
                s.titulo_apps(&mut a);
                s.aplicaciones(&mut a, None);
                let mut b = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(r.right() - wl, r.top()), r.max)).id_salt("lado"));
                s.lado(&mut b);
            });
        } else {
            self.columna(ui, 760.0, |s, ui| {
                ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_max_width(ui.available_width() - 12.0);
                    s.resumen(ui);
                    s.titulo_apps(ui);
                    s.aplicaciones(ui, Some(if s.abierto == "apps" { usize::MAX } else { 5 }));
                    ui.add_space(16.0);
                    s.lado(ui);
                });
            });
        }
    }

    fn cifras(&self, ui: &mut egui::Ui, t: f32, l: &[(&str, String, String)]) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 44.0;
            for (n, v, sub) in l {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.small(RichText::new(*n).color(self.k.dim));
                    ui.label(neg(v, t));
                    if !sub.is_empty() {
                        ui.small(RichText::new(sub).color(self.k.dim));
                    }
                });
            }
        });
    }

    /// Titular, cifras de hoy y tráfico.
    fn resumen(&mut self, ui: &mut egui::Ui) {
        let k = self.k;
        let trk: u64 = self.semana.cells.iter().sum();
        let (tips, w) = (self.consejos.len(), ui.available_width());
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.set_height(56.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if tips > 0 && ui.add(Button::new(RichText::new(tr("Ver qué bloquear")).size(14.5).color(Color32::WHITE)).fill(k.brand).min_size(vec2(150.0, 38.0))).clicked() {
                    self.ir(Vista::Proteccion);
                }
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    ui.label(neg(if trk == 0 { tr("Sin envíos a rastreadores esta semana").to_string() } else { trf!("{} enviados a rastreadores esta semana", bytes(trk)) }, 22.0));
                    ui.colored_label(k.dim, match tips { 0 => tr("No hay recomendaciones pendientes.").to_string(), 1 => tr("Hay 1 recomendación para reducirlos.").into(), n => trf!("Hay {} recomendaciones para reducirlos.", n) });
                });
            });
        });
        ui.add_space(6.0);
        let h = self.s.today;
        self.cifras(ui, 17.0, &[(tr("Datos de hoy"), bytes(h.down + h.up), String::new()), (tr("A rastreadores hoy"), bytes(h.trk), String::new()), (tr("Intentos bloqueados hoy"), num(h.cut), String::new())]);
        ui.add_space(6.0);
        let (r, _) = ui.allocate_exact_size(vec2(w, 104.0), Sense::hover());
        self.caja(ui, r, Margin::symmetric(18, 10), |u| {
            u.horizontal(|ui| {
                ui.colored_label(k.dim, tr("Tráfico ahora"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(neg(ps(self.s.rd + self.s.ru), 16.0)));
            });
            g::linea(u, "trafico", tr("Bajada"), &self.hist, 1, 300.0, k.down, &self.s, &k);
        });
        ui.add_space(12.0);
    }

    fn titulo_apps(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.set_height(28.0);
            ui.label(neg(tr("Aplicaciones"), 15.0));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(10.0);
                Self::buscar(ui, &mut self.q[0], tr("Buscar"), 150.0);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add_space(4.0);
                    ui.add(Label::new(RichText::new(tr("Apaga una para dejarla sin internet")).size(12.5).color(self.k.dim)).truncate())
                });
            });
        });
    }

    /// Quién te rastrea más y las últimas novedades.
    fn lado(&mut self, ui: &mut egui::Ui) {
        let k = self.k;
        ui.horizontal(|ui| {
            ui.set_height(28.0);
            ui.label(neg(tr("Quién te rastrea más"), 15.0));
        });
        let mut acc = None;
        let l = &self.semana.trackers;
        if l.is_empty() {
            ui.colored_label(k.dim, tr("No se ha visto ningún rastreador esta semana."));
        }
        let max = l.first().map_or(1, |x| x.v).max(1) as f32;
        ui.spacing_mut().item_spacing.y = 0.0;
        for x in l {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
            let wb = 100.0;
            let p = ui.painter_at(r);
            let c = if x.blocked { k.dim } else { k.tele };
            p.text(r.left_top() + vec2(0.0, 14.0), Align2::LEFT_CENTER, &x.n, FontId::proportional(14.0), if x.blocked { k.dim } else { k.ink });
            p.text(pos2(r.right() - wb - 12.0, r.top() + 14.0), Align2::RIGHT_CENTER, bytes(x.v), FontId::proportional(13.0), k.dim);
            p.rect_filled(Rect::from_min_size(r.left_top() + vec2(0.0, 27.0), vec2(((r.width() - wb - 12.0) * x.v as f32 / max).max(2.0), 4.0)), 2.0, c);
            resp.on_hover_text_at_pointer(x.doms.iter().take(10).cloned().collect::<Vec<_>>().join("\n"));
            let mut u = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(r.right() - wb, r.top()), r.max)).id_salt(&x.n).layout(Layout::right_to_left(Align::Center)));
            if self.boton_bloqueo(&mut u, x.blocked) && self.ocupado == 0 {
                let a = Acc::Pedir("blockowner", json!({"Value": x.n, "On": !x.blocked}), if x.blocked { trf!("Rastreadores de {} desbloqueados", x.n) } else { trf!("Rastreadores de {} bloqueados", x.n) });
                acc = Some((a, (!x.blocked && !x.effect.is_empty()).then(|| trf!("Se bloquearán los rastreadores de {}.\n\n{}\n\nSe puede deshacer.", x.n, x.effect))));
            }
        }
        match acc {
            Some((a, None)) => self.hacer(a),
            Some((a, Some(t))) => self.preg = Some(Pregunta { texto: t, boton: tr("Bloquear"), acc: a }),
            None => {}
        }
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.set_height(28.0);
            ui.label(neg(tr("Actividad reciente"), 15.0));
        });
        if self.s.events.is_empty() {
            ui.colored_label(k.dim, tr("Todavía no hay actividad."));
        }
        for e in self.s.events.iter().take(5) {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 27.0), Sense::hover());
            if !ui.is_rect_visible(r) {
                continue;
            }
            let mut u = ui.new_child(UiBuilder::new().max_rect(r).id_salt((&e.text, r.top() as i32)).layout(Layout::right_to_left(Align::Center)));
            u.label(RichText::new(&e.h).size(12.5).color(k.dim));
            u.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(Label::new(&e.text).truncate()));
            resp.on_hover_text_at_pointer(&e.text);
        }
    }

    /// Lista de aplicaciones. Con tope, para la ventana estrecha: el resto se despliega.
    fn aplicaciones(&mut self, ui: &mut egui::Ui, tope: Option<usize>) {
        let k = self.k;
        let mut l: Vec<App> = self.s.apps.iter().filter(|a| (a.down + a.up > 0 || a.conns > 0 || a.blocked) && coincide(&self.q[0], &[&a.name, &a.path])).cloned().collect();
        l.sort_by(|a, b| (b.down + b.up).cmp(&(a.down + a.up)).then_with(|| a.id.cmp(&b.id)));
        if l.is_empty() {
            ui.add_space(20.0);
            ui.colored_label(k.dim, if self.q[0].is_empty() { tr("Esperando tráfico…") } else { tr("Ninguna aplicación coincide con la búsqueda.") });
            return;
        }
        let (mut cambio, mut abre) = (None, None);
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut fila = |s: &mut Self, ui: &mut egui::Ui, a: &App| {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width() - 10.0, 46.0), Sense::click());
            if resp.hovered() || s.sel.as_deref() == Some(&a.id) {
                ui.painter().rect_filled(r, 6.0, k.pan);
            }
            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                abre = Some(a.id.clone());
            }
            let mut u = ui.new_child(UiBuilder::new().max_rect(r.shrink2(vec2(12.0, 0.0))).id_salt(&a.id).layout(Layout::left_to_right(Align::Center)));
            s.icono_app(&mut u, &a.id, &a.name);
            u.add_space(6.0);
            u.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if s.interruptor(ui, !a.blocked, &trf!("Internet para {}", a.name)) {
                    cambio = Some((a.id.clone(), !a.blocked));
                }
                ui.add_space(14.0);
                let v = a.rd + a.ru;
                let (t, c) = if a.blocked { (tr("Sin internet").to_string(), k.dim) } else if v > 0 { (ps(v), k.ink) } else { (bytes(a.down + a.up), k.dim) };
                ui.allocate_ui_with_layout(vec2(86.0, 46.0), Layout::right_to_left(Align::Center), |ui| {
                    ui.set_min_width(86.0);
                    ui.colored_label(c, t)
                });
                if a.trk > 0 && !a.quiet && !a.blocked {
                    ui.label(RichText::new(tr("Te rastrea")).size(12.5).color(k.tele));
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(Label::new(RichText::new(&a.name).size(14.0)).truncate()));
            });
        };
        match tope {
            None => {
                ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, 46.0, l.len(), |ui, ran| l[ran].iter().for_each(|a| fila(self, ui, a)));
            }
            Some(n) => {
                l.iter().take(n).for_each(|a| fila(self, ui, a));
                if l.len() > 5 && ui.add(Button::new(RichText::new(if n > 5 { tr("Ver menos").to_string() } else { trf!("Ver {} más", l.len() - n) }).color(k.down)).frame_when_inactive(false)).clicked() {
                    self.abierto = if n > 5 { String::new() } else { "apps".into() };
                }
            }
        }
        if let Some((id, on)) = cambio {
            self.bloquear("app", &id, on);
        } else if let Some(i) = abre {
            self.sel = if self.sel.as_ref() == Some(&i) { None } else { Some(i) };
            self.flows = leer("flows", Value::Null);
        }
    }

    fn detalle(&mut self, ui: &mut egui::Ui, a: &App) {
        let k = self.k;
        ui.horizontal(|ui| {
            self.icono_app(ui, &a.id, &a.name);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(Button::new(self.con_icono(CERRAR, "", k.ink)).frame_when_inactive(false)).on_hover_text(tr("Cerrar detalle")).clicked() {
                    self.sel = None;
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(Label::new(neg(&a.name, 16.0)).truncate()));
            });
        });
        ui.add_space(4.0);
        if ui.button(if a.blocked { RichText::new(tr("Devolver internet")) } else { RichText::new(tr("Quitar internet")).color(k.cut) }).clicked() {
            self.bloquear("app", &a.id, !a.blocked);
        }
        if a.blocked && ui.button(tr("Devolver internet 10 minutos")).clicked() {
            self.un_rato("app", &a.id);
        }
        ui.add_space(8.0);
        ui.small(RichText::new(tr("Últimos 2 minutos")).color(k.dim));
        let vacio = vec![];
        ui.allocate_ui(vec2(ui.available_width(), 84.0), |ui| g::linea(ui, "detalle_linea", tr("Bajada"), self.spark.get(&a.id).unwrap_or(&vacio), 1, 120.0, k.down, &self.s, &k));
        ui.add_space(8.0);
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.label(neg(tr("Destinos"), 14.0));
            let mut m: HashMap<&str, (u64, &str)> = HashMap::new();
            for f in self.flows.iter().filter(|f| f.app == a.id) {
                let e = m.entry(if f.dom.is_empty() { &f.ip } else { &f.dom }).or_insert((0, &f.cat));
                e.0 += f.down + f.up;
            }
            let mut v: Vec<_> = m.into_iter().collect();
            v.sort_by(|a, b| rastreador(b.1 .1).cmp(&rastreador(a.1 .1)).then(b.1 .0.cmp(&a.1 .0)));
            if v.is_empty() {
                ui.colored_label(k.dim, tr("Sin conexiones recientes."));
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
            }
            ui.add_space(10.0);
            egui::CollapsingHeader::new(RichText::new(tr("Más datos")).color(k.dim)).id_salt("masdatos").show(ui, |ui| {
            let t = (a.first / 1000 + self.s.tz).max(0);
            let hoy = (self.s.t / 1000 + self.s.tz) / 86400;
            let dia = match hoy - t / 86400 { 0 => tr("hoy").to_string(), 1 => tr("ayer").into(), n => trf!("hace {} días", n) };
            egui::Grid::new("datos").num_columns(2).spacing(vec2(14.0, 7.0)).show(ui, |ui| {
                for (n, v) in [
                    (tr("Bajada"), trf!("{}, {} en total", ps(a.rd), bytes(a.down))),
                    (tr("Subida"), trf!("{}, {} en total", ps(a.ru), bytes(a.up))),
                    (tr("A rastreadores"), bytes(a.trk)),
                    (tr("Primera vez"), format!("{dia}, {:02}:{:02}", t / 3600 % 24, t / 60 % 60)),
                    (tr("Archivo"), a.path.clone()),
                ] {
                    ui.vertical(|ui| {
                        ui.set_min_width(92.0);
                        ui.add(Label::new(RichText::new(n).color(k.dim)).extend())
                    });
                    ui.vertical(|ui| ui.add(Label::new(v).wrap()));
                    ui.end_row();
                }
            });
            });
        });
    }

    // ---------- Conexiones y dominios ----------

    fn hace(&self, t: i64) -> String {
        let s = (self.s.t - t).max(0) / 1000;
        if s < 5 {
            tr("ahora").into()
        } else if s < 60 {
            trf!("hace {} s", s)
        } else if s < 3600 {
            trf!("hace {} min", s / 60)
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

    /// Cabecera de Actividad: qué se mira y un solo filtro.
    fn cabecera(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let v = [Vista::Conexiones, Vista::Mapa, Vista::Historial];
            if let Some(i) = self.segmento(ui, &[tr("Conexiones"), tr("Mapa"), tr("Historial")], v.iter().position(|x| *x == self.vista).unwrap_or(0)) {
                self.ir(v[i]);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.vista == Vista::Conexiones {
                    Self::buscar(ui, &mut self.q[1], tr("Buscar"), 180.0);
                } else {
                    let d = self.dias;
                    let t = |d: u32| if d == 1 { tr("Hoy").to_string() } else { trf!("{} días", d) };
                    egui::ComboBox::from_id_salt("dias").width(96.0).selected_text(t(d)).show_ui(ui, |ui| {
                        for x in [1, 7, 30] {
                            ui.selectable_value(&mut self.dias, x, t(x));
                        }
                    });
                    if d != self.dias {
                        self.cargar();
                    }
                }
                if self.vista != Vista::Historial {
                    ui.add_space(10.0);
                    if ui.checkbox(&mut self.trk, tr("Solo rastreadores")).changed() {
                        self.cargar();
                    }
                }
            });
        });
        ui.add_space(8.0);
    }

    fn conexiones(&mut self, ui: &mut egui::Ui) {
        let k = self.k;
        self.cabecera(ui);
        if self.vista != Vista::Conexiones {
            return;
        }
        let nom: HashMap<String, String> = self.s.apps.iter().map(|a| (a.id.clone(), a.name.clone())).collect();
        // Una fila por aplicación y destino: los puertos e IP repetidos solo hacían bulto.
        let mut m: HashMap<(String, String), (String, Flow, Vec<String>)> = HashMap::new();
        for f in self.flows.iter().filter(|f| !self.trk || rastreador(&f.cat)) {
            let n = nom.get(&f.app).cloned().unwrap_or_else(|| f.app.clone());
            if !coincide(&self.q[1], &[&n, &f.dom, &f.ip, &f.port.to_string(), &f.owner, mapa::nombre(f.geo), if f.new { tr("nueva") } else { "" }]) {
                continue;
            }
            let d = if f.dom.is_empty() { &f.ip } else { &f.dom };
            let e = m.entry((f.app.clone(), d.clone())).or_insert_with(|| (n, Flow { down: 0, up: 0, ..f.clone() }, vec![]));
            e.1.down += f.down;
            e.1.up += f.up;
            e.1.last = e.1.last.max(f.last);
            e.1.new |= f.new;
            let ip = format!("{}  {} {}", f.ip, f.port, f.proto);
            if !e.2.contains(&ip) {
                e.2.push(ip);
            }
        }
        let mut l: Vec<_> = m.into_values().collect();
        let (col, desc) = (self.t[0].col, self.t[0].desc);
        l.sort_by(|(na, a, _), (nb, b, _)| {
            let o = match col {
                0 => na.to_lowercase().cmp(&nb.to_lowercase()),
                1 => a.dom.cmp(&b.dom),
                2 => mapa::nombre(a.geo).cmp(mapa::nombre(b.geo)),
                _ => (a.down + a.up).cmp(&(b.down + b.up)),
            };
            (if desc { o.reverse() } else { o }).then_with(|| (&a.app, &a.dom, &a.ip).cmp(&(&b.app, &b.dom, &b.ip)))
        });
        let bl: std::collections::HashSet<String> = self.doms.iter().filter(|d| d.blocked).map(|d| d.dom.clone()).chain(self.prot.ips.iter().cloned()).collect();
        let cols = [(tr("Aplicación"), 190.0, false), (tr("Destino"), 280.0, false), (tr("País"), 125.0, false), (tr("Datos"), 90.0, true), ("", 115.0, true)];
        let self_vacio = self.q[1].is_empty() && !self.trk;
        self.en_tabla(ui, |s, ui| {
            if l.is_empty() {
                ui.centered_and_justified(|ui| ui.colored_label(k.dim, if self_vacio { tr("Esperando conexiones…") } else { tr("Ninguna conexión coincide con el filtro.") }));
                return;
            }
            let mut acc = None;
            let clic = s.tabla(ui, 0, &cols, l.len(), 40.0, |s, ui, i, c| {
                let (n, f, ips) = &l[i];
                match c {
                    0 => {
                        s.icono_app(ui, &f.app, n);
                        ui.add_space(10.0);
                        ui.add(Label::new(n).truncate());
                    }
                    1 => {
                        let r = rastreador(&f.cat);
                        let d = if f.dom.is_empty() { &f.ip } else { &f.dom };
                        if f.new {
                            let (q, _) = ui.allocate_exact_size(vec2(48.0, 19.0), Sense::hover());
                            ui.painter().rect_filled(q, 9.5, g::alfa(k.down, 0.22));
                            ui.painter().text(q.center(), Align2::CENTER_CENTER, tr("Nueva"), FontId::proportional(12.0), if k.dark { k.ink } else { k.down });
                            ui.add_space(8.0);
                        }
                        ui.add(Label::new(RichText::new(d).color(if r { k.tele } else { k.ink })).truncate());
                        let mut t = if f.new { trf!("{} no se había conectado nunca a este sitio\n", n) } else { String::new() };
                        t += &if r { trf!("{} de {}", tipo(&f.cat), f.owner) + "\n" } else { String::new() };
                        t += &ips.iter().take(6).cloned().collect::<Vec<_>>().join("\n");
                        t += &trf!("\nÚltima vez: {}", s.hace(f.last));
                        let q = ui.max_rect();
                        ui.interact(q, ui.id().with(("ip", i)), Sense::hover()).on_hover_text_at_pointer(t);
                    }
                    2 => {
                        if f.geo > 0 {
                            ui.add(Label::new(RichText::new(mapa::nombre(f.geo)).color(k.dim)).truncate());
                        }
                    }
                    3 => {
                        ui.label(bytes(f.down + f.up));
                    }
                    _ => {
                        let (kd, v) = if !f.dom.is_empty() && !f.ptr && f.cat != "lan" { ("domain", &f.dom) } else { ("ip", &f.ip) };
                        let b = bl.contains(v);
                        if s.boton_bloqueo(ui, b) {
                            acc = Some((kd, v.clone(), !b));
                        }
                    }
                }
            });
            if let Some((a, b, c)) = acc {
                s.bloquear(a, &b, c);
            } else if let Some(i) = clic {
                s.sel = Some(l[i].1.app.clone());
            }
        });
    }

    /// Botón discreto: texto gris que se marca al pasar el ratón.
    fn boton_bloqueo(&self, ui: &mut egui::Ui, bloqueado: bool) -> bool {
        let (t, c) = if bloqueado { (tr("Desbloquear"), self.k.cut) } else { (tr("Bloquear"), self.k.dim) };
        ui.scope(|ui| {
            ui.spacing_mut().button_padding = vec2(8.0, 2.0);
            ui.spacing_mut().interact_size.y = 24.0;
            ui.add(Button::new(RichText::new(t).size(13.0).color(c)).frame_when_inactive(false)).clicked()
        })
        .inner
    }

    // ---------- Historial ----------

    fn historial(&mut self, ui: &mut egui::Ui) {
        let k = self.k;
        self.cabecera(ui);
        if self.vista != Vista::Historial {
            return;
        }
        let h = &self.histo;
        let t = |f: fn(&Bar) -> u64| h.bars.iter().map(f).sum::<u64>();
        let c = |f: fn(&Suma) -> u64| if h.cmp { compara(f(&h.cur), f(&h.prev), self.dias) } else { String::new() };
        self.cifras(ui, 20.0, &[
            (tr("Tráfico"), bytes(t(|b| b.down + b.up)), c(|x| x.down + x.up)),
            (tr("A rastreadores"), bytes(t(|b| b.trk)), c(|x| x.trk)),
            (tr("Intentos bloqueados"), num(t(|b| b.cut)), c(|x| x.cut)),
        ]);
        ui.add_space(6.0);
        let r = ui.available_rect_before_wrap();
        let h1 = (r.height() - 262.0).max(150.0);
        let w = (r.width() - 12.0) / 2.0;
        let m = Margin::symmetric(18, 14);
        self.caja(ui, Rect::from_min_size(r.min, vec2(r.width(), h1)), m, |u| g::barras(u, h, &k));
        for (i, (n, l, c, v)) in [(tr("Aplicaciones"), &h.apps, k.down, tr("Todavía no hay datos.")), (tr("Rastreadores"), &h.trk, k.tele, tr("Ningún rastreador detectado."))].into_iter().enumerate() {
            self.caja(ui, Rect::from_min_size(r.min + vec2((w + 12.0) * i as f32, h1 + 12.0), vec2(w, r.height() - h1 - 12.0)), m, |u| {
                self.titulo(u, n, |_| {});
                u.spacing_mut().item_spacing.y = 4.0;
                g::lista(u, &l[..l.len().min(6)], c, v, &k);
            });
        }
    }

    // ---------- Red de casa ----------

    fn red_casa(&mut self, ui: &mut egui::Ui) {
        let k = self.k;
        ui.horizontal(|ui| {
            ui.label(neg(tr("Red de casa"), 20.0));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add_enabled(!self.buscando, Button::new(if self.buscando { tr("Buscando…") } else { tr("Buscar aparatos") })).clicked() {
                    self.buscando = true;
                    self.pedir("lan", Value::Null, Fin::Lan);
                }
                if (self.casa.connected || !self.casa_err.is_empty()) && ui.button(tr("Desconectar")).clicked() {
                    self.casa = Home::default();
                    self.casa_err.clear();
                    self.pedir("homeforget", Value::Null, Fin::Nada(tr("Desconectado").into()));
                }
            });
        });
        if let Some(l) = &self.lan {
            self.marco().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(neg(tr("Aparatos conectados ahora"), 14.0));
                if l.is_empty() {
                    ui.colored_label(k.dim, tr("No ha respondido ningún aparato."));
                }
                ScrollArea::vertical().id_salt("lan").max_height(170.0).show(ui, |ui| {
                    egui::Grid::new("lan").num_columns(3).spacing(vec2(40.0, 7.0)).show(ui, |ui| {
                        for d in l {
                            ui.label(if d.name.is_empty() { tr("Sin nombre") } else { &d.name });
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
                ui.colored_label(k.dim, tr("AdGuard Home todavía no ha recibido consultas. Comprueba que el router lo reparte como DNS."));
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
                                ui.small(RichText::new(trf!("{} consultas, {} a rastreadores, {} bloqueadas", d.n, d.trk, d.cut)).color(k.dim));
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
                                    ui.colored_label(k.dim, trf!("{} consultas, {} bloqueadas", x.n, x.cut));
                                    if rastreador(&x.cat) {
                                        ui.colored_label(k.tele, trf!("{} de {}", tipo(&x.cat), x.owner));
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
                    ui.label(tr("Tu PC no recibe el tráfico de los demás aparatos, así que para verlo hace falta algo siempre encendido que haga de DNS de la casa, como una Raspberry Pi con AdGuard Home. Cuando lo tengas, conéctalo aquí: verás qué consulta cada aparato y podrás bloquearlo."));
                });
            } else {
                ui.label(neg(frase(&self.casa_err), 13.5));
            }
            ui.add_space(6.0);
            for (i, (n, p)) in [(tr("Dirección de AdGuard Home"), "192.168.1.5:3000"), (tr("Usuario"), ""), (tr("Contraseña"), "")].iter().enumerate() {
                let l = ui.label(*n);
                ui.add(egui::TextEdit::singleline(&mut self.form[i]).hint_text(*p).password(i == 2).desired_width(380.0).margin(Margin::symmetric(9, 6))).labelled_by(l.id);
            }
            ui.add_space(4.0);
            if ui.add(Button::new(RichText::new(tr("Conectar")).color(Color32::WHITE)).fill(k.brand)).clicked() && !self.form[0].trim().is_empty() {
                let b = json!({"URL": self.form[0], "User": self.form[1], "Pass": std::mem::take(&mut self.form[2])});
                self.pedir("homeconnect", b, Fin::Recargar);
            }
        });
    }

    // ---------- Protección ----------

    /// Fila con interruptor. Al pulsar el título se despliega la explicación.
    fn opcion(&mut self, ui: &mut egui::Ui, id: &str, t: &str, desc: &str, mas: &[String], on: bool, cerrar: &str) -> bool {
        let k = self.k;
        let ab = self.abierto == id;
        let mut cambia = false;
        ui.horizontal(|ui| {
            ui.set_height(42.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                cambia = self.interruptor(ui, on, t);
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::click());
                let c = pos2(r.left() + 5.0, r.center().y);
                let p = if ab { vec![c + vec2(-4.0, -2.0), c + vec2(4.0, -2.0), c + vec2(0.0, 3.0)] } else { vec![c + vec2(-2.0, -4.0), c + vec2(3.0, 0.0), c + vec2(-2.0, 4.0)] };
                ui.painter().add(egui::Shape::convex_polygon(p, k.dim, Stroke::NONE));
                ui.painter_at(r).text(r.left_center() + vec2(20.0, 0.0), Align2::LEFT_CENTER, t, FontId::proportional(14.0), k.ink);
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, trf!("Qué hace: {}", t)));
                if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    self.abierto = if ab { cerrar.into() } else { id.into() };
                }
            });
        });
        if ab {
            Frame::new().inner_margin(Margin { left: 20, right: 60, top: 0, bottom: 12 }).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.colored_label(k.dim, desc);
                for d in mas {
                    ui.small(RichText::new(d).color(k.dim));
                }
            });
        }
        cambia
    }

    /// Título de un apartado plegado.
    fn seccion(&mut self, ui: &mut egui::Ui, t: &str, n: &str, ab: bool, id: &str) {
        ui.horizontal(|ui| {
            ui.set_height(30.0);
            ui.label(neg(t, 15.0));
            ui.colored_label(self.k.dim, n);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(Button::new(RichText::new(if ab { tr("Ocultar") } else { tr("Mostrar") }).color(self.k.down)).frame_when_inactive(false)).clicked() {
                    self.abierto = if ab { String::new() } else { id.into() };
                }
            });
        });
    }

    fn proteccion(&mut self, ui: &mut egui::Ui) {
        let k = self.k;
        let p = std::mem::take(&mut self.prot);
        let consejos = std::mem::take(&mut self.consejos);
        let doms = std::mem::take(&mut self.doms);
        let mut acc: Vec<Acc> = vec![];
        let mut blq: Option<(&'static str, String, bool)> = None;
        let mut rato: Option<(&'static str, String)> = None;
        self.columna(ui, 760.0, |s, ui| {
            ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.set_max_width(ui.available_width() - 12.0);
                if p.old {
                    s.marco().show(ui, |ui| ui.label(tr("Se han detectado cambios hechos con el script anterior. Ábrelo y elige «Revertir todo» antes de activar nada aquí.")));
                }
                // Recomendado
                let seguras = consejos.iter().filter(|c| c.safe).count();
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.set_height(48.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if seguras > 0 && ui.add_enabled(s.ocupado == 0, Button::new(RichText::new(tr("Activar lo recomendado")).size(14.5).color(Color32::WHITE)).fill(k.brand).min_size(vec2(190.0, 38.0))).clicked() {
                            let l: Vec<String> = consejos.iter().filter(|c| c.safe).map(|c| format!("•  {}", c.title)).collect();
                            s.preg = Some(Pregunta { texto: trf!("Se activará lo siguiente:\n\n{}\n\nSe puede deshacer.", l.join("\n")), boton: tr("Activar"), acc: Acc::Pedir("followall", Value::Null, tr("Protección activada").into()) });
                        }
                        ui.with_layout(Layout::top_down(Align::Min), |ui| {
                            ui.spacing_mut().item_spacing.y = 4.0;
                            ui.label(neg(if consejos.is_empty() { tr("Sin recomendaciones pendientes") } else { tr("Recomendaciones") }, 20.0));
                            ui.colored_label(k.dim, if consejos.is_empty() { tr("Todos los rastreadores vistos esta semana están bloqueados.") } else { tr("Basadas en el tráfico de tu PC de esta semana.") });
                        });
                    });
                });
                ui.add_space(6.0);
                if !consejos.is_empty() {
                    s.marco().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let todas = s.abierto == "todas";
                        for x in consejos.iter().take(if todas { 99 } else { 4 }) {
                            ui.horizontal(|ui| {
                                ui.set_height(50.0);
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.add_enabled(s.ocupado == 0, Button::new(&x.button)).clicked() {
                                        acc.push(Acc::Pedir("follow", json!({"ID": x.id}), trf!("Aplicado: {}", x.title)));
                                    }
                                    let b = ui.add(Button::new(RichText::new(tr("Ignorar")).size(13.0).color(k.dim)).frame_when_inactive(false));
                                    if b.clicked() {
                                        acc.push(Acc::Pedir("ignore", json!({"ID": x.id, "On": true}), String::new()));
                                    }
                                    let q = ui.available_rect_before_wrap();
                                    ui.with_layout(Layout::top_down(Align::Min), |ui| {
                                        ui.spacing_mut().item_spacing.y = 2.0;
                                        ui.add_space(6.0);
                                        ui.add(Label::new(RichText::new(&x.title).size(14.0)).truncate());
                                        ui.add(Label::new(RichText::new(&x.why).size(12.5).color(k.dim)).truncate());
                                    });
                                    let mut t = format!("{}\n{}", x.why, x.effect);
                                    if !x.doms.is_empty() {
                                        t += &format!("\n\n{}", x.doms.join("\n"));
                                    }
                                    ui.interact(q, ui.id().with(&x.id), Sense::hover()).on_hover_text_at_pointer(t);
                                });
                            });
                        }
                        if consejos.len() > 4 && {
                            ui.spacing_mut().button_padding.x = 0.0;
                            true
                        } && ui.add(Button::new(RichText::new(if todas { tr("Ver menos").to_string() } else { trf!("Ver {} más", consejos.len() - 4) }).color(k.down)).frame_when_inactive(false)).clicked() {
                            s.abierto = if todas { String::new() } else { "todas".into() };
                        }
                    });
                }
                // Windows y programas
                ui.add_space(18.0);
                let ab = s.abierto == "prot" || p.items.iter().any(|x| x.id == s.abierto);
                s.seccion(ui, tr("Protecciones"), &trf!("{} de {} activas", p.items.iter().filter(|x| x.on).count(), p.items.len()), ab, "prot");
                if ab {
                    s.marco().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for x in &p.items {
                        let d = if x.note.is_empty() { x.desc.clone() } else { format!("{}\n{}", x.desc, x.note) };
                        if s.opcion(ui, &x.id, &x.title, &d, &x.details, x.on, "prot") {
                            acc.push(Acc::Pedir("setprotect", json!({"ID": x.id, "On": !x.on}), if x.on { tr("Desactivado y restaurado") } else { tr("Activado") }.into()));
                        }
                    }
                });
                }
                // Bloqueos
                ui.add_space(18.0);
                let mut l: Vec<(&'static str, String, String, String, bool)> = p.apps.iter().map(|(a, n)| ("app", a.clone(), n.clone(), tr("Aplicación").to_string(), true)).collect();
                let veces = |d: &str| doms.iter().find(|x| x.dom == d).map_or(0, |x| x.cut);
                let int = |n: u32| match n { 0 => String::new(), 1 => tr("1 intento").into(), n => trf!("{} intentos", num(n as u64)) };
                l.extend(p.doms.iter().map(|d| ("domain", d.clone(), d.clone(), int(veces(d)), true)));
                l.extend(p.ips.iter().map(|d| ("ip", d.clone(), d.clone(), String::new(), true)));
                l.extend(doms.iter().filter(|d| d.blocked && !p.doms.contains(&d.dom)).map(|d| ("domain", d.dom.clone(), d.dom.clone(), int(d.cut), true)));
                l.extend(p.allow.iter().filter(|d| !p.temps.iter().any(|t| t.value == **d)).map(|d| ("domain", d.clone(), d.clone(), tr("Desbloqueado por ti").to_string(), false)));
                let ab = s.abierto == "bloqueos";
                let n = l.iter().filter(|x| x.4).count();
                s.seccion(ui, tr("Bloqueos"), &match n { 0 => tr("ninguno").to_string(), n => n.to_string() }, ab, "bloqueos");
                if ab {
                    s.marco().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        for t in &p.temps {
                            ui.horizontal(|ui| {
                                ui.set_height(30.0);
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.add(Button::new(RichText::new(tr("Bloquear ya")).size(13.0).color(k.down)).frame_when_inactive(false)).clicked() {
                                        acc.push(Acc::Pedir("block", json!({"Kind": t.kind, "Value": t.value, "On": true}), tr("Bloqueado").into()));
                                    }
                                    ui.colored_label(k.dim, trf!("Desbloqueado {} min más", t.left));
                                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(Label::new(&t.name).truncate()));
                                });
                            });
                        }
                        for (kd, v, n, x, b) in &l {
                            ui.horizontal(|ui| {
                                ui.set_height(30.0);
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if s.boton_bloqueo(ui, *b) {
                                        blq = Some((kd, v.clone(), !b));
                                    }
                                    if *b && ui.add(Button::new(RichText::new(tr("Desbloquear 10 min")).size(13.0).color(k.dim)).frame_when_inactive(false)).on_hover_text(tr("Pasado ese tiempo se vuelve a bloquear.")).clicked() {
                                        rato = Some((*kd, v.clone()));
                                    }
                                    ui.colored_label(k.dim, x);
                                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(Label::new(n).truncate()));
                                });
                            });
                        }
                        ui.horizontal(|ui| {
                            let r = ui.add(egui::TextEdit::singleline(&mut s.nuevo).hint_text(tr("ejemplo.com")).desired_width(220.0).margin(Margin::symmetric(9, 5)));
                            let b = ui.button(tr("Bloquear dominio")).clicked();
                            if (b || r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) && !s.nuevo.trim().is_empty() {
                                blq = Some(("domain", std::mem::take(&mut s.nuevo), true));
                            }
                        });
                    });
                }
                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().button_padding.x = 0.0;
                    ui.spacing_mut().item_spacing.x = 24.0;
                    if ui.add(Button::new(RichText::new(tr("Deshacer todos los cambios")).color(k.dim)).frame_when_inactive(false)).clicked() {
                        s.preg = Some(Pregunta { texto: tr("Se quitarán todos los bloqueos y Windows volverá a los valores que tenía antes de usar el programa. El historial se conserva.").into(), boton: tr("Deshacer todo"), acc: Acc::Revertir });
                    }
                    if p.ignored > 0 && ui.add(Button::new(RichText::new(trf!("Mostrar las ignoradas ({})", p.ignored)).color(k.dim)).frame_when_inactive(false)).clicked() {
                        acc.push(Acc::Pedir("unignore", Value::Null, String::new()));
                    }
                });
                ui.add_space(12.0);
            });
        });
        self.prot = p;
        self.consejos = consejos;
        self.doms = doms;
        for x in acc {
            self.hacer(x);
        }
        if let Some((a, b, c)) = blq {
            self.bloquear(a, &b, c);
        }
        if let Some((a, b)) = rato {
            self.un_rato(a, &b);
        }
    }

    // ---------- Ajustes ----------

    fn ajuste(&self, ui: &mut egui::Ui, t: &str, d: &str, on: bool) -> bool {
        let mut cambia = false;
        ui.horizontal(|ui| {
            ui.set_height(56.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                cambia = self.interruptor(ui, on, t);
                ui.add_space(16.0);
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.add_space(9.0);
                    ui.label(RichText::new(t).size(14.0));
                    ui.add(Label::new(RichText::new(d).size(12.5).color(self.k.dim)).truncate()).on_hover_text(d);
                });
            });
        });
        cambia
    }

    fn ajustes(&mut self, ui: &mut egui::Ui) {
        let k = self.k;
        let mut acc = None;
        self.columna(ui, 760.0, |s, ui| {
            ui.add_space(8.0);
            ui.label(neg(tr("Ajustes"), 20.0));
            ui.add_space(6.0);
            let (nt, bg, st, af, up) = (s.prot.notify, s.prot.background, s.prot.autostart, s.prot.autofix, s.prot.updates);
            s.marco().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 0.0;
                for (i, t, d, on) in [
                    ("autostart", tr("Arrancar con Windows"), tr("Se copia a Archivos de programa y se inicia sin ventana."), st),
                    ("background", tr("Seguir vigilando al cerrar la ventana"), tr("Para volver a abrirla, pulsa el icono junto al reloj."), bg),
                    ("notify", tr("Avisos de Windows"), tr("Cuando una aplicación se conecta por primera vez, se desactiva una protección o hay una versión nueva."), nt),
                    ("autofix", tr("Reactivar las protecciones si Windows las quita"), tr("Se comprueba al arrancar y cada 6 horas."), af),
                    ("updates", tr("Buscar actualizaciones"), tr("Pregunta a GitHub al abrir la app y una vez al día. Te avisa, pero no instala nada."), up),
                ] {
                    if s.ajuste(ui, t, d, on) {
                        acc = Some(Acc::Pedir("setting", json!({"ID": i, "On": !on}), if on { tr("Desactivado") } else { tr("Activado") }.into()));
                    }
                }
                ui.horizontal(|ui| {
                    ui.set_height(56.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        // Cada idioma se escribe en el suyo, para encontrarlo sin entender el otro.
                        let l = [("", tr("Automático")), ("es", "Español"), ("en", "English")];
                        let act = l.iter().position(|x| x.0 == s.prot.lang).unwrap_or(0);
                        let mut i = act;
                        egui::ComboBox::from_id_salt("idioma").width(120.0).selected_text(l[act].1).show_ui(ui, |ui| {
                            for (j, x) in l.iter().enumerate() {
                                ui.selectable_value(&mut i, j, x.1);
                            }
                        });
                        if i != act {
                            acc = Some(Acc::Pedir("setting", json!({"ID": "lang", "Value": l[i].0}), String::new()));
                        }
                        ui.with_layout(Layout::top_down(Align::Min), |ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.add_space(9.0);
                            ui.label(RichText::new(tr("Idioma")).size(14.0));
                            ui.add(Label::new(RichText::new(tr("Automático usa el idioma de Windows.")).size(12.5).color(k.dim)).truncate());
                        });
                    });
                });
                if s.ajuste(ui, tr("Tema oscuro"), tr("Si lo apagas, la ventana usa fondo claro."), k.dark) {
                    s.k = if k.dark { CLARO } else { OSCURO };
                    s.estilo();
                    s.mapa = None;
                    ui.ctx().request_repaint();
                }
            });
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui.add_enabled(s.ocupado == 0, Button::new(tr("Comprobar las protecciones"))).clicked() {
                    s.pedir("check", Value::Null, Fin::Texto);
                }
                if ui.add_enabled(s.ocupado == 0, Button::new(tr("Buscar actualizaciones ahora"))).clicked() {
                    s.pedir("update", Value::Null, Fin::Texto);
                }
                if ui.button(tr("Exportar conexiones a CSV")).clicked() {
                    s.pedir("export", Value::Null, Fin::Exportado);
                }
            });
            ui.add_space(6.0);
            ui.small(RichText::new(trf!("Versión {}", s.s.version)).color(k.dim));
        });
        if let Some(a) = acc {
            self.hacer(a);
        }
    }

    // ---------- Mapa ----------

    fn mundo(&mut self, ui: &mut egui::Ui) {
        let k = self.k;
        self.cabecera(ui);
        let k2 = Color { escala: if self.trk { k.tele } else { k.escala }, ..k };
        let val = |z: &Zona| if self.trk { z.trk } else { z.down + z.up };
        let max = self.zonas.first().map_or(0, val).max(1) as f64;
        // Siete niveles de color: el mapa solo se vuelve a dibujar cuando un país cambia de nivel.
        let mut nivel = vec![0u8; 256];
        for z in self.zonas.iter().filter(|z| val(z) > 0) {
            nivel[z.i as usize] = (6.0 + (val(z) as f64 / max).log10() * 1.5).round().clamp(1.0, 6.0) as u8;
        }
        let r = ui.available_rect_before_wrap();
        let ancha = r.width() > 860.0;
        let ancha = ancha || self.pais.is_some();
        let wl = if self.pais.is_some() { 330.0 } else if ancha { 260.0 } else { 0.0 };
        let rm = Rect::from_min_max(r.min, pos2(r.right() - if ancha { wl + 8.0 } else { 0.0 }, r.bottom()));
        ui.painter().rect(rm, 4.0, k.pan, Stroke::new(1.0_f32, k.line), StrokeKind::Inside);
        let q = Rect::from_min_max(rm.min + vec2(12.0, 12.0), rm.max - vec2(12.0, 38.0));
        let resp = ui.interact(q, ui.id().with("mapa"), Sense::click_and_drag());
        let m = self.mapa.get_or_insert_with(mapa::Mapa::new);
        m.v.encajar(q.size());
        if let Some(p) = resp.hover_pos() {
            let f = ui.input(|i| i.zoom_delta() * (i.smooth_scroll_delta().y * 0.0045).exp());
            if f != 1.0 {
                m.v.acercar(f, [(p.x - q.left()) / q.width(), (p.y - q.top()) / q.height()]);
            }
        }
        if resp.dragged() {
            let d = resp.drag_delta();
            m.v.mover([d.x / q.width(), d.y / q.height()]);
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }
        let botones = Rect::from_min_max(pos2(rm.right() - 200.0, rm.bottom() - 32.0), rm.max - vec2(10.0, 4.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(botones).layout(Layout::right_to_left(Align::Center)), |ui| {
            let z = m.v.z;
            if ui.add_enabled(z < mapa::ZOOM_MAX, Button::new("+").min_size(vec2(26.0, 24.0))).on_hover_text(tr("Acercar")).clicked() {
                m.v.acercar(1.6, [0.5, 0.5]);
            }
            if ui.add_enabled(z > 1.0, Button::new("−").min_size(vec2(26.0, 24.0))).on_hover_text(tr("Alejar")).clicked() {
                m.v.acercar(1.0 / 1.6, [0.5, 0.5]);
            }
            if z > 1.0 && ui.button(tr("Ver todo")).clicked() {
                m.v.acercar(0.0, [0.5, 0.5]);
            }
        });
        let sobre = m.dibujar(ui, q, nivel, &k2, resp.hover_pos());
        ui.painter().text(pos2(rm.left() + 16.0, rm.bottom() - 16.0), Align2::LEFT_CENTER, if rm.width() > 760.0 { tr("Rueda: acercar. Arrastrar: mover. El país es el de registro de la IP; el servidor puede estar en otro.") } else { tr("Rueda: acercar. Arrastrar: mover.") }, FontId::proportional(12.0), k.dim);
        let mut abre = None;
        if let Some(i) = sobre {
            let t = match self.zonas.iter().find(|z| z.i == i) {
                Some(z) => {
                    let mut t = trf!("{}\nBajada {}\nSubida {}\nRastreadores {}", z.name, bytes(z.down), bytes(z.up), bytes(z.trk));
                    if !z.apps.is_empty() {
                        t += &trf!("\nAhora: {}", z.apps.iter().map(|a| a.n.as_str()).collect::<Vec<_>>().join(", "));
                    }
                    if resp.clicked() {
                        abre = Some(z.i);
                    }
                    t
                }
                None => trf!("{}\nSin tráfico", mapa::nombre(i)),
            };
            resp.on_hover_text_at_pointer(t);
        }
        if ancha {
            let rl = Rect::from_min_max(pos2(r.right() - wl, r.top()), r.max);
            if self.pais.is_some() {
                self.un_pais(ui, rl);
            } else {
            self.caja(ui, rl, Margin::symmetric(14, 10), |u| {
                self.titulo(u, tr("Países"), |_| {});
                u.small(RichText::new(tr("Pulsa uno para ver sus destinos")).color(k.dim));
                u.add_space(4.0);
                if self.zonas.is_empty() {
                    u.colored_label(k.dim, tr("Todavía no hay tráfico de este periodo."));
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
                            abre = Some(z.i);
                        }
                    }
                });
            });
            }
        }
        if abre.is_some() {
            self.pais = abre;
            self.ver_pais();
        }
    }

    /// Qué aplicaciones y destinos hay detrás de un país.
    fn un_pais(&mut self, ui: &mut egui::Ui, r: Rect) {
        let k = self.k;
        let (mut acc, mut fuera) = (None, ui.input(|i| i.key_pressed(egui::Key::Escape)));
        let i = self.pais.unwrap_or(0);
        self.caja(ui, r, Margin::symmetric(14, 10), |u| {
            self.titulo(u, mapa::nombre(i), |ui| {
                fuera |= ui.add(Button::new(RichText::new(tr("Ver todos los países")).color(k.down)).frame_when_inactive(false)).clicked();
            });
            if let Some(z) = self.zonas.iter().find(|z| z.i == i) {
                u.small(RichText::new(trf!("{} de bajada, {} de subida", bytes(z.down), bytes(z.up))).color(k.dim));
                u.add_space(4.0);
            }
            if self.destinos.is_empty() {
                u.colored_label(k.dim, if self.trk { tr("Ningún rastreador en este periodo.") } else { tr("Sin detalle de este periodo.") });
            }
            u.spacing_mut().item_spacing.y = 0.0;
            ScrollArea::vertical().auto_shrink([false, false]).id_salt("destinos").show_rows(u, 46.0, self.destinos.len(), |ui, ran| {
                for d in &self.destinos[ran] {
                    ui.horizontal(|ui| {
                        ui.set_height(46.0);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add_space(6.0);
                            if self.boton_bloqueo(ui, d.blocked) {
                                acc = Some((d.kind.clone(), d.dom.clone(), !d.blocked));
                            }
                            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.add_space(5.0);
                                ui.add(Label::new(RichText::new(&d.dom).color(if d.trk > 0 { k.tele } else { k.ink })).truncate()).on_hover_text(&d.dom);
                                ui.add(Label::new(RichText::new(format!("{}, {}", d.app, bytes(if self.trk { d.trk } else { d.v }))).size(12.0).color(k.dim)).truncate());
                            });
                        });
                    });
                }
            });
        });
        if let Some((a, b, on)) = acc {
            self.bloquear(&a, &b, on);
        } else if fuera {
            self.pais = None;
        }
    }
}
