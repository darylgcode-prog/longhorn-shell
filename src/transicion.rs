//! Efectos al cambiar el fondo de pantalla. Una ventana detrás de todas las demás muestra el paso
//! de una imagen a otra mientras Windows cambia el fondo de verdad por debajo.
use crate::{anime, gfx::*, sistema::*, tema};
use std::cell::{Cell, RefCell};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Efecto { Aurora, Circulo, Petalos, Fundido, Nada }
pub const EFECTOS: [(&str, &str, Efecto); 5] = [("aurora", "Aurora", Efecto::Aurora), ("circulo", "Círculo", Efecto::Circulo), ("petalos", "Pétalos", Efecto::Petalos), ("fundido", "Fundido", Efecto::Fundido), ("nada", "Sin efecto", Efecto::Nada)];

/// Efecto elegido; None es automático.
pub fn elegido() -> Option<Efecto> { let t = leer("efecto.txt")?; EFECTOS.iter().find(|e| e.0 == t.trim()).map(|e| e.2) }
pub fn elegir(e: Option<Efecto>) { guardar("efecto.txt", e.map_or("auto", |e| EFECTOS.iter().find(|x| x.2 == e).unwrap().0)); }
pub fn nombre() -> &'static str { elegido().map_or("Automático", |e| EFECTOS.iter().find(|x| x.2 == e).unwrap().1) }
fn actual() -> Efecto { elegido().unwrap_or(if anime::activo() { Efecto::Petalos } else { Efecto::Aurora }) }

/// Lo que cada píxel guarda es cuándo le toca cambiar, de 0 a LLEGA.
const LLEGA: f32 = 40_000.0;
struct Paquete { antes: Vec<u32>, luego: Vec<u32>, cuando: Vec<u16>, tabla: Vec<[u32; 4]>, ms: f32, petalos: Vec<Hoja> }
struct Hoja { p: Pix, y: f32, atraso: f32, sube: f32 }
struct Marcha { w: i32, a: i32, bits: *mut u32, q: Paquete, gen: u32, puesto: Arc<AtomicBool>, ini: Instant, reloj: Instant, ms: f32, previo: f32, copia: Vec<u32> }
static GEN: AtomicU32 = AtomicU32::new(0);
static ULTIMA: Mutex<Option<String>> = Mutex::new(None);
thread_local! {
    static MARCHA: RefCell<Option<Marcha>> = const { RefCell::new(None) };
    /// (ventana, contexto, ancho, alto): lo que necesita WM_PAINT.
    static DIBUJO: Cell<(isize, isize, i32, i32)> = const { Cell::new((0, 0, 0, 0)) };
}

fn poner(ruta: &str) {
    let u = ws(ruta);
    unsafe { let _ = SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(u.as_ptr() as *mut _), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE); }
}
fn vigente() -> String {
    if let Some(u) = ULTIMA.lock().unwrap().clone() { return u; }
    let mut b = [0u16; 520];
    unsafe { let _ = SystemParametersInfoW(SPI_GETDESKWALLPAPER, 520, Some(b.as_mut_ptr() as *mut _), Default::default()); }
    String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)])
}

/// Cambia el fondo con el efecto elegido.
pub fn cambiar(ruta: &str) {
    let gen = GEN.fetch_add(1, Relaxed) + 1;
    let (ruta, antes, e) = (ruta.to_string(), vigente(), actual());
    // si nadie lo va a ver, se cambia sin gastar nada
    let tapado = unsafe { let f = GetForegroundWindow(); !f.is_invalid() && IsZoomed(f).as_bool() };
    if e == Efecto::Nada || juego() || tapado || antes == ruta {
        *ULTIMA.lock().unwrap() = None;
        std::thread::spawn(move || poner(&ruta));
        return;
    }
    *ULTIMA.lock().unwrap() = Some(ruta.clone());
    let mut p = POINT::default();
    unsafe { clase(w!("LonghornTransicion"), Some(wp)); let _ = GetCursorPos(&mut p); }
    // hilo propio: el efecto no se frena aunque el resto esté redibujándose
    std::thread::spawn(move || {
        if !correr(gen, e, &antes, &ruta, (p.x as f32, p.y as f32)) && gen == GEN.load(Relaxed) { poner(&ruta); }
        if gen == GEN.load(Relaxed) { *ULTIMA.lock().unwrap() = None; }
    });
}

