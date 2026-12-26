//! Win+Tab: las ventanas en cascada, inclinadas y en perspectiva. Son retratos tomados al abrir;
//! el del frente se renueva solo. Dibujo propio por programa, sin depender de la tarjeta gráfica.
use crate::{barra, gfx::*, sistema::*, sonidos, tema};
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

static ABIERTA: AtomicBool = AtomicBool::new(false);
static FIJA: AtomicBool = AtomicBool::new(false);
static VENTANA: AtomicIsize = AtomicIsize::new(0);
/// Pasos pedidos antes de que la ventana exista.
static ANTES: Mutex<Vec<(u32, isize)>> = Mutex::new(Vec::new());
const PASO: u32 = WM_USER + 1;
const FIN: u32 = WM_USER + 2;
const CANCELA: u32 = WM_USER + 3;
const MAX: usize = 14;

pub fn abierta() -> bool { ABIERTA.load(Relaxed) }
/// Abierta desde Inicio se queda hasta elegir; con Win+Tab, hasta soltar la tecla Windows.
pub fn fija() -> bool { FIJA.load(Relaxed) }
fn avisar(m: u32, l: isize) {
    let h = VENTANA.load(Relaxed);
    if h == 0 { ANTES.lock().unwrap().push((m, l)); } else { unsafe { let _ = PostMessageW(Some(HWND(h as *mut _)), m, WPARAM(0), LPARAM(l)); } }
}
pub fn paso(n: isize) { if abierta() { avisar(PASO, n) } else { abrir_cascada(false) } }
pub fn elegir() { if abierta() { avisar(FIN, 0) } }
pub fn cancelar() { if abierta() { avisar(CANCELA, 0) } }

pub fn abrir_cascada(fija: bool) {
    if ABIERTA.swap(true, Relaxed) { return; }
    FIJA.store(fija, Relaxed);
    ANTES.lock().unwrap().clear();
    VENTANA.store(0, Relaxed);
    let v: Vec<Carta> = ventanas().into_iter().take(MAX).map(Carta::de).collect();
    if v.is_empty() { ABIERTA.store(false, Relaxed); return; }
    sonidos::tocar(sonidos::S::Cascada);
    clase(w!("LonghornCascada"), Some(wp));
    std::thread::spawn(move || {
        unsafe { correr(v); }
        VENTANA.store(0, Relaxed);
        ABIERTA.store(false, Relaxed);
    });
}

/// Retrato de una ventana aunque esté tapada, sin su sombra invisible.
pub fn retratar(v: HWND, max: i32) -> Option<Pix> {
    unsafe {
        if IsHungAppWindow(v).as_bool() { return None; }
        let (mut q, mut m) = (RECT::default(), RECT::default());
        GetWindowRect(v, &mut q).ok()?;
        if DwmGetWindowAttribute(v, DWMWA_EXTENDED_FRAME_BOUNDS, &mut m as *mut _ as *mut _, size_of::<RECT>() as u32).is_err() || m.right <= m.left { m = q; }
        let (w, a) = (q.right - q.left, q.bottom - q.top);
        if w < 2 || a < 2 || w > 9000 || a > 9000 { return None; }
        let (dc, bmp, bits) = dib(w, a)?;
        let o = SelectObject(dc, bmp.into());
        // 2: incluye lo que dibuja la tarjeta gráfica (navegadores, juegos en ventana)
        let vacia = || { let _ = GdiFlush(); std::slice::from_raw_parts(bits, (w * a) as usize).iter().step_by(97).all(|c| c & 0xFF_FFFF == 0) };
        let mut ok = PrintWindow(v, dc, PRINT_WINDOW_FLAGS(2)).as_bool() && !vacia();
        // segundo intento: copiar lo que la ventana ya tiene dibujado
        if !ok { let q = GetWindowDC(Some(v)); ok = BitBlt(dc, 0, 0, w, a, Some(q), 0, 0, SRCCOPY).is_ok() && !vacia(); ReleaseDC(Some(v), q); }
        let (x0, y0) = ((m.left - q.left).clamp(0, w - 1), (m.top - q.top).clamp(0, a - 1));
        let (cw, ca) = ((m.right - m.left).min(w - x0), (m.bottom - m.top).min(a - y0));
        let px = std::slice::from_raw_parts(bits, (w * a) as usize);
        let mut p = Pix { w: cw, h: ca, d: Vec::with_capacity((cw * ca) as usize) };
        for y in y0..y0 + ca { p.d.extend(px[(y * w + x0) as usize..(y * w + x0 + cw) as usize].iter().map(|c| c | 0xFF00_0000)); }
        SelectObject(dc, o);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(dc);
        // negra entera: el programa no se deja retratar
        if !ok { return None; }
        while p.w > max * 2 { p = mitad(&p); }
        Some(if p.w > max { p.reducir(max, p.h * max / p.w) } else { p })
    }
}
fn mitad(p: &Pix) -> Pix {
    let (w, h) = ((p.w / 2).max(1), (p.h / 2).max(1));
    let mut o = Pix { w, h, d: Vec::with_capacity((w * h) as usize) };
    for y in 0..h as usize {
        let (a, b) = (&p.d[(y * 2) * p.w as usize..], &p.d[(y * 2 + 1).min(p.h as usize - 1) * p.w as usize..]);
        for x in 0..w as usize {
            let k = (x * 2 + 1).min(p.w as usize - 1);
            let v = [a[x * 2], a[k], b[x * 2], b[k]];
            let s = |d: u32| (v.iter().map(|c| c >> d & 255).sum::<u32>() >> 2) << d;
            o.d.push(0xFF00_0000 | s(16) | s(8) | s(0));
        }
    }
    o
}

