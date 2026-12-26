//! Elegir fondo de pantalla: buscador de Wallhaven y los que ya tienes guardados.
use crate::{anime, campo::Campo, explorador::{self, vista::*}, gfx::*, imagenes::{self, Tipo}, red, sistema::*, tema};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Condvar, LazyLock, Mutex, Once};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const TIT: f32 = 40.0;
const CAB: f32 = 92.0;
const BOT: f32 = 46.0;
const CIAN: u32 = 0xFF8FD8FF;
const WM_NOVEDAD: u32 = WM_USER + 50;
const ORDENES: [(&str, &str); 4] = [("Populares", "toplist"), ("Nuevos", "date_added"), ("Favoritos", "favorites"), ("Al azar", "random")];
const TIPOS: [&str; 3] = ["General", "Anime", "Personas"];

#[derive(Clone, Copy, PartialEq)]
enum Z { Min, Max, Cerrar, Web, Mios, Buscar, Borrar, Orden(usize), Tipo(usize), Foto(usize), Poner, Guardar, Abrir, Atras, Fuera, Carpeta, Anterior, Efecto, Tapa }

#[derive(Clone)]
struct Foto { id: String, mini: String, ruta: String, medida: String, bytes: u64, favoritos: u64, local: Option<Origen> }
#[derive(Clone, PartialEq)]
enum Origen { Archivo(PathBuf), Anime, Longhorn }

enum Aviso { Pagina(u32, u32, u32, Vec<Foto>), Fallo(u32, String), Listo(String, bool), Error(String) }
static BUZON: Mutex<Vec<(isize, Aviso)>> = Mutex::new(Vec::new());
static MINIS: LazyLock<Mutex<HashMap<String, Option<Arc<Pix>>>>> = LazyLock::new(Default::default);
static COLA: LazyLock<(Mutex<Vec<(String, String, isize)>>, Condvar)> = LazyLock::new(Default::default);
static HILOS: Once = Once::new();
static GEN: AtomicU32 = AtomicU32::new(0);
static AVANCE: (AtomicUsize, AtomicUsize) = (AtomicUsize::new(0), AtomicUsize::new(0));
static BAJANDO: AtomicBool = AtomicBool::new(false);
static CANCELAR: AtomicBool = AtomicBool::new(false);

fn avisar(h: isize, a: Aviso) { BUZON.lock().unwrap().push((h, a)); unsafe { let _ = PostMessageW(Some(HWND(h as *mut _)), WM_NOVEDAD, WPARAM(0), LPARAM(0)); } }

/// Solo se aceptan direcciones del propio Wallhaven.
fn partir<'a>(url: &'a str, host: &str) -> Option<&'a str> { url.strip_prefix("https://")?.strip_prefix(host).filter(|r| r.starts_with('/')) }

struct Consulta { q: String, orden: usize, tipos: [bool; 3], pagina: u32, semilla: String }
fn buscar(h: isize, c: Consulta) {
    let g = if c.pagina == 1 { GEN.fetch_add(1, Relaxed) + 1 } else { GEN.load(Relaxed) };
    std::thread::spawn(move || {
        // con búsqueda escrita, los más pertinentes primero en vez de los populares del mes
        let orden = if !c.q.is_empty() && c.orden == 0 { "relevance" } else { ORDENES[c.orden].1 };
        let (w, a) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
        let t: String = c.tipos.iter().map(|t| if *t { '1' } else { '0' }).collect();
        // purity=100: solo contenido apto para todo público
        let mut r = format!("/api/v1/search?purity=100&categories={t}&sorting={orden}&order=desc&atleast={w}x{a}&ratios=landscape&page={}", c.pagina);
        if !c.q.is_empty() { r += &format!("&q={}", red::cod(&c.q)); }
        if orden == "toplist" { r += "&topRange=1M"; }
        if orden == "random" { r += &format!("&seed={}", c.semilla); }
        match red::json("wallhaven.cc", &r) {
            Ok(v) => {
                let s = |x: &serde_json::Value| x.as_str().unwrap_or("").to_string();
                let f: Vec<Foto> = v["data"].as_array().into_iter().flatten().filter(|x| x["purity"].as_str() == Some("sfw")).map(|x| Foto {
                    id: s(&x["id"]).chars().filter(|c| c.is_ascii_alphanumeric()).take(16).collect(), mini: s(&x["thumbs"]["large"]), ruta: s(&x["path"]), medida: s(&x["resolution"]).replace('x', " × "),
                    bytes: x["file_size"].as_u64().unwrap_or(0), favoritos: x["favorites"].as_u64().unwrap_or(0), local: None,
                }).filter(|f| !f.id.is_empty()).collect();
                avisar(h, Aviso::Pagina(g, c.pagina, v["meta"]["last_page"].as_u64().unwrap_or(1) as u32, f));
            }
            Err(e) => avisar(h, Aviso::Fallo(g, e)),
        }
    });
}
fn miniatura(h: HWND, f: &Foto) -> Option<Arc<Pix>> {
    let mut m = MINIS.lock().unwrap();
    if let Some(i) = m.get(&f.id) { return i.clone(); }
    if m.len() > 400 { m.clear(); }
    m.insert(f.id.clone(), None);
    drop(m);
    HILOS.call_once(|| for _ in 0..4 { std::thread::spawn(|| loop {
        let (id, url, h) = { let mut q = COLA.0.lock().unwrap(); loop { match q.pop() { Some(p) => break p, None => q = COLA.1.wait(q).unwrap() } } };
        let p = partir(&url, "th.wallhaven.cc").and_then(|r| red::bajar("th.wallhaven.cc", r, 3_000_000, &|_, _| true).ok()).filter(|r| r.0 == 200).and_then(|r| Pix::de_bytes(&r.1));
        // si falló, se olvida para poder pedirla otra vez más adelante
        match p { Some(p) => { MINIS.lock().unwrap().insert(id, Some(Arc::new(p))); } None => { std::thread::sleep(std::time::Duration::from_secs(2)); MINIS.lock().unwrap().remove(&id); } }
        unsafe { let _ = PostMessageW(Some(HWND(h as *mut _)), imagenes::WM_IMAGEN, WPARAM(0), LPARAM(0)); }
    }); });
    COLA.0.lock().unwrap().push((f.id.clone(), f.mini.clone(), h.0 as isize));
    COLA.1.notify_one();
    None
}

