//! Mapamundi. Se dibuja una sola vez en una imagen y solo se repite si cambia el tamaño, el
//! tema o el color de algún país. Al salir de la pestaña se libera.
//! Contornos: Natural Earth (dominio público), simplificados y proyectados de antemano.
use crate::{
    graficas::mezcla,
    ui::Color,
};
use egui::{pos2, vec2, Color32, ColorImage, Pos2, Rect, TextureHandle, TextureOptions, Vec2};

const DATOS: &[u8] = include_bytes!("../recursos/mapa.bin");
pub const PAISES: &str = include_str!("../motor/geo/paises.txt");
pub const ASPECTO: f32 = 2.300_284_6;

pub fn nombre(i: u8) -> &'static str {
    PAISES.lines().nth(i as usize).and_then(|l| l.split('\t').nth(1)).unwrap_or("")
}

struct Pais {
    id: u8,
    centro: [f32; 2],
    ini: usize, // posición de sus contornos en DATOS
    n: u16,
}

pub struct Mapa {
    paises: Vec<Pais>,
    img: Option<([usize; 2], bool, Vec<u8>, TextureHandle)>,
    pub veces: u32,
}

fn u(i: usize) -> u16 {
    u16::from_le_bytes([DATOS[i], DATOS[i + 1]])
}

impl Mapa {
    pub fn new() -> Self {
        let mut p = 2;
        let mut paises = Vec::with_capacity(u(0) as usize);
        for _ in 0..u(0) {
            let k = Pais { id: u(p) as u8, centro: [u(p + 2) as f32 / 65535.0, u(p + 4) as f32 / 65535.0], n: u(p + 6), ini: p + 8 };
            p += 8;
            for _ in 0..k.n {
                p += 2 + u(p) as usize * 4;
            }
            paises.push(k);
        }
        Self { paises, img: None, veces: 0 }
    }

    /// Recorre los lados de todos los contornos de un país, en coordenadas 0..1.
    fn lados(p: &Pais, mut f: impl FnMut([f32; 2], [f32; 2])) {
        let mut i = p.ini;
        for _ in 0..p.n {
            let n = u(i) as usize;
            i += 2;
            let q = |k: usize| [u(i + (k % n) * 4) as f32 / 65535.0, u(i + (k % n) * 4 + 2) as f32 / 65535.0];
            for k in 0..n {
                f(q(k), q(k + 1));
            }
            i += n * 4;
        }
    }

    fn pintar(&mut self, w: usize, h: usize, nivel: &[u8], k: &Color) -> ColorImage {
        self.veces += 1;
        let mut img = ColorImage::filled([w, h], k.pan);
        let tierra = mezcla(k.pan, k.dim, if k.dark { 0.24 } else { 0.2 });
        let mut acc: Vec<f32> = vec![];
        for p in &self.paises {
            if p.n == 0 {
                continue;
            }
            let (mut a, mut b) = ([f32::MAX; 2], [0f32; 2]);
            Self::lados(p, |q, _| {
                for e in 0..2 {
                    a[e] = a[e].min(q[e]);
                    b[e] = b[e].max(q[e]);
                }
            });
            let (x0, y0) = ((a[0] * w as f32) as usize, (a[1] * h as f32) as usize);
            let (cw, ch) = (((b[0] * w as f32).ceil() as usize).min(w) - x0 + 2, ((b[1] * h as f32).ceil() as usize).min(h) - y0 + 1);
            acc.clear();
            acc.resize(cw * ch + 2, 0.0);
            Self::lados(p, |q, r| {
                let t = |z: [f32; 2]| [z[0] * w as f32 - x0 as f32, z[1] * h as f32 - y0 as f32];
                trazo(&mut acc, cw, ch, t(q), t(r));
            });
            let n = nivel[p.id as usize];
            let c = if n == 0 { tierra } else { mezcla(tierra, k.escala, n as f32 / 6.0) };
            for y in 0..ch.min(h - y0) {
                let mut s = 0.0;
                for x in 0..cw {
                    s += acc[y * cw + x];
                    let v = s.abs().min(1.0);
                    if v > 0.004 && x0 + x < w {
                        let d = &mut img.pixels[(y0 + y) * w + x0 + x];
                        *d = mezcla(*d, c, v);
                    }
                }
            }
        }
        // Fronteras
        for p in &self.paises {
            Self::lados(p, |q, r| {
                let (a, b) = ([q[0] * w as f32, q[1] * h as f32], [r[0] * w as f32, r[1] * h as f32]);
                let l = (a[0] - b[0]).hypot(a[1] - b[1]);
                if l > w as f32 * 0.2 {
                    return;
                }
                let n = (l * 1.4).ceil().max(1.0);
                for i in 0..n as usize {
                    let t = i as f32 / n;
                    let (x, y) = (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t);
                    if x >= 0.0 && y >= 0.0 && (x as usize) < w && (y as usize) < h {
                        let d = &mut img.pixels[y as usize * w + x as usize];
                        *d = mezcla(*d, k.pan, 0.34);
                    }
                }
            });
        }
        img
    }

    pub fn liberar(&mut self) {
        self.img = None;
    }