/// Prepara y muestra el efecto. Devuelve false si no se pudo y hay que cambiar el fondo sin él.
fn correr(gen: u32, e: Efecto, antes: &str, ruta: &str, clic: (f32, f32)) -> bool {
    unsafe {
        let (w, a) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let (Some(x), Some(y)) = (componer(antes, w, a), componer(ruta, w, a)) else { return false };
        let q = preparar(e, x, y, clic);
        // se pidió otro fondo mientras este se preparaba
        if gen != GEN.load(Relaxed) { return true; }
        let Some((dc, bmp, bits)) = dib(w, a) else { return false };
        let Ok(h) = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT, w!("LonghornTransicion"), None, WS_POPUP, 0, 0, w, a, None, None, None, None) else { let _ = DeleteDC(dc); let _ = DeleteObject(bmp.into()); return false };
        SelectObject(dc, bmp.into());
        std::slice::from_raw_parts_mut(bits, q.antes.len()).copy_from_slice(&q.antes);
        let copia = if q.petalos.is_empty() { vec![] } else { q.antes.clone() };
        DIBUJO.set((h.0 as isize, dc.0 as isize, w, a));
        let puesto = Arc::new(AtomicBool::new(false));
        MARCHA.set(Some(Marcha { w, a, bits, q, gen, puesto: puesto.clone(), ini: Instant::now(), reloj: Instant::now(), ms: 0.0, previo: -1.0, copia }));
        let _ = SetWindowPos(h, Some(HWND_BOTTOM), 0, 0, w, a, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        let _ = UpdateWindow(h);
        #[cfg(feature = "volcar")]
        { let (mut n, mut k) = (GetWindow(h, GW_HWNDNEXT).ok(), 0); while let Some(x) = n { if IsWindowVisible(x).as_bool() { k += 1; } n = GetWindow(x, GW_HWNDNEXT).ok(); } traza(&format!("TRANS visibles debajo: {k}")); }
        // con la imagen anterior ya puesta delante, Windows cambia la suya sin que se note
        let u = ruta.to_string();
        std::thread::spawn(move || { if gen == GEN.load(Relaxed) { poner(&u); } std::thread::sleep(std::time::Duration::from_millis(250)); puesto.store(true, Relaxed); });
        SetTimer(Some(h), 1, 15, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { DispatchMessageW(&m); }
        DIBUJO.set((0, 0, 0, 0));
        MARCHA.set(None);
        let _ = DeleteDC(dc);
        let _ = DeleteObject(bmp.into());
    }
    true
}

/// La imagen tal como la mostrará Windows, según su ajuste (rellenar, ajustar, expandir o centrar).
fn componer(ruta: &str, w: i32, a: i32) -> Option<Pix> {
    let c = unsafe { GetSysColor(COLOR_DESKTOP) };
    let liso = 0xFF00_0000 | (c & 255) << 16 | (c & 0xFF00) | (c >> 16 & 255);
    let mut o = Pix { w, h: a, d: vec![liso; (w * a) as usize] };
    if ruta.is_empty() { return Some(o); }
    let p = Pix::de_archivo(Path::new(ruta), 9000)?;
    let (pw, ph, sw, sh) = (p.w as f32, p.h as f32, w as f32, a as f32);
    let k = match estilo() { 6 => (sw / pw).min(sh / ph), 0 => 1.0, _ => (sw / pw).max(sh / ph) };
    let (dw, dh) = if estilo() == 2 { (sw, sh) } else { (pw * k, ph * k) };
    { let g = G::en_memoria(o.d.as_mut_ptr(), w, a, 1.0); g.imagen_libre(&p, r((sw - dw) / 2.0, (sh - dh) / 2.0, dw, dh)); }
    Some(o)
}
fn estilo() -> u32 {
    use windows::Win32::System::Registry::*;
    let (mut b, mut n) = ([0u16; 8], 16u32);
    unsafe { if RegGetValueW(HKEY_CURRENT_USER, w!("Control Panel\\Desktop"), w!("WallpaperStyle"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as *mut _), Some(&mut n)).is_err() { return 10; } }
    String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]).parse().unwrap_or(10)
}