pub fn carpeta_fondos() -> PathBuf {
    let b = unsafe { SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None).ok().and_then(|p| { let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as *const _)); s }) };
    let d = b.map(PathBuf::from).unwrap_or_else(carpeta).join("Fondos Longhorn");
    let _ = std::fs::create_dir_all(&d);
    d
}
fn archivo(f: &Foto) -> PathBuf { carpeta_fondos().join(format!("wallhaven-{}.{}", f.id, if f.ruta.ends_with(".png") { "png" } else { "jpg" })) }
/// Baja la imagen original a tu carpeta y, si `poner`, la deja de fondo.
fn descargar(h: isize, f: Foto, poner: bool) {
    let d = archivo(&f);
    if d.exists() { return avisar(h, Aviso::Listo(d.display().to_string(), poner)); }
    if BAJANDO.swap(true, Relaxed) { return; }
    CANCELAR.store(false, Relaxed);
    AVANCE.0.store(0, Relaxed);
    AVANCE.1.store(f.bytes as usize, Relaxed);
    std::thread::spawn(move || {
        let r = (|| {
            let r = partir(&f.ruta, "w.wallhaven.cc").ok_or("Dirección no válida")?;
            let ult = std::cell::Cell::new(0);
            let (c, b) = red::bajar("w.wallhaven.cc", r, 80_000_000, &|n, t| {
                AVANCE.0.store(n, Relaxed);
                if t > 0 { AVANCE.1.store(t, Relaxed); }
                if n - ult.get() > 200_000 { ult.set(n); unsafe { let _ = PostMessageW(Some(HWND(h as *mut _)), imagenes::WM_IMAGEN, WPARAM(0), LPARAM(0)); } }
                !CANCELAR.load(Relaxed)
            })?;
            // se comprueba que de verdad sea una imagen antes de guardarla
            if c != 200 || !(b.starts_with(&[0xFF, 0xD8, 0xFF]) || b.starts_with(b"\x89PNG\r\n")) { return Err(format!("No se pudo descargar (error {c})")); }
            let t = d.with_extension("parte");
            std::fs::write(&t, b).and_then(|_| std::fs::rename(&t, &d)).map_err(|e| e.to_string())
        })();
        BAJANDO.store(false, Relaxed);
        avisar(h, match r { Ok(_) => Aviso::Listo(d.display().to_string(), poner), Err(e) => Aviso::Error(e) });
    });
}
fn mios() -> Vec<Foto> {
    let f = |id: &str, o: Origen, m: &str, b: u64| Foto { id: id.into(), mini: String::new(), ruta: String::new(), medida: m.into(), bytes: b, favoritos: 0, local: Some(o) };
    let mut v: Vec<(std::time::SystemTime, Foto)> = std::fs::read_dir(carpeta_fondos()).into_iter().flatten().flatten().filter(|e| crate::visor::sirve(&e.path())).filter_map(|e| { let m = e.metadata().ok()?; Some((m.modified().ok()?, f(&e.file_name().to_string_lossy(), Origen::Archivo(e.path()), "", m.len()))) }).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    [f("Longhorn Anime", Origen::Anime, "2560 × 1440", 0), f("Longhorn", Origen::Longhorn, "A tu medida", 0)].into_iter().chain(v.into_iter().map(|x| x.1)).collect()
}

struct F {
    h: HWND, s: f32, w: f32, a: f32, web: bool, fotos: Vec<Foto>, q: Campo, hecha: String, orden: usize, tipos: [bool; 3], pagina: u32, ultima: u32, cargando: bool, error: Option<String>, semilla: String,
    desp: f32, foco: bool, ver: Option<Foto>, nota: Option<(String, bool)>, zonas: Vec<(R, Z)>, sobre: Option<Z>, nc: Option<Z>, propios: HashMap<u8, Rc<Pix>>,
}
thread_local! { static ACT: RefCell<Option<Rc<RefCell<F>>>> = const { RefCell::new(None) }; }
fn de(h: HWND) -> Option<Rc<RefCell<F>>> { ACT.with_borrow(|a| a.clone()).filter(|f| f.try_borrow().map(|f| f.h == h).unwrap_or(true)) }