type Foto = Arc<Vec<Pix>>;
struct Carta { h: isize, t: String, ic: Option<Pix>, real: [f32; 4], mini: bool, foto: Option<Foto> }
impl Carta {
    fn de(h: HWND) -> Carta {
        unsafe {
            let mini = IsIconic(h).as_bool();
            let mut q = RECT::default();
            if mini { let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() }; let _ = GetWindowPlacement(h, &mut p); q = p.rcNormalPosition; }
            else if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut q as *mut _ as *mut _, size_of::<RECT>() as u32).is_err() || q.right <= q.left { let _ = GetWindowRect(h, &mut q); }
            Carta { h: h.0 as isize, t: titulo(h), ic: icono_ventana(h).and_then(|i| Pix::de_hicon(i, (24.0 * escala()) as i32)), real: [(q.left + q.right) as f32 / 2.0, (q.top + q.bottom) as f32 / 2.0, (q.right - q.left).max(120) as f32, (q.bottom - q.top).max(60) as f32], mini, foto: None }
        }
    }
}
fn niveles(p: Pix) -> Foto { let mut v = vec![p]; while v.last().unwrap().w > 90 && v.len() < 5 { let m = mitad(v.last().unwrap()); v.push(m); } Arc::new(v) }

/// Una carta ya puesta en la pantalla: lados verticales, con su escala en cada uno.
struct Puesta { i: usize, x: [f32; 2], arriba: [f32; 2], abajo: [f32; 2], esc: [f32; 2], luz: f32, alfa: f32 }
struct Mesa {
    w: i32, a: i32, k: f32, v: Vec<Carta>, limpio: Vec<u32>, borroso: Vec<u32>, pos: f32, meta: f32, abre: f32, cierra: bool, elegida: Option<usize>, puestas: Vec<Puesta>,
    bits: *mut u32, reloj: Instant, sucia: bool, luz: u32,
}
thread_local! { static M: RefCell<Option<Mesa>> = const { RefCell::new(None) }; static LISTO: Cell<bool> = const { Cell::new(false) }; }
struct Tela(*mut u32);
unsafe impl Sync for Tela {}

