//! Visor de fotos, videos y música: zoom, tira de miniaturas, giro, presentación y pantalla completa.
use crate::{explorador::{self, vista::*}, gfx::*, imagenes::{self, Tipo}, ops, reproductor::{self as rep, Orden}, sistema::*};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const TIT: f32 = 40.0;
const PIE: f32 = 56.0;
const TIRA: f32 = 78.0;
const BOT: f32 = 46.0;
const MINI: f32 = 62.0;
const CIAN: u32 = 0xFF8FD8FF;
const WM_LISTA: u32 = WM_USER + 40;
const WM_CINE: u32 = WM_USER + 46;

/// La imagen y sus mitades sucesivas: alejar se ve nítido y sigue siendo rápido.
type Niveles = Arc<Vec<Pix>>;
static BUZON: Mutex<Vec<(isize, PathBuf, Option<Niveles>)>> = Mutex::new(Vec::new());

pub fn es_foto(p: &Path) -> bool { imagenes::es_imagen(p) || matches!(imagenes::ext(p).as_str(), "webp" | "heic" | "heif" | "avif" | "jfif" | "dds" | "jxl") }

pub fn sirve(p: &Path) -> bool { es_foto(p) || rep::sirve(p) }
/// Fotos y videos se miran juntos; la música va aparte.
pub fn juntos(a: &Path, b: &Path) -> bool { sirve(a) && sirve(b) && rep::es_audio(a) == rep::es_audio(b) }

#[derive(Clone, Copy, PartialEq)]
enum Z { Min, Max, Cerrar, Ant, Sig, Menos, Mas, Real, Ajustar, Girar, Pase, Completa, Eliminar, Otra, Fondo, Mini(usize) }

struct V {
    h: HWND, s: f32, w: f32, a: f32, lista: Vec<(PathBuf, bool)>, i: usize, cache: Vec<(PathBuf, Option<Niveles>)>, pedidas: Vec<PathBuf>,
    giro: Option<(PathBuf, u8, Niveles)>, zoom: Option<f32>, cx: f32, cy: f32, arr: Option<(f32, f32, f32, f32)>, zonas: Vec<(R, Z)>, sobre: Option<Z>,
    pase: bool, completa: Option<WINDOWPLACEMENT>, nc: Option<Z>, raton: u64,
    /// reproductor, lo que tiene puesto y hasta cuándo no debe tomar el archivo
    cine: Option<HWND>, puesto: Option<(PathBuf, [i32; 4], bool)>, espera: u64,
}
thread_local! { static VS: RefCell<Vec<(isize, Rc<RefCell<V>>)>> = const { RefCell::new(vec![]) }; }
pub fn ninguna() -> bool { VS.with(|v| v.borrow().is_empty()) }
fn de(h: HWND) -> Option<Rc<RefCell<V>>> { VS.with(|v| v.borrow().iter().find(|x| x.0 == h.0 as isize).map(|x| x.1.clone())) }
fn tick() -> u64 { unsafe { windows::Win32::System::SystemInformation::GetTickCount64() } }
fn en_nube(p: &Path) -> bool { let a = unsafe { GetFileAttributesW(PCWSTR(ops::ancha(p).as_ptr())) }; a != u32::MAX && a & 0x0044_1000 != 0 }

/// Abre un solo archivo y permite pasar por las demás imágenes de su carpeta.
pub fn abrir_archivo(p: &Path) {
    let mut v: Vec<PathBuf> = p.parent().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten().map(|e| e.path()).filter(|q| juntos(p, q)).collect();
    let n = |q: &Path| q.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    v.sort_by(|a, b| crate::archivos::natural(&n(a), &n(b)));
    let i = v.iter().position(|q| n(q) == n(p)).unwrap_or_else(|| { v.insert(0, p.into()); 0 });
    abrir_lista(v.into_iter().map(|p| { let n = en_nube(&p); (p, n) }).collect(), i);
}
/// Presentación a pantalla completa.
pub fn presentar(lista: Vec<(PathBuf, bool)>, i: usize) {
    if let Some(h) = crear(lista, i) { if let Some(v) = de(h) { completa(h, &v); v.borrow_mut().presentacion(true); } }
}
pub fn abrir_lista(lista: Vec<(PathBuf, bool)>, i: usize) { crear(lista, i); }
fn crear(lista: Vec<(PathBuf, bool)>, i: usize) -> Option<HWND> {
    if lista.is_empty() { return None; }
    unsafe {
        clase(w!("LonghornVisor"), Some(wp));
        let s = escala();
        let Ok(h) = CreateWindowExW(WS_EX_APPWINDOW, w!("LonghornVisor"), w!("Fotos"), WS_POPUP | WS_THICKFRAME | WS_CAPTION | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_CLIPCHILDREN,
            (130.0 * s) as i32, (50.0 * s) as i32, (1080.0 * s) as i32, (740.0 * s) as i32, None, None, None, None) else { return None };
        let mut v = V { h, s, w: 0.0, a: 0.0, i: i.min(lista.len() - 1), lista, cache: vec![], pedidas: vec![], giro: None, zoom: None, cx: 0.5, cy: 0.5, arr: None, zonas: vec![], sobre: None, pase: false, completa: None, nc: None, raton: 0, cine: None, puesto: None, espera: 0 };
        v.ir(v.i);
        VS.with(|x| x.borrow_mut().push((h.0 as isize, Rc::new(RefCell::new(v)))));
        vidrio_ventana(h);
        let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER);
        SetTimer(Some(h), 1, 700, None);
        let _ = ShowWindow(h, SW_SHOW);
        let _ = SetForegroundWindow(h);
        Some(h)
    }
}