/// El fondo puesto ahora, recortado a `w` x `h`.
pub fn miniatura_actual(w: i32, h: i32) -> Option<Pix> {
    let mut b = [0u16; 520];
    unsafe { SystemParametersInfoW(SPI_GETDESKWALLPAPER, 520, Some(b.as_mut_ptr() as *mut _), Default::default()).ok()?; }
    let p = String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]);
    if p.is_empty() { return None; }
    let i = Pix::de_archivo(std::path::Path::new(&p), w.max(h) * 2)?;
    let k = (w as f32 / i.w as f32).max(h as f32 / i.h as f32);
    let i = i.reducir(((i.w as f32 * k).ceil() as i32).max(w), ((i.h as f32 * k).ceil() as i32).max(h));
    let (x, y) = ((i.w - w) / 2, (i.h - h) / 2);
    let mut o = Pix { w, h, d: Vec::with_capacity((w * h) as usize) };
    for f in 0..h { let a = ((y + f) * i.w + x) as usize; o.d.extend_from_slice(&i.d[a..a + w as usize]); }
    Some(o)
}
pub fn abrir_ventana() {
    unsafe {
        if let Some(f) = ACT.with_borrow(|a| a.clone()) { let h = f.borrow().h; let _ = ShowWindow(h, SW_RESTORE); let _ = SetForegroundWindow(h); return; }
        clase(w!("LonghornFondos"), Some(wp));
        let s = escala();
        let Ok(h) = CreateWindowExW(WS_EX_APPWINDOW, w!("LonghornFondos"), w!("Fondos de pantalla"), WS_POPUP | WS_THICKFRAME | WS_CAPTION | WS_MINIMIZEBOX | WS_MAXIMIZEBOX, (110.0 * s) as i32, (50.0 * s) as i32, (1100.0 * s) as i32, (740.0 * s) as i32, None, None, None, None) else { return };
        // «orden,general,anime,personas»
        let v: Vec<usize> = leer("fondos.txt").unwrap_or_default().split(',').filter_map(|x| x.parse().ok()).collect();
        let (orden, tipos) = if v.len() == 4 && v[0] < 4 && v[1] + v[2] + v[3] > 0 { (v[0], [v[1] == 1, v[2] == 1, v[3] == 1]) } else if anime::activo() { (0, [false, true, false]) } else { (0, [true, true, false]) };
        let mut f = F { h, s, w: 0.0, a: 0.0, web: true, fotos: vec![], q: Default::default(), hecha: String::new(), orden, tipos, pagina: 0, ultima: 1, cargando: false, error: None, semilla: String::new(), desp: 0.0, foco: false, ver: None, nota: None, zonas: vec![], sobre: None, nc: None, propios: Default::default() };
        f.nueva();
        ACT.set(Some(Rc::new(RefCell::new(f))));
        vidrio_ventana(h);
        let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER);
        let _ = ShowWindow(h, SW_SHOW);
        let _ = SetForegroundWindow(h);
    }
}

impl F {
    fn pintar(&self) { unsafe { let _ = InvalidateRect(Some(self.h), None, false); } }
    fn nueva(&mut self) {
        self.fotos.clear();
        (self.desp, self.error, self.ver, self.pagina, self.ultima, self.cargando) = (0.0, None, None, 0, 1, false);
        if !self.web { self.fotos = mios(); return; }
        self.hecha = self.q.texto().trim().into();
        self.semilla = format!("{:06}", unsafe { windows::Win32::System::SystemInformation::GetTickCount64() } % 1_000_000);
        self.mas();
    }
    fn mas(&mut self) {
        if !self.web || self.cargando || self.pagina >= self.ultima { return; }
        self.cargando = true;
        self.error = None;
        buscar(self.h.0 as isize, Consulta { q: self.hecha.clone(), orden: self.orden, tipos: self.tipos, pagina: self.pagina + 1, semilla: self.semilla.clone() });
    }
    fn anotar(&self) { guardar("fondos.txt", &format!("{},{},{},{}", self.orden, self.tipos[0] as u8, self.tipos[1] as u8, self.tipos[2] as u8)); }
    fn area(&self) -> R { r(12.0, CAB + 6.0, self.w - 24.0, self.a - CAB - 18.0) }
    fn celda(&self) -> (usize, f32, f32) { let a = self.area(); let c = ((a.w - 16.0) / 250.0).max(1.0) as usize; let w = (a.w - 16.0) / c as f32; (c, w, w * 0.6) }
    fn limitar(&mut self) {
        let (c, _, h) = self.celda();
        let max = (self.fotos.len().div_ceil(c) as f32 * h + 60.0 - self.area().h).max(0.0);
        self.desp = self.desp.clamp(0.0, max);
        // al acercarse al final se pide la página siguiente
        if self.web && !self.fotos.is_empty() && self.error.is_none() && self.desp > max - h * 1.5 { self.mas(); }
    }
    fn imagen(&mut self, f: &Foto, px: f32) -> Option<Arc<Pix>> {
        let p = (px * self.s) as i32;
        match &f.local {
            None => miniatura(self.h, f),
            Some(Origen::Archivo(r)) => imagenes::pedir(self.h, format!("m:f{p}:{}", r.display()), r.clone(), p, Tipo::Miniatura),
            _ => None,
        }
    }
    fn propio(&mut self, o: &Origen) -> Option<Rc<Pix>> {
        let k = match o { Origen::Anime => 0, Origen::Longhorn => 1, _ => return None };
        if !self.propios.contains_key(&k) {
            let i = if k == 0 { Pix::de_bytes(anime::FONDO)?.reducir(800, 450) } else { tema::crudo(|| pix_fondo(800, 450)) };
            self.propios.insert(k, Rc::new(i));
        }
        self.propios.get(&k).cloned()
    }