impl Mesa {
    fn indice(&self, slot: i32) -> usize { slot.rem_euclid(self.v.len() as i32) as usize }
    fn poner(&mut self) {
        let (w, a) = (self.w as f32, self.a as f32);
        let e = { let t = self.abre; t * t * (3.0 - 2.0 * t) };
        let n = self.v.len() as i32;
        let fuga = (w * 0.90, a * 0.20);
        let mut o = vec![];
        let p0 = self.pos.floor() as i32;
        for slot in p0..p0 + n + 1 {
            let d = slot as f32 - self.pos;
            // la que se va por delante y la que entra por atrás son la misma ventana: se cruzan
            let alfa = (if d < 0.0 { 1.0 + d } else { (n as f32 - d).min(1.0) }).clamp(0.0, 1.0);
            if alfa < 0.01 { continue; }
            let i = self.indice(slot);
            let c = &self.v[i];
            let alfa = if c.mini && self.elegida != Some(i) { alfa * e } else { alfa };
            let real = c.real.map(|v| v / self.k);
            let k = (w * 0.50 / real[2]).min(a * 0.56 / real[3]).min(1.15);
            let m = |x: f32, y: f32| x + (y - x) * e;
            let (cx, cy) = (m(real[0], w * 0.36), m(real[1], a * 0.55));
            let (hw, hh) = (real[2] / 2.0 * m(1.0, k), real[3] / 2.0 * m(1.0, k));
            let ang = 0.62 * e;
            let hondo = 1.0 + (0.26 * d) * e;
            let lado = |s: f32| { let z = s * hw * ang.sin() / (w * 0.95); 1.0 / (hondo + z).max(0.2) };
            let (si, sd) = (lado(-1.0), lado(1.0));
            let x = |s: f32, k: f32| fuga.0 + (cx - fuga.0 + s * hw * ang.cos()) * k;
            let y = |s: f32, k: f32| fuga.1 + (cy - fuga.1 + s * hh) * k;
            o.push(Puesta { i, x: [x(-1.0, si), x(1.0, sd)], arriba: [y(-1.0, si), y(-1.0, sd)], abajo: [y(1.0, si), y(1.0, sd)], esc: [si, sd], luz: (1.0 - 0.075 * d.max(0.0) * e).max(0.4), alfa });
        }
        o.reverse();
        self.puestas = o;
    }
    fn pintar(&mut self) {
        #[cfg(feature = "volcar")]
        let reloj = Instant::now();
        self.poner();
        let (w, a) = (self.w as usize, self.a as usize);
        let e = (self.abre * 256.0) as u32;
        let hilos = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 8);
        let turno = std::sync::atomic::AtomicUsize::new(0);
        let franjas = hilos * 4;
        let tela = Tela(self.bits);
        let (limpio, borroso, puestas, v, luz) = (&self.limpio, &self.borroso, &self.puestas, &self.v, self.luz);
        let trabajar = || { let tela = &tela; loop {
            let i = turno.fetch_add(1, Relaxed);
            if i >= franjas { break; }
            let (x0, x1) = (w * i / franjas, w * (i + 1) / franjas);
            unsafe {
                for y in 0..a {
                    let d = std::slice::from_raw_parts_mut(tela.0.add(y * w + x0), x1 - x0);
                    let (p, q) = (&limpio[y * w + x0..y * w + x1], &borroso[y * w + x0..y * w + x1]);
                    if e >= 256 { d.copy_from_slice(q); continue; }
                    for ((d, p), q) in d.iter_mut().zip(p).zip(q) {
                        let rb = (((p & 0xFF00FF) * (256 - e) + (q & 0xFF00FF) * e) >> 8) & 0xFF00FF;
                        let g = (((p & 0xFF00) * (256 - e) + (q & 0xFF00) * e) >> 8) & 0xFF00;
                        *d = 0xFF00_0000 | rb | g;
                    }
                }
                for (n, c) in puestas.iter().enumerate() { carta(tela.0, w as i32, a as i32, c, &puestas[n + 1..], v[c.i].foto.as_ref(), (x0 as i32, x1 as i32), luz, e); }
            }
        }};
        std::thread::scope(|s| { for _ in 1..hilos { s.spawn(&trabajar); } trabajar(); });
        // rótulo de la ventana del frente
        let s = escala() / self.k;
        let g = G::en_memoria(self.bits, self.w, self.a, s);
        let (lw, la) = (self.w as f32 / s, self.a as f32 / s);
        for c in &self.puestas {
            // las que aún no tienen retrato muestran su icono
            if self.v[c.i].foto.is_some() { continue; }
            if let Some(ic) = &self.v[c.i].ic { let (x, y) = ((c.x[0] + c.x[1]) / 2.0 / s, (c.arriba[0] + c.abajo[1]) / 2.0 / s); g.encajar(ic, r(x - 16.0, y - 16.0, 32.0, 32.0)); }
        }
        if self.abre > 0.6 {
            let c = &self.v[self.indice(self.meta.round() as i32)];
            let tw = (g.ancho(&c.t, 16.0, true) + 62.0).clamp(160.0, lw * 0.7);
            let q = r((lw - tw) / 2.0, la - 92.0, tw, 38.0);
            g.redondo(q, 19.0, 0xC0245080, 0xD8071628);
            g.redondo(r(q.x + 8.0, q.y + 1.5, q.w - 16.0, 15.0), 9.0, 0x50FFFFFF, 0x06FFFFFF);
            g.borde(q, 19.0, 0xA0CBEBFF);
            if let Some(i) = &c.ic { g.encajar(i, r(q.x + 13.0, q.y + 8.0, 22.0, 22.0)); }
            g.texto_v(&c.t, r(q.x + 42.0, q.y, q.w - 56.0, q.h), 16.0, 0xFFFFFFFF, true, Al::Izq);
            g.texto_v(if fija() { "Rueda o flechas para recorrer · Enter o clic para elegir · Esc para volver" } else { "Tab o rueda para recorrer · suelta la tecla Windows para elegir" }, r(0.0, la - 46.0, lw, 20.0), 12.5, 0xC0D6ECFA, false, Al::Cen);
        }
        #[cfg(feature = "volcar")]
        crate::transicion::traza(&format!("cascada {}", reloj.elapsed().as_micros()));
    }
    fn en(&self, x: f32, y: f32) -> Option<usize> {
        self.puestas.iter().rev().filter(|c| c.alfa > 0.5).find(|c| {
            if x < c.x[0] || x > c.x[1] { return false; }
            let t = (x - c.x[0]) / (c.x[1] - c.x[0]).max(0.1);
            y >= c.arriba[0] + (c.arriba[1] - c.arriba[0]) * t && y <= c.abajo[0] + (c.abajo[1] - c.abajo[0]) * t
        }).map(|c| c.i)
    }
    fn cerrar(&mut self, i: Option<usize>) {
        if self.cierra { return; }
        self.cierra = true;
        self.elegida = i;
        if let Some(i) = i { let n = self.v.len() as i32; let a = self.pos.round() as i32; let d = (i as i32 - a).rem_euclid(n); self.meta = (a + if d > n / 2 { d - n } else { d }) as f32; } else { self.meta = (self.pos / self.v.len() as f32).round() * self.v.len() as f32; }
    }
    /// Devuelve true cuando terminó de cerrarse.
    fn avanzar(&mut self) -> bool {
        let dt = self.reloj.elapsed().as_secs_f32().min(0.05);
        self.reloj = Instant::now();
        let d = self.meta - self.pos;
        if d.abs() > 0.002 { self.pos += d * (1.0 - (-dt / 0.085).exp()); self.sucia = true; } else if d != 0.0 { self.pos = self.meta; self.sucia = true; }
        if self.cierra {
            self.sucia = true;
            // espera a que la elegida llegue al frente antes de desarmarse
            if d.abs() < 0.35 { self.abre = (self.abre - dt / 0.24).max(0.0); }
            return self.abre <= 0.0;
        }
        if self.abre < 1.0 { self.abre = (self.abre + dt / 0.38).min(1.0); self.sucia = true; }
        false
    }
}
/// Pinta la carta y su reflejo en el piso, solo dentro de la franja `f`.
unsafe fn carta(o: *mut u32, w: i32, a: i32, c: &Puesta, delante: &[Puesta], foto: Option<&Foto>, f: (i32, i32), luz: u32, abre: u32) {
    let an = c.x[1] - c.x[0];
    if an < 1.0 { return; }
    let p = foto.map(|v| { let k = (v[0].w as f32 / an).log2().floor().max(0.0) as usize; &v[k.min(v.len() - 1)] });
    let reflejo = 0.24 * abre as f32 / 256.0;
    let (lr, lg, lb) = (luz >> 16 & 255, luz >> 8 & 255, luz & 255);
    for x in (c.x[0].floor() as i32).max(f.0)..(c.x[1].ceil() as i32).min(f.1) {
        let t = ((x as f32 + 0.5 - c.x[0]) / an).clamp(0.0, 1.0);
        let cob = (x as f32 + 1.0 - c.x[0]).min(c.x[1] - x as f32).clamp(0.0, 1.0) * c.alfa;
        let u = t * c.esc[1] / ((1.0 - t) * c.esc[0] + t * c.esc[1]);
        let (y0, y1) = (c.arriba[0] + (c.arriba[1] - c.arriba[0]) * t, c.abajo[0] + (c.abajo[1] - c.abajo[0]) * t);
        let alto = (y1 - y0).max(1.0);
        let lado = (x as f32 + 0.5 - c.x[0]).min(c.x[1] - x as f32 - 0.5) < 1.6;
        let (sx, fx) = p.map_or((0, 0), |p| { let s = (u * p.w as f32 - 0.5).clamp(0.0, (p.w - 1) as f32); (s as usize, (s.fract() * 256.0) as u32) });
        // lo que tapa una carta más cercana no se calcula
        let tapa = delante.iter().filter(|d| d.alfa > 0.999 && x as f32 > d.x[0] + 1.0 && (x as f32) < d.x[1] - 2.0).map(|d| {
            let t = (x as f32 + 0.5 - d.x[0]) / (d.x[1] - d.x[0]);
            ((d.arriba[0] + (d.arriba[1] - d.arriba[0]) * t).ceil() as i32 + 1, (d.abajo[0] + (d.abajo[1] - d.abajo[0]) * t).floor() as i32 - 1)
        }).max_by_key(|q| q.1 - q.0).unwrap_or((0, 0));
        for y in (y0.floor() as i32).max(0)..((y1 + alto * reflejo).ceil() as i32).min(a) {
            if y >= tapa.0 && y < tapa.1 { continue; }
            let v = (y as f32 + 0.5 - y0) / alto;
            let (v, k, borde) = if v > 1.0 {
                let q = (v - 1.0) / reflejo.max(0.001);
                (2.0 - v, cob * 0.34 * (1.0 - q).max(0.0).powi(2), false)
            } else { let d = (y as f32 + 0.5 - y0).min(y1 - y as f32 - 0.5); (v, cob * (d + 0.5).clamp(0.0, 1.0), lado || d < 1.6) };
            if k <= 0.004 { continue; }
            let v = v.clamp(0.0, 1.0);
            let mut s = if let Some(p) = p {
                let sy = (v * p.h as f32 - 0.5).clamp(0.0, (p.h - 1) as f32);
                let (yy, fy) = (sy as usize, (sy.fract() * 256.0) as u32);
                let (r0, r1) = (yy * p.w as usize, (yy + 1).min(p.h as usize - 1) * p.w as usize);
                let x1 = (sx + 1).min(p.w as usize - 1);
                let (q0, q1, q2, q3) = (*p.d.get_unchecked(r0 + sx), *p.d.get_unchecked(r0 + x1), *p.d.get_unchecked(r1 + sx), *p.d.get_unchecked(r1 + x1));
                let m = |s: u32| { let g = |c: u32| c >> s & 255; ((g(q0) * (256 - fx) + g(q1) * fx) * (256 - fy) + (g(q2) * (256 - fx) + g(q3) * fx) * fy) >> 16 };
                [m(16), m(8), m(0)]
            } else { let q = (v * 30.0) as u32; [58 - q, 92 - q, 128 - q] };
            // brillo de vidrio en la parte alta
            let vid = ((0.13 - v * 0.30 + u * 0.05).max(0.0) * abre as f32) as u32;
            let l = (c.luz * 256.0) as u32;
            for s in &mut s { *s = *s * l >> 8; *s += (255 - *s) * vid >> 8; }
            if borde { s = [(lr + 255) / 2, (lg + 255) / 2, (lb + 255) / 2]; }
            let k = (k * 256.0) as u32;
            let d = &mut *o.add((y * w + x) as usize);
            let m = |s: u32, d: u32| (s * k + d * (256 - k)) >> 8;
            *d = 0xFF00_0000 | m(s[0], *d >> 16 & 255) << 16 | m(s[1], *d >> 8 & 255) << 8 | m(s[2], *d & 255);
        }
    }
}