// ---------- lectura ----------
fn leer(p: &Path) -> Option<Pix> {
    unsafe {
        let u = ops::ancha(p);
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let d = f.CreateDecoderFromFilename(PCWSTR(u.as_ptr()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand).ok()?;
        let c = d.GetFrame(0).ok()?;
        // las fotos de celular guardan aparte hacia dónde es «arriba»
        let o = orientacion(p).unwrap_or(1);
        let (mut w, mut h) = (0, 0);
        c.GetSize(&mut w, &mut h).ok()?;
        if w == 0 || h == 0 { return None; }
        let mut b: IWICBitmapSource = c.cast().ok()?;
        // imágenes gigantes: se limita a unos 60 megapíxeles para no agotar la memoria
        let k = (60e6 / (w as f64 * h as f64)).sqrt();
        if k < 1.0 {
            (w, h) = (((w as f64 * k) as u32).max(1), ((h as f64 * k) as u32).max(1));
            let e = f.CreateBitmapScaler().ok()?;
            e.Initialize(&b, w, h, WICBitmapInterpolationModeFant).ok()?;
            b = e.cast().ok()?;
        }
        let v = f.CreateFormatConverter().ok()?;
        v.Initialize(&b, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
        let mut px = vec![0u32; (w * h) as usize];
        v.CopyPixels(std::ptr::null(), w * 4, std::slice::from_raw_parts_mut(px.as_mut_ptr() as *mut u8, px.len() * 4)).ok()?;
        Some(orientar(Pix { w: w as i32, h: h as i32, d: px }, o))
    }
}
/// Lee la etiqueta de orientación EXIF de un JPEG.
fn orientacion(p: &Path) -> Option<u16> {
    use std::io::Read;
    if !matches!(imagenes::ext(p).as_str(), "jpg" | "jpeg" | "jfif") { return None; }
    let mut b = vec![];
    std::fs::File::open(p).ok()?.take(256 * 1024).read_to_end(&mut b).ok()?;
    let mut i = 2;
    // bloques del JPEG hasta dar con el APP1 que empieza por «Exif»
    while b.get(i) == Some(&0xFF) && *b.get(i + 1)? != 0xDA {
        let n = u16::from_be_bytes([*b.get(i + 2)?, *b.get(i + 3)?]) as usize;
        let c = b.get(i + 4..i + 2 + n)?;
        i += 2 + n;
        let Some(t) = c.strip_prefix(b"Exif\0\0") else { continue };
        let le = t.starts_with(b"II");
        let u2 = |k: usize| t.get(k..k + 2).map(|x| if le { u16::from_le_bytes([x[0], x[1]]) } else { u16::from_be_bytes([x[0], x[1]]) });
        let u4 = |k: usize| Some(if le { u2(k)? as usize | (u2(k + 2)? as usize) << 16 } else { (u2(k)? as usize) << 16 | u2(k + 2)? as usize });
        let d = u4(4)?;
        return (0..u2(d)? as usize).map(|k| d + 2 + k * 12).find(|k| u2(*k) == Some(0x0112)).and_then(|k| u2(k + 8));
    }
    None
}
/// Orientación EXIF (1 a 8).
fn orientar(p: Pix, o: u16) -> Pix {
    if !(2..=8).contains(&o) { return p; }
    let (w, h) = (p.w as usize, p.h as usize);
    let (nw, nh) = if o >= 5 { (h, w) } else { (w, h) };
    let mut d = Vec::with_capacity(w * h);
    for y in 0..nh { for x in 0..nw {
        let (a, b) = match o { 2 => (w - 1 - x, y), 3 => (w - 1 - x, h - 1 - y), 4 => (x, h - 1 - y), 5 => (y, x), 6 => (y, h - 1 - x), 7 => (w - 1 - y, h - 1 - x), _ => (w - 1 - y, x) };
        d.push(p.d[b * w + a]);
    } }
    Pix { w: nw as i32, h: nh as i32, d }
}
fn niveles(p: Pix) -> Vec<Pix> {
    let mut v = vec![p];
    while v.last().is_some_and(|p| p.w > 500 && p.h > 2 || p.h > 500 && p.w > 2) {
        let p = v.last().unwrap();
        let (w, h, l) = ((p.w / 2) as usize, (p.h / 2) as usize, p.w as usize);
        let mut d = Vec::with_capacity(w * h);
        for y in 0..h {
            let (a, b) = (&p.d[y * 2 * l..], &p.d[(y * 2 + 1) * l..]);
            for x in 0..w {
                let q = [a[x * 2], a[x * 2 + 1], b[x * 2], b[x * 2 + 1]];
                // dos canales por suma: promedia los cuatro píxeles sin desbordar
                let lo: u32 = q.iter().map(|c| c & 0x00FF_00FF).sum::<u32>() + 0x0002_0002;
                let hi: u32 = q.iter().map(|c| c >> 8 & 0x00FF_00FF).sum::<u32>() + 0x0002_0002;
                d.push(lo >> 2 & 0x00FF_00FF | (hi >> 2 & 0x00FF_00FF) << 8);
            }
        }
        v.push(Pix { w: w as i32, h: h as i32, d });
    }
    v
}
fn pedir(h: HWND, p: PathBuf) {
    let h = h.0 as isize;
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let o = leer(&p).or_else(|| Pix::de_archivo(&p, 8000)).map(|x| Arc::new(niveles(x)));
        BUZON.lock().unwrap().push((h, p, o));
        let _ = PostMessageW(Some(HWND(h as *mut _)), WM_LISTA, WPARAM(0), LPARAM(0));
    });
}