    fn dibujar(&mut self, g: &G, w: f32, h: f32) {
        let mut z = vec![];
        let sobre = self.sobre;
        g.grad(r(0.0, 0.0, w, h), vid(0x74143A66), vid(0x86061426));
        g.halo(r(-w * 0.25, -260.0, w * 0.8, 520.0), 0x6A2FA6F0);
        g.halo(r(w * 0.42, -300.0, w * 0.8, 560.0), 0x5030D8C0);
        g.grad(r(0.0, 0.0, w, 22.0), 0x40FFFFFF, 0x00FFFFFF);
        g.rect(r(0.0, 0.0, w, 1.0), 0x70E8F8FF);
        g.emblema(22.0, 21.0, 24.0, true);
        g.texto_v("Fondos", r(44.0, 5.0, 80.0, 32.0), 15.0, 0xFFFFFFFF, true, Al::Izq);
        for (i, (t, q)) in [("Wallhaven", Z::Web), ("Mis fondos", Z::Mios)].into_iter().enumerate() {
            let a = r(122.0 + i as f32 * 108.0, 7.0, 104.0, 28.0);
            let act = self.web == (i == 0);
            if act || sobre == Some(q) { pildora(g, a, 9.0, act); }
            g.texto_v(t, a, 13.0, if act { 0xFFFFFFFF } else { 0xFFC9E2F4 }, act, Al::Cen);
            z.push((a, q));
        }
        for (i, q) in [Z::Min, Z::Max, Z::Cerrar].into_iter().enumerate() {
            let b = r(w - BOT * (3 - i) as f32, 0.0, BOT, 32.0);
            if sobre == Some(q) { if q == Z::Cerrar { g.grad(b, 0xF0F08A6A, 0xF0B8321A) } else { g.grad(b, 0x70FFFFFF, 0x30A9D6F2) } }
            let (cx, cy) = (b.x + BOT / 2.0, 16.0);
            match q { Z::Min => g.linea(cx - 5.0, cy, cx + 5.0, cy, 0xFFFFFFFF, 1.3), Z::Max => g.borde(r(cx - 5.0, cy - 5.0, 10.0, 10.0), 1.5, 0xFFFFFFFF), _ => equis(g, cx, cy, 4.8, 0xFFFFFFFF, 1.3) }
            z.push((b, q));
        }
        // filtros
        let y = TIT + 8.0;
        let mut zc = vec![];
        let mut chip = |t: &str, q: Z, x: f32, act: bool| -> f32 {
            let a = r(x, y + 3.0, g.ancho(t, 12.5, false) + 22.0, 28.0);
            pildora(g, a, 14.0, act || sobre == Some(q));
            g.texto_v(t, a, 12.5, if act { 0xFFFFFFFF } else { 0xFFC9E2F4 }, act, Al::Cen);
            zc.push((a, q));
            a.x + a.w + 5.0
        };
        if self.web {
            let mut x = 290.0;
            for (i, o) in ORDENES.iter().enumerate() { x = chip(o.0, Z::Orden(i), x, self.orden == i); }
            x += 12.0;
            for (i, t) in TIPOS.iter().enumerate() { x = chip(t, Z::Tipo(i), x, self.tipos[i]); }
            let c = r(14.0, y, 262.0, 34.0);
            g.redondo(c, 17.0, vid(0x96040E1C), vid(0x78102C48));
            g.borde(c, 17.0, if self.foco { 0xE08FD8FF } else { 0x50CBEBFF });
            g.aro(r(c.x + 14.0, c.y + 10.5, 9.5, 9.5), CIAN, 1.7);
            g.linea(c.x + 22.5, c.y + 19.0, c.x + 26.5, c.y + 23.0, CIAN, 2.2);
            self.q.dibujar(g, r(c.x + 34.0, c.y + 2.0, c.w - 62.0, c.h - 4.0), 13.0, self.foco, "Buscar y pulsar Enter");
            z.push((c, Z::Buscar));
            if !self.q.vacio() { let a = r(c.x + c.w - 28.0, c.y + 7.0, 20.0, 20.0); equis(g, a.x + 10.0, a.y + 10.0, 3.6, 0xFFFFFFFF, 1.4); z.push((a, Z::Borrar)); }
        } else {
            let x = chip("Abrir la carpeta", Z::Carpeta, 14.0, false);
            if fondo_tipo().is_some() { chip("Volver a mi fondo anterior", Z::Anterior, x, false); }
        }
        chip(&format!("Efecto: {}", crate::transicion::nombre()), Z::Efecto, w - if self.web { 172.0 } else { 176.0 }, false);
        z.append(&mut zc);
        // galería
        self.limitar();
        let a = self.area();
        g.redondo(a, 12.0, vid(0x7C081A30), vid(0x86050F1E));
        g.borde(a, 12.0, 0x3CC4E8FF);
        let (c, cw, ch) = self.celda();
        g.recorte(Some(a.meter(1.0)));
        let ini = (self.desp / ch) as usize * c;
        for i in ini..(ini + ((a.h / ch) as usize + 2) * c).min(self.fotos.len()) {
            let q = r(a.x + 8.0 + (i % c) as f32 * cw, a.y + 8.0 + (i / c) as f32 * ch - self.desp, cw, ch).meter(4.0);
            let f = self.fotos[i].clone();
            let s = sobre == Some(Z::Foto(i));
            if s { g.halo(r(q.x - 16.0, q.y - 16.0, q.w + 32.0, q.h + 32.0), 0x804FC3FF); }
            g.redondo(q, 8.0, 0x28FFFFFF, 0x10FFFFFF);
            let local = f.local.clone();
            let img = self.imagen(&f, cw);
            let pro = local.as_ref().and_then(|o| self.propio(o));
            if let Some(p) = img.as_deref().or(pro.as_deref()) { cubrir(g, p, q); }
            let ya = f.local.is_none() && archivo_existe(&f);
            if s || f.local.is_some() {
                g.grad(r(q.x, q.y + q.h - 34.0, q.w, 34.0), 0x00020812, 0xD0020812);
                let t = if f.local.is_some() { f.id.trim_start_matches("wallhaven-").to_string() } else { f.medida.clone() };
                g.texto_v(&t, r(q.x + 10.0, q.y + q.h - 24.0, q.w - 80.0, 20.0), 12.0, 0xFFFFFFFF, true, Al::Izq);
                if f.local.is_none() { g.texto_v(&format!("♥ {}", f.favoritos), r(q.x + q.w - 80.0, q.y + q.h - 24.0, 70.0, 20.0), 12.0, 0xFFFFC3DA, false, Al::Der); }
            }
            if ya { let b = r(q.x + q.w - 26.0, q.y + 6.0, 20.0, 20.0); g.elipse(b, 0xF07FC4EE, 0xF0145A92); g.linea(b.x + 5.5, b.y + 10.0, b.x + 9.0, b.y + 13.5, 0xFFFFFFFF, 1.9); g.linea(b.x + 9.0, b.y + 13.5, b.x + 14.5, b.y + 6.5, 0xFFFFFFFF, 1.9); }
            g.borde(q, 1.0, if s { 0xE0B5E6FF } else { 0x40CBEBFF });
            let (y0, y1) = (q.y.max(a.y), (q.y + q.h).min(a.y + a.h));
            if y1 > y0 { z.push((r(q.x, y0, q.w, y1 - y0), Z::Foto(i))); }
        }
        let y = a.y + 8.0 + self.fotos.len().div_ceil(c) as f32 * ch - self.desp;
        if self.fotos.is_empty() || (self.web && (self.cargando || self.error.is_some())) {
            let t = match &self.error { Some(e) => e.clone(), None if self.cargando => "Buscando…".into(), None => "No encontré nada. Prueba con otra palabra, mejor en inglés.".into() };
            let y = if self.fotos.is_empty() { a.y + a.h / 2.0 - 20.0 } else { y + 4.0 };
            if self.fotos.is_empty() && anime::activo() { if let Some(i) = anime::imagen(if self.cargando { anime::Pose::Feliz } else { anime::Pose::Apuro }, (130.0 * g.s) as i32) { g.encajar(&i, r(a.x + a.w / 2.0 - 65.0, y - 150.0, 130.0, 148.0)); } }
            g.texto_v(&t, r(a.x, y, a.w, 34.0), 14.0, if self.error.is_some() { 0xFFFFD9C4 } else { 0xFFC9E6F8 }, false, Al::Cen);
        }
        g.recorte(None);
        if let Some(f) = self.ver.clone() { self.detalle(g, w, h, &f, &mut z); }
        self.zonas = z;
    }
    fn detalle(&mut self, g: &G, w: f32, h: f32, f: &Foto, z: &mut Vec<(R, Z)>) {
        g.rect(r(0.0, 0.0, w, h), 0xA803080F);
        z.push((r(0.0, 0.0, w, h), Z::Atras));
        let an = (w * 0.74).min((h - 210.0) / 0.5625);
        let a = r((w - an - 32.0) / 2.0, (h - an * 0.5625 - 150.0) / 2.0, an + 32.0, an * 0.5625 + 150.0);
        g.redondo(a, 16.0, 0xF4153654, 0xF4071524);
        g.borde(a, 16.0, 0xA08FD8FF);
        g.redondo(r(a.x + 12.0, a.y + 2.0, a.w - 24.0, 18.0), 8.0, 0x34FFFFFF, 0x02FFFFFF);
        z.push((a, Z::Tapa));
        let q = r(a.x + 16.0, a.y + 16.0, an, an * 0.5625);
        g.rect(q, 0xFF020812);
        let img = self.imagen(f, an);
        let pro = f.local.as_ref().and_then(|o| self.propio(o));
        let p = img.as_deref().or(pro.as_deref());
        if let Some(p) = p { cubrir(g, p, q); }
        g.borde(q, 1.0, 0x80CBEBFF);
        let y = q.y + q.h + 12.0;
        let nombre = if f.local.is_some() { f.id.clone() } else { format!("wallhaven-{}", f.id) };
        g.texto_v(&nombre, r(q.x, y, an * 0.55, 22.0), 15.0, 0xFFFFFFFF, true, Al::Izq);
        let mut l = vec![];
        if !f.medida.is_empty() { l.push(f.medida.clone()); }
        if f.bytes > 0 { l.push(format!("{:.1} MB", f.bytes as f32 / 1048576.0).replace('.', ",")); }
        if f.local.is_none() { l.push(format!("♥ {}", f.favoritos)); }
        g.texto_v(&l.join("   ·   "), r(q.x, y + 22.0, an * 0.55, 18.0), 12.5, 0xFFC9E6F8, false, Al::Izq);
        // así quedarían los colores de Longhorn con «Color según el fondo»
        if let Some(p) = p {
            let t = tema::analizar(p);
            g.texto_v("Longhorn quedaría así", r(q.x + q.w - 250.0, y + 4.0, 170.0, 22.0), 12.0, 0xFFC9E6F8, false, Al::Der);
            for (i, c) in [0xFF8FD8FF, 0xFF1C6FB0, 0xFF30D8C0].into_iter().enumerate() { let c = tema::traducir(c, t); tema::crudo(|| { g.elipse(r(q.x + q.w - 72.0 + i as f32 * 24.0, y + 5.0, 20.0, 20.0), c, c); g.aro(r(q.x + q.w - 72.0 + i as f32 * 24.0, y + 5.0, 20.0, 20.0), 0x90FFFFFF, 1.0); }); }
        }
        let y = a.y + a.h - 48.0;
        if BAJANDO.load(Relaxed) {
            let (n, t) = (AVANCE.0.load(Relaxed), AVANCE.1.load(Relaxed).max(1));
            let b = r(q.x, y + 10.0, an - 110.0, 12.0);
            g.redondo(b, 6.0, 0xA0020812, 0x60305878);
            g.redondo(r(b.x, b.y, (b.w * n as f32 / t as f32).clamp(12.0, b.w), 12.0), 6.0, 0xFFB5F0FF, 0xFF2C9AE0);
            let c = r(q.x + an - 96.0, y, 96.0, 32.0);
            pildora(g, c, 16.0, self.sobre == Some(Z::Fuera));
            g.texto_v("Cancelar", c, 12.5, 0xFFFFFFFF, true, Al::Cen);
            z.push((c, Z::Fuera));
            return;
        }
        let mut bs = vec![("Poner de fondo", Z::Poner, true)];
        if f.local.is_none() { bs.push((if archivo_existe(f) { "Ya guardado" } else { "Solo guardar" }, Z::Guardar, false)); bs.push(("Ver en la web", Z::Abrir, false)); }
        let mut x = q.x;
        for (t, k, p) in bs {
            let b = r(x, y, g.ancho(t, 13.0, true) + 34.0, 32.0);
            let s = self.sobre == Some(k);
            g.redondo(b, 16.0, if p { if s { 0xFFB9ECFF } else { 0xF07FC4EE } } else if s { 0x70FFFFFF } else { 0x38FFFFFF }, if p { 0xF0145A92 } else { 0x14FFFFFF });
            g.borde(b, 16.0, 0x90CBEBFF);
            g.texto_v(t, b, 13.0, 0xFFFFFFFF, true, Al::Cen);
            z.push((b, k));
            x += b.w + 8.0;
        }
        if let Some((t, mal)) = &self.nota { g.texto_v(t, r(x + 6.0, y, q.x + an - x - 6.0, 32.0), 12.5, if *mal { 0xFFFFB59A } else { 0xFFB0FFD8 }, false, Al::Izq); }
    }
}
fn archivo_existe(f: &Foto) -> bool {
    // se pregunta por cada celda visible en cada dibujo: se recuerda un par de segundos
    thread_local! { static C: RefCell<(u64, HashMap<String, bool>)> = RefCell::default(); }
    let t = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() } / 2000;
    C.with_borrow_mut(|c| { if c.0 != t { *c = (t, HashMap::new()); } *c.1.entry(f.id.clone()).or_insert_with(|| archivo(f).exists()) })
}
/// Llena `a` con la imagen, recortando lo que sobre, como hace Windows con el fondo.
fn cubrir(g: &G, p: &Pix, a: R) {
    let k = (a.w / p.w as f32).max(a.h / p.h as f32);
    let (w, h) = (a.w / k, a.h / k);
    g.parte(p, r((p.w as f32 - w) / 2.0, (p.h as f32 - h) / 2.0, w, h), a, false);
}

