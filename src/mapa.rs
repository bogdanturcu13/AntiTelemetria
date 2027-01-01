//! Mapamundi. Se dibuja una sola vez en una imagen y solo se repite si cambia el tamaño, el
//! encuadre, el tema o el color de algún país. Al salir de la pestaña se libera.
//! Contornos: Natural Earth (dominio público), simplificados y proyectados de antemano.
use crate::{
    graficas::mezcla,
    ui::Color,
};
use egui::{pos2, vec2, Color32, ColorImage, Pos2, Rect, TextureHandle, TextureOptions, Vec2};

const DATOS: &[u8] = include_bytes!("../recursos/mapa.bin");
pub const PAISES: &str = include_str!("../motor/geo/paises.txt");
const ASPECTO: f32 = 2.300_284_6;

pub fn nombre(i: u8) -> &'static str {
    PAISES.lines().nth(i as usize).and_then(|l| l.split('\t').nth(1 + crate::idioma::ingles() as usize)).unwrap_or("")
}

struct Pais {
    id: u8,
    centro: [f32; 2],
    caja: [f32; 4], // izquierda, arriba, derecha, abajo
    talla: f32,     // tamaño de su contorno mayor
    ini: usize, // posición de sus contornos en DATOS
    n: u16,
}

pub const ZOOM_MAX: f32 = 24.0;

/// Parte del mundo que se ve: aumento, esquina superior izquierda (el mundo va de 0 a 1) y
/// cuántas veces cabe el mundo entero en el recuadro, a lo ancho y a lo alto.
#[derive(Clone, Copy, PartialEq)]
pub struct Encuadre {
    pub z: f32,
    o: [f32; 2],
    s: [f32; 2],
}

impl Encuadre {
    const TODO: Self = Self { z: 1.0, o: [0.0; 2], s: [1.0; 2] };

    fn ajustar(&mut self) {
        for e in 0..2 {
            // El hueco de cada borde nunca supera al que hay con el mapa entero, que queda centrado.
            let hueco = (self.s[e] - 1.0) / 2.0 / self.z;
            self.o[e] = self.o[e].clamp(-hueco, 1.0 - 1.0 / self.z - hueco);
        }
    }
    /// Adapta el encuadre a un recuadro de ese tamaño.
    pub fn encajar(&mut self, t: Vec2) {
        let w = t.x.min(t.y * ASPECTO);
        self.s = [t.x / w, t.y * ASPECTO / w];
        self.ajustar();
    }
    /// Acerca o aleja sin mover el punto `p` (0..1 dentro del recuadro).
    pub fn acercar(&mut self, f: f32, p: [f32; 2]) {
        let z = (self.z * f).clamp(1.0, ZOOM_MAX);
        for e in 0..2 {
            self.o[e] += p[e] * self.s[e] * (1.0 / self.z - 1.0 / z);
        }
        self.z = z;
        self.ajustar();
    }
    /// Desplaza el mapa `d` (en anchos y altos del recuadro).
    pub fn mover(&mut self, d: [f32; 2]) {
        for e in 0..2 {
            self.o[e] -= d[e] * self.s[e] / self.z;
        }
        self.ajustar();
    }
    fn a_vista(&self, c: [f32; 2]) -> [f32; 2] {
        [(c[0] - self.o[0]) * self.z / self.s[0], (c[1] - self.o[1]) * self.z / self.s[1]]
    }
    fn a_mundo(&self, c: [f32; 2]) -> [f32; 2] {
        [c[0] * self.s[0] / self.z + self.o[0], c[1] * self.s[1] / self.z + self.o[1]]
    }
}

struct Imagen {
    t: [usize; 2],
    oscuro: bool,
    v: Encuadre,
    nivel: Vec<u8>,
    tex: TextureHandle,
}

pub struct Mapa {
    paises: Vec<Pais>,
    img: Option<Imagen>,
    pub v: Encuadre,
}