fn preparar(e: Efecto, x: Pix, y: Pix, clic: (f32, f32)) -> Paquete {
    // los colores de Longhorn parten junto con el efecto
    let q = tema::analizar(&y.reducir(96, 96 * y.h / y.w.max(1)));
    let pal = if tema::es_auto() { tema::adelantar(q); q } else { tema::vigente() };
    let (w, h) = (y.w as usize, y.h as usize);
    let (fw, fh) = (w as f32, h as f32);
    // ancho de la franja que está cambiando, en la misma escala que `cuando`
    let (ms, banda) = match e { Efecto::Aurora => (1700.0, 15_000), Efecto::Circulo => (1200.0, 5_000), Efecto::Petalos => (1900.0, 9_000), _ => (900.0, 40_000) };
    let mut cuando = vec![0u16; w * h];
    let lejos = [(0.0, 0.0), (fw, 0.0), (0.0, fh), (fw, fh)].iter().map(|c| (c.0 - clic.0).hypot(c.1 - clic.1)).fold(1.0, f32::max);
    if e != Efecto::Fundido {
        let hilos = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 8);
        let alto = h.div_ceil(hilos);
        std::thread::scope(|s| for (n, t) in cuando.chunks_mut(alto * w).enumerate() {
            s.spawn(move || for (j, fila) in t.chunks_mut(w).enumerate() {
                let y = (n * alto + j) as f32;
                let v = y / fh;
                // cortina ondulada: tres ondas que no se repiten
                let onda = 0.06 * (v * 5.3 + 0.8).sin() + 0.035 * (v * 11.7 + 2.1).sin() + 0.012 * (v * 27.0).sin();
                for (i, c) in fila.iter_mut().enumerate() {
                    let u = i as f32 / fw;
                    let d = match e {
                        Efecto::Circulo => (i as f32 - clic.0).hypot(y - clic.1) / lejos,
                        Efecto::Petalos => (u * 0.8 + v * 0.2 + onda * 0.8 + 0.09) / 1.18,
                        _ => (u + onda + 0.11 + v * 0.12) / 1.34,
                    };
                    *c = (d.clamp(0.0, 1.0) * LLEGA) as u16;
                }
            });
        });
    }
    // por cada punto de la franja: mezcla y luz que se suma
    let luz = |c: u32| { let c = tema::traducir(c, pal); [(c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32] };
    let (l1, l2, l3) = (luz(0xFF9FE4FF), luz(0xFF30D8C0), luz(0xFF4A8CFF));
    let camp = |x: f32, c: f32, a: f32| (-((x - c) / a).powi(2)).exp();
    let tabla = (0..banda).map(|i| {
        let u = i as f32 / banda as f32;
        let (m, f) = match e {
            // cintas de luz de distinto color, con el cambio de imagen escondido bajo la más brillante
            Efecto::Aurora => (((u - 0.12) / 0.3).clamp(0.0, 1.0), [camp(u, 0.26, 0.10) * 0.95, camp(u, 0.52, 0.14) * 0.6, camp(u, 0.78, 0.13) * 0.45]),
            Efecto::Circulo => ((u / 0.35).min(1.0), [camp(u, 0.22, 0.14) * 0.9, camp(u, 0.6, 0.22) * 0.3, 0.0]),
            Efecto::Petalos => (u, [camp(u, 0.5, 0.22) * 0.22, 0.0, 0.0]),
            _ => (u, [0.0; 3]),
        };
        let m = m * m * (3.0 - 2.0 * m);
        let s = |k: usize| ((l1[k] * f[0] + l2[k] * f[1] + l3[k] * f[2]) * (1.0 - u).min(0.12) / 0.12) as u32;
        [(m * 256.0) as u32, s(0), s(1), s(2)]
    }).collect();
    let mut petalos = vec![];
    if e == Efecto::Petalos {
        let mut z = 0x9E37_79B9u32;
        let mut az = || { z ^= z << 13; z ^= z >> 17; z ^= z << 5; z as f32 / u32::MAX as f32 };
        for i in 0..90 {
            let d = ((14.0 + az() * az() * 46.0) * fh / 900.0) as i32;
            petalos.push(Hoja { p: anime::petalo(d.max(8), az() * 6.28, i), y: az() * 1.2 - 0.15, atraso: az() * 0.2 - 0.05, sube: az() * 0.2 - 0.05 });
        }
    }
    Paquete { antes: x.d, luego: y.d, cuando, tabla, ms, petalos }
}

