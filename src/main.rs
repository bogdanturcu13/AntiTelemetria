#![cfg_attr(windows, windows_subsystem = "windows")]
//! Ventana nativa. Se dibuja con la CPU, una vez por segundo o cuando hay ratón o teclado,
//! y nada mientras está minimizada. Al cerrarla en segundo plano se libera su memoria.
mod bandeja;
mod graficas;
mod idioma;
mod mapa;
mod motor;
mod ui;

use idioma::tr;
use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};
use std::{
    num::NonZeroU32,
    rc::Rc,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy, OwnedDisplayHandle},
    window::{Icon, Window, WindowId},
};

pub enum Aviso {
    Mostrar,
    Resultado,
    Segundo,
    Pintar,
    Pausar(bool),
    Cortar(bool),
    Salir,
    AvisoPulsado,
}

/// Órdenes al hilo del reloj.
enum Reloj {
    Marcha(bool),
    Pintar(Duration),
}

/// Duerme hasta el siguiente aviso. Sin ventana queda parado del todo.
fn reloj(rx: std::sync::mpsc::Receiver<Reloj>, p: EventLoopProxy<Aviso>) {
    let (mut seg, mut pin): (Option<Instant>, Option<Instant>) = (None, None);
    loop {
        let m = match [seg, pin].into_iter().flatten().min() {
            None => rx.recv().map_err(|_| true),
            Some(t) => rx.recv_timeout(t.saturating_duration_since(Instant::now())).map_err(|e| e == std::sync::mpsc::RecvTimeoutError::Disconnected),
        };
        match m {
            Ok(Reloj::Marcha(si)) => {
                seg = si.then(Instant::now);
                pin = None;
            }
            Ok(Reloj::Pintar(d)) => pin = Instant::now().checked_add(d),
            Err(true) => return,
            Err(false) => {}
        }
        let now = Instant::now();
        if seg.is_some_and(|t| now >= t) {
            seg = Some(now + Duration::from_secs(1));
            pin = None;
            p.send_event(Aviso::Segundo).ok();
        } else if pin.is_some_and(|t| now >= t) {
            pin = None;
            p.send_event(Aviso::Pintar).ok();
        }
    }
}

struct Ventana {
    win: Rc<Window>,
    _ctx: softbuffer::Context<OwnedDisplayHandle>,
    surf: softbuffer::Surface<OwnedDisplayHandle, Rc<Window>>,
    egui: egui::Context,
    ew: egui_winit::State,
    rend: EguiSoftwareRender,
    ui: ui::Ui,
    sucio: bool,
    reloj: std::sync::mpsc::Sender<Reloj>,
}

struct Programa {
    v: Option<Ventana>,
    proxy: EventLoopProxy<Aviso>,
    fondo: bool,
    reloj: std::sync::mpsc::Sender<Reloj>,
    ultimo: Option<ui::Memoria>,
}

const ICONO: &[u8] = include_bytes!("../recursos/icono64.rgba");

impl Programa {
    /// Pone al día el icono y la ventana tras un cambio hecho desde el icono.
    fn refrescar(&mut self) {
        let s: motor::Snap = motor::leer("snap", serde_json::Value::Null);
        bandeja::estado(s.paused, s.cut);
        if let Some(v) = &mut self.v {
            v.ui.tick(true);
            v.sucio = true;
        }
    }

    fn abrir(&mut self, el: &ActiveEventLoop) {
        if let Some(v) = &self.v {
            v.win.set_minimized(false);
            v.win.focus_window();
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("Chivato")
            .with_inner_size(winit::dpi::LogicalSize::new(1080.0, 780.0))
            .with_min_inner_size(winit::dpi::LogicalSize::new(720.0, 520.0))
            .with_window_icon(Icon::from_rgba(ICONO.to_vec(), 64, 64).ok());
        let r = (|| -> Result<Ventana, Box<dyn std::error::Error>> {
            let win = Rc::new(el.create_window(attrs)?);
            let ctx = softbuffer::Context::new(el.owned_display_handle())?;
            let surf = softbuffer::Surface::new(&ctx, win.clone())?;
            let egui = egui::Context::default();
            let ew = egui_winit::State::new(egui.clone(), egui::ViewportId::ROOT, el, Some(win.scale_factor() as f32), win.theme(), None);
            let oscuro = win.theme() != Some(winit::window::Theme::Light);
            let ui = ui::Ui::new(&egui, self.proxy.clone(), oscuro, self.ultimo.take());
            Ok(Ventana { win, _ctx: ctx, surf, egui, ew, rend: EguiSoftwareRender::new(ColorFieldOrder::Bgra), ui, reloj: self.reloj.clone(), sucio: true })
        })();
        match r {
            Ok(v) => {
                self.v = Some(v);
                self.reloj.send(Reloj::Marcha(true)).ok();
            }
            Err(e) => {
                motor::mensaje(&trf!("No se puede abrir la ventana: {}", e));
                el.exit();
            }
        }
    }
}

impl Ventana {
    fn visible(&self) -> bool {
        !self.win.is_minimized().unwrap_or(false) && self.win.inner_size().width > 0
    }

