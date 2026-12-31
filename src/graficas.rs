//! Gráficas del panel. Las líneas y barras son de egui_plot y el reparto por empresas usa
//! el crate treemap; el diagrama de flujo se coloca aquí con curvas de Bézier de egui.
use crate::{
    motor::{Hist, Snap, Week},
    ui::{bytes, ps, rastreador, Color},
};
use egui::{epaint::CubicBezierShape, pos2, vec2, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Ui};
use egui_plot::{Bar, BarChart, GridMark, HLine, Legend, Line, Plot, PlotBounds, PlotPoints};
use std::collections::{HashMap, HashSet};

pub fn alfa(c: Color32, a: f32) -> Color32 {
    c.gamma_multiply(a)
}
pub fn mezcla(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}
fn hora(t: f64, tz: i64) -> String {
    let s = (t as i64 + tz).rem_euclid(86400);
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// Un punto por cada par de píxeles como mucho, conservando los picos.
fn reducir(v: impl Iterator<Item = [f64; 2]>, n: usize, max: usize) -> Vec<[f64; 2]> {
    let k = n.div_ceil(max.max(1)).max(1);
    let mut o: Vec<[f64; 2]> = Vec::with_capacity(n / k + 1);
    for (i, p) in v.enumerate() {
        if i % k == 0 {
            o.push(p);
        } else if let Some(u) = o.last_mut() {
            u[1] = u[1].max(p[1]);
        }
    }
    o
}

pub fn linea(ui: &mut Ui, id: &str, nombre: &str, hist: &[[f64; 4]], col: usize, rango: f64, c: Color32, s: &Snap, k: &Color) {
    let fin = s.t as f64 / 1000.0;
    let ini = hist.partition_point(|p| p[0] < fin - rango - 2.0);
    let h = &hist[ini..];
    let pts = reducir(h.iter().map(|p| [p[0] - fin, p[col]]), h.len(), (ui.available_width() / 2.0) as usize);
    let max = pts.iter().fold(1000.0f64, |m, p| m.max(p[1])) * 1.06;
    let (tz, nom) = (s.tz, nombre.to_string());
    Plot::new(id.to_owned())
        .show_axes(false)
        .show_grid(false)
        .show_background(false)
        .allow_drag(false)
        .allow_zoom(false)
        .allow_scroll(false)
        .allow_boxed_zoom(false)
        .allow_double_click_reset(false)
        .set_margin_fraction(vec2(0.0, 0.0))
        .cursor_color(k.dim)
        .label_formatter(move |_, v| format!("{}\n{nom} {}", hora(fin + v.x, tz), ps(v.y.max(0.0) as u64)))
        .show(ui, |p| {
            p.set_plot_bounds(PlotBounds::from_min_max([-rango, 0.0], [0.0, max]));
            for f in [0.0, 0.5, 0.995] {
                p.hline(HLine::new("", max * f).stroke(Stroke::new(1.0_f32, k.line)).allow_hover(false));
            }
            p.line(Line::new(nombre, PlotPoints::from(pts)).color(c).width(1.5).fill(0.0).fill_alpha(0.14));
        });
}

pub fn barras(ui: &mut Ui, h: &Hist, k: &Color) {
    let etq: Vec<String> = h.bars.iter().map(|b| b.l.clone()).collect();
    let n = h.bars.len();
    let paso = n.div_ceil(12);
    let datos: Vec<_> = h.bars.iter().map(|b| (b.l.clone(), b.down, b.up, b.trk, b.cut)).collect();
    ui.visuals_mut().override_text_color = Some(k.dim);
    let r = Plot::new("historial")
        .allow_drag(false)
        .allow_zoom(false)
        .allow_scroll(false)
        .allow_boxed_zoom(false)
        .show_background(false)
        .show_x(false)
        .show_y(false)
        .legend(Legend::default().background_alpha(0.0))
        .show_grid([false, true])
        .y_axis_min_width(64.0)
        .y_axis_formatter(|m: GridMark, _| if m.value < 0.0 { String::new() } else { bytes(m.value as u64) })
        .x_grid_spacer(move |_| (0..n).filter(|i| (n - 1 - i) % paso == 0).map(|i| GridMark { value: i as f64, step_size: paso as f64 }).collect())
        .x_axis_formatter(move |m: GridMark, _| etq.get(m.value.round() as usize).cloned().unwrap_or_default())
        .show(ui, |p| {
            let max = h.bars.iter().map(|b| b.down + b.up).max().unwrap_or(0).max(1000) as f64;
            p.set_plot_bounds(PlotBounds::from_min_max([-0.6, 0.0], [n as f64 - 0.4, max * 1.1]));
            let abajo = BarChart::new("Bajada", h.bars.iter().enumerate().map(|(i, b)| Bar::new(i as f64, b.down as f64).width(0.62).fill(k.down).stroke(Stroke::NONE)).collect()).color(k.down).allow_hover(false);
            let arriba = BarChart::new("Subida", h.bars.iter().enumerate().map(|(i, b)| Bar::new(i as f64, b.up as f64).width(0.62).fill(k.up).stroke(Stroke::NONE)).collect()).color(k.up).allow_hover(false).stack_on(&[&abajo]);
            p.bar_chart(abajo);
            p.bar_chart(arriba);
            p.pointer_coordinate().map(|c| c.x.round() as i64)
        });
    if let Some(i) = r.inner.filter(|i| *i >= 0 && (*i as usize) < n) {
        let (l, d, u, t, c) = &datos[i as usize];
        r.response.on_hover_text_at_pointer(format!("{l}\nBajada {}\nSubida {}\nRastreadores {}\nBloqueados {c}", bytes(*d), bytes(*u), bytes(*t)));
    }
}

pub fn calor(ui: &mut Ui, w: &Week, k: &Color) {
    let (r, resp) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
    if w.days.len() != 7 || w.cells.len() != 168 {
        return;
    }
    let p = ui.painter_at(r);
    let area = Rect::from_min_max(r.min + vec2(48.0, 0.0), r.max - vec2(0.0, 18.0));
    let (cw, ch) = (area.width() / 24.0, area.height() / 7.0);
    let max = (*w.cells.iter().max().unwrap() as f32).max(1.0).sqrt();
    let f = FontId::proportional(11.0);
    for (y, d) in w.days.iter().enumerate() {
        p.text(pos2(area.left() - 8.0, area.top() + ch * (y as f32 + 0.5)), Align2::RIGHT_CENTER, d, f.clone(), k.dim);
        for x in 0..24 {
            let v = (w.cells[y * 24 + x] as f32).sqrt() / max;
            let c = if v == 0.0 { mezcla(k.pan, k.dim, 0.13) } else { mezcla(k.pan, k.tele, 0.22 + 0.78 * v) };
            p.rect_filled(Rect::from_min_size(area.min + vec2(x as f32 * cw, y as f32 * ch), vec2(cw - 2.0, ch - 2.0)), 1.0, c);
        }
    }
    for x in (0..24).step_by(4) {
        p.text(pos2(area.left() + cw * (x as f32 + 0.5), r.bottom()), Align2::CENTER_BOTTOM, format!("{x} h"), f.clone(), k.dim);
    }
    if let Some(m) = resp.hover_pos().filter(|m| area.contains(*m)) {
        let (x, y) = ((((m.x - area.left()) / cw) as usize).min(23), (((m.y - area.top()) / ch) as usize).min(6));
        resp.on_hover_text_at_pointer(format!("{}, de {x}:00 a {}:00\nA rastreadores {}", w.days[y], x + 1, bytes(w.cells[y * 24 + x])));
    }
}

/// Devuelve la empresa pulsada.
pub fn empresas(ui: &mut Ui, w: &Week, k: &Color) -> Option<String> {
    use treemap::{MapItem, Mappable, TreemapLayout};
    let (r, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click());
    let p = ui.painter_at(r);
    if w.owners.is_empty() {
        p.text(r.center(), Align2::CENTER_CENTER, "Ningún rastreador detectado todavía", FontId::proportional(13.0), k.dim);
        return None;
    }
    let mut it: Vec<MapItem> = w.owners.iter().map(|o| MapItem::with_size(o.v as f64)).collect();
    TreemapLayout::new().layout_items(&mut it, treemap::Rect::from_points(0.0, 0.0, r.width() as f64, r.height() as f64));
    let max = w.owners.iter().map(|o| o.v).max().unwrap_or(1) as f32;
    let mut sel = None;
    for (o, i) in w.owners.iter().zip(&it) {
        let b = i.bounds();
        let q = Rect::from_min_size(r.min + vec2(b.x as f32, b.y as f32), vec2((b.w as f32 - 2.0).max(0.0), (b.h as f32 - 2.0).max(0.0)));
        let t = (o.v as f32 / max).powf(0.6);
        p.rect_filled(q, 1.0, mezcla(k.pan, k.tele, if k.dark { 0.25 + 0.37 * t } else { 0.3 + 0.45 * t }));
        if q.width() > 46.0 && q.height() > 34.0 {
            let c = p.with_clip_rect(q.shrink(3.0));
            c.text(q.center() - vec2(0.0, 8.0), Align2::CENTER_CENTER, &o.n, FontId::proportional(12.0), k.ink);
            c.text(q.center() + vec2(0.0, 8.0), Align2::CENTER_CENTER, bytes(o.v), FontId::proportional(12.0), k.ink);
        }
        if resp.hover_pos().is_some_and(|m| q.contains(m)) {
            sel = Some(o);
        }
    }
    let o = sel?;
    let c = resp.clicked();
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text_at_pointer(format!("{}  {}", o.n, bytes(o.v)));
    (c && o.n != "Otras").then(|| o.n.clone())
}

pub fn lista(ui: &mut Ui, l: &[crate::motor::Par], c: Color32, vacio: &str, k: &Color) {
    if l.is_empty() {
        ui.colored_label(k.dim, vacio);
        return;
    }
    let max = l[0].v.max(1) as f32;
    for x in l {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 25.0), Sense::hover());
        let p = ui.painter_at(r);
        p.with_clip_rect(Rect::from_min_max(r.min, pos2(r.left() + 200.0, r.bottom()))).text(r.left_center(), Align2::LEFT_CENTER, &x.n, FontId::proportional(13.0), k.ink);
        let w = (r.width() - 290.0).max(20.0) * x.v as f32 / max;
        p.rect_filled(Rect::from_min_size(pos2(r.left() + 212.0, r.center().y - 4.0), vec2(w.max(2.0), 8.0)), 0.0, c);
        p.text(pos2(r.left() + 220.0 + w, r.center().y), Align2::LEFT_CENTER, bytes(x.v), FontId::proportional(12.0), k.dim);
    }
}

