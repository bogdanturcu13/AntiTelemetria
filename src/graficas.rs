//! Gráficas. Las líneas y barras son de egui_plot.
use crate::{
    idioma::tr,
    motor::{Hist, Snap},
    trf,
    ui::{bytes, ps, Color},
};
use egui::{pos2, vec2, Align2, Color32, FontId, Rect, Sense, Stroke, Ui};
use egui_plot::{Bar, BarChart, GridMark, HLine, Legend, Line, Plot, PlotBounds, PlotPoints};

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
        .min_size(vec2(20.0, 20.0))
        .cursor_color(k.dim)
        .label_formatter(move |_, v| format!("{}\n{nom} {}", hora(fin + v.x, tz), ps(v.y.max(0.0) as u64)))
        .show(ui, |p| {
            p.set_plot_bounds(PlotBounds::from_min_max([-rango, 0.0], [0.0, max]));
            for f in [0.0, 0.5, 0.995] {
                p.hline(HLine::new("", max * f).stroke(Stroke::new(1.0_f32, k.line)).allow_hover(false));
            }
            p.line(Line::new(nombre, PlotPoints::from(pts)).color(c).width(1.5_f32).fill(0.0_f32).fill_alpha(0.14_f32));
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
            let abajo = BarChart::new(tr("Bajada"), h.bars.iter().enumerate().map(|(i, b)| Bar::new(i as f64, b.down as f64).width(0.62).fill(k.down).stroke(Stroke::NONE)).collect()).color(k.down).allow_hover(false);
            let arriba = BarChart::new(tr("Subida"), h.bars.iter().enumerate().map(|(i, b)| Bar::new(i as f64, b.up as f64).width(0.62).fill(k.up).stroke(Stroke::NONE)).collect()).color(k.up).allow_hover(false).stack_on(&[&abajo]);
            p.bar_chart(abajo);
            p.bar_chart(arriba);
            p.pointer_coordinate().map(|c| c.x.round() as i64)
        });
    if let Some(i) = r.inner.filter(|i| *i >= 0 && (*i as usize) < n) {
        let (l, d, u, t, c) = &datos[i as usize];
        r.response.on_hover_text_at_pointer(trf!("{}\nBajada {}\nSubida {}\nRastreadores {}\nBloqueados {}", l, bytes(*d), bytes(*u), bytes(*t), c));
    }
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
