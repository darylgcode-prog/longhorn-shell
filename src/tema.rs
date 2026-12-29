//! Temas de color. Todo se dibuja en azul Longhorn y aquí se traduce al tono elegido,
//! conservando la luminosidad: así el texto se lee igual de bien en cualquier tema.
use crate::{gfx::Pix, sistema::*};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{GetSysColor, InvalidateRect, COLOR_DESKTOP};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Tono principal, tono de la aurora y cuánta viveza.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Paleta { pub h1: f32, pub h2: f32, pub s: f32 }
const fn p(h1: f32, h2: f32, s: f32) -> Paleta { Paleta { h1, h2, s } }

pub const SAKURA: usize = 8;
pub const TEMAS: [(&str, Paleta); 9] = [
    ("Azul Longhorn", p(207.0, 172.0, 1.0)), ("Turquesa", p(183.0, 145.0, 0.9)), ("Esmeralda", p(150.0, 90.0, 0.8)), ("Atardecer", p(20.0, 340.0, 0.85)),
    ("Rubí", p(350.0, 25.0, 0.8)), ("Rosa", p(322.0, 275.0, 0.75)), ("Violeta", p(266.0, 210.0, 0.85)), ("Grafito", p(215.0, 200.0, 0.14)), ("Sakura", p(296.0, 338.0, 0.72)),
];

static ACTUAL: Mutex<Paleta> = Mutex::new(TEMAS[0].1);
static VERSION: AtomicU32 = AtomicU32::new(0);
static HILO: AtomicU32 = AtomicU32::new(0);