unsafe fn correr(v: Vec<Carta>) -> Option<()> {
    let previa = GetForegroundWindow();
    let (w, a) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
    let k = if w > 2600 { 2 } else { 1 };
    let (cw, ca) = (w / k, a / k);
    // la pantalla tal como está: de ahí nacen las cartas
    let (dc, bmp, bits) = dib(cw, ca)?;
    let viejo = SelectObject(dc, bmp.into());
    let pan = GetDC(None);
    if k == 1 { let _ = BitBlt(dc, 0, 0, cw, ca, Some(pan), 0, 0, SRCCOPY); } else { SetStretchBltMode(dc, HALFTONE); let _ = StretchBlt(dc, 0, 0, cw, ca, Some(pan), 0, 0, w, a, SRCCOPY); }
    ReleaseDC(None, pan);
    let _ = GdiFlush();
    let limpio: Vec<u32> = std::slice::from_raw_parts(bits, (cw * ca) as usize).iter().map(|c| c | 0xFF00_0000).collect();
    let p = Pix { w: cw, h: ca, d: limpio };
    let mut chico = mitad(&p);
    while chico.w > cw / 24 { chico = mitad(&chico); }
    let mut b = chico.reducir(cw, ca);
    let tono = tema::color(0xFF0C2C50);
    for c in &mut b.d { let m = |s: u32| ((*c >> s & 255) * 34 + (tono >> s & 255) * 66) / 100 * 86 / 100; *c = 0xFF00_0000 | m(16) << 16 | m(8) << 8 | m(0); }
    let n = v.len();
    let hs: Vec<(usize, isize)> = v.iter().enumerate().filter(|c| !c.1.mini).map(|(i, c)| (i, c.h)).collect();
    let Ok(h) = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST, w!("LonghornCascada"), w!("Ventanas"), WS_POPUP, 0, 0, w, a, None, None, None, None) else { return None };
    no_es_completa(h);
    std::slice::from_raw_parts_mut(bits, p.d.len()).copy_from_slice(&p.d);
    DATOS.set((dc.0 as isize, cw, ca));
    M.set(Some(Mesa { w: cw, a: ca, k: k as f32, v, limpio: p.d, borroso: b.d, pos: 0.0, meta: 0.0, abre: 0.0, cierra: false, elegida: None, puestas: vec![], bits, reloj: Instant::now(), sucia: true, luz: tema::color(0xFF8FD8FF) }));
    // los retratos llegan de a poco, desde otro hilo, empezando por los de adelante
    let (tx, rx) = std::sync::mpsc::channel::<(usize, Foto)>();
    let ancho = cw * 6 / 10;
    let yo = Arc::new(AtomicBool::new(true));
    let vivo = yo.clone();
    std::thread::spawn(move || {
        for (i, h) in hs { if !vivo.load(Relaxed) { return; } if let Some(p) = retratar(HWND(h as *mut _), ancho) { let _ = tx.send((i, niveles(p))); } }
        drop(tx);
    });
    let espera = Instant::now();
    // un respiro para que las primeras estén listas y no aparezcan en blanco
    let mut listas = vec![];
    while espera.elapsed().as_millis() < 140 && listas.len() < 3.min(n) { match rx.recv_timeout(std::time::Duration::from_millis(40)) { Ok(x) => listas.push(x), Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break, _ => {} } }
    M.with_borrow_mut(|m| if let Some(m) = m { for (i, f) in listas { m.v[i].foto = Some(f); } m.reloj = Instant::now(); m.meta = if n > 1 { 1.0 } else { 0.0 }; });
    let _ = ShowWindow(h, SW_SHOW);
    if !SetForegroundWindow(h).as_bool() || GetForegroundWindow() != h { teclas(&[VIRTUAL_KEY(0xE8)]); let _ = SetForegroundWindow(h); }
    let _ = SetFocus(Some(h));
    VENTANA.store(h.0 as isize, Relaxed);
    LISTO.set(true);
    for (m, l) in std::mem::take(&mut *ANTES.lock().unwrap()) { let _ = PostMessageW(Some(h), m, WPARAM(0), LPARAM(l)); }
    let r = 'x: loop {
        let mut m = MSG::default();
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
        while let Ok((i, f)) = rx.try_recv() { M.with_borrow_mut(|m| if let Some(m) = m { m.v[i].foto = Some(f); m.sucia = true; }); }
        let (fin, pinta) = M.with_borrow_mut(|m| { let m = m.as_mut().unwrap(); let fin = m.avanzar(); let p = std::mem::take(&mut m.sucia); if p { m.pintar(); } (fin.then(|| m.elegida.map(|i| m.v[i].h)), p) });
        if pinta { let _ = InvalidateRect(Some(h), None, false); let _ = UpdateWindow(h); }
        if let Some(e) = fin { break 'x e; }
        if pinta { if DwmFlush().is_err() { std::thread::sleep(std::time::Duration::from_millis(12)); } }
        else { MsgWaitForMultipleObjects(None, false, 40, QS_ALLINPUT); }
        #[cfg(feature = "volcar")]
        if pinta { std::thread::sleep(std::time::Duration::from_millis(8)); }
    };
    yo.store(false, Relaxed);
    LISTO.set(false);
    // primero se activa la elegida, después se quita esta: así no parpadea el escritorio
    if let Some(v) = r { barra::activar(HWND(v as *mut _), false); std::thread::sleep(std::time::Duration::from_millis(30)); }
    // al arrepentirse, el teclado vuelve a donde estaba
    else if !previa.is_invalid() && GetForegroundWindow() == h { let _ = SetForegroundWindow(previa); }
    M.set(None);
    let _ = DestroyWindow(h);
    SelectObject(dc, viejo);
    let _ = DeleteObject(bmp.into());
    let _ = DeleteDC(dc);
    Some(())
}
thread_local! { static DATOS: Cell<(isize, i32, i32)> = const { Cell::new((0, 0, 0)) }; }

unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let con = |f: &mut dyn FnMut(&mut Mesa)| { M.with(|m| if let Ok(mut m) = m.try_borrow_mut() { if let Some(m) = m.as_mut() { f(m); m.sucia = true; } }) };
    let mover = |d: f32| con(&mut |m| if !m.cierra { m.meta += d; });
    match m {
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let q = BeginPaint(h, &mut ps);
            let (dc, w, a) = DATOS.get();
            let mut c = RECT::default();
            let _ = GetClientRect(h, &mut c);
            let dc = HDC(dc as *mut _);
            if c.right == w { let _ = BitBlt(q, 0, 0, w, a, Some(dc), 0, 0, SRCCOPY); } else { SetStretchBltMode(q, COLORONCOLOR); let _ = StretchBlt(q, 0, 0, c.right, c.bottom, Some(dc), 0, 0, w, a, SRCCOPY); }
            let _ = EndPaint(h, &ps);
        }
        PASO => mover(l.0 as f32),
        WM_MOUSEWHEEL => mover(if (w.0 >> 16) as i16 > 0 { -1.0 } else { 1.0 }),
        FIN => con(&mut |m| { let i = m.indice(m.meta.round() as i32); m.cerrar(Some(i)); }),
        CANCELA => con(&mut |m| m.cerrar(None)),
        WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) {
            VK_ESCAPE => con(&mut |m| m.cerrar(None)),
            VK_RETURN | VK_SPACE => con(&mut |m| { let i = m.indice(m.meta.round() as i32); m.cerrar(Some(i)); }),
            VK_TAB => mover(if GetKeyState(VK_SHIFT.0 as i32) < 0 { -1.0 } else { 1.0 }),
            VK_RIGHT | VK_DOWN => mover(1.0),
            VK_LEFT | VK_UP => mover(-1.0),
            _ => {}
        },
        WM_LBUTTONUP => { let (x, y) = ((l.0 & 0xFFFF) as i16 as f32, (l.0 >> 16 & 0xFFFF) as i16 as f32); con(&mut |m| { let i = m.en(x / m.k, y / m.k); m.cerrar(i); }) }
        WM_ACTIVATE => if w.0 & 0xFFFF == 0 && LISTO.get() { con(&mut |m| m.cerrar(None)); },
        WM_CLOSE => con(&mut |m| m.cerrar(None)),
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