// ---------- Diagrama de flujo ----------

#[derive(Default)]
struct Lazo {
    app: String,
    nombre: String,
    dst: String,
    cat: char, // n normal, t rastreador, l red local, x bloqueado
    q: String,
    d: f32,
    u: f32,
    nd: f32,
    nu: f32,
    at: i64,
    det: Vec<String>,
}
#[derive(Default)]
pub struct Flujo {
    l: HashMap<String, Lazo>,
    orden: HashMap<String, usize>,
}
pub enum Pulsado {
    App(String),
    Destino(char, String),
}

pub fn base(d: &str) -> &str {
    if d.parse::<std::net::IpAddr>().is_ok() {
        return d;
    }
    let p: Vec<&str> = d.split('.').collect();
    if p.len() < 3 {
        return d;
    }
    let n = p.len();
    let k = if p[n - 1].len() == 2 && ["com", "co", "org", "net", "gob", "ac", "edu"].contains(&p[n - 2]) { 3 } else { 2 };
    &d[d.len() - (p[n - k..].iter().map(|x| x.len()).sum::<usize>() + k - 1)..]
}

struct Nodo {
    nombre: String,
    lado: usize,
    grupo: u8,
    ord: usize,
    peso: f32,
    cat: char,
    q: String,
    app: String,
    y: f32,
    h: f32,
    usado: f32,
    lazos: Vec<usize>,
}

