//! Enlace con el motor en Go, que va dentro del mismo ejecutable.
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::Value;
use std::ffi::{c_char, c_int, CStr, CString};

extern "C" {
    fn at_start(demo: c_int) -> *mut c_char;
    fn at_stop() -> *mut c_char;
    fn at_wait_show();
    fn at_wait_notice() -> *mut c_char;
    fn at_call(name: *const c_char, body: *const c_char) -> *mut c_char;
    fn at_free(p: *mut c_char);
    fn at_cli(cmd: *const c_char) -> *mut c_char;
}

fn texto(p: *mut c_char) -> String {
    // SAFETY: el motor devuelve siempre una cadena terminada en cero que se libera aquí.
    unsafe {
        let s = CStr::from_ptr(p).to_string_lossy().into_owned();
        at_free(p);
        s
    }
}

pub fn iniciar(demo: bool) -> String {
    texto(unsafe { at_start(demo as c_int) })
}
/// Órdenes del instalador. Devuelve el error, o vacío.
pub fn orden(cmd: &str) -> String {
    let c = CString::new(cmd).unwrap_or_default();
    texto(unsafe { at_cli(c.as_ptr()) })
}
pub fn parar() -> String {
    texto(unsafe { at_stop() })
}
pub fn esperar_aviso() {
    unsafe { at_wait_show() }
}

pub fn esperar_noticia() -> Noticia {
    serde_json::from_str(&texto(unsafe { at_wait_notice() })).unwrap_or_default()
}

pub fn pedir(nombre: &str, cuerpo: Value) -> Result<Value, String> {
    let n = CString::new(nombre).unwrap();
    let c = CString::new(cuerpo.to_string()).map_err(|_| "texto no válido".to_string())?;
    let s = texto(unsafe { at_call(n.as_ptr(), c.as_ptr()) });
    let v: Value = serde_json::from_str(&s).map_err(|e| e.to_string())?;
    match v.get("error").and_then(|e| e.as_str()) {
        Some(e) => Err(e.to_string()),
        None => Ok(v),
    }
}

/// Lee datos sin pasar por un árbol JSON intermedio.
pub fn leer<T: DeserializeOwned + Default>(nombre: &str, cuerpo: Value) -> T {
    let n = CString::new(nombre).unwrap();
    let c = CString::new(cuerpo.to_string()).unwrap_or_default();
    let p = unsafe { at_call(n.as_ptr(), c.as_ptr()) };
    let r = serde_json::from_slice(unsafe { CStr::from_ptr(p) }.to_bytes()).unwrap_or_else(|e| {
        debug_assert!(false, "respuesta de «{nombre}» no válida: {e}");
        T::default()
    });
    unsafe { at_free(p) };
    r
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;
    #[link(name = "user32")]
    extern "system" {
        pub fn MessageBoxW(h: *mut c_void, t: *const u16, c: *const u16, f: u32) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetCurrentProcess() -> *mut c_void;
        pub fn SetProcessWorkingSetSize(p: *mut c_void, a: usize, b: usize) -> i32;
    }
}

pub fn mensaje(s: &str) {
    #[cfg(windows)]
    {
        let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        unsafe { win::MessageBoxW(std::ptr::null_mut(), w(s).as_ptr(), w("Chivato").as_ptr(), 0x10) };
    }
    #[cfg(not(windows))]
    eprintln!("{s}");
}

