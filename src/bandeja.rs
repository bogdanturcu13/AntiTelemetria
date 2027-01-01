//! Icono junto al reloj, con su menú y los avisos de escritorio de Windows.
use crate::Aviso;
use winit::event_loop::EventLoopProxy;

#[cfg(not(windows))]
pub fn iniciar(_: EventLoopProxy<Aviso>) {}
#[cfg(not(windows))]
pub fn avisar(t: &str, x: &str) {
    println!("AVISO {t}: {x}");
}
#[cfg(not(windows))]
pub fn estado(_: bool, _: bool) {}
#[cfg(not(windows))]
pub fn quitar() {}

#[cfg(windows)]
pub use win::*;

#[cfg(windows)]
mod win {
    use super::*;
    use crate::idioma::tr;
    use std::{
        ffi::c_void,
        mem::{size_of, zeroed},
        ptr::{null, null_mut},
        sync::{
            atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::Relaxed},
            OnceLock,
        },
    };
    type H = *mut c_void;

    #[repr(C)]
    struct Clase {
        estilo: u32,
        proc_: unsafe extern "system" fn(H, u32, usize, isize) -> isize,
        ce: i32,
        we: i32,
        inst: H,
        icono: H,
        cursor: H,
        fondo: H,
        menu: *const u16,
        nombre: *const u16,
    }
    #[repr(C)]
    struct Datos {
        cb: u32,
        hwnd: H,
        id: u32,
        flags: u32,
        msg: u32,
        icono: H,
        tip: [u16; 128],
        st: u32,
        stm: u32,
        info: [u16; 256],
        ver: u32,
        titulo: [u16; 64],
        iflags: u32,
        guid: [u32; 4],
        globo: H,
    }
    const _: () = assert!(size_of::<Datos>() == 976);
    #[repr(C)]
    struct Msg {
        h: H,
        m: u32,
        w: usize,
        l: isize,
        t: u32,
        p: [i32; 2],
        x: u32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn RegisterClassW(c: *const Clase) -> u16;
        fn CreateWindowExW(ex: u32, c: *const u16, n: *const u16, s: u32, x: i32, y: i32, w: i32, h: i32, p: H, m: H, i: H, l: H) -> H;
        fn DefWindowProcW(h: H, m: u32, w: usize, l: isize) -> isize;
        fn GetMessageW(m: *mut Msg, h: H, a: u32, b: u32) -> i32;
        fn DispatchMessageW(m: *const Msg) -> isize;
        fn LoadImageW(i: H, n: *const u16, t: u32, w: i32, h: i32, f: u32) -> H;
        fn GetSystemMetrics(i: i32) -> i32;
        fn CreatePopupMenu() -> H;
        fn AppendMenuW(m: H, f: u32, id: usize, t: *const u16) -> i32;
        fn SetMenuDefaultItem(m: H, id: u32, pos: u32) -> i32;
        fn TrackPopupMenu(m: H, f: u32, x: i32, y: i32, r: i32, h: H, rc: *const c_void) -> i32;
        fn DestroyMenu(m: H) -> i32;
        fn GetCursorPos(p: *mut [i32; 2]) -> i32;
        fn SetForegroundWindow(h: H) -> i32;
        fn PostMessageW(h: H, m: u32, w: usize, l: isize) -> i32;
        fn RegisterWindowMessageW(s: *const u16) -> u32;
        fn ChangeWindowMessageFilterEx(h: H, m: u32, a: u32, s: *mut c_void) -> i32;
    }
    #[link(name = "shell32")]
    extern "system" {
        fn Shell_NotifyIconW(m: u32, d: *const Datos) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(n: *const u16) -> H;
    }

    const LLAMADA: u32 = 0x8001;
    static HWND: AtomicIsize = AtomicIsize::new(0);
    static ICONO: AtomicIsize = AtomicIsize::new(0);
    static PAUSA: AtomicBool = AtomicBool::new(false);
    static CORTE: AtomicBool = AtomicBool::new(false);
    static BARRA: AtomicU32 = AtomicU32::new(0);
    static PROXY: OnceLock<EventLoopProxy<Aviso>> = OnceLock::new();

    fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }
    fn copia(d: &mut [u16], s: &str) {
        let n = d.len() - 1;
        for (a, b) in d[..n].iter_mut().zip(s.encode_utf16()) {
            *a = b;
        }
    }
    fn manda(a: Aviso) {
        if let Some(p) = PROXY.get() {
            p.send_event(a).ok();
        }
    }

    fn datos() -> Datos {
        // SAFETY: la estructura solo tiene enteros y punteros; todo a cero es válido.
        let mut d: Datos = unsafe { zeroed() };
        d.cb = size_of::<Datos>() as u32;
        d.hwnd = HWND.load(Relaxed) as H;
        d.id = 1;
        d
    }
    fn icono(m: u32) -> bool {
        let mut d = datos();
        d.flags = 1 | 2 | 4;
        d.msg = LLAMADA;
        d.icono = ICONO.load(Relaxed) as H;
        copia(&mut d.tip, if CORTE.load(Relaxed) { tr("Chivato: internet cortado") } else if PAUSA.load(Relaxed) { tr("Chivato: en pausa") } else { tr("Chivato: vigilando") });
        unsafe { Shell_NotifyIconW(m, &d) != 0 }
    }

    pub fn estado(pausa: bool, corte: bool) {
        if PAUSA.swap(pausa, Relaxed) != pausa || CORTE.swap(corte, Relaxed) != corte {
            icono(1);
        }
    }
    pub fn avisar(t: &str, x: &str) {
        let mut d = datos();
        d.flags = 0x10;
        d.iflags = 4 | 0x20; // con el icono del programa, en grande
        d.globo = ICONO.load(Relaxed) as H;
        d.iflags = if d.globo.is_null() { 1 } else { 4 };
        copia(&mut d.titulo, t);
        copia(&mut d.info, x);
        unsafe { Shell_NotifyIconW(1, &d) };
    }
    pub fn quitar() {
        unsafe { Shell_NotifyIconW(2, &datos()) };
    }

    unsafe fn menu(h: H) {
        let m = CreatePopupMenu();
        for (id, t) in [
            (1, tr("Abrir Chivato")),
            (0, ""),
            (2, if PAUSA.load(Relaxed) { tr("Reanudar la vigilancia") } else { tr("Pausar la vigilancia") }),
            (3, if CORTE.load(Relaxed) { tr("Restablecer internet") } else { tr("Cortar internet") }),
            (0, ""),
            (4, tr("Cerrar programa")),
        ] {
            AppendMenuW(m, if id == 0 { 0x800 } else { 0 }, id, w(t).as_ptr());
        }
        SetMenuDefaultItem(m, 1, 0);
        let mut p = [0; 2];
        GetCursorPos(&mut p);
        SetForegroundWindow(h); // sin esto el menú no se cierra al pulsar fuera
        let r = TrackPopupMenu(m, 0x100 | 0x2, p[0], p[1], 0, h, null());
        PostMessageW(h, 0, 0, 0);
        DestroyMenu(m);
        match r {
            1 => manda(Aviso::Mostrar),
            2 => manda(Aviso::Pausar(!PAUSA.load(Relaxed))),
            3 => manda(Aviso::Cortar(!CORTE.load(Relaxed))),
            4 => manda(Aviso::Salir),
            _ => {}
        }
    }

    unsafe extern "system" fn proc_(h: H, m: u32, a: usize, l: isize) -> isize {
        if m == LLAMADA {
            match l as u32 & 0xffff {
                0x202 => manda(Aviso::Mostrar),
                0x205 => menu(h),
                0x405 => manda(Aviso::AvisoPulsado),
                _ => {}
            }
            return 0;
        }
        if m == 0x8009 {
            manda(Aviso::Salir); // lo pide el instalador (closeOthers, en el motor)
            return 0x4154;
        }
        if m == BARRA.load(Relaxed) && m != 0 {
            icono(0); // el Explorador se ha reiniciado: hay que volver a poner el icono
            return 0;
        }
        DefWindowProcW(h, m, a, l)
    }

    pub fn iniciar(p: EventLoopProxy<Aviso>) {
        PROXY.set(p).ok();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .stack_size(256 * 1024)
            .spawn(move || unsafe {
                let inst = GetModuleHandleW(null());
                let n = w("ChivatoBandeja");
                let mut c: Clase = Clase { estilo: 0, proc_, ce: 0, we: 0, inst, icono: null_mut(), cursor: null_mut(), fondo: null_mut(), menu: null(), nombre: n.as_ptr() };
                c.inst = inst;
                RegisterClassW(&c);
                let h = CreateWindowExW(0, n.as_ptr(), n.as_ptr(), 0, 0, 0, 0, 0, null_mut(), null_mut(), inst, null_mut());
                HWND.store(h as isize, Relaxed);
                ICONO.store(LoadImageW(inst, 1 as *const u16, 1, GetSystemMetrics(49), GetSystemMetrics(50), 0) as isize, Relaxed);
                let b = RegisterWindowMessageW(w("TaskbarCreated").as_ptr());
                BARRA.store(b, Relaxed);
                // El programa es administrador y el Explorador no: hay que permitir sus mensajes.
                ChangeWindowMessageFilterEx(h, b, 1, null_mut());
                ChangeWindowMessageFilterEx(h, LLAMADA, 1, null_mut());
                // Al arrancar con Windows, la barra de tareas puede tardar en estar lista.
                for _ in 0..20 {
                    if icono(0) {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_secs(1));
                }
                tx.send(()).ok();
                let mut m: Msg = zeroed();
                while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
                    DispatchMessageW(&m);
                }
            })
            .ok();
        rx.recv_timeout(std::time::Duration::from_secs(2)).ok();
    }
}