    fn dibujar(&mut self) -> bool {
        let s = self.win.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(s.width), NonZeroU32::new(s.height)) else { return false };
        let input = self.ew.take_egui_input(&self.win);
        let ui = &mut self.ui;
        let out = self.egui.run_ui(input, |u| ui.dibujar(u));
        self.ew.handle_platform_output(&self.win, out.platform_output);
        let d = out.viewport_output.get(&egui::ViewportId::ROOT).map_or(Duration::MAX, |v| v.repaint_delay);
        // Las animaciones de egui piden repintar sin espera: se limita a 30 veces por segundo.
        if d < Duration::from_millis(990) {
            self.reloj.send(Reloj::Pintar(d.max(Duration::from_millis(33)))).ok();
        }
        let prims = self.egui.tessellate(out.shapes, out.pixels_per_point);
        if self.surf.resize(w, h).is_err() {
            return false;
        }
        if let Ok(mut b) = self.surf.buffer_mut() {
            b.fill(0);
            let mut r = BufferMutRef::new(bytemuck::cast_slice_mut(&mut b), w.get() as usize, h.get() as usize);
            self.rend.render(&mut r, &prims, &out.textures_delta, out.pixels_per_point);
            b.present().ok();
        }
        self.ui.salir
    }
}

impl ApplicationHandler<Aviso> for Programa {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if !self.fondo {
            self.abrir(el);
        }
    }

    fn user_event(&mut self, el: &ActiveEventLoop, a: Aviso) {
        match a {
            Aviso::Mostrar => self.abrir(el),
            Aviso::AvisoPulsado => {
                self.abrir(el);
                if let Some(v) = &mut self.v {
                    v.ui.desde_aviso();
                    v.sucio = true;
                }
            }
            Aviso::Pausar(si) => {
                motor::pedir("pause", serde_json::json!({"On": si})).ok();
                self.refrescar();
            }
            Aviso::Cortar(si) => {
                if let Err(e) = motor::pedir("cut", serde_json::json!({"On": si})) {
                    bandeja::avisar(tr("No se ha podido cambiar la conexión"), &e);
                } else if si {
                    bandeja::avisar(tr("Internet cortado"), tr("Ninguna aplicación tiene conexión. Se restablece desde este mismo icono o al cerrar el programa."));
                }
                self.refrescar();
            }
            Aviso::Salir => el.exit(),
            Aviso::Segundo => {
                if let Some(v) = &mut self.v {
                    let ver = v.visible();
                    v.ui.tick(ver);
                    if ver {
                        v.sucio = true;
                    }
                }
            }
            Aviso::Resultado | Aviso::Pintar => {
                if let Some(v) = &mut self.v {
                    v.sucio = true;
                }
            }
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, ev: WindowEvent) {
        let Some(v) = &mut self.v else { return };
        match ev {
            WindowEvent::RedrawRequested => v.sucio = true,
            WindowEvent::CloseRequested => {
                if v.ui.segundo_plano() {
                    self.reloj.send(Reloj::Marcha(false)).ok();
                    self.ultimo = self.v.take().map(|v| v.ui.memoria());
                    if let Some(t) = motor::pedir("closed", serde_json::Value::Null).ok().and_then(|r| r["text"].as_str().map(String::from)) {
                        bandeja::avisar(tr("Chivato sigue abierto"), &t);
                    }
                    motor::recortar_memoria();
                } else {
                    el.exit();
                }
            }
            ev => {
                if v.ew.on_window_event(&v.win, &ev).repaint {
                    v.sucio = true;
                }
            }
        }
    }

    /// Se dibuja aquí, una sola vez por tanda de eventos, y no con el mensaje de repintado de
    /// Windows: así la espera duerme de verdad hasta que haya algo que hacer.
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if let Some(v) = self.v.as_mut().filter(|v| v.sucio && v.visible()) {
            v.sucio = false;
            if v.dibujar() {
                el.exit();
            }
        }
    }
}

/// Las bibliotecas se cargan solo desde System32: el programa corre como administrador y
/// una DLL dejada en su carpeta no debe poder colarse.
#[cfg(windows)]
fn solo_system32() {
    #[link(name = "kernel32")]
    extern "system" {
        fn SetDefaultDllDirectories(flags: u32) -> i32;
    }
    unsafe { SetDefaultDllDirectories(0x800) };
}

fn main() {
    #[cfg(windows)]
    solo_system32();
    let args: Vec<String> = std::env::args().collect();
    let has = |a: &str| args.iter().any(|x| x == a);
    if let Some(o) = args.get(1).filter(|a| ["--cerrar", "--arranque", "--migrar", "--desinstalar", "--desinstalar-sin-deshacer"].contains(&a.as_str())) {
        let e = motor::orden(o);
        if !e.is_empty() {
            eprintln!("{e}");
        }
        std::process::exit(!e.is_empty() as i32);
    }
    match motor::iniciar(has("--demo")).as_str() {
        "" => {}
        "YA" => return,
        e => {
            motor::mensaje(e);
            return;
        }
    }
    idioma::poner(motor::leer::<motor::Snap>("snap", serde_json::Value::Null).english);
    let el = EventLoop::<Aviso>::with_user_event().build().expect("bucle de eventos");
    let proxy = el.create_proxy();
    let p2 = proxy.clone();
    std::thread::Builder::new()
        .stack_size(64 * 1024)
        .spawn(move || loop {
            motor::esperar_aviso();
            if p2.send_event(Aviso::Mostrar).is_err() {
                return;
            }
        })
        .ok();
    bandeja::iniciar(proxy.clone());
    std::thread::Builder::new()
        .stack_size(64 * 1024)
        .spawn(|| loop {
            let n = motor::esperar_noticia();
            bandeja::avisar(&n.title, &n.text);
        })
        .ok();
    let (reloj_tx, rx) = std::sync::mpsc::channel();
    let p3 = proxy.clone();
    std::thread::Builder::new().stack_size(64 * 1024).spawn(move || reloj(rx, p3)).ok();
    el.set_control_flow(ControlFlow::Wait);
    let mut p = Programa { v: None, proxy, fondo: has("--fondo"), reloj: reloj_tx, ultimo: None };
    el.run_app(&mut p).ok();
    bandeja::quitar();
    let e = motor::parar();
    if !e.is_empty() {
        motor::mensaje(&e);
    }
}