impl Flujo {
    pub fn tick(&mut self, s: &Snap) {
        for l in self.l.values_mut() {
            l.nd = 0.0;
            l.nu = 0.0;
        }
        let une = |m: &mut HashMap<String, Lazo>, a: &crate::motor::App, dst: &str, cat: char, q: &str, d: u64, u: u64, det: &str| {
            let l = m.entry(format!("{}\n{cat}{dst}", a.id)).or_insert_with(|| Lazo { app: a.id.clone(), dst: dst.into(), cat, q: q.into(), d: d as f32, u: u as f32, ..Default::default() });
            l.nombre.clone_from(&a.name);
            l.at = s.t;
            l.nd += d as f32;
            l.nu += u as f32;
            if l.det.len() < 6 && !l.det.iter().any(|x| x == det) {
                l.det.push(det.into());
            }
        };
        let apps: HashMap<&str, &crate::motor::App> = s.apps.iter().map(|a| (a.id.as_str(), a)).collect();
        for f in &s.flows {
            let Some(a) = apps.get(f.app.as_str()).filter(|a| !a.blocked) else { continue };
            let h = if f.dom.is_empty() { &f.ip } else { &f.dom };
            let (n, c) = if f.cat == "lan" { ("Red local", 'l') } else if rastreador(&f.cat) { (f.owner.as_str(), 't') } else { (base(h), 'n') };
            une(&mut self.l, a, n, c, if c == 'l' { "" } else { n }, f.rd, f.ru, h);
        }
        for c in &s.cuts {
            for n in &c.apps {
                if let Some(a) = s.apps.iter().find(|a| a.name == *n) {
                    une(&mut self.l, a, "Bloqueado", 'x', "", 0, 0, &c.dom);
                }
            }
        }
        for a in s.apps.iter().filter(|a| a.blocked) {
            une(&mut self.l, a, "Bloqueado", 'x', "", 0, 0, "Toda la aplicación");
        }
        self.l.retain(|_, l| s.t - l.at < 9000);
        for l in self.l.values_mut() {
            l.d = l.d * 0.7 + l.nd * 0.3;
            l.u = l.u * 0.7 + l.nu * 0.3;
        }
    }