impl V {
    fn pintar(&self) { unsafe { let _ = InvalidateRect(Some(self.h), None, false); } }
    fn ruta(&self) -> &PathBuf { &self.lista[self.i].0 }
    fn ir(&mut self, i: usize) {
        self.i = i;
        (self.zoom, self.cx, self.cy, self.arr) = (None, 0.5, 0.5, None);
        let n = self.lista.len();
        // la actual y sus vecinas quedan listas; las que están solo en la nube no se adelantan
        let q: Vec<usize> = if n == 1 { vec![i] } else { vec![i, (i + 1) % n, (i + n - 1) % n] };
        let cerca: Vec<PathBuf> = q.iter().map(|k| self.lista[*k].0.clone()).collect();
        self.cache.retain(|c| cerca.contains(&c.0));
        for (k, p) in q.into_iter().zip(cerca) {
            if rep::sirve(&p) || (self.lista[k].1 && k != i) || self.pedidas.contains(&p) || self.cache.iter().any(|c| c.0 == p) { continue; }
            self.pedidas.push(p.clone());
            pedir(self.h, p);
        }
        let u = ws(&self.ruta().file_name().unwrap_or_default().to_string_lossy());
        unsafe { let _ = SetWindowTextW(self.h, PCWSTR(u.as_ptr())); }
    }
    fn es_cine(&self) -> bool { rep::sirve(self.ruta()) }
    /// Dónde va el reproductor ahora mismo, en píxeles.
    fn meta_cine(&self) -> Option<(PathBuf, [i32; 4], bool)> {
        if !self.es_cine() || tick() < self.espera { return None; }
        let (a, c) = (self.area(), self.completa.is_some());
        let a = if c { a } else { a.meter(3.0) };
        let p = |v: f32| (v * self.s).round() as i32;
        Some((self.ruta().clone(), [p(a.x), p(a.y), p(a.w), p(a.h)], c))
    }
    fn paso(&mut self, d: isize) { let n = self.lista.len() as isize; self.ir((self.i as isize + d).rem_euclid(n) as usize); }
    /// None: aún cargando. Some(None): no se pudo leer.
    fn imagen(&self) -> Option<Option<Niveles>> {
        if let Some((p, _, n)) = &self.giro { if p == self.ruta() { return Some(Some(n.clone())); } }
        self.cache.iter().find(|c| c.0 == *self.ruta()).map(|c| c.1.clone())
    }
    fn area(&self) -> R {
        if self.completa.is_some() { r(0.0, 0.0, self.w, self.a) }
        else { r(8.0, TIT + 2.0, self.w - 16.0, (self.a - TIT - PIE - if self.lista.len() > 1 { TIRA } else { 0.0 } - 4.0).max(50.0)) }
    }
    /// Escala actual en píxeles de pantalla por píxel de imagen.
    fn esc(&self, p: &Pix) -> f32 {
        let a = self.area();
        let m = if self.completa.is_some() { 0.0 } else { 16.0 };
        self.zoom.unwrap_or_else(|| ((a.w - m) * self.s / p.w as f32).min((a.h - m) * self.s / p.h as f32).min(1.0))
    }
    fn acercar(&mut self, f: f32, punto: Option<(f32, f32)>) {
        let Some(Some(n)) = self.imagen() else { return };
        let (p, a, e) = (&n[0], self.area(), self.esc(&n[0]));
        self.zoom = None;
        let ajuste = self.esc(p);
        let q = (e * f).clamp((ajuste * 0.5).min(1.0), 24.0);
        // el punto bajo el mouse no se mueve
        let (x, y) = punto.unwrap_or((a.x + a.w / 2.0, a.y + a.h / 2.0));
        let (dx, dy) = ((x - a.x - a.w / 2.0) * self.s, (y - a.y - a.h / 2.0) * self.s);
        self.cx += dx / p.w as f32 * (1.0 / e - 1.0 / q);
        self.cy += dy / p.h as f32 * (1.0 / e - 1.0 / q);
        self.zoom = Some(q);
        self.limitar();
    }
    fn limitar(&mut self) {
        let Some(Some(n)) = self.imagen() else { return };
        let (p, a, e) = (&n[0], self.area(), self.esc(&n[0]));
        let l = |c: f32, v: f32, t: f32| { let m = v * self.s / (t * e) / 2.0; if m >= 0.5 { 0.5 } else { c.clamp(m, 1.0 - m) } };
        (self.cx, self.cy) = (l(self.cx, a.w, p.w as f32), l(self.cy, a.h, p.h as f32));
    }
    fn girar(&mut self) {
        let Some(Some(n)) = self.imagen() else { return };
        let v = match &self.giro { Some((p, v, _)) if p == self.ruta() => (v + 1) % 4, _ => 1 };
        let g: Vec<Pix> = n.iter().map(|p| orientar(Pix { w: p.w, h: p.h, d: p.d.clone() }, 6)).collect();
        self.giro = if v == 0 { None } else { Some((self.ruta().clone(), v, Arc::new(g))) };
        (self.zoom, self.cx, self.cy) = (None, 0.5, 0.5);
    }
    fn presentacion(&mut self, si: bool) {
        self.pase = si && self.lista.len() > 1;
        unsafe { if self.pase { SetTimer(Some(self.h), 2, 4000, None); } else { let _ = KillTimer(Some(self.h), 2); } }
    }