fn accion(h: HWND, v: &Rc<RefCell<F>>, z: Z) {
    let mut f = v.borrow_mut();
    if z != Z::Buscar { f.foco = false; }
    let hh = h.0 as isize;
    match z {
        Z::Web | Z::Mios => { f.web = z == Z::Web; f.nueva(); }
        Z::Buscar => f.foco = true,
        Z::Borrar => { f.q = Default::default(); f.foco = true; f.nueva(); }
        Z::Orden(i) => { f.orden = i; f.anotar(); f.nueva(); }
        Z::Tipo(i) => { f.tipos[i] ^= true; if f.tipos == [false; 3] { f.tipos[i] = true; } else { f.anotar(); f.nueva(); } }
        Z::Foto(i) => { f.ver = f.fotos.get(i).cloned(); f.nota = None; }
        Z::Atras => if !BAJANDO.load(Relaxed) { f.ver = None },
        Z::Fuera => CANCELAR.store(true, Relaxed),
        Z::Poner | Z::Guardar => if let Some(x) = f.ver.clone() {
            f.nota = None;
            match x.local {
                None => { drop(f); descargar(hh, x, z == Z::Poner); v.borrow().pintar(); return; }
                Some(o) => {
                    drop(f);
                    match &o { Origen::Archivo(p) => poner_fondo_archivo(p), Origen::Anime => poner_fondo(Some("anime")), Origen::Longhorn => poner_fondo(Some("longhorn")) }
                    let f = &mut *v.borrow_mut();
                    f.nota = Some(("¡Listo!".into(), false));
                    f.pintar();
                    return;
                }
            }
        },
        // se arma con el identificador: nunca se abre una dirección que venga de afuera
        Z::Abrir => if let Some(x) = &f.ver { let u = format!("https://wallhaven.cc/w/{}", x.id); drop(f); abrir(&u, ""); return; },
        Z::Efecto => { drop(f); crate::barra::menu_efectos(); v.borrow().pintar(); return; }
        Z::Carpeta => { drop(f); explorador::abrir_ventana(carpeta_fondos().to_str()); return; }
        Z::Anterior => { drop(f); poner_fondo(None); v.borrow().pintar(); return; }
        Z::Min | Z::Max | Z::Cerrar | Z::Tapa => {}
    }
    f.pintar();
}

unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_NCCALCSIZE if w.0 != 0 => { let (x, y) = borde_max(h); let q = &mut (*(l.0 as *mut NCCALCSIZE_PARAMS)).rgrc[0]; q.left += x; q.right -= x; q.bottom -= y; if IsZoomed(h).as_bool() { q.top += y; } return LRESULT(0); }
        WM_NCACTIVATE => return DefWindowProcW(h, m, WPARAM(1), LPARAM(-1)),
        WM_ERASEBKGND => return LRESULT(1),
        _ => {}
    }
    let Some(v) = de(h) else { return DefWindowProcW(h, m, w, l) };
    let zona = |f: &F, x: f32, y: f32| f.zonas.iter().rev().find(|z| z.0.contiene(x, y)).map(|z| z.1);
    let tomar = || v.try_borrow_mut().ok();
    match m {
        WM_PAINT => { let s = escala(); match tomar() { Some(mut f) => pintar(h, s, |g, a, b| f.dibujar(g, a, b)), None => { let _ = ValidateRect(Some(h), None); } } }
        WM_SIZE => if let Some(mut f) = tomar() { let mut c = RECT::default(); let _ = GetClientRect(h, &mut c); (f.w, f.a) = (c.right as f32 / f.s, c.bottom as f32 / f.s); f.pintar(); },
        WM_GETMINMAXINFO => { let s = escala(); (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: (1070.0 * s) as i32, y: (520.0 * s) as i32 }; }
        WM_NCHITTEST => {
            let d = DefWindowProcW(h, m, w, l);
            let Some(f) = tomar() else { return d };
            if d.0 as u32 != HTCLIENT { return d; }
            let (px, py) = punto(h, l);
            let (x, y) = (px as f32 / f.s, py as f32 / f.s);
            if y < 5.0 && !IsZoomed(h).as_bool() && x < f.w - BOT * 3.0 { return LRESULT(HTTOP as isize); }
            return LRESULT(match zona(&f, x, y) { Some(Z::Min) => HTMINBUTTON, Some(Z::Max) => HTMAXBUTTON, Some(Z::Cerrar) => HTCLOSE, None if y < TIT => HTCAPTION, _ => HTCLIENT } as isize);
        }
        WM_NCMOUSEMOVE | WM_NCMOUSELEAVE | WM_NCLBUTTONDOWN | WM_NCLBUTTONUP | WM_NCLBUTTONDBLCLK => {
            let z = if m == WM_NCMOUSELEAVE { None } else { match w.0 as u32 { HTMINBUTTON => Some(Z::Min), HTMAXBUTTON => Some(Z::Max), HTCLOSE => Some(Z::Cerrar), _ => None } };
            let mut hacer = None;
            if let Some(mut f) = tomar() {
                if f.sobre != z { f.sobre = z; f.pintar(); }
                if m == WM_NCMOUSEMOVE && z.is_some() { let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: h, dwHoverTime: 0 }; let _ = TrackMouseEvent(&mut t); }
                if m == WM_NCLBUTTONDOWN { f.nc = z; }
                if m == WM_NCLBUTTONUP && z.is_some() && f.nc.take() == z { hacer = z; }
            }
            match hacer {
                Some(Z::Min) => { let _ = ShowWindow(h, SW_MINIMIZE); }
                Some(Z::Max) => { let _ = ShowWindow(h, if IsZoomed(h).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }); }
                Some(Z::Cerrar) => { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); }
                _ => {}
            }
            if z.is_none() { return DefWindowProcW(h, m, w, l); }
        }
        WM_MOUSEMOVE => if let Some(mut f) = tomar() { let (x, y) = raton(l, f.s); let z = zona(&f, x, y); if f.sobre != z { f.sobre = z; seguir_raton(h); f.pintar(); } },
        WM_MOUSELEAVE => if let Some(mut f) = tomar() { f.sobre = None; f.pintar(); },
        WM_LBUTTONUP => {
            let z = tomar().and_then(|f| { let (x, y) = raton(l, f.s); zona(&f, x, y) });
            match z { Some(z) => accion(h, &v, z), None => if let Some(mut f) = tomar() { f.foco = false; f.pintar(); } }
        }
        WM_MOUSEWHEEL => if let Some(mut f) = tomar() { if f.ver.is_none() { let c = f.celda().2; f.desp -= (w.0 >> 16) as i16 as f32 / 120.0 * c * 0.7; f.limitar(); f.pintar(); } },
        WM_KEYDOWN => {
            let k = VIRTUAL_KEY(w.0 as u16);
            let (ctrl, may, alt) = (GetKeyState(VK_CONTROL.0 as i32) < 0, GetKeyState(VK_SHIFT.0 as i32) < 0, GetKeyState(VK_MENU.0 as i32) < 0);
            let ver = v.borrow().ver.is_some();
            match k {
                VK_ESCAPE if ver => accion(h, &v, if BAJANDO.load(Relaxed) { Z::Fuera } else { Z::Atras }),
                VK_ESCAPE => { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); }
                VK_RETURN if ver => accion(h, &v, Z::Poner),
                VK_LEFT | VK_RIGHT if ver => if let Some(mut f) = tomar() {
                    if BAJANDO.load(Relaxed) { return LRESULT(0); }
                    let n = f.fotos.len();
                    if let Some(i) = f.ver.as_ref().and_then(|x| f.fotos.iter().position(|y| y.id == x.id)) { let j = if k == VK_LEFT { (i + n - 1) % n } else { (i + 1) % n }; f.ver = f.fotos.get(j).cloned(); f.nota = None; }
                    f.pintar();
                },
                VK_RETURN => if let Some(mut f) = tomar() { if f.web { f.nueva(); f.pintar(); } },
                VK_F if ctrl => accion(h, &v, Z::Buscar),
                VK_A if ctrl => if let Some(mut f) = tomar() { if f.web { f.foco = true; f.q.todo(); f.pintar(); } },
                _ => if let Some(mut f) = tomar() { if f.foco && !alt { f.q.tecla(k, ctrl, may); f.pintar(); } },
            }
        }
        WM_SYSKEYDOWN if w.0 as u16 == VK_F4.0 => { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); }
        // escribir lleva directo al buscador
        WM_CHAR => if let Some(mut f) = tomar() { if f.web && f.ver.is_none() { if let Some(c) = char::from_u32(w.0 as u32).filter(|c| !c.is_control()) { f.foco = true; f.q.caracter(c); f.pintar(); } } },
        WM_NOVEDAD => {
            let v2: Vec<Aviso> = { let mut b = BUZON.lock().unwrap(); let (a, o): (Vec<_>, Vec<_>) = std::mem::take(&mut *b).into_iter().partition(|x| x.0 == h.0 as isize); *b = o; a.into_iter().map(|x| x.1).collect() };
            for a in v2 {
                match a {
                    Aviso::Pagina(g, p, u, fs) => if let Some(mut f) = tomar() { if g == GEN.load(Relaxed) && f.web { f.cargando = false; f.pagina = p; f.ultima = u; for x in fs { if !f.fotos.iter().any(|y| y.id == x.id) { f.fotos.push(x); } } } },
                    Aviso::Fallo(g, e) => if let Some(mut f) = tomar() { if g == GEN.load(Relaxed) { f.cargando = false; f.error = Some(e); } },
                    Aviso::Listo(p, poner) => {
                        if poner { poner_fondo_archivo(Path::new(&p)); }
                        if let Some(mut f) = tomar() { f.nota = Some((if poner { "¡Listo! Quedó guardado en Mis fondos" } else { "Guardado en Mis fondos" }.into(), false)); }
                    }
                    Aviso::Error(e) => if let Some(mut f) = tomar() { f.nota = Some((e, true)); },
                }
            }
            let _ = InvalidateRect(Some(h), None, false);
        }
        imagenes::WM_IMAGEN => { let _ = InvalidateRect(Some(h), None, false); }
        WM_CLOSE => { CANCELAR.store(true, Relaxed); let _ = DestroyWindow(h); }
        WM_DESTROY => { ACT.set(None); GEN.fetch_add(1, Relaxed); }
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