    pub fn dibujar(&mut self, ui: &mut Ui, k: &Color, vacio: &str) -> Option<Pulsado> {
        let (r, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click());
        let p = ui.painter_at(r);
        if self.l.is_empty() {
            p.text(r.center(), Align2::CENTER_CENTER, vacio, FontId::proportional(13.0), k.dim);
            return None;
        }
        // El grosor va comprimido para que un rastreador de pocos KB no desaparezca junto a una descarga.
        let peso = |l: &Lazo| (l.d + l.u).powf(0.38).max(if l.cat == 'x' { 12.0 } else { 5.0 });
        let mut claves: Vec<&String> = self.l.keys().collect();
        claves.sort();
        let lz: Vec<&Lazo> = claves.iter().map(|c| &self.l[*c]).collect();
        let filas = ((r.height() / 25.0) as usize).clamp(4, 14);
        let elige = |id: &dyn Fn(&Lazo) -> String, n: usize| -> HashSet<String> {
            let mut m: HashMap<String, f32> = HashMap::new();
            for l in &lz {
                *m.entry(id(l)).or_default() += peso(l) + if l.cat == 'x' { 1e6 } else if l.cat == 't' { 1e4 } else { 0.0 };
            }
            let mut v: Vec<_> = m.into_iter().collect();
            v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
            v.into_iter().take(n).map(|x| x.0).collect()
        };
        let ida = |l: &Lazo| l.app.clone();
        let idd = |l: &Lazo| format!("{}{}", l.cat, l.dst);
        let (sa, sd) = (elige(&ida, filas), elige(&idd, filas));
        let mut ns: Vec<Nodo> = vec![];
        let mut ix: HashMap<(usize, String), usize> = HashMap::new();
        let mut es: Vec<(usize, usize, f32, char, Vec<usize>)> = vec![];
        for (i, l) in lz.iter().enumerate() {
            let (ia, id) = (sa.contains(&ida(l)), sd.contains(&idd(l)));
            let mut nodo = |lado: usize, dentro: bool, id: String, nombre: &str, grupo: u8| -> usize {
                let id = if dentro { id } else { "*".into() };
                let n = *ix.entry((lado, id.clone())).or_insert_with(|| {
                    let s = self.orden.len();
                    let ord = *self.orden.entry(format!("{lado}{id}")).or_insert(s);
                    ns.push(Nodo { nombre: nombre.into(), lado, grupo, ord, peso: 0.0, cat: l.cat, q: String::new(), app: String::new(), y: 0.0, h: 0.0, usado: 0.0, lazos: vec![] });
                    ns.len() - 1
                });
                ns[n].peso += peso(l);
                ns[n].lazos.push(i);
                n
            };
            let a = nodo(0, ia, ida(l), if ia { &l.nombre } else { "Otras aplicaciones" }, if ia { 0 } else { 9 });
            let d = nodo(1, id, idd(l), if id { &l.dst } else { "Otros destinos" }, if l.cat == 'x' { 4 } else if !id { 3 } else if l.cat == 't' { 2 } else { 1 });
            if ia {
                ns[a].app = l.app.clone();
            }
            if id {
                ns[d].q = l.q.clone();
            }
            match es.iter_mut().find(|e| e.0 == a && e.1 == d) {
                Some(e) => {
                    e.2 += peso(l);
                    e.4.push(i);
                }
                None => es.push((a, d, peso(l), l.cat, vec![i])),
            }
        }
        let hueco = 9.0;
        let esc = (0..2)
            .map(|l| {
                let v: Vec<_> = ns.iter().filter(|n| n.lado == l).collect();
                (r.height() - 12.0 - hueco * (v.len() as f32 - 1.0)) / v.iter().map(|n| n.peso).sum::<f32>()
            })
            .fold(f32::MAX, f32::min)
            .max(0.01);
        for lado in 0..2 {
            let mut v: Vec<usize> = (0..ns.len()).filter(|i| ns[*i].lado == lado).collect();
            v.sort_by_key(|i| (ns[*i].grupo, ns[*i].ord));
            let mut y = r.top() + 6.0;
            // Etiquetas a 15 px como mínimo aunque la barra sea fina.
            let extra: f32 = v.iter().map(|i| (15.0 - ns[*i].peso * esc - hueco).max(0.0)).sum();
            let libre = r.height() - 12.0 - v.iter().map(|i| ns[*i].peso * esc).sum::<f32>() - hueco * (v.len() as f32 - 1.0);
            let f = if extra > 0.0 { (libre / extra).clamp(0.0, 1.0) } else { 0.0 };
            for i in v {
                let h = ns[i].peso * esc;
                let m = (15.0 - h - hueco).max(0.0) * f;
                ns[i].y = y + m / 2.0;
                ns[i].h = h.max(1.5);
                y += h + hueco + m;
            }
        }
        let color = |c: char| match c {
            'x' => k.cut,
            't' => k.tele,
            'l' => k.dim,
            _ => k.down,
        };
        let marg = (r.width() * 0.24).clamp(90.0, 150.0);
        let (x0, x1) = (r.left() + marg, r.right() - marg);
        let raton = resp.hover_pos();
        let sobre = raton.and_then(|m| ns.iter().position(|n| m.y >= n.y - 6.0 && m.y <= n.y + n.h + 6.0 && if n.lado == 0 { m.x < x0 + 6.0 } else { m.x > x1 - 6.0 }));
        let mut pos = vec![(0.0f32, 0.0f32); es.len()];
        for lado in 0..2 {
            let mut o: Vec<usize> = (0..es.len()).collect();
            o.sort_by(|a, b| {
                let y = |e: usize| if lado == 0 { ns[es[e].1].y } else { ns[es[e].0].y };
                y(*a).total_cmp(&y(*b))
            });
            for e in o {
                let n = if lado == 0 { es[e].0 } else { es[e].1 };
                let c = ns[n].y + ns[n].usado + es[e].2 * esc / 2.0;
                ns[n].usado += es[e].2 * esc;
                if lado == 0 { pos[e].0 = c } else { pos[e].1 = c }
            }
        }
        let mut dentro: Option<usize> = None;
        for (i, e) in es.iter().enumerate() {
            let (y0, y1) = pos[i];
            let g = (e.2 * esc).max(1.2);
            let t = |t: f32| y0 + (y1 - y0) * (3.0 * t * t - 2.0 * t * t * t);
            if let Some(m) = raton.filter(|m| sobre.is_none() && m.x > x0 + 6.0 && m.x < x1 - 6.0) {
                // x de la curva con tangentes horizontales: se invierte por bisección.
                let q = (m.x - x0) / (x1 - x0);
                let (mut a, mut b) = (0.0f32, 1.0f32);
                for _ in 0..18 {
                    let c = (a + b) / 2.0;
                    if 1.5 * c * (1.0 - c) * (1.0 - c) + 1.5 * c * c * (1.0 - c) + c * c * c < q { a = c } else { b = c }
                }
                if (t(a) - m.y).abs() <= (g / 2.0).max(4.0) {
                    dentro = Some(i);
                }
            }
        }
        for (i, e) in es.iter().enumerate() {
            let act = dentro == Some(i) || sobre.is_some_and(|n| e.0 == n || e.1 == n);
            let hay = dentro.is_some() || sobre.is_some();
            let a = if act { 0.6 } else if hay { 0.12 } else if matches!(e.3, 'n' | 'l') { if k.dark { 0.3 } else { 0.22 } } else { 0.45 };
            let ((y0, y1), m) = (pos[i], (x1 - x0) / 2.0);
            p.add(CubicBezierShape::from_points_stroke(
                [pos2(x0 + 6.0, y0), pos2(x0 + m, y0), pos2(x1 - m, y1), pos2(x1 - 6.0, y1)],
                false,
                Color32::TRANSPARENT,
                Stroke::new((e.2 * esc).max(1.2), alfa(color(e.3), a)),
            ));
        }
        for n in &ns {
            let x = if n.lado == 0 { x0 } else { x1 - 6.0 };
            p.rect_filled(Rect::from_min_size(Pos2::new(x, n.y), vec2(6.0, n.h)), 0.0, if n.lado == 0 { k.dim } else { color(n.cat) });
            let (al, tx, ancho) = if n.lado == 0 { (Align2::RIGHT_CENTER, x - 7.0, marg - 8.0) } else { (Align2::LEFT_CENTER, x + 13.0, marg - 8.0) };
            let max = (ancho / 6.6) as usize;
            let t: String = if n.nombre.chars().count() > max { n.nombre.chars().take(max.saturating_sub(1)).chain(['…']).collect() } else { n.nombre.clone() };
            p.text(pos2(tx, n.y + n.h / 2.0), al, t, FontId::proportional(12.0), k.ink);
        }
        let tip = |tit: String, v: &[usize]| {
            let (d, u) = v.iter().fold((0.0, 0.0), |s, i| (s.0 + lz[*i].d, s.1 + lz[*i].u));
            let mut t = tit;
            if v.iter().all(|i| lz[*i].cat == 'x') {
                t += "\nSin salida a internet";
            } else {
                t += &format!("\nBajada {}\nSubida {}", ps(d as u64), ps(u as u64));
            }
            let mut vistos = vec![];
            for x in v.iter().flat_map(|i| &lz[*i].det) {
                if vistos.len() < 6 && !vistos.contains(&x) {
                    vistos.push(x);
                    t += &format!("\n{x}");
                }
            }
            t
        };
        let clic = resp.clicked();
        if let Some(n) = sobre.map(|i| &ns[i]) {
            resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text_at_pointer(tip(n.nombre.clone(), &n.lazos));
            if clic {
                return if n.lado == 0 { (!n.app.is_empty()).then(|| Pulsado::App(n.app.clone())) } else { Some(Pulsado::Destino(n.cat, n.q.clone())) };
            }
        } else if let Some(e) = dentro.map(|i| &es[i]) {
            resp.on_hover_text_at_pointer(tip(format!("{} con {}", ns[e.0].nombre, ns[e.1].nombre), &e.4));
        }
        None
    }
}