    fn dibujar(&mut self, g: &G, w: f32, h: f32) {
        let mut z = vec![];
        // crear o mover el reproductor reparte mensajes: se hace fuera del dibujo
        if self.meta_cine() != self.puesto { unsafe { let _ = PostMessageW(Some(self.h), WM_CINE, WPARAM(0), LPARAM(0)); } }
        let cine = self.es_cine();
        if cine && self.completa.is_some() { g.rect(r(0.0, 0.0, w, h), 0xFF000000); self.zonas = z; return; }
        let a = self.area();
        let com = self.completa.is_some();
        if com { g.rect(r(0.0, 0.0, w, h), 0xFF000000); } else {
            g.grad(r(0.0, 0.0, w, h), vid(0x74143A66), vid(0x86061426));
            g.halo(r(-w * 0.25, -260.0, w * 0.8, 520.0), 0x6A2FA6F0);
            g.halo(r(w * 0.42, -300.0, w * 0.8, 560.0), 0x5030D8C0);
            g.grad(r(0.0, 0.0, w, 22.0), 0x40FFFFFF, 0x00FFFFFF);
            g.rect(r(0.0, 0.0, w, 1.0), 0x70E8F8FF);
            g.redondo(a, 12.0, vid(0x8C050F1E), vid(0x96020812));
        }
        let img = self.imagen();
        let mut info = String::new();
        match &img {
            None if cine => {}
            None => g.texto_v("Abriendo…", a, 14.0, 0xFFA9CBE2, false, Al::Cen),
            Some(None) => g.texto_v("No se pudo abrir esta imagen. Prueba con «Abrir con…».", a, 14.0, 0xFFFFD9C4, false, Al::Cen),
            Some(Some(n)) => {
                let (p, e) = (&n[0], self.esc(&n[0]));
                info = format!("{} × {}   ·   {:.0}%", p.w, p.h, e * 100.0);
                // tamaño en unidades lógicas y esquina de la imagen completa
                let (iw, ih) = (p.w as f32 * e / self.s, p.h as f32 * e / self.s);
                let (ix, iy) = (a.x + a.w / 2.0 - iw * self.cx, a.y + a.h / 2.0 - ih * self.cy);
                let (x0, y0) = (ix.max(a.x), iy.max(a.y));
                let (x1, y1) = ((ix + iw).min(a.x + a.w), (iy + ih).min(a.y + a.h));
                if x1 > x0 && y1 > y0 {
                    let q = n.iter().rev().find(|q| q.w as f32 >= p.w as f32 * e * 0.98).unwrap_or(p);
                    let (kx, ky) = (q.w as f32 / iw, q.h as f32 / ih);
                    if !com && self.zoom.is_none() { g.redondo(r(x0 - 3.0, y0 - 1.0, x1 - x0 + 6.0, y1 - y0 + 6.0), 6.0, 0x60000000, 0x60000000); }
                    g.recorte(Some(r(x0, y0, x1 - x0, y1 - y0)));
                    if p.d.iter().step_by(997).any(|c| c >> 24 < 255) { cuadros(g, r(x0, y0, x1 - x0, y1 - y0)); }
                    // se pide por píxeles enteros: el recorte quita lo que sobra y el borde no sangra
                    let (u0, v0) = (((x0 - ix) * kx).floor().max(0.0), ((y0 - iy) * ky).floor().max(0.0));
                    let (u1, v1) = (((x1 - ix) * kx).ceil().min(q.w as f32), ((y1 - iy) * ky).ceil().min(q.h as f32));
                    g.parte(q, r(u0, v0, u1 - u0, v1 - v0), r(ix + u0 / kx, iy + v0 / ky, (u1 - u0) / kx, (v1 - v0) / ky), e >= 3.0);
                    g.recorte(None);
                }
            }
        }
        if !com { g.borde(a, 12.0, 0x3CC4E8FF); }
        let nombre = self.ruta().file_name().unwrap_or_default().to_string_lossy().into_owned();
        // en pantalla completa los controles aparecen solo al mover el mouse
        if com && tick() - self.raton > 2200 { self.zonas = z; return; }
        if !com {
            g.emblema(22.0, 21.0, 24.0, true);
            g.texto_v(&nombre, r(44.0, 5.0, w - 44.0 - BOT * 3.0 - 230.0, 32.0), 14.0, 0xFFFFFFFF, true, Al::Izq);
            g.texto_v(&info, r(w - BOT * 3.0 - 230.0, 5.0, 216.0, 32.0), 12.0, 0xFFC9E6F8, false, Al::Der);
            for (i, q) in [Z::Min, Z::Max, Z::Cerrar].into_iter().enumerate() {
                let b = r(w - BOT * (3 - i) as f32, 0.0, BOT, 32.0);
                if self.sobre == Some(q) { if q == Z::Cerrar { g.grad(b, 0xF0F08A6A, 0xF0B8321A) } else { g.grad(b, 0x70FFFFFF, 0x30A9D6F2) } }
                let (cx, cy) = (b.x + BOT / 2.0, 16.0);
                match q { Z::Min => g.linea(cx - 5.0, cy, cx + 5.0, cy, 0xFFFFFFFF, 1.3), Z::Max => g.borde(r(cx - 5.0, cy - 5.0, 10.0, 10.0), 1.5, 0xFFFFFFFF), _ => equis(g, cx, cy, 4.8, 0xFFFFFFFF, 1.3) }
                z.push((b, q));
            }
        }
        let n = self.lista.len();
        if n > 1 && !com {
            // tira de miniaturas centrada en la actual
            let y = a.y + a.h + 8.0;
            let caben = (((w - 24.0) / (MINI + 6.0)) as usize).min(n);
            let ini = self.i.saturating_sub(caben / 2).min(n - caben);
            let x0 = (w - caben as f32 * (MINI + 6.0) + 6.0) / 2.0;
            for k in 0..caben {
                let j = ini + k;
                let q = r(x0 + k as f32 * (MINI + 6.0), y, MINI, MINI);
                let act = j == self.i;
                if act { g.halo(r(q.x - 14.0, q.y - 14.0, MINI + 28.0, MINI + 28.0), 0xA04FC3FF); }
                pildora(g, q, 8.0, act || self.sobre == Some(Z::Mini(j)));
                let px = ((MINI - 10.0) * self.s) as i32;
                let (p, nube) = &self.lista[j];
                if let Some(m) = imagenes::pedir(self.h, format!("m:v{px}:{}", p.display()), p.clone(), px, if *nube { Tipo::Icono } else { Tipo::Miniatura }) { g.encajar(&m, q.meter(5.0)); }
                if act { g.borde(q, 8.0, CIAN); }
                z.push((q, Z::Mini(j)));
            }
        }
        if n > 1 && !cine {
            for (q, x, der) in [(Z::Ant, a.x + 34.0, false), (Z::Sig, a.x + a.w - 34.0, true)] {
                boton_nav(g, x, a.y + a.h / 2.0, 38.0, der, self.sobre == Some(q), true);
                z.push((r(x - 24.0, a.y + a.h / 2.0 - 24.0, 48.0, 48.0), q));
            }
        }
        // controles
        let mut bs: Vec<(&str, Z, bool)> = vec![("−", Z::Menos, false), ("+", Z::Mas, false), ("100%", Z::Real, false), ("Ajustar", Z::Ajustar, self.zoom.is_none()), ("Girar", Z::Girar, false)];
        if cine { bs.clear(); }
        if n > 1 { bs.push(("Presentación", Z::Pase, self.pase)); }
        bs.extend([(if com { "Salir de pantalla completa" } else { "Pantalla completa" }, Z::Completa, false), ("Eliminar", Z::Eliminar, false)]);
        if !cine { bs.push(("De fondo", Z::Fondo, false)); }
        bs.push(("Abrir con…", Z::Otra, false));
        let an: Vec<f32> = bs.iter().map(|b| g.ancho(b.0, 12.5, false) + 20.0).collect();
        let tot: f32 = an.iter().sum::<f32>() + 12.0;
        let c = r((w - tot) / 2.0, h - PIE + 9.0, tot, 38.0);
        g.redondo(c, 19.0, if com { 0xD0102A44 } else { 0x44FFFFFF }, if com { 0xD0061220 } else { 0x10FFFFFF });
        g.borde(c, 19.0, 0x58CBEBFF);
        z.push((c, Z::Mini(self.i)));
        let mut x = c.x + 6.0;
        for ((t, q, m), l) in bs.into_iter().zip(an) {
            let b = r(x, c.y + 6.0, l, 26.0);
            if self.sobre == Some(q) || m { pildora(g, b, 13.0, self.sobre == Some(q)); }
            g.texto_v(t, b, 12.5, 0xFFF2FAFF, m, Al::Cen);
            z.push((b, q));
            x += l;
        }
        if n > 1 && c.x > 90.0 { g.texto_v(&format!("{} de {n}", self.i + 1), r(16.0, c.y, 90.0, c.h), 12.5, 0xFFC9E6F8, false, Al::Izq); }
        self.zonas = z;
    }
}
/// Damero para las partes transparentes.
fn cuadros(g: &G, a: R) {
    g.rect(a, 0xFFDCE6EE);
    let n = 14.0;
    for j in 0..(a.h / n) as i32 + 1 { for i in 0..(a.w / n) as i32 + 1 { if (i + j) % 2 == 0 { g.rect(r(a.x + i as f32 * n, a.y + j as f32 * n, n, n), 0xFFB9C9D6); } } }
}