thread_local! {
    static PIEL: Cell<Piel> = const { Cell::new(Piel::Vidrio) };
    static CACHE: RefCell<(u32, Paleta, HashMap<(u32, bool, u8), u32>)> = RefCell::new((u32::MAX, TEMAS[0].1, HashMap::new()));
    static CRUDO: Cell<bool> = const { Cell::new(false) };
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Piel { /** vidrio oscuro con texto blanco */ Vidrio, /** fondo claro con texto oscuro */ Clara }
pub fn piel() -> Piel { PIEL.get() }
/// Dibuja `f` con otra piel y vuelve a la anterior.
pub fn con_piel<T>(p: Piel, f: impl FnOnce() -> T) -> T { let a = PIEL.replace(p); let r = f(); PIEL.set(a); r }
/// Vuelve a dibujar todas las ventanas aunque la paleta sea la misma.
pub fn renovar() { let q = *ACTUAL.lock().unwrap(); fijar(q); }
/// Pasa un color pensado para vidrio oscuro a su papel equivalente sobre fondo claro.
fn aclarar(c: u32) -> u32 {
    let (a, (h, s, l)) = (c >> 24, a_hsl(c));
    let arma = |a: u32, h: f32, s: f32, l: f32| { let q = de_hsl(h, s, l); let n = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u32; a << 24 | n(q.0) << 16 | n(q.1) << 8 | n(q.2) };
    let frio = s < 0.08 || (160.0..=260.0).contains(&h);
    // rojos y ámbar: señales. Solo se oscurecen los que eran casi blancos, que eran texto
    if !frio { return if l > 0.72 && a > 0xC0 { arma(a, h, s.min(0.85), 0.36) } else { c }; }
    if a >= 0xC0 {
        // opacos: texto y trazos claros pasan a oscuros, y las superficies oscuras a claras
        return if l > 0.93 { a << 24 | 0x14_2850 } else if l > 0.5 { arma(a, 216.0, 0.6, (0.62 - l * 0.42).max(0.2)) } else { arma(a, 215.0, 0.75, 0.985 - l * 0.45) };
    }
    if l > 0.85 {
        // brillos blancos: apenas una sombra azulada; los celestes eran bordes
        return if s < 0.35 { (a * 30 / 100) << 24 | 0x2A_6AC8 } else { (a * 85 / 100) << 24 | 0x5B_8FD8 };
    }
    if l > 0.28 { return (a * 58 / 100) << 24 | (arma(0, 212.0, 0.85, 0.62) & 0xFF_FFFF); }
    // superficies de vidrio oscuro
    arma(a, 215.0, 0.7, 0.97 - l * 0.25)
}
/// Texto tenue: sobre claro sigue siendo oscuro, solo que más suave.
pub fn tinta(c: u32) -> u32 { if !CRUDO.get() && PIEL.get() == Piel::Clara && c >> 24 < 0xC0 && a_hsl(c).2 > 0.5 { ((c >> 24) + 0x28).min(0xBF) << 24 | 0x28_4878 } else { c } }
/// Rellenos vivos (barras de avance, botones): conservan su celeste en vez de oscurecerse como el texto.
pub fn relleno(c: u32) -> Option<u32> {
    if CRUDO.get() || PIEL.get() != Piel::Clara || c >> 24 < 0xC0 { return None; }
    let (h, s, l) = a_hsl(c);
    if s > 0.2 && !(160.0..=260.0).contains(&h) { return Some(c); }
    if s < 0.45 || !(0.35..0.9).contains(&l) { return None; }
    let q = de_hsl(212.0, 0.85, 0.5 + (l - 0.6) * 0.35);
    let n = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u32;
    Some(con_piel(Piel::Vidrio, || color((c & 0xFF00_0000) | n(q.0) << 16 | n(q.1) << 8 | n(q.2))))
}
pub fn version() -> u32 { VERSION.load(Relaxed) }
/// Dibuja sin traducir los colores (muestras de temas y fondo de pantalla).
pub fn crudo<T>(f: impl FnOnce() -> T) -> T { let a = CRUDO.replace(true); let r = f(); CRUDO.set(a); r }

fn a_hsl(c: u32) -> (f32, f32, f32) {
    let (r, g, b) = ((c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0);
    let (ma, mi) = (r.max(g).max(b), r.min(g).min(b));
    let (l, d) = ((ma + mi) / 2.0, ma - mi);
    if d < 1e-4 { return (0.0, 0.0, l); }
    let h = if ma == r { ((g - b) / d).rem_euclid(6.0) } else if ma == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    (h * 60.0, d / (1.0 - (2.0 * l - 1.0).abs()).max(1e-4), l)
}
fn de_hsl(h: f32, s: f32, l: f32) -> (f32, f32, f32) {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let k = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (k % 2.0 - 1.0).abs());
    let (r, g, b) = match k as u32 { 0 => (c, x, 0.0), 1 => (x, c, 0.0), 2 => (0.0, c, x), 3 => (0.0, x, c), 4 => (x, 0.0, c), _ => (c, 0.0, x) };
    let m = l - c / 2.0;
    (r + m, g + m, b + m)
}
fn luz(c: (f32, f32, f32)) -> f32 { 0.299 * c.0 + 0.587 * c.1 + 0.114 * c.2 }

pub fn traducir(c: u32, p: Paleta) -> u32 {
    let (h, s, _) = a_hsl(c);
    // ámbar, rojos y grises neutros son señales o carpetas: no cambian
    if p == TEMAS[0].1 || s < 0.02 || !(165.0..=250.0).contains(&h) { return c; }
    let h = if h < 188.0 { p.h2 + h - 172.0 } else { p.h1 + (h - 207.0) * 0.6 };
    let meta = luz(((c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0));
    let (mut a, mut b) = (0.0, 1.0);
    for _ in 0..12 { let m = (a + b) / 2.0; if luz(de_hsl(h, (s * p.s).min(1.0), m)) < meta { a = m } else { b = m } }
    let q = de_hsl(h, (s * p.s).min(1.0), (a + b) / 2.0);
    let n = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u32;
    (c & 0xFF00_0000) | n(q.0) << 16 | n(q.1) << 8 | n(q.2)
}
pub fn color(c: u32) -> u32 {
    if CRUDO.get() { return c; }
    CACHE.with(|k| {
        let mut k = k.borrow_mut();
        let v = version();
        if k.0 != v { *k = (v, *ACTUAL.lock().unwrap(), HashMap::new()); }
        let q = crate::partes::dibujando();
        let p = q.and_then(|q| q.color).unwrap_or(k.1);
        let clara = PIEL.get() == Piel::Clara;
        *k.2.entry((c, clara, q.map_or(crate::partes::TODO as u8, |q| q.parte))).or_insert_with(|| traducir(if clara { aclarar(c) } else { c }, p))
    })
}
/// El mismo color en el orden que usa Windows (0x00BBGGRR).
pub fn bgr(c: u32) -> u32 { let c = color(c); (c & 255) << 16 | (c & 0xFF00) | (c >> 16 & 255) }

/// Tema elegido; None es automático.
pub fn elegido() -> Option<usize> { leer("tema.txt").and_then(|t| t.trim().parse().ok()).filter(|i| *i < TEMAS.len()) }
pub fn elegir(i: Option<usize>) {
    guardar("tema.txt", &i.map(|i| i.to_string()).unwrap_or("auto".into()));
    aplicar(i.map(|i| TEMAS[i].1).unwrap_or_else(|| ultima_auto().unwrap_or(TEMAS[0].1)));
}
/// Color propio, guardado como su tono, viveza y segundo tono.
fn propio() -> Option<Paleta> {
    let t = leer("tema.txt")?;
    let mut v = t.strip_prefix("propio ")?.split_whitespace().filter_map(|x| x.parse::<f32>().ok()).filter(|x| x.is_finite());
    let (h, s) = (v.next()?, v.next()?);
    Some(p(h, v.next().unwrap_or(h - 35.0), s))
}
pub fn elegir_propio(c: u32) { let (h, s, _) = a_hsl(c); guardar("tema.txt", &format!("propio {h} {}", s.clamp(0.1, 0.95))); releer(); }
/// Desde los deslizadores: se ve al instante, sin el viaje de colores.
pub fn poner_propia(q: Paleta) {
    guardar("tema.txt", &format!("propio {} {} {}", q.h1, q.s, q.h2));
    *META.lock().unwrap() = q;
    PASO.fetch_add(1, Relaxed);
    fijar(q);
}
/// Paleta que da un color suelto.
pub fn paleta_de(c: u32) -> Paleta { let (h, s, _) = a_hsl(c); p(h, (h - 35.0).rem_euclid(360.0), s.clamp(0.0, 1.0)) }
pub fn es_auto() -> bool { elegido().is_none() && propio().is_none() }
pub fn es_propio() -> bool { propio().is_some() }
fn fija() -> Option<Paleta> { elegido().map(|i| TEMAS[i].1).or_else(propio) }
pub fn releer() { aplicar(fija().or_else(ultima_auto).unwrap_or(TEMAS[0].1)); }
fn ultima_auto() -> Option<Paleta> {
    let t = leer("tema_auto.txt")?;
    let v: Vec<f32> = t.split_whitespace().filter_map(|x| x.parse().ok()).filter(|x: &f32| x.is_finite()).collect();
    (v.len() == 3).then(|| p(v[0], v[1], v[2]))
}
static META: Mutex<Paleta> = Mutex::new(TEMAS[0].1);
static PASO: AtomicU32 = AtomicU32::new(0);
fn fijar(q: Paleta) {
    *ACTUAL.lock().unwrap() = q;
    VERSION.fetch_add(1, Relaxed);
    unsafe extern "system" fn cb(h: HWND, _: LPARAM) -> BOOL { let _ = InvalidateRect(Some(h), None, false); true.into() }
    unsafe { let _ = EnumThreadWindows(HILO.load(Relaxed), Some(cb), LPARAM(0)); }
}
fn aplicar(q: Paleta) {
    let gen = {
        let mut m = META.lock().unwrap();
        let giro = |a: f32, b: f32| ((a - b + 540.0).rem_euclid(360.0) - 180.0).abs();
        // el mismo fondo leído a otro tamaño da un tono casi igual: no vale la pena moverse
        if giro(m.h1, q.h1) < 4.0 && giro(m.h2, q.h2) < 8.0 && (m.s - q.s).abs() < 0.05 { return; }
        *m = q;
        PASO.fetch_add(1, Relaxed) + 1
    };
    if juego() || HILO.load(Relaxed) == 0 { fijar(q); return; }
    std::thread::spawn(move || {
        let a = *ACTUAL.lock().unwrap();
        // por el camino más corto del círculo de colores
        let ir = |x: f32, y: f32, v: f32| (x + ((y - x + 540.0).rem_euclid(360.0) - 180.0) * v).rem_euclid(360.0);
        for i in 1..=14 {
            if PASO.load(Relaxed) != gen { return; }
            let v = i as f32 / 14.0;
            let v = v * v * (3.0 - 2.0 * v);
            fijar(if i == 14 { q } else { p(ir(a.h1, q.h1, v), ir(a.h2, q.h2, v), a.s + (q.s - a.s) * v) });
            std::thread::sleep(Duration::from_millis(70));
        }
    });
}
/// El cambio de fondo ya sabe los colores nuevos: se usan sin esperar al vigilante.
pub fn adelantar(q: Paleta) { guardar("tema_auto.txt", &format!("{} {} {}", q.h1, q.h2, q.s)); aplicar(q); }
/// Cambia cada vez que se piden de nuevo los colores a las ventanas.
pub fn vuelta() -> u32 { VERSION.load(Relaxed) }
pub fn vigente() -> Paleta { *META.lock().unwrap() }

/// Colores dominantes de una imagen.
pub fn analizar(i: &Pix) -> Paleta {
    let mut v = [0f32; 36];
    let (mut fuerza, mut peso) = (0.0, 0.0);
    for c in &i.d {
        let (h, s, l) = a_hsl(*c);
        // los casi negros y casi blancos tienen un tono que el ojo no ve
        let w = s * (1.0 - (2.0 * l - 1.0).abs());
        v[(h / 10.0) as usize % 36] += w * w;
        fuerza += w;
        peso += 1.0;
    }
    let suave: Vec<f32> = (0..36).map(|k| v[k] + 0.6 * (v[(k + 1) % 36] + v[(k + 35) % 36])).collect();
    let mejor = |f: &dyn Fn(usize) -> bool| (0..36).filter(|k| f(*k)).max_by(|a, b| suave[*a].total_cmp(&suave[*b])).unwrap_or(20);
    // tono exacto: promedio entre el pico y sus vecinos
    let fino = |k: usize| { let (a, b, c) = (v[(k + 35) % 36], v[k], v[(k + 1) % 36]); k as f32 * 10.0 + 5.0 + 10.0 * (c - a) / (a + b + c).max(1e-6) };
    let k1 = mejor(&|_| true);
    let lejos = |k: usize| { let d = k.abs_diff(k1); d.min(36 - d) >= 3 };
    let k2 = mejor(&lejos);
    let media: f32 = fuerza / f32::max(peso, 1.0);
    let h2 = if suave[k2] > suave[k1] * 0.12 { fino(k2) } else { fino(k1) - 35.0 };
    if media < 0.035 { return TEMAS[7].1; }
    p(fino(k1).rem_euclid(360.0), h2.rem_euclid(360.0), (0.45 + media * 1.8).min(0.95))
}

fn fecha(p: &PathBuf) -> Option<SystemTime> { std::fs::metadata(p).and_then(|m| m.modified()).ok() }
fn del_fondo() -> (String, PathBuf, PathBuf) {
    let mut b = [0u16; 520];
    unsafe { let _ = SystemParametersInfoW(SPI_GETDESKWALLPAPER, 520, Some(b.as_mut_ptr() as *mut _), Default::default()); }
    let a = PathBuf::from(String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]));
    // copia que hace Windows del fondo en uso, también con presentaciones
    let t = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Microsoft\\Windows\\Themes\\TranscodedWallpaper");
    let liso = unsafe { GetSysColor(COLOR_DESKTOP) };
    (format!("{} {:?} {:?} {liso}", a.display(), fecha(&a), fecha(&t)), a, t)
}
fn calcular(a: &PathBuf, t: &PathBuf) -> Paleta {
    if a.as_os_str().is_empty() {
        let c = unsafe { GetSysColor(COLOR_DESKTOP) };
        return analizar(&Pix { w: 1, h: 1, d: vec![(c & 255) << 16 | (c & 0xFF00) | (c >> 16 & 255)] });
    }
    Pix::de_archivo(a, 96).or_else(|| Pix::de_archivo(t, 96)).map(|i| analizar(&i)).unwrap_or(TEMAS[0].1)
}

/// Carga el tema y vigila en segundo plano el fondo y los cambios hechos desde otra ventana.
pub fn iniciar() {
    // el primero se pone de una vez, sin animación
    releer();
    HILO.store(unsafe { GetCurrentThreadId() }, Relaxed);
    std::thread::spawn(|| {
        let mut vista = String::new();
        loop {
            crate::partes::revisar();
            match fija() {
                Some(q) => { aplicar(q); vista.clear(); }
                None => {
                    let (f, a, t) = del_fondo();
                    if f != vista {
                        let q = calcular(&a, &t);
                        // se pudo cambiar a un tema fijo mientras se analizaba
                        if fija().is_none() { guardar("tema_auto.txt", &format!("{} {} {}", q.h1, q.h2, q.s)); aplicar(q); }
                        vista = f;
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(1500));
        }
    });
}