    /// Dibuja el mapa y devuelve el país que hay bajo el ratón.
    pub fn dibujar(&mut self, ui: &egui::Ui, r: Rect, nivel: Vec<u8>, k: &Color, raton: Option<Pos2>) -> Option<u8> {
        let e = ui.ctx().pixels_per_point();
        let t = [(r.width() * e) as usize, (r.height() * e) as usize];
        if t[0] < 50 || t[1] < 20 {
            return None;
        }
        if self.img.as_ref().is_none_or(|i| i.0 != t || i.1 != k.dark || i.2 != nivel) {
            let im = self.pintar(t[0], t[1], &nivel, k);
            let h = ui.ctx().load_texture("mapa", im, TextureOptions::NEAREST);
            self.img = Some((t, k.dark, nivel, h));
        }
        let (_, _, nivel, tex) = self.img.as_ref().unwrap();
        let p = ui.painter();
        p.image(tex.id(), Rect::from_min_size(r.min, vec2(t[0] as f32, t[1] as f32) / e), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        let en = |c: [f32; 2]| r.min + Vec2::new(c[0] * r.width(), c[1] * r.height());
        // Países demasiado pequeños para verse en el mapa (Singapur, Malta…): un punto.
        let mut sobre = None;
        for x in self.paises.iter().filter(|x| x.n == 0 && nivel[x.id as usize] > 0) {
            let c = en(x.centro);
            p.circle(c, 4.0, mezcla(k.pan, k.escala, 0.4 + 0.1 * nivel[x.id as usize] as f32), egui::Stroke::new(1.0_f32, k.pan));
            if raton.is_some_and(|m| m.distance(c) < 7.0) {
                sobre = Some(x.id);
            }
        }
        let m = raton.filter(|m| r.contains(*m))?;
        if sobre.is_some() {
            return sobre;
        }
        let q = [(m.x - r.left()) / r.width(), (m.y - r.top()) / r.height()];
        for x in &self.paises {
            let mut d = false;
            Self::lados(x, |a, b| {
                if (a[1] > q[1]) != (b[1] > q[1]) && q[0] < (b[0] - a[0]) * (q[1] - a[1]) / (b[1] - a[1]) + a[0] {
                    d = !d;
                }
            });
            if d {
                // Contorno resaltado: solo del país señalado.
                Self::lados(x, |a, b| {
                    if (a[0] - b[0]).abs() < 0.2 {
                        p.line_segment([en(a), en(b)], egui::Stroke::new(1.2_f32, k.ink));
                    }
                });
                return Some(x.id);
            }
        }
        None
    }
}

/// Acumula el área con signo de un lado (relleno con bordes suaves, sin librerías).
fn trazo(acc: &mut [f32], w: usize, h: usize, a: [f32; 2], b: [f32; 2]) {
    if a[1] == b[1] {
        return;
    }
    let (d, p, q) = if a[1] < b[1] { (1.0, a, b) } else { (-1.0, b, a) };
    let dx = (q[0] - p[0]) / (q[1] - p[1]);
    let mut x = p[0];
    if p[1] < 0.0 {
        x -= p[1] * dx;
    }
    for y in p[1].max(0.0) as usize..h.min(q[1].ceil() as usize) {
        let l = y * w;
        let dy = ((y + 1) as f32).min(q[1]) - (y as f32).max(p[1]);
        let xs = x + dx * dy;
        let v = d * dy;
        let (x0, x1) = if x < xs { (x, xs) } else { (xs, x) };
        let (f0, c1) = (x0.floor(), x1.ceil());
        let (i, j) = (f0 as usize, c1 as usize);
        if j <= i + 1 {
            let m = 0.5 * (x + xs) - f0;
            acc[l + i] += v - v * m;
            acc[l + i + 1] += v * m;
        } else {
            let s = 1.0 / (x1 - x0);
            let g = x0 - f0;
            let a0 = 0.5 * s * (1.0 - g) * (1.0 - g);
            let g1 = x1 - c1 + 1.0;
            let am = 0.5 * s * g1 * g1;
            acc[l + i] += v * a0;
            if j == i + 2 {
                acc[l + i + 1] += v * (1.0 - a0 - am);
            } else {
                let a1 = s * (1.5 - g);
                acc[l + i + 1] += v * (a1 - a0);
                for z in i + 2..j - 1 {
                    acc[l + z] += v * s;
                }
                let a2 = a1 + (j as f32 - i as f32 - 3.0) * s;
                acc[l + j - 1] += v * (1.0 - a2 - am);
            }
            acc[l + j] += v * am;
        }
        x = xs;
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn relleno_exacto() {
        let mut a = vec![0.0; 8 * 8 + 2];
        let q = [[1.5, 1.0], [5.5, 1.0], [5.5, 4.0], [1.5, 4.0]];
        for i in 0..4 {
            trazo(&mut a, 8, 8, q[i], q[(i + 1) % 4]);
        }
        let f: Vec<f32> = a[16..24].iter().scan(0.0, |s, v| { *s += v; Some(f32::abs(*s)) }).collect();
        assert_eq!(f, [0.0, 0.5, 1.0, 1.0, 1.0, 0.5, 0.0, 0.0]);
    }
    #[test]
    fn datos_validos() {
        let m = Mapa::new();
        assert!(m.paises.len() > 200 && m.paises.iter().filter(|p| p.n > 0).count() > 170);
        assert_eq!(nombre(m.paises.iter().find(|p| nombre(p.id) == "España").unwrap().id), "España");
    }
}