fn completa(h: HWND, v: &Rc<RefCell<V>>) {
    unsafe {
        let antes = v.borrow().completa;
        let marco = (WS_THICKFRAME | WS_CAPTION).0 as i32;
        let e = GetWindowLongW(h, GWL_STYLE);
        // cambiar el tamaño envía mensajes: el estado no puede estar tomado
        if let Some(p) = antes {
            v.borrow_mut().completa = None;
            SetWindowLongW(h, GWL_STYLE, e | marco);
            let _ = SetWindowPlacement(h, &p);
            let _ = SetWindowPos(h, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE);
        } else {
            let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            let _ = GetWindowPlacement(h, &mut p);
            let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m);
            { let mut x = v.borrow_mut(); x.completa = Some(p); x.raton = tick(); }
            SetWindowLongW(h, GWL_STYLE, e & !marco);
            let q = m.rcMonitor;
            let _ = SetWindowPos(h, Some(HWND_TOPMOST), q.left, q.top, q.right - q.left, q.bottom - q.top, SWP_FRAMECHANGED);
        }
    }
}
fn accion(h: HWND, v: &Rc<RefCell<V>>, z: Z) {
    let mut e = v.borrow_mut();
    match z {
        Z::Ant => e.paso(-1),
        Z::Sig => e.paso(1),
        Z::Menos => e.acercar(1.0 / 1.25, None),
        Z::Mas => e.acercar(1.25, None),
        Z::Real => { if let Some(Some(n)) = e.imagen() { let f = 1.0 / e.esc(&n[0]); e.acercar(f, None); } }
        Z::Ajustar => (e.zoom, e.cx, e.cy) = (None, 0.5, 0.5),
        Z::Girar => e.girar(),
        Z::Pase => { let p = !e.pase; e.presentacion(p); }
        Z::Completa => { drop(e); completa(h, v); v.borrow().pintar(); return; }
        // va a la papelera; si Windows pregunta y se cancela, la imagen sigue en la lista
        Z::Eliminar => { let p = e.ruta().clone(); e.presentacion(false); e.espera = tick() + 1500; let c = e.cine; e.puesto = None; drop(e); if let Some(c) = c { rep::soltar(c); } ops::eliminar(h, vec![p], false); return; }
        Z::Fondo => { let p = e.ruta().clone(); drop(e); poner_fondo_archivo(&p); return; }
        Z::Otra => { let p = e.ruta().clone(); let c = e.cine; drop(e); if let Some(c) = c { rep::orden(c, Orden::Pausa); } ops::elegir_programa(h, &p); return; }
        Z::Mini(i) => if i != e.i { e.ir(i) },
        Z::Min | Z::Max | Z::Cerrar => {}
    }
    e.pintar();
}

unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_NCCALCSIZE if w.0 != 0 => {
            if GetWindowLongW(h, GWL_STYLE) as u32 & WS_THICKFRAME.0 != 0 {
                let (x, y) = borde_max(h);
                let q = &mut (*(l.0 as *mut NCCALCSIZE_PARAMS)).rgrc[0];
                q.left += x; q.right -= x; q.bottom -= y;
                if IsZoomed(h).as_bool() { q.top += y; }
            }
            return LRESULT(0);
        }
        WM_NCACTIVATE => return DefWindowProcW(h, m, WPARAM(1), LPARAM(-1)),
        WM_ERASEBKGND => return LRESULT(1),
        _ => {}
    }
    let Some(v) = de(h) else { return DefWindowProcW(h, m, w, l) };
    let zona = |e: &V, x: f32, y: f32| e.zonas.iter().rev().find(|z| z.0.contiene(x, y)).map(|z| z.1);
    match m {
        WM_PAINT => { let s = escala(); match v.try_borrow_mut() { Ok(mut e) => pintar(h, s, |g, a, b| e.dibujar(g, a, b)), Err(_) => { let _ = ValidateRect(Some(h), None); } } }
        WM_SIZE => if let Ok(mut e) = v.try_borrow_mut() { let mut c = RECT::default(); let _ = GetClientRect(h, &mut c); (e.w, e.a) = (c.right as f32 / e.s, c.bottom as f32 / e.s); e.limitar(); e.pintar(); },
        WM_GETMINMAXINFO => { let s = escala(); (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: (760.0 * s) as i32, y: (420.0 * s) as i32 }; }
        WM_NCHITTEST => {
            let d = DefWindowProcW(h, m, w, l);
            let Ok(e) = v.try_borrow() else { return d };
            if d.0 as u32 != HTCLIENT || e.completa.is_some() { return d; }
            let (px, py) = punto(h, l);
            let (x, y) = (px as f32 / e.s, py as f32 / e.s);
            if y < 5.0 && !IsZoomed(h).as_bool() && x < e.w - BOT * 3.0 { return LRESULT(HTTOP as isize); }
            return LRESULT(match zona(&e, x, y) { Some(Z::Min) => HTMINBUTTON, Some(Z::Max) => HTMAXBUTTON, Some(Z::Cerrar) => HTCLOSE, None if y < TIT => HTCAPTION, _ => HTCLIENT } as isize);
        }
        WM_NCMOUSEMOVE | WM_NCMOUSELEAVE | WM_NCLBUTTONDOWN | WM_NCLBUTTONUP | WM_NCLBUTTONDBLCLK => {
            let z = if m == WM_NCMOUSELEAVE { None } else { match w.0 as u32 { HTMINBUTTON => Some(Z::Min), HTMAXBUTTON => Some(Z::Max), HTCLOSE => Some(Z::Cerrar), _ => None } };
            let mut hacer = None;
            if let Ok(mut e) = v.try_borrow_mut() {
                if e.sobre != z { e.sobre = z; e.pintar(); }
                if m == WM_NCMOUSEMOVE && z.is_some() { let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: h, dwHoverTime: 0 }; let _ = TrackMouseEvent(&mut t); }
                if m == WM_NCLBUTTONDOWN { e.nc = z; }
                if m == WM_NCLBUTTONUP && z.is_some() && e.nc.take() == z { hacer = z; }
            }
            match hacer {
                Some(Z::Min) => { let _ = ShowWindow(h, SW_MINIMIZE); }
                Some(Z::Max) => { let _ = ShowWindow(h, if IsZoomed(h).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }); }
                Some(Z::Cerrar) => { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); }
                _ => {}
            }
            if z.is_none() { return DefWindowProcW(h, m, w, l); }
        }
        WM_MOUSEMOVE => {
            let mut e = v.borrow_mut();
            let (x, y) = raton(l, e.s);
            let oculto = tick() - e.raton > 2200;
            e.raton = tick();
            if let Some((x0, y0, cx, cy)) = e.arr {
                if let Some(Some(n)) = e.imagen() {
                    let k = e.esc(&n[0]) / e.s;
                    e.cx = cx - (x - x0) / (n[0].w as f32 * k);
                    e.cy = cy - (y - y0) / (n[0].h as f32 * k);
                    e.limitar();
                    e.pintar();
                }
            } else { let z = zona(&e, x, y); if e.sobre != z || (oculto && e.completa.is_some()) { e.sobre = z; seguir_raton(h); e.pintar(); } }
        }
        WM_MOUSELEAVE => { let mut e = v.borrow_mut(); e.sobre = None; e.pintar(); }
        WM_LBUTTONDOWN => {
            let mut e = v.borrow_mut();
            let (x, y) = raton(l, e.s);
            if zona(&e, x, y).is_none() && e.area().contiene(x, y) { e.arr = Some((x, y, e.cx, e.cy)); drop(e); SetCapture(h); }
        }
        WM_LBUTTONUP => {
            let (z, arr) = { let mut e = v.borrow_mut(); let (x, y) = raton(l, e.s); let a = e.arr.take().is_some(); (zona(&e, x, y), a) };
            if arr { let _ = ReleaseCapture(); } else if let Some(z) = z { accion(h, &v, z); }
        }
        WM_LBUTTONDBLCLK => {
            let (z, p, libre) = { let e = v.borrow(); let p = raton(l, e.s); (zona(&e, p.0, p.1), p, e.zoom.is_none()) };
            if z.is_some() { return wp(h, WM_LBUTTONDOWN, w, l); }
            if libre { let mut e = v.borrow_mut(); if let Some(Some(n)) = e.imagen() { let k = e.esc(&n[0]); e.acercar(if k > 0.95 { 2.0 } else { 1.0 / k }, Some(p)); } e.pintar(); } else { accion(h, &v, Z::Ajustar); }
        }
        // deslizar dos dedos hacia un lado pasa una sola foto por gesto
        WM_MOUSEHWHEEL => {
            thread_local! { static GESTO: std::cell::Cell<(f32, u64, bool)> = const { std::cell::Cell::new((0.0, 0, false)) }; }
            let (mut s, t, mut ya) = GESTO.get();
            if tick() - t > 220 { (s, ya) = (0.0, false); }
            s += (w.0 >> 16) as i16 as f32;
            if !ya && s.abs() >= 100.0 { ya = true; accion(h, &v, if s > 0.0 { Z::Sig } else { Z::Ant }); }
            GESTO.set((s, tick(), ya));
        }
        WM_MOUSEWHEEL => {
            let mut e = v.borrow_mut();
            let (px, py) = punto(h, l);
            let p = (px as f32 / e.s, py as f32 / e.s);
            let d = (w.0 >> 16) as i16 as f32 / 120.0;
            if e.es_cine() { let c = e.cine; drop(e); if let Some(c) = c { rep::orden(c, Orden::Volumen(d * 0.05)); } return LRESULT(0); }
            if e.area().contiene(p.0, p.1) { e.acercar(1.2f32.powf(d), Some(p)); } else if d != 0.0 { e.paso(if d > 0.0 { -1 } else { 1 }); }
            e.pintar();
        }
        WM_XBUTTONUP => { accion(h, &v, if (w.0 >> 16) & 1 != 0 { Z::Ant } else { Z::Sig }); return LRESULT(1); }
        WM_KEYDOWN if v.borrow().es_cine() && v.borrow().cine.is_some() && GetKeyState(VK_CONTROL.0 as i32) >= 0
            && matches!(VIRTUAL_KEY(w.0 as u16), VK_SPACE | VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_M) => {
            let c = v.borrow().cine.unwrap();
            rep::orden(c, match VIRTUAL_KEY(w.0 as u16) { VK_SPACE => Orden::Alternar, VK_LEFT => Orden::Saltar(-5.0), VK_RIGHT => Orden::Saltar(5.0), VK_UP => Orden::Volumen(0.05), VK_DOWN => Orden::Volumen(-0.05), _ => Orden::Mudo });
        }
        WM_CINE => {
            let (meta, puesto, cine) = { let e = v.borrow(); (e.meta_cine(), e.puesto.clone(), e.cine) };
            if meta == puesto { return LRESULT(0); }
            v.borrow_mut().puesto = meta.clone();
            match (meta, cine) {
                (Some((p, q, com)), c) => {
                    let nuevo = c.is_none();
                    let varias = v.borrow().lista.len() > 1;
                    let Some(c) = c.or_else(|| rep::crear(h, varias)) else { return LRESULT(0) };
                    if nuevo { v.borrow_mut().cine = Some(c); }
                    rep::colocar(c, q[0], q[1], q[2], q[3], com);
                    if puesto.is_none_or(|x| x.0 != p) { rep::abrir(c, &p); }
                }
                (None, Some(c)) => { v.borrow_mut().cine = None; rep::cerrar(c); }
                _ => {}
            }
        }
        rep::WM_PIDE => match w.0 {
            rep::PIDE_COMPLETA => accion(h, &v, Z::Completa),
            rep::PIDE_ANTERIOR => accion(h, &v, Z::Ant),
            rep::PIDE_SIGUIENTE => accion(h, &v, Z::Sig),
            rep::PIDE_OTRO => accion(h, &v, Z::Otra),
            // al terminar sigue la presentación o la canción siguiente
            _ => { let sigue = { let e = v.borrow(); e.pase || (rep::es_audio(e.ruta()) && e.i + 1 < e.lista.len()) }; if sigue { accion(h, &v, Z::Sig); } }
        },
        WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) {
            VK_LEFT | VK_PRIOR | VK_UP => accion(h, &v, Z::Ant),
            VK_RIGHT | VK_NEXT | VK_DOWN | VK_SPACE => accion(h, &v, Z::Sig),
            VK_HOME => accion(h, &v, Z::Mini(0)),
            VK_END => { let n = v.borrow().lista.len(); accion(h, &v, Z::Mini(n - 1)) }
            VK_ADD | VK_OEM_PLUS => accion(h, &v, Z::Mas),
            VK_SUBTRACT | VK_OEM_MINUS => accion(h, &v, Z::Menos),
            VK_0 | VK_NUMPAD0 => accion(h, &v, Z::Ajustar),
            VK_1 | VK_NUMPAD1 => accion(h, &v, Z::Real),
            VK_R => accion(h, &v, Z::Girar),
            VK_F5 => accion(h, &v, Z::Pase),
            VK_F11 | VK_F | VK_RETURN => accion(h, &v, Z::Completa),
            VK_DELETE => accion(h, &v, Z::Eliminar),
            VK_ESCAPE => if v.borrow().completa.is_some() { accion(h, &v, Z::Completa) } else { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); },
            _ => {}
        },
        WM_SYSKEYDOWN if w.0 as u16 == VK_F4.0 => { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); }
        WM_TIMER => {
            let mut e = v.borrow_mut();
            if w.0 == 2 {
                // no se adelanta si la siguiente todavía se está abriendo
                if e.pase && !e.es_cine() && e.arr.is_none() && e.imagen().is_some() { e.paso(1); }
            } else if !e.ruta().to_string_lossy().starts_with("\\\\") && !e.ruta().exists() {
                let i = e.i;
                e.lista.remove(i);
                if e.lista.is_empty() { drop(e); let _ = DestroyWindow(h); return LRESULT(0); }
                let i = i.min(e.lista.len() - 1);
                e.ir(i);
            } else if e.completa.is_none() { return LRESULT(0); }
            e.pintar();
        }
        WM_LISTA => {
            let ms: Vec<_> = { let mut b = BUZON.lock().unwrap(); let (a, o): (Vec<_>, Vec<_>) = std::mem::take(&mut *b).into_iter().partition(|x| x.0 == h.0 as isize); *b = o; a };
            let mut e = v.borrow_mut();
            for (_, p, n) in ms {
                e.pedidas.retain(|q| *q != p);
                let k = e.lista.len();
                let d = e.lista.iter().position(|q| q.0 == p).map(|j| (j + k - e.i) % k);
                // si ya se pasó de largo, no vale la pena guardarla
                if d.is_some_and(|d| d <= 1 || d == k - 1) { e.cache.push((p, n)); }
            }
            e.pintar();
        }
        imagenes::WM_IMAGEN => { let _ = InvalidateRect(Some(h), None, false); }
        WM_CLOSE => { let _ = DestroyWindow(h); }
        WM_DESTROY => { VS.with(|x| x.borrow_mut().retain(|x| x.0 != h.0 as isize)); explorador::cerrar_si_solo(); }
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