/// Pinta solo lo que cambió entre dos instantes.
fn avanzar(antes: &[u32], luego: &[u32], cuando: &[u16], tabla: &[[u32; 4]], o: &mut [u32], t0: i32, t1: i32) {
    let b = tabla.len() as i32;
    for i in 0..o.len() {
        let d = cuando[i] as i32;
        let k = t1 - d;
        if k < 0 { continue; }
        if k >= b { if t0 - d < b { o[i] = luego[i]; } continue; }
        let [m, lr, lg, lb] = tabla[k as usize];
        let (x, y) = (antes[i], luego[i]);
        // mezcla de dos canales por vez, y luz sumada en modo «trama» para no quemar los claros
        let rb = (((x & 0xFF00FF) * (256 - m) + (y & 0xFF00FF) * m) >> 8) & 0xFF00FF;
        let g = (((x >> 8 & 255) * (256 - m) + (y >> 8 & 255) * m) >> 8) & 255;
        let (r, b) = (rb >> 16, rb & 255);
        let suma = |c: u32, l: u32| c + ((255 - c) * l.min(255)) / 255;
        o[i] = 0xFF00_0000 | suma(r, lr) << 16 | suma(g, lg) << 8 | suma(b, lb);
    }
}

unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_ERASEBKGND => return LRESULT(1),
        WM_TIMER => {
            let fin = MARCHA.with_borrow_mut(|x| {
                let Some(x) = x else { return true };
                if x.gen != GEN.load(Relaxed) { return true; }
                // si el equipo se traba un momento, el efecto espera en vez de saltar
                x.ms += (x.reloj.elapsed().as_secs_f32() * 1000.0).min(50.0);
                x.reloj = Instant::now();
                let v = (x.ms / x.q.ms).min(1.0);
                #[cfg(feature = "volcar")]
                if x.previo < 1.0 { traza(&format!("t {}", x.ini.elapsed().as_millis())); }
                if x.previo < 1.0 {
                    let total = LLEGA + x.q.tabla.len() as f32;
                    // arranca y termina suave
                    let e = if x.q.petalos.is_empty() { v * v * (3.0 - 2.0 * v) } else { v };
                    let (t0, t1) = ((x.previo.max(0.0) * total) as i32 - 1, (e * total) as i32 + 1);
                    let n = x.q.luego.len();
                    let vista = std::slice::from_raw_parts_mut(x.bits, n);
                    if x.q.petalos.is_empty() { avanzar(&x.q.antes, &x.q.luego, &x.q.cuando, &x.q.tabla, vista, t0, t1); } else {
                        avanzar(&x.q.antes, &x.q.luego, &x.q.cuando, &x.q.tabla, &mut x.copia, t0, t1);
                        vista.copy_from_slice(&x.copia);
                        let g = G::en_memoria(x.bits, x.w, x.a, 1.0);
                        for (i, p) in x.q.petalos.iter().enumerate() {
                            let u = (e * 1.45 - 0.18 - p.atraso) * x.w as f32;
                            let y = (p.y + e * p.sube + 0.03 * (e * 9.0 + i as f32).sin()) * x.a as f32;
                            if u > -80.0 && u < x.w as f32 { g.imagen_libre(&p.p, r(u, y, p.p.w as f32, p.p.h as f32)); }
                        }
                    }
                    x.previo = if v >= 1.0 { 1.0 } else { e };
                    let _ = InvalidateRect(Some(h), None, false);
                    let _ = UpdateWindow(h);
                }
                // no se quita hasta que Windows haya terminado de cambiar el suyo
                v >= 1.0 && (x.puesto.load(Relaxed) || x.ini.elapsed().as_secs() > 8)
            });
            if fin { let _ = KillTimer(Some(h), 1); let _ = DestroyWindow(h); }
        }
        WM_DESTROY => PostQuitMessage(0),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(h, &mut ps);
            // al avanzar, MARCHA está tomada: el contexto se consigue sin pedirla
            let d = DIBUJO.get();
            if d.0 == h.0 as isize { let _ = BitBlt(hdc, 0, 0, d.2, d.3, Some(HDC(d.1 as *mut _)), 0, 0, SRCCOPY); }
            let _ = EndPaint(h, &ps);
        }
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}

#[cfg(feature = "volcar")]
pub fn traza(t: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open("Z:\\tmp\\trans.txt") { let _ = writeln!(f, "{t}"); }
}