fn u(i: usize) -> u16 {
    u16::from_le_bytes([DATOS[i], DATOS[i + 1]])
}

impl Mapa {
    pub fn new() -> Self {
        let mut p = 2;
        let mut paises = Vec::with_capacity(u(0) as usize);
        for _ in 0..u(0) {
            let mut k = Pais { id: u(p) as u8, centro: [u(p + 2) as f32 / 65535.0, u(p + 4) as f32 / 65535.0], caja: [1.0, 1.0, 0.0, 0.0], talla: 0.0, n: u(p + 6), ini: p + 8 };
            p += 8;
            for _ in 0..k.n {
                let n = u(p) as usize;
                p += 2;
                let mut c = [1.0f32, 1.0, 0.0, 0.0];
                for i in 0..n {
                    let q = [u(p + i * 4) as f32 / 65535.0, u(p + i * 4 + 2) as f32 / 65535.0];
                    for e in 0..2 {
                        c[e] = c[e].min(q[e]);
                        c[e + 2] = c[e + 2].max(q[e]);
                    }
                }
                p += n * 4;
                k.talla = k.talla.max(((c[2] - c[0]) * ASPECTO * (c[3] - c[1])).sqrt());
                for e in 0..2 {
                    k.caja[e] = k.caja[e].min(c[e]);
                    k.caja[e + 2] = k.caja[e + 2].max(c[e + 2]);
                }
            }
            paises.push(k);
        }
        Self { paises, img: None, v: Encuadre::TODO }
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

    fn pintar(&self, w: usize, h: usize, nivel: &[u8], k: &Color) -> ColorImage {
        let mut img = ColorImage::filled([w, h], k.pan);
        let tierra = mezcla(k.pan, k.dim, if k.dark { 0.24 } else { 0.2 });
        let mut acc: Vec<f32> = vec![];
        for p in &self.paises {
            let Some([a, b]) = self.visible(p) else { continue };
            let (x0, y0) = ((a[0] * w as f32) as usize, (a[1] * h as f32) as usize);
            let (cw, ch) = (((b[0] * w as f32).ceil() as usize).min(w) - x0 + 2, ((b[1] * h as f32).ceil() as usize).min(h) - y0 + 1);
            acc.clear();
            acc.resize(cw * ch + 2, 0.0);
            Self::lados(p, |q, r| {
                let t = |z: [f32; 2]| {
                    let z = self.v.a_vista(z);
                    [z[0] * w as f32 - x0 as f32, z[1] * h as f32 - y0 as f32]
                };
                recortado(&mut acc, cw, ch, t(q), t(r));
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
        for p in self.paises.iter().filter(|p| self.visible(p).is_some()) {
            let mut ult = usize::MAX;
            Self::lados(p, |q, r| {
                let (q, r) = (self.v.a_vista(q), self.v.a_vista(r));
                if (0..2).any(|e| q[e].max(r[e]) < 0.0 || q[e].min(r[e]) > 1.0) {
                    return;
                }
                let (a, b) = ([q[0] * w as f32, q[1] * h as f32], [r[0] * w as f32, r[1] * h as f32]);
                let l = (a[0] - b[0]).hypot(a[1] - b[1]);
                if l > w as f32 * 0.2 * self.v.z / self.v.s[0] {
                    return;
                }
                let n = (l * 1.4).ceil().max(1.0);
                for i in 0..n as usize {
                    let t = i as f32 / n;
                    let (x, y) = (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t);
                    if x >= 0.0 && y >= 0.0 && (x as usize) < w && (y as usize) < h {
                        let j = y as usize * w + x as usize;
                        if j != ult {
                            ult = j;
                            img.pixels[j] = mezcla(img.pixels[j], k.pan, 0.34);
                        }
                    }
                }
            });
        }
        img
    }

    /// Trozo del recuadro (0..1) que ocupa un país, si se ve.
    fn visible(&self, p: &Pais) -> Option<[[f32; 2]; 2]> {
        let (a, b) = (self.v.a_vista([p.caja[0], p.caja[1]]), self.v.a_vista([p.caja[2], p.caja[3]]));
        (p.n > 0 && (0..2).all(|e| a[e] < 1.0 && b[e] > 0.0)).then(|| [a.map(|x| x.max(0.0)), b.map(|x| x.min(1.0))])
    }

    /// Dibuja el mapa y devuelve el país que hay bajo el ratón.
    pub fn dibujar(&mut self, ui: &egui::Ui, r: Rect, nivel: Vec<u8>, k: &Color, raton: Option<Pos2>) -> Option<u8> {
        let e = ui.ctx().pixels_per_point();
        let t = [(r.width() * e) as usize, (r.height() * e) as usize];
        if t[0] < 50 || t[1] < 20 {
            return None;
        }
        if self.img.as_ref().is_none_or(|i| i.t != t || i.oscuro != k.dark || i.v != self.v || i.nivel != nivel) {
            let im = self.pintar(t[0], t[1], &nivel, k);
            // Siempre una textura nueva: el dibujante no se entera si cambia el contenido de la anterior.
            let tex = ui.ctx().load_texture("mapa", im, TextureOptions::NEAREST);
            self.img = Some(Imagen { t, oscuro: k.dark, v: self.v, nivel, tex });
        }
        let Imagen { nivel, tex, .. } = self.img.as_ref().unwrap();
        let p = &ui.painter().with_clip_rect(r);
        p.image(tex.id(), Rect::from_min_size(r.min, vec2(t[0] as f32, t[1] as f32) / e), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        let en = |c: [f32; 2]| {
            let c = self.v.a_vista(c);
            r.min + Vec2::new(c[0] * r.width(), c[1] * r.height())
        };
        // Países demasiado pequeños para verse con este aumento (Singapur, Malta…): un punto.
        let mut sobre = None;
        let mut cerca = 9.0;
        for x in self.paises.iter().filter(|x| x.talla * self.v.z * r.height() / self.v.s[1] < 7.0 && nivel[x.id as usize] > 0) {
            let c = en(x.centro);
            p.circle(c, 4.0, mezcla(k.pan, k.escala, 0.4 + 0.1 * nivel[x.id as usize] as f32), egui::Stroke::new(1.0_f32, k.pan));
            if let Some(d) = raton.map(|m| m.distance(c)).filter(|d| *d < cerca && r.contains(c)) {
                cerca = d;
                sobre = Some(x.id);
            }
        }
        let m = raton.filter(|m| r.contains(*m))?;
        if sobre.is_some() {
            return sobre;
        }
        let q = self.v.a_mundo([(m.x - r.left()) / r.width(), (m.y - r.top()) / r.height()]);
        for x in self.paises.iter().filter(|x| (0..2).all(|e| x.caja[e] <= q[e] && q[e] <= x.caja[e + 2])) {
            let mut d = false;
            Self::lados(x, |a, b| {
                if (a[1] > q[1]) != (b[1] > q[1]) && q[0] < (b[0] - a[0]) * (q[1] - a[1]) / (b[1] - a[1]) + a[0] {
                    d = !d;
                }
            });
            if d {
                // Contorno resaltado: solo del país señalado.
                let mut ini: Option<([f32; 2], Pos2)> = None; // último punto de mapa y de pantalla
                let marco = r.expand(2.0);
                Self::lados(x, |a, b| {
                    let s = ini.filter(|i| i.0 == a).map_or(en(a), |i| i.1);
                    let t = en(b);
                    if s.distance(t) < 2.0 {
                        ini = Some((b, s)); // los lados diminutos se juntan
                        return;
                    }
                    ini = None;
                    if (a[0] - b[0]).abs() < 0.2 && marco.intersects(Rect::from_two_pos(s, t)) {
                        p.line_segment([s, t], egui::Stroke::new(1.2_f32, k.ink));
                    }
                });
                return Some(x.id);
            }
        }
        None
    }
}

/// Un lado que se sale por la izquierda o la derecha se parte y se pega al borde, para que el
/// relleno de lo que sí se ve siga siendo exacto.
fn recortado(acc: &mut [f32], w: usize, h: usize, a: [f32; 2], b: [f32; 2]) {
    let m = w as f32 - 2.0;
    if a[1].max(b[1]) <= 0.0 || a[1].min(b[1]) >= h as f32 || a[0].min(b[0]) >= m {
        return;
    }
    let mut c = [0.0, 1.0, 1.0, 1.0];
    let mut n = 1;
    for x in [0.0, m] {
        let t = (x - a[0]) / (b[0] - a[0]);
        if t > 0.0 && t < 1.0 {
            c[n] = t;
            n += 1;
        }
    }
    if n == 3 && c[1] > c[2] {
        c.swap(1, 2);
    }
    let en = |t: f32| [(a[0] + (b[0] - a[0]) * t).clamp(0.0, m), a[1] + (b[1] - a[1]) * t];
    c[n] = 1.0;
    for i in 0..n {
        trazo(acc, w, h, en(c[i]), en(c[i + 1]));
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
    fn recorte_exacto() {
        // Un rectángulo que se sale por los cuatro lados llena todo lo visible.
        let mut a = vec![0.0; 10 * 8 + 2];
        let q = [[-5.0, -3.0], [30.0, -4.0], [31.0, 20.0], [-9.0, 19.0]];
        for i in 0..4 {
            recortado(&mut a, 10, 8, q[i], q[(i + 1) % 4]);
        }
        for f in a[..80].chunks(10) {
            let mut s = 0.0;
            assert!(f[..8].iter().all(|v| { s += v; (f32::abs(s) - 1.0).abs() < 1e-4 }), "{f:?}");
        }
    }
    #[test]
    fn encuadre() {
        let mut v = Encuadre::TODO;
        let p = [0.7, 0.3];
        let c = v.a_mundo(p);
        v.acercar(5.0, p);
        assert!((v.a_vista(c)[0] - p[0]).abs() < 1e-4 && (v.a_vista(c)[1] - p[1]).abs() < 1e-4);
        v.mover([99.0, -99.0]);
        assert!(v.o[0] == 0.0 && (v.o[1] - 0.8).abs() < 1e-5);
        v.acercar(1e-9, p);
        assert!(v == Encuadre::TODO);
        v.acercar(1e9, p);
        assert!(v.z == ZOOM_MAX);
        // Recuadro más alto que el mapa: centrado al alejar y lleno al acercar.
        let mut v = Encuadre::TODO;
        v.encajar(Vec2::new(100.0 * ASPECTO, 200.0));
        assert!((v.a_vista([0.5, 0.5])[1] - 0.5).abs() < 1e-5 && (v.a_vista([0.0, 0.0])[1] - 0.25).abs() < 1e-5);
        // Al acercar poco a poco, lo que hay bajo el cursor no se mueve del sitio.
        let c = v.a_mundo(p);
        for _ in 0..30 {
            v.acercar(1.1, p);
            assert!((v.a_vista(c)[0] - p[0]).abs() < 1e-3 && (v.a_vista(c)[1] - p[1]).abs() < 1e-3);
        }
        for _ in 0..40 {
            v.acercar(0.9, [0.1, 0.9]);
        }
        assert!((v.a_vista([0.5, 0.5])[1] - 0.5).abs() < 1e-4);
    }
    #[test]
    fn datos_validos() {
        let m = Mapa::new();
        assert!(m.paises.len() > 200 && m.paises.iter().filter(|p| p.n > 0).count() > 170);
        assert_eq!(nombre(m.paises.iter().find(|p| nombre(p.id) == "España").unwrap().id), "España");
    }
}