/// Devuelve a Windows la memoria que ya no se usa al cerrar la ventana.
pub fn recortar_memoria() {
    #[cfg(windows)]
    unsafe {
        win::SetProcessWorkingSetSize(win::GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct App {
    pub id: String,
    pub name: String,
    pub path: String,
    pub down: u64,
    pub up: u64,
    pub trk: u64,
    pub quiet: bool,
    pub rd: u64,
    pub ru: u64,
    pub conns: u32,
    pub blocked: bool,
    pub first: i64,
}
#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Flow {
    pub app: String,
    pub dom: String,
    pub ptr: bool,
    pub ip: String,
    pub port: u16,
    pub proto: String,
    pub cat: String,
    pub owner: String,
    pub rd: u64,
    pub ru: u64,
    pub down: u64,
    pub up: u64,
    pub last: i64,
    pub open: bool,
    pub geo: u8,
    pub new: bool,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Cut {
    pub dom: String,
    pub owner: String,
    pub apps: Vec<String>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Ev {
    pub h: String,
    pub text: String,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Snap {
    pub t: i64,
    pub tz: i64,
    pub rd: u64,
    pub ru: u64,
    pub rt: u64,
    pub ncut: u64,
    pub apps: Vec<App>,
    pub flows: Vec<Flow>,
    pub cuts: Vec<Cut>,
    pub events: Vec<Ev>,
    pub paused: bool,
    pub cut: bool,
    pub err: String,
    pub demo: bool,
    pub background: bool,
    pub drift: Vec<Revertida>,
    pub tips: usize,
    pub today: Suma,
    pub update: String,
    pub version: String,
    pub english: bool,
}
#[derive(Deserialize, Default, Clone, Copy)]
#[serde(default)]
pub struct Suma {
    pub down: u64,
    pub up: u64,
    pub trk: u64,
    pub cut: u64,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Empresa {
    pub n: String,
    pub v: u64,
    pub doms: Vec<String>,
    pub blocked: bool,
    pub effect: String,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Destino {
    pub app: String,
    pub dom: String,
    pub kind: String,
    pub v: u64,
    pub trk: u64,
    pub blocked: bool,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Rato {
    pub kind: String,
    pub value: String,
    pub name: String,
    pub left: u32,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Domain {
    pub dom: String,
    pub cat: String,
    pub owner: String,
    pub n: u32,
    pub cut: u32,
    pub last: i64,
    pub blocked: bool,
    pub apps: Vec<String>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Par {
    pub n: String,
    pub v: u64,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Week {
    pub days: Vec<String>,
    pub cells: Vec<u64>,
    pub owners: Vec<Par>,
    pub trackers: Vec<Empresa>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Bar {
    pub l: String,
    pub down: u64,
    pub up: u64,
    pub trk: u64,
    pub cut: u64,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Hist {
    pub bars: Vec<Bar>,
    pub apps: Vec<Par>,
    pub trk: Vec<Par>,
    pub cur: Suma,
    pub prev: Suma,
    pub cmp: bool,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Item {
    pub id: String,
    pub title: String,
    pub desc: String,
    pub note: String,
    pub details: Vec<String>,
    pub on: bool,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Prot {
    pub items: Vec<Item>,
    pub temps: Vec<Rato>,
    pub apps: std::collections::BTreeMap<String, String>,
    pub doms: Vec<String>,
    pub ips: Vec<String>,
    pub allow: Vec<String>,
    pub background: bool,
    pub autostart: bool,
    pub autofix: bool,
    pub updates: bool,
    pub notify: bool,
    pub checked: i64,
    pub ignored: usize,
    pub old: bool,
    pub lang: String,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct HomeDom {
    pub dom: String,
    pub cat: String,
    pub owner: String,
    pub n: u32,
    pub cut: u32,
    pub blocked: bool,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Dev {
    pub ip: String,
    pub name: String,
    pub n: u32,
    pub trk: u32,
    pub cut: u32,
    pub doms: Vec<HomeDom>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Home {
    pub connected: bool,
    pub devices: Vec<Dev>,
}
#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Lan {
    pub ip: String,
    pub mac: String,
    pub name: String,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Rgba {
    pub w: usize,
    pub h: usize,
    pub pix: String,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Noticia {
    pub title: String,
    pub text: String,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Revertida {
    pub id: String,
    pub title: String,
    pub items: Vec<String>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Consejo {
    pub id: String,
    pub title: String,
    pub why: String,
    pub effect: String,
    pub safe: bool,
    pub button: String,
    pub doms: Vec<String>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Zona {
    pub i: u8,
    pub name: String,
    pub down: u64,
    pub up: u64,
    pub trk: u64,
    pub apps: Vec<Par>,
}
