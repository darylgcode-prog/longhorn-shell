//! El escritorio de Longhorn: los mismos archivos del escritorio de Windows, con las carpetas
//! personalizadas y el vidrio de Longhorn. Es una ventana transparente justo delante del fondo.
//! Los archivos no se tocan: solo se esconden los iconos de Windows mientras está encendido.
//!
//! La lectura del orden de los iconos y la forma de quedarse al fondo están adaptadas de Norbanner
//! (`crates/norbanner-shell/src/desktop_items.rs`, `apps/shell/src/desktop.rs`), licencia MIT,
//! Copyright (c) 2026 Norbanner contributors y Muelle contributors. Ver CREDITOS.md.
use crate::{adornos, entrada, estilo, explorador, explorador::vista::{carpeta_viva, zip_vivo}, gfx::*, imagenes, ops, portapapeles as pp, sistema::*, tema};
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const CW: f32 = 90.0;
const CA: f32 = 98.0;
const MARGEN: f32 = 10.0;
/// Un punto apenas visible: hace que Windows nos entregue los clics sobre el vacío.
#[cfg_attr(feature = "volcar", allow(dead_code))]
const VACIO: u32 = 0x0100_0000;
const WM_LISTA: u32 = WM_USER + 40;
use ops::PAPELERA;
const EQUIPO: &str = "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}";
type Celda = (i32, i32);

#[derive(Clone, PartialEq)]
struct Item { ruta: PathBuf, nombre: String, dir: bool, esp: bool }
struct Lienzo { dc: HDC, bmp: HBITMAP, viejo: HGDIOBJ, bits: *mut u32, w: i32, a: i32 }
impl Drop for Lienzo { fn drop(&mut self) { unsafe { SelectObject(self.dc, self.viejo); let _ = DeleteObject(self.bmp.into()); let _ = DeleteDC(self.dc); } } }
#[derive(Clone, Copy, PartialEq)]
enum Tirar { Nada, Icono(f32, f32, bool), Banda(f32, f32) }
struct E {
    h: HWND, s: f32, area: RECT, l: Option<Lienzo>, items: Vec<Item>, pos: HashMap<PathBuf, Celda>, vista: Vec<Celda>,
    sel: HashSet<PathBuf>, antes: HashSet<PathBuf>, cur: Option<PathBuf>, asomo: crate::asoma::Asomo, sobre: Option<usize>, meta: Option<usize>, tirar: Tirar, raton: (f32, f32), version: u32,
    /// dónde se soltó algo desde otra ventana: ahí aparecen los archivos nuevos
    caida: Option<(Celda, Instant)>,
}
thread_local! {
    static ACT: RefCell<Option<E>> = const { RefCell::new(None) };
    static MENU: Cell<bool> = const { Cell::new(false) };
    static OCULTOS: Cell<bool> = const { Cell::new(false) };
}
struct Lista { items: Vec<Item>, windows: Option<Vec<(PathBuf, Celda)>> }
static LISTA: Mutex<Option<Lista>> = Mutex::new(None);
static PARAR: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

/// Escritorio despejado: los archivos siguen en su carpeta, solo no se dibujan. Los widgets quedan.
pub fn ocultos() -> bool { if activo() { OCULTOS.get() } else { leer("iconos-ocultos.txt").as_deref() == Some("1") } }
pub fn ocultar_iconos(si: bool) {
    guardar("iconos-ocultos.txt", if si { "1" } else { "0" });
    if !activo() { return elegir(true); }
    OCULTOS.set(si);
    con(|e| { e.sel.clear(); e.sobre = None; e.todo(); });
}
pub fn activo() -> bool { ACT.with_borrow(|e| e.is_some()) }
pub fn quiere() -> bool { leer("escritorio-propio.txt").as_deref() != Some("0") }
fn con<T>(f: impl FnOnce(&mut E) -> T) -> Option<T> { ACT.with(|e| e.try_borrow_mut().ok().and_then(|mut e| e.as_mut().map(f))) }
fn carpetas_base() -> Vec<PathBuf> { [&FOLDERID_Desktop, &FOLDERID_PublicDesktop].into_iter().filter_map(explorador::conocida).collect() }
pub fn carpeta_escritorio() -> PathBuf { carpetas_base().into_iter().next().unwrap_or_default() }

// ---------- iconos de Windows ----------
/// La ventana que muestra los iconos de Windows: Progman, o un WorkerW si hay un fondo animado.
fn anfitrion() -> Option<HWND> {
    unsafe {
        let p = FindWindowW(w!("Progman"), None).ok();
        if let Some(p) = p { if FindWindowExW(Some(p), None, w!("SHELLDLL_DefView"), None).is_ok() { return Some(p); } }
        let mut antes = None;
        while let Ok(w) = FindWindowExW(None, antes, w!("WorkerW"), None) {
            if FindWindowExW(Some(w), None, w!("SHELLDLL_DefView"), None).is_ok() { return Some(w); }
            antes = Some(w);
        }
        p
    }
}
/// Esconde los iconos de Windows o los devuelve. La marca evita mostrar los que el usuario ya tenía ocultos.
pub fn iconos_windows(ver: bool) {
    unsafe {
        let Some(l) = anfitrion().and_then(|a| FindWindowExW(Some(a), None, w!("SHELLDLL_DefView"), None).ok()).and_then(|v| FindWindowExW(Some(v), None, w!("SysListView32"), None).ok()) else { return };
        let marca = w!("LonghornOculto");
        let puesta = !GetPropW(l, marca).0.is_null();
        let visible = IsWindowVisible(l).as_bool();
        if !ver && visible { let _ = SetPropW(l, marca, Some(HANDLE(1 as _))); let _ = ShowWindow(l, SW_HIDE); }
        else if ver && puesta { let _ = RemovePropW(l, marca); let _ = ShowWindow(l, SW_SHOWNOACTIVATE); }
    }
}
unsafe fn texto_de(i: &IShellItem, f: SIGDN) -> Option<String> { let p = i.GetDisplayName(f).ok()?; let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as *const _)); s }
/// Cómo tenía ordenado el escritorio en Windows.
fn orden_windows() -> Result<Vec<(PathBuf, Celda)>> {
    unsafe {
        let ws: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
        let mut h = 0;
        let d = ws.FindWindowSW(&VARIANT::from(0i32), &VARIANT::default(), SWC_DESKTOP, &mut h, SWFO_NEEDDISPATCH)?;
        let b: IShellBrowser = d.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
        let v: IFolderView2 = b.QueryActiveShellView()?.cast()?;
        let mut paso = POINT::default();
        v.GetSpacing(&mut paso)?;
        let (px, py) = (paso.x.max(1) as f32, paso.y.max(1) as f32);
        let mut o = vec![];
        for i in 0..v.ItemCount(SVGIO_ALLVIEW)? {
            let Some(r) = v.GetItem::<IShellItem>(i).ok().and_then(|x| texto_de(&x, SIGDN_DESKTOPABSOLUTEPARSING)) else { continue };
            let Ok(id) = v.Item(i) else { continue };
            let p = v.GetItemPosition(id);
            CoTaskMemFree(Some(id as *const _));
            if let Ok(p) = p { o.push((PathBuf::from(r), ((p.x as f32 / px).round() as i32, (p.y as f32 / py).round() as i32))); }
        }
        Ok(o)
    }
}
fn listar(esp: &[PathBuf]) -> Vec<Item> {
    let mut o = vec![];
    for p in esp {
        let u: Vec<u16> = p.as_os_str().encode_wide().chain([0]).collect();
        let n = unsafe { SHCreateItemFromParsingName::<_, _, IShellItem>(PCWSTR(u.as_ptr()), None).ok().and_then(|i| texto_de(&i, SIGDN_NORMALDISPLAY)) };
        o.push(Item { nombre: n.unwrap_or_else(|| "Papelera de reciclaje".into()), ruta: p.clone(), dir: false, esp: true });
    }
    for d in carpetas_base() {
        let mut v: Vec<Item> = std::fs::read_dir(d).into_iter().flatten().flatten().filter_map(|e| {
            use std::os::windows::fs::MetadataExt;
            let m = e.metadata().ok()?;
            if m.file_attributes() & 6 != 0 { return None; } // ocultos y de sistema
            let ruta = e.path();
            let corto = matches!(imagenes::ext(&ruta).as_str(), "lnk" | "url" | "pif") && !m.is_dir();
            let nombre = if corto { ruta.file_stem()? } else { ruta.file_name()? }.to_string_lossy().into_owned();
            Some(Item { dir: ruta.is_dir(), ruta, nombre, esp: false })
        }).collect();
        v.sort_by_key(|i| (!i.dir, i.nombre.to_lowercase()));
        o.extend(v);
    }
    o
}
/// Relee el escritorio cuando algo cambia. En su hilo: un disco lento o de red no congela nada.
fn vigilar(h: isize, parar: HANDLE, esp: Vec<PathBuf>, primera: bool) {
    let parar = parar.0 as isize;
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let parar = HANDLE(parar as *mut _);
        let mut windows = None;
        if primera || esp.is_empty() {
            // recién encendido el equipo, el escritorio de Windows puede tardar en estar listo
            for _ in 0..20 { if let Ok(o) = orden_windows() { if !o.is_empty() { windows = Some(o); break; } } if WaitForSingleObject(parar, 500) == WAIT_OBJECT_0 || cfg!(feature = "volcar") { break; } }
        }
        let mut esp = esp;
        if let Some(o) = &windows { esp = o.iter().filter(|x| x.0.to_string_lossy().starts_with("::{")).map(|x| x.0.clone()).collect(); }
        else if esp.is_empty() { esp.push(PAPELERA.into()); }
        let mandar = |windows| {
            *LISTA.lock().unwrap() = Some(Lista { items: listar(&esp), windows });
            let _ = PostMessageW(Some(HWND(h as *mut _)), WM_LISTA, WPARAM(0), LPARAM(0));
        };
        mandar(windows);
        let mut av = vec![parar];
        for d in carpetas_base() {
            let u: Vec<u16> = d.as_os_str().encode_wide().chain([0]).collect();
            if let Ok(x) = FindFirstChangeNotificationW(PCWSTR(u.as_ptr()), false, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME | FILE_NOTIFY_CHANGE_ATTRIBUTES | FILE_NOTIFY_CHANGE_LAST_WRITE) { av.push(x); }
        }
        let llena = || { let mut q = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() }; SHQueryRecycleBinW(None, &mut q).is_ok() && q.i64NumItems > 0 };
        let mut habia = llena();
        loop {
            let n = WaitForMultipleObjects(&av, false, 5000).0;
            if n == 0 || n == WAIT_FAILED.0 { break; }
            let cambio = n < av.len() as u32;
            if cambio {
                std::thread::sleep(Duration::from_millis(120));
                let _ = FindNextChangeNotification(av[n as usize]);
            }
            let l = if juego() { habia } else { llena() };
            if l != habia { habia = l; imagenes::olvidar("esp:"); }
            else if !cambio { continue; }
            mandar(None);
        }
        for x in &av[1..] { let _ = FindCloseChangeNotification(*x); }
        let _ = CloseHandle(parar);
    });
}

// ---------- estado ----------
/// El espacio libre entre la barra lateral y la barra de tareas.
pub fn area() -> RECT {
    unsafe {
        let s = escala();
        let mut a = RECT::default();
        let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut a as *mut _ as *mut _), Default::default());
        let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        if a.right <= a.left { a = RECT { left: 0, top: 0, right: w, bottom: h }; }
        a.bottom = a.bottom.min(h - (crate::barra::ALTO * s) as i32);
        if crate::lateral::modo() == crate::lateral::Modo::Fija { a.right = a.right.min(w - crate::lateral::ocupa()); }
        a
    }
}
impl E {
    fn rejilla(&self) -> Celda {
        let (w, a) = ((self.area.right - self.area.left) as f32 / self.s, (self.area.bottom - self.area.top) as f32 / self.s);
        ((((w - MARGEN * 2.0) / CW) as i32).max(1), (((a - MARGEN * 2.0) / CA) as i32).max(1))
    }
    fn rect(&self, c: Celda) -> R { r(MARGEN + c.0 as f32 * CW, MARGEN + c.1 as f32 * CA, CW, CA) }
    fn celda(&self, x: f32, y: f32) -> Celda { let g = self.rejilla(); ((((x - MARGEN) / CW).floor() as i32).clamp(0, g.0 - 1), (((y - MARGEN) / CA).floor() as i32).clamp(0, g.1 - 1)) }
    fn en(&self, x: f32, y: f32) -> Option<usize> { if OCULTOS.get() { return None; } (0..self.items.len()).rev().find(|i| { let a = self.rect(self.vista[*i]); r(a.x + 6.0, a.y + 2.0, a.w - 12.0, a.h - 6.0).contiene(x, y) }) }
    fn libre(&self, usadas: &HashSet<Celda>, cerca: Option<Celda>) -> Celda {
        let g = self.rejilla();
        let todas = (0..g.0).flat_map(|x| (0..g.1).map(move |y| (x, y))).filter(|c| !usadas.contains(c));
        match cerca { Some(c) => todas.min_by_key(|q| (q.0 - c.0).pow(2) + (q.1 - c.1).pow(2)), None => { let mut t = todas; t.next() } }.unwrap_or((g.0 - 1, g.1 - 1))
    }
    /// Pone cada icono en su celda. Los que no caben (otra resolución) se acomodan sin perder su lugar guardado.
    fn acomodar(&mut self) {
        let g = self.rejilla();
        let mut usadas = HashSet::new();
        let mut v = vec![None; self.items.len()];
        for (i, q) in self.items.iter().enumerate() {
            if let Some(c) = self.pos.get(&q.ruta) { if c.0 < g.0 && c.1 < g.1 && c.0 >= 0 && c.1 >= 0 && usadas.insert(*c) { v[i] = Some(*c); } }
        }
        let cerca = self.caida.filter(|c| c.1.elapsed() < Duration::from_secs(20)).map(|c| c.0);
        for i in 0..v.len() {
            if v[i].is_some() { continue; }
            let sabida = self.pos.get(&self.items[i].ruta).copied();
            let c = self.libre(&usadas, sabida.or(cerca));
            usadas.insert(c);
            v[i] = Some(c);
            if sabida.is_none() { self.pos.insert(self.items[i].ruta.clone(), c); }
        }
        self.vista = v.into_iter().flatten().collect();
    }
    fn guardar(&self) {
        let p: serde_json::Map<String, Value> = self.pos.iter().map(|(p, c)| (p.to_string_lossy().into_owned(), json!([c.0, c.1]))).collect();
        let e: Vec<_> = self.items.iter().filter(|i| i.esp).map(|i| i.ruta.to_string_lossy()).collect();
        guardar("escritorio.json", &json!({ "pos": p, "esp": e }).to_string());
    }
    fn elegidos(&self) -> Vec<Item> { self.items.iter().filter(|i| self.sel.contains(&i.ruta)).cloned().collect() }
    fn archivos(&self) -> Vec<PathBuf> { self.elegidos().into_iter().filter(|i| !i.esp).map(|i| i.ruta).collect() }
    fn uno(&mut self, i: usize) { let p = self.items[i].ruta.clone(); self.sel = HashSet::from([p.clone()]); self.cur = Some(p); }
    fn todo(&mut self) { self.pintar(None); }
    fn celda_sucia(&mut self, i: Option<usize>) { if let Some(i) = i.filter(|i| *i < self.vista.len()) { let a = self.rect(self.vista[i]); self.pintar(Some(a.meter(-3.0))); } }

    // ---------- dibujo ----------
    fn pintar(&mut self, sucio: Option<R>) {
        let (w, a) = (self.area.right - self.area.left, self.area.bottom - self.area.top);
        if w <= 0 || a <= 0 { return; }
        let mut sucio = sucio;
        if self.l.as_ref().is_none_or(|l| (l.w, l.a) != (w, a)) {
            self.l = None;
            let Some((dc, bmp, bits)) = (unsafe { dib(w, a) }) else { return };
            self.l = Some(Lienzo { dc, bmp, viejo: unsafe { SelectObject(dc, bmp.into()) }, bits, w, a });
            sucio = None;
        }
        let l = self.l.as_ref().unwrap();
        let s = self.s;
        let q = sucio.map_or(RECT { left: 0, top: 0, right: w, bottom: a }, |q| RECT { left: ((q.x * s).floor() as i32).clamp(0, w), top: ((q.y * s).floor() as i32).clamp(0, a), right: ((q.x + q.w) * s).ceil().clamp(0.0, w as f32) as i32, bottom: ((q.y + q.h) * s).ceil().clamp(0.0, a as f32) as i32 });
        if q.right <= q.left || q.bottom <= q.top { return; }
        unsafe {
            #[cfg(feature = "volcar")]
            de_prueba(l.bits, (w, a), (0, 0), q);
            #[cfg(not(feature = "volcar"))]
            for y in q.top..q.bottom { std::slice::from_raw_parts_mut(l.bits.add((y * w + q.left) as usize), (q.right - q.left) as usize).fill(VACIO); }
            {
                let g = G::en_memoria(l.bits, w, a, s);
                let zona = r(q.left as f32 / s, q.top as f32 / s, (q.right - q.left) as f32 / s, (q.bottom - q.top) as f32 / s);
                g.recorte(Some(zona));
                self.dibujar(&g, zona);
                g.recorte(None);
            }
            let _ = GdiFlush();
            let (o, t) = (POINT { x: self.area.left, y: self.area.top }, SIZE { cx: w, cy: a });
            let bf = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 1 };
            let cero = POINT::default();
            let i = UPDATELAYEREDWINDOWINFO { cbSize: size_of::<UPDATELAYEREDWINDOWINFO>() as u32, pptDst: &o, psize: &t, hdcSrc: l.dc, pptSrc: &cero, pblend: &bf, dwFlags: ULW_ALPHA, prcDirty: if sucio.is_some() { &q } else { std::ptr::null() }, ..Default::default() };
            let _ = UpdateLayeredWindowIndirect(self.h, &i);
        }
    }
    fn dibujar(&self, g: &G, zona: R) {
        let toca = |a: R| a.x < zona.x + zona.w && a.x + a.w > zona.x && a.y < zona.y + zona.h && a.y + a.h > zona.y;
        let (dx, dy) = if let Tirar::Icono(x, y, true) = self.tirar { (self.raton.0 - x, self.raton.1 - y) } else { (0.0, 0.0) };
        for vez in if OCULTOS.get() { 0..0 } else { 0..2 } {
            for (i, q) in self.items.iter().enumerate() {
                let elegido = self.sel.contains(&q.ruta);
                // lo que se lleva con el mouse va encima de todo
                let llevado = elegido && (dx, dy) != (0.0, 0.0);
                if llevado != (vez == 1) { continue; }
                let mut a = self.rect(self.vista[i]);
                if llevado { (a.x, a.y) = (a.x + dx, a.y + dy); }
                if !toca(a) { continue; }
                self.icono(g, q, a, elegido, self.sobre == Some(i) && !llevado, self.meta == Some(i));
            }
        }
        if let Tirar::Banda(x, y) = self.tirar {
            let a = entre((x, y), self.raton);
            g.redondo(a, 3.0, 0x406CC6FF, 0x302E8FD0);
            g.borde(a, 3.0, 0xC0B5E6FF);
        }
    }
    /// Dice qué carpeta o .zip tiene el mouse encima, para que se abra. Devuelve si hay que echar a andar el reloj.
    fn asomar(&mut self) -> bool {
        let p = self.sobre.and_then(|i| self.items.get(i)).filter(|q| !q.esp && (q.dir || crate::comprimidos::es(&q.ruta))).map(|q| q.ruta.clone());
        self.asomo.sobre(p.as_deref())
    }
    fn icono(&self, g: &G, q: &Item, a: R, elegido: bool, sobre: bool, meta: bool) {
        let c = r(a.x + 3.0, a.y + 1.0, a.w - 6.0, a.h - 4.0);
        if elegido || meta {
            g.redondo(c, 9.0, if meta { 0x90FFD27A } else { 0x7084D4FF }, if meta { 0x50C27A1E } else { 0x502374B4 });
            g.borde(c, 9.0, if meta { 0xE0FFE3AC } else { 0xC0CBEBFF });
            g.redondo(r(c.x + 2.0, c.y + 1.5, c.w - 4.0, c.h * 0.34), 8.0, 0x48FFFFFF, 0x06FFFFFF);
        } else if sobre { g.redondo(c, 9.0, 0x44FFFFFF, 0x186CC6FF); g.borde(c, 9.0, 0x66CBEBFF); }
        let i = r(a.x + (a.w - 50.0) / 2.0, a.y + 7.0, 50.0, 50.0);
        if q.dir { carpeta_viva(g, &q.ruta, r(i.x - 2.0, i.y + 1.0, 54.0, 48.0), self.h, self.asomo.valor(&q.ruta)); }
        else if let Some(c) = crate::comprimidos::clase(&q.ruta).filter(|_| !q.esp) { let a = r(i.x - 2.0, i.y + 1.0, 54.0, 48.0); zip_vivo(g, Some(&q.ruta), a, self.h, self.asomo.valor(&q.ruta)); crate::explorador::vista::etiqueta(g, a, c); }
        else {
            let px = (48.0 * g.s).round() as i32;
            let k = if q.esp { format!("esp:{px}:{}", q.ruta.display()) } else { format!("m:d{px}:{}", q.ruta.display()) };
            let mini = !q.esp && imagenes::con_miniatura(&q.ruta);
            match imagenes::pedir(self.h, k, q.ruta.clone(), px, if mini { imagenes::Tipo::Miniatura } else { imagenes::Tipo::Icono }) {
                Some(p) => { let e = g.encajar(&p, r(i.x + 1.0, i.y + 1.0, 48.0, 48.0)); if mini && e.w > 0.0 && p.w != p.h { g.borde(e, 1.0, 0x90FFFFFF); } }
                None => { g.redondo(i.meter(9.0), 6.0, 0x40CBEBFF, 0x202E8FD0); }
            }
        }
        let v = lineas_nombre(g, &q.nombre, a.w - 2.0, 2);
        for (k, t) in v.iter().enumerate() {
            let l = r(a.x - 3.0, a.y + 60.0 + k as f32 * 15.0, a.w + 6.0, 16.0);
            // doble sombra: el fondo puede ser cualquiera
            for (x, y) in [(1.0, 0.0), (-1.0, 0.0), (0.0, -1.0), (0.0, 2.0)] { g.texto(t, r(l.x + x, l.y + y, l.w, l.h), 12.0, 0x70000814, false, Al::Cen); }
            g.texto_v(t, l, 12.0, 0xFFFFFFFF, false, Al::Cen);
        }
    }
}
/// Wine no mezcla las ventanas transparentes: en las pruebas se pinta el fondo aquí mismo.
#[cfg(feature = "volcar")]
pub unsafe fn de_prueba(bits: *mut u32, t: (i32, i32), en: (i32, i32), q: RECT) {
    thread_local! { static F: Pix = Pix::de_archivo(Path::new("Z:\\tmp\\fondo_prueba.png"), 4000).unwrap_or_else(|| pix_fondo(1600, 900)); }
    F.with(|f| for y in q.top..q.bottom { for x in q.left..q.right { *bits.add((y * t.0 + x) as usize) = 0xFF00_0000 | f.d[((y + en.1).clamp(0, f.h - 1) * f.w + (x + en.0).clamp(0, f.w - 1)) as usize]; } });
}
fn entre(p: (f32, f32), q: (f32, f32)) -> R { r(p.0.min(q.0), p.1.min(q.1), (p.0 - q.0).abs().max(1.0), (p.1 - q.1).abs().max(1.0)) }
/// Parte el nombre en líneas cortando también palabras largas, que en archivos son comunes.
fn lineas_nombre(g: &G, t: &str, w: f32, max: usize) -> Vec<String> {
    let mut o: Vec<String> = vec![];
    let mut resto: Vec<char> = t.chars().take(120).collect();
    while !resto.is_empty() {
        if o.len() + 1 == max {
            let junto = |v: &[char], f: &str| v.iter().collect::<String>().trim_end().to_string() + f;
            let mut n = resto.len();
            if g.ancho(&junto(&resto, ""), 12.0, false) > w { while n > 1 && g.ancho(&junto(&resto[..n], "…"), 12.0, false) > w { n -= 1; } }
            o.push(junto(&resto[..n], if n < resto.len() { "…" } else { "" }));
            break;
        }
        let mut n = resto.len();
        while n > 1 && g.ancho(&resto[..n].iter().collect::<String>(), 12.0, false) > w { n -= (n / 8).max(1); }
        if n < resto.len() {
            while n < resto.len() && g.ancho(&resto[..n + 1].iter().collect::<String>(), 12.0, false) <= w { n += 1; }
            if let Some(k) = resto[..n].iter().rposition(|c| matches!(c, ' ' | '-' | '_')).filter(|k| *k > n / 3) { n = k + 1; }
        }
        o.push(resto[..n].iter().collect::<String>().trim().into());
        resto.drain(..n);
        while resto.first() == Some(&' ') { resto.remove(0); }
    }
    o
}

// ---------- vida ----------
pub fn elegir(si: bool) { guardar("escritorio-propio.txt", if si { "1" } else { "0" }); if si { iniciar(); } else { quitar(); } }
pub fn iniciar() {
    if activo() { return; }
    unsafe {
        clase(w!("LonghornEscritorio"), Some(wp));
        let a = area();
        let Ok(h) = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW, w!("LonghornEscritorio"), w!("Escritorio Longhorn"), WS_POPUP, a.left, a.top, a.right - a.left, a.bottom - a.top, None, None, None, None) else { return };
        let g = leer("escritorio.json").and_then(|t| serde_json::from_str::<Value>(&t).ok());
        let pos: HashMap<PathBuf, Celda> = g.as_ref().and_then(|v| v["pos"].as_object()).map(|m| m.iter().filter_map(|(k, v)| Some((k.into(), (v[0].as_i64()? as i32, v[1].as_i64()? as i32)))).collect()).unwrap_or_default();
        let esp: Vec<PathBuf> = g.as_ref().and_then(|v| v["esp"].as_array()).map(|v| v.iter().filter_map(|x| x.as_str().map(Into::into)).collect()).unwrap_or_default();
        ACT.set(Some(E { h, s: escala(), area: a, l: None, items: vec![], pos, vista: vec![], sel: HashSet::new(), antes: HashSet::new(), cur: None, sobre: None, meta: None, tirar: Tirar::Nada, raton: (0.0, 0.0), version: tema::version(), caida: None, asomo: Default::default() }));
        OCULTOS.set(leer("iconos-ocultos.txt").as_deref() == Some("1"));
        con(|e| e.todo());
        ops::Receptor::registrar(h, soltar_en);
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        let Ok(ev) = CreateEventW(None, true, false, None) else { return };
        PARAR.store(ev.0 as isize, std::sync::atomic::Ordering::Relaxed);
        vigilar(h.0 as isize, ev, esp, g.is_none());
        SetTimer(Some(h), 1, 1000, None);
        adornos::iniciar();
        mantener();
    }
}
pub fn quitar() {
    adornos::quitar();
    let p = PARAR.swap(0, std::sync::atomic::Ordering::Relaxed);
    unsafe { if p != 0 { let _ = SetEvent(HANDLE(p as *mut _)); } }
    if let Some(e) = ACT.take() { unsafe { let _ = windows::Win32::System::Ole::RevokeDragDrop(e.h); let _ = DestroyWindow(e.h); } }
    iconos_windows(true);
}
/// Lo deja justo delante del fondo de Windows, con los adornos encima y todo lo demás delante.
pub fn mantener() {
    let Some(h) = con(|e| e.h) else { return };
    unsafe {
        if let Some(a) = anfitrion() {
            let mut arriba = GetWindow(a, GW_HWNDPREV).ok();
            let mut bien = false;
            while let Some(v) = arriba {
                if v == h { bien = true; break; }
                let mut pid = 0;
                GetWindowThreadProcessId(v, Some(&mut pid));
                if pid != GetCurrentProcessId() && IsWindowVisible(v).as_bool() { break; }
                arriba = GetWindow(v, GW_HWNDPREV).ok();
            }
            if !bien { subir(h, a); }
        }
        adornos::sobre_escritorio(h);
    }
    iconos_windows(false);
}
/// Pone `h` inmediatamente delante de `base`.
pub fn subir(h: HWND, base: HWND) {
    unsafe {
        let d = GetWindow(base, GW_HWNDPREV).ok().filter(|w| *w != h && GetWindowLongPtrW(*w, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 == 0).unwrap_or(HWND_TOP);
        if GetWindow(base, GW_HWNDPREV).ok() == Some(h) { return; }
        MOVIENDO.set(true);
        let _ = SetWindowPos(h, Some(d), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        MOVIENDO.set(false);
    }
}
thread_local! { static MOVIENDO: Cell<bool> = const { Cell::new(false) }; }
/// Un clic no debe traer el escritorio delante de los programas.
pub unsafe fn quieta(l: LPARAM) { if !MOVIENDO.get() { (*(l.0 as *mut WINDOWPOS)).flags |= SWP_NOZORDER; } }
/// Tras un cambio de aspecto de una carpeta.
pub fn refrescar() { con(|e| e.todo()); }
pub fn acomodar() { if activo() { recolocar(); } }
pub fn recolocar() {
    let a = area();
    con(|e| if e.area != a { e.area = a; e.acomodar(); e.todo(); });
    adornos::recolocar();
}

fn soltar_en(_: HWND, p: POINT, fin: bool) -> Option<PathBuf> {
    con(|e| {
        let (x, y) = ((p.x - e.area.left) as f32 / e.s, (p.y - e.area.top) as f32 / e.s);
        let i = if p.x < -20000 { None } else { e.en(x, y).filter(|i| e.items[*i].dir || ops::es_papelera(&e.items[*i].ruta)) };
        let marca = if fin { None } else { i };
        if e.meta != marca { let a = std::mem::replace(&mut e.meta, marca); e.celda_sucia(a); e.celda_sucia(marca); }
        if fin && p.x > -20000 { e.caida = Some((e.celda(x, y), Instant::now())); }
        Some(match i { Some(i) => e.items[i].ruta.clone(), None => carpeta_escritorio() })
    }).flatten()
}
fn recibir() {
    let Some(l) = LISTA.lock().unwrap().take() else { return };
    con(|e| {
        if let Some(w) = l.windows { for (p, c) in w { e.pos.insert(p, c); } }
        let habia: HashSet<&PathBuf> = e.items.iter().map(|i| &i.ruta).collect();
        let nuevos: Vec<PathBuf> = l.items.iter().filter(|i| !e.pos.contains_key(&i.ruta)).map(|i| i.ruta.clone()).collect();
        let primera = habia.is_empty();
        e.items = l.items;
        let hay: HashSet<PathBuf> = e.items.iter().map(|i| i.ruta.clone()).collect();
        // un lugar solo se olvida si el archivo se fue y la carpeta sigue ahí
        if !primera { e.pos.retain(|p, _| hay.contains(p)); }
        e.sel.retain(|p| hay.contains(p));
        if !primera && !nuevos.is_empty() && e.caida.is_some() { e.sel = nuevos.into_iter().collect(); }
        e.sobre = None;
        e.acomodar();
        e.guardar();
        e.todo();
    });
}

// ---------- acciones ----------
/// A dónde lleva un acceso directo.
fn destino(p: &Path) -> Option<PathBuf> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let u: Vec<u16> = p.as_os_str().encode_wide().chain([0]).collect();
        l.cast::<IPersistFile>().ok()?.Load(PCWSTR(u.as_ptr()), STGM_READ).ok()?;
        let mut b = [0u16; 520];
        l.GetPath(&mut b, std::ptr::null_mut(), 0).ok()?;
        let s = String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]);
        (!s.is_empty()).then(|| s.into())
    }
}
fn abrir_item(h: HWND, q: &Item) {
    let s = q.ruta.to_string_lossy().into_owned();
    if q.esp {
        if s.eq_ignore_ascii_case(EQUIPO) { explorador::abrir_equipo(); } else { abrir("explorer.exe", &if s.eq_ignore_ascii_case(PAPELERA) { "shell:RecycleBinFolder".into() } else { format!("shell:{s}") }); }
    }
    // un comprimido se abre como carpeta en el Explorador
    else if q.dir || crate::comprimidos::es(&q.ruta) { explorador::abrir_ventana(Some(&s)); }
    else if crate::visor::sirve(&q.ruta) {
        let v: Vec<_> = con(|e| e.items.iter().filter(|x| !x.dir && !x.esp && crate::visor::juntos(&q.ruta, &x.ruta)).map(|x| (x.ruta.clone(), false)).collect()).unwrap_or_default();
        let i = v.iter().position(|x: &(PathBuf, bool)| x.0 == q.ruta).unwrap_or(0);
        crate::visor::abrir_lista(v, i);
    }
    else if let Some(d) = (imagenes::ext(&q.ruta) == "lnk").then(|| destino(&q.ruta)).flatten().filter(|d| !d.starts_with("\\\\") && d.is_dir()) { explorador::abrir_ventana(d.to_str()); }
    else { ops::abrir_archivo(h, &q.ruta); }
}
fn abrir_elegidos(h: HWND) { for q in con(|e| e.elegidos()).unwrap_or_default().iter().take(15) { abrir_item(h, q); } }
fn aviso(h: HWND, t: &str) { unsafe { MessageBoxW(Some(h), PCWSTR(ws(t).as_ptr()), w!("Longhorn"), MB_ICONWARNING); } }
fn renombrar(h: HWND) {
    let Some(q) = con(|e| e.elegidos()).unwrap_or_default().into_iter().find(|i| !i.esp) else { return };
    // sin la terminación, para no cambiarla por error
    let ext = if q.dir { String::new() } else { q.ruta.extension().map(|x| format!(".{}", x.to_string_lossy())).unwrap_or_default() };
    let base = q.ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let base = base.strip_suffix(ext.as_str()).unwrap_or(&base).to_string();
    let h = h.0 as isize;
    entrada::pedir("Cambiar nombre", &base.clone(), &base.clone(), move |t| {
        let h = HWND(h as *mut _);
        let t = t.trim().trim_end_matches('.').to_string();
        if t.is_empty() || t == base { return; }
        if t.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) { return aviso(h, "Un nombre no puede llevar \\ / : * ? \" < > |"); }
        let n = q.ruta.with_file_name(format!("{t}{ext}"));
        if n.exists() && n.to_string_lossy().to_lowercase() != q.ruta.to_string_lossy().to_lowercase() { return aviso(h, "Ya hay algo con ese nombre en el escritorio."); }
        match std::fs::rename(&q.ruta, &n) {
            Ok(_) => { estilo::mover(&[(q.ruta.clone(), n.clone())]); con(|e| { if let Some(c) = e.pos.get(&q.ruta).copied() { e.pos.insert(n.clone(), c); } e.sel = HashSet::from([n]); e.guardar(); }); }
            Err(x) => aviso(h, &format!("No se pudo cambiar el nombre:\n{x}")),
        }
    });
}
fn nuevo(h: HWND, carpeta: bool, en: Celda) {
    let d = carpeta_escritorio();
    let (b, x) = if carpeta { ("Nueva carpeta", "") } else { ("Nuevo documento", ".txt") };
    let p = (1..500).map(|i| d.join(if i == 1 { format!("{b}{x}") } else { format!("{b} ({i}){x}") })).find(|p| !p.exists()).unwrap_or_else(|| d.join(b));
    let o = if carpeta { std::fs::create_dir(&p) } else { std::fs::File::create_new(&p).map(|_| ()) };
    match o {
        Ok(_) => { con(|e| { let u = e.vista.iter().copied().collect(); let c = e.libre(&u, Some(en)); e.pos.insert(p.clone(), c); e.items.push(Item { nombre: p.file_name().unwrap().to_string_lossy().into_owned(), ruta: p.clone(), dir: carpeta, esp: false }); e.sel = HashSet::from([p]); e.acomodar(); e.guardar(); e.todo(); }); renombrar(h); }
        Err(x) => aviso(h, &format!("No se pudo crear:\n{x}")),
    }
}
fn ordenar(tipo: bool) {
    con(|e| {
        let mut v: Vec<Item> = e.items.clone();
        v.sort_by_key(|i| (!i.esp, !i.dir, if tipo { imagenes::ext(&i.ruta) } else { String::new() }, i.nombre.to_lowercase()));
        let n = e.rejilla().1;
        for (k, i) in v.into_iter().enumerate() { e.pos.insert(i.ruta, (k as i32 / n, k as i32 % n)); }
        e.acomodar(); e.guardar(); e.todo();
    });
}
fn menu_icono(h: HWND) {
    let v = con(|e| e.elegidos()).unwrap_or_default();
    if v.is_empty() { return; }
    if v.iter().any(|i| i.esp) {
        let bin = v[0].ruta.to_string_lossy().eq_ignore_ascii_case(PAPELERA);
        match ops::menu_simple(h, &[("Abrir", true), ("", false), ("Vaciar la papelera", bin)]) { Some(0) => abrir_elegidos(h), Some(2) => unsafe { let _ = SHEmptyRecycleBinW(Some(h), None, 0); }, _ => {} }
        return;
    }
    let rutas: Vec<PathBuf> = v.iter().map(|i| i.ruta.clone()).collect();
    let dirs = v.iter().all(|i| i.dir);
    let mut ex = if dirs { vec!["Abrir con Longhorn", "Personalizar carpeta…"] } else { vec!["Abrir"] };
    ex.push("Anclar a la barra");
    MENU.set(true);
    let o = ops::menu(h, &rutas, dirs, &ex);
    MENU.set(false);
    match o {
        ops::Eleccion::Renombrar => renombrar(h),
        ops::Eleccion::Navegar | ops::Eleccion::Extra(0) => abrir_elegidos(h),
        ops::Eleccion::Extra(i) if i + 1 == ex.len() => crate::ancla::anclar(&rutas),
        ops::Eleccion::Extra(_) => explorador::personalizar_en(&carpeta_escritorio(), rutas),
        // el escritorio junta dos carpetas: la propia y la que comparten todos los usuarios
        ops::Eleccion::Eliminar => ops::eliminar(h, rutas, false),
        ops::Eleccion::Nada => {}
    }
}
fn menu_fondo(h: HWND) {
    let en = con(|e| e.celda(e.raton.0, e.raton.1)).unwrap_or_default();
    let pegar = pp::leer_archivos().is_some();
    let n = ops::menu_simple(h, &[("Nueva carpeta", true), ("Nuevo documento de texto", true), ("Pegar", pegar), ("", false), ("Ordenar por nombre", true), ("Ordenar por tipo", true), (if ocultos() { "Mostrar los iconos" } else { "Ocultar los iconos" }, true), ("", false), ("Widgets…", true), ("Elegir fondo de pantalla…", true), ("Colores…", true), ("Configuración de pantalla", true), ("Abrir terminal aquí", true), ("", false), ("Volver al escritorio de Windows", true)]);
    match n {
        Some(0) => nuevo(h, true, en),
        Some(1) => nuevo(h, false, en),
        Some(2) => { con(|e| e.caida = Some((en, Instant::now()))); ops::pegar(h, &carpeta_escritorio()); }
        Some(4) => ordenar(false),
        Some(5) => ordenar(true),
        Some(6) => ocultar_iconos(!ocultos()),
        Some(8) => adornos::menu(h),
        Some(9) => crate::fondos::abrir_ventana(),
        Some(10) => crate::barra::menu_colores(),
        Some(11) => abrir("explorer.exe", "ms-settings:display"),
        Some(12) => ops::terminal(&carpeta_escritorio()),
        Some(14) => elegir(false),
        _ => {}
    }
}
/// Termina de mover iconos con el mouse: a otra celda, dentro de una carpeta o a la papelera.
fn soltar_iconos(h: HWND, x: f32, y: f32) {
    let o = con(|e| {
        let Tirar::Icono(x0, y0, true) = std::mem::replace(&mut e.tirar, Tirar::Nada) else { return None };
        let meta = e.meta.take();
        if let Some(i) = meta { let v = e.archivos(); let d = e.items[i].clone(); e.todo(); return Some((v, d)); }
        let g = e.rejilla();
        let salto = (((x - x0) / CW).round() as i32, ((y - y0) / CA).round() as i32);
        if salto != (0, 0) {
            let idx: Vec<usize> = (0..e.items.len()).filter(|i| e.sel.contains(&e.items[*i].ruta)).collect();
            let mut usadas: HashSet<Celda> = (0..e.items.len()).filter(|i| !idx.contains(i)).map(|i| e.vista[i]).collect();
            for i in idx {
                let q = ((e.vista[i].0 + salto.0).clamp(0, g.0 - 1), (e.vista[i].1 + salto.1).clamp(0, g.1 - 1));
                let c = e.libre(&usadas, Some(q));
                usadas.insert(c);
                e.pos.insert(e.items[i].ruta.clone(), c);
            }
            e.acomodar();
            e.guardar();
        }
        e.todo();
        None
    }).flatten();
    if let Some((v, d)) = o { if v.is_empty() { return; } if d.esp { ops::eliminar(h, v, false); } else { ops::llevar(h, v, &d.ruta, unsafe { GetKeyState(VK_CONTROL.0 as i32) } >= 0); } }
}
fn flecha(k: VIRTUAL_KEY, mas: bool) {
    con(|e| {
        let Some(i) = e.items.iter().position(|i| Some(&i.ruta) == e.cur.as_ref()) else { if !e.items.is_empty() { e.uno(0); e.todo(); } return };
        let c = e.vista[i];
        let (dx, dy) = match k { VK_LEFT => (-1, 0), VK_RIGHT => (1, 0), VK_UP => (0, -1), _ => (0, 1) };
        let n = (0..e.items.len()).filter_map(|j| { let q = e.vista[j]; let (a, b) = (q.0 - c.0, q.1 - c.1); let (d, l) = (a * dx + b * dy, (a * dy).abs() + (b * dx).abs()); (d > 0).then_some((d + l * 3, j)) }).min();
        if let Some((_, j)) = n { if mas { let p = e.items[j].ruta.clone(); e.sel.insert(p.clone()); e.cur = Some(p); } else { e.uno(j); } e.todo(); }
    });
}

unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if MENU.get() && ops::mensaje_menu(m, w, l) { return LRESULT(0); }
    let p = || con(|e| raton(l, e.s)).unwrap_or_default();
    let ctrl = || GetKeyState(VK_CONTROL.0 as i32) < 0;
    match m {
        WM_LISTA => recibir(),
        imagenes::WM_IMAGEN => { SetTimer(Some(h), 2, 60, None); }
        WM_TIMER => match w.0 {
            // varias imágenes listas a la vez se dibujan juntas
            2 => { let _ = KillTimer(Some(h), 2); refrescar(); }
            // una carpeta se está abriendo o cerrando: solo se vuelven a dibujar sus celdas
            7 => { con(|e| { let v = e.asomo.rutas(); if !e.asomo.paso() { let _ = KillTimer(Some(e.h), 7); } for p in v.into_iter().chain(e.asomo.rutas()) { let i = e.items.iter().position(|q| q.ruta == p); e.celda_sucia(i); } }); }
            _ => if !juego() { recolocar(); mantener(); con(|e| if e.version != tema::version() { e.version = tema::version(); e.todo(); }); adornos::latido(); },
        },
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE => { if m == WM_SETTINGCHANGE && !juego_solo() { recolocar(); } return DefWindowProcW(h, m, w, l); }
        WM_WINDOWPOSCHANGING => quieta(l),
        WM_MOUSEMOVE => {
            let (x, y) = p();
            seguir_raton(h);
            let afuera = con(|e| {
                e.raton = (x, y);
                match e.tirar {
                    Tirar::Icono(a, b, ya) if w.0 & 1 != 0 => {
                        if !ya && (x - a).abs() + (y - b).abs() < 6.0 { return None; }
                        e.tirar = Tirar::Icono(a, b, true);
                        // al salir hacia otra ventana, sigue como arrastre de Windows
                        let mut q = POINT::default();
                        let _ = GetCursorPos(&mut q);
                        let otra = GetAncestor(WindowFromPoint(q), GA_ROOT);
                        if otra != h { let v = e.archivos(); if !v.is_empty() { (e.tirar, e.meta) = (Tirar::Nada, None); e.todo(); return Some(v); } }
                        e.meta = e.en(x, y).filter(|i| { let q = &e.items[*i]; !e.sel.contains(&q.ruta) && (q.dir || q.ruta.to_string_lossy().eq_ignore_ascii_case(PAPELERA)) });
                        e.todo();
                    }
                    Tirar::Banda(a, b) => {
                        let z = entre((a, b), (x, y));
                        let mut s = if ctrl() { e.antes.clone() } else { HashSet::new() };
                        for i in 0..if OCULTOS.get() { 0 } else { e.items.len() } { let c = e.rect(e.vista[i]).meter(10.0); if c.x < z.x + z.w && c.x + c.w > z.x && c.y < z.y + z.h && c.y + c.h > z.y { s.insert(e.items[i].ruta.clone()); } }
                        e.sel = s;
                        e.todo();
                    }
                    _ => { let i = e.en(x, y); if i != e.sobre { let a = std::mem::replace(&mut e.sobre, i); e.celda_sucia(a); e.celda_sucia(i); if e.asomar() { SetTimer(Some(e.h), 7, 30, None); } } }
                }
                None
            }).flatten();
            if let Some(v) = afuera { let _ = ReleaseCapture(); ops::arrastrar(h, &v); }
        }
        WM_MOUSELEAVE => { con(|e| { let a = e.sobre.take(); e.celda_sucia(a); if e.asomar() { SetTimer(Some(e.h), 7, 30, None); } }); }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
            let _ = SetForegroundWindow(h);
            let _ = SetFocus(Some(h));
            let (x, y) = p();
            let izq = m == WM_LBUTTONDOWN;
            mantener();
            con(|e| {
                e.raton = (x, y);
                match e.en(x, y) {
                    Some(i) => {
                        let q = e.items[i].ruta.clone();
                        if ctrl() && izq { if !e.sel.remove(&q) { e.sel.insert(q.clone()); } e.cur = Some(q); }
                        else if !e.sel.contains(&q) { e.uno(i); }
                        else { e.cur = Some(q); }
                        if izq { e.tirar = Tirar::Icono(x, y, false); }
                    }
                    None => {
                        e.antes = e.sel.clone();
                        if !ctrl() { e.sel.clear(); }
                        if izq { e.tirar = Tirar::Banda(x, y); }
                    }
                }
                e.todo();
            });
            if izq { SetCapture(h); }
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            let (x, y) = p();
            let q = con(|e| e.tirar).unwrap_or(Tirar::Nada);
            match q {
                Tirar::Icono(_, _, true) => soltar_iconos(h, x, y),
                Tirar::Icono(..) => { con(|e| { e.tirar = Tirar::Nada; if !ctrl() { if let Some(i) = e.en(x, y) { e.uno(i); } } e.todo(); }); }
                _ => { con(|e| { e.tirar = Tirar::Nada; e.todo(); }); }
            }
        }
        WM_CAPTURECHANGED => { con(|e| if e.tirar != Tirar::Nada && GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0 { (e.tirar, e.meta) = (Tirar::Nada, None); e.todo(); }); }
        WM_LBUTTONDBLCLK => { let (x, y) = p(); if con(|e| { let i = e.en(x, y); if let Some(i) = i { e.uno(i); e.todo(); } i.is_some() }) == Some(true) { abrir_elegidos(h); } }
        WM_RBUTTONUP => { let (x, y) = p(); if con(|e| e.en(x, y).is_some()) == Some(true) { menu_icono(h); } else { menu_fondo(h); } }
        WM_KEYDOWN => {
            let k = VIRTUAL_KEY(w.0 as u16);
            let may = GetKeyState(VK_SHIFT.0 as i32) < 0;
            // sin iconos a la vista, las teclas no deben abrir ni borrar nada
            if OCULTOS.get() { return DefWindowProcW(h, m, w, l); }
            match k {
                VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN => flecha(k, may),
                VK_RETURN => abrir_elegidos(h),
                VK_F2 => renombrar(h),
                VK_DELETE => ops::eliminar(h, con(|e| e.archivos()).unwrap_or_default(), may),
                VK_F5 => { imagenes::olvidar("m:d"); imagenes::olvidar("esp:"); let _ = SetFocus(Some(h)); refrescar(); }
                VK_ESCAPE => { let _ = con(|e| { e.sel.clear(); (e.tirar, e.meta) = (Tirar::Nada, None); e.todo(); }); let _ = ReleaseCapture(); }
                VK_A if ctrl() => { con(|e| { e.sel = e.items.iter().map(|i| i.ruta.clone()).collect(); e.todo(); }); }
                VK_C | VK_X if ctrl() => { let v = con(|e| e.archivos()).unwrap_or_default(); if !v.is_empty() { pp::poner_archivos(&v, k == VK_X); } }
                VK_V if ctrl() => ops::pegar(h, &carpeta_escritorio()),
                VK_N if ctrl() && may => nuevo(h, true, (0, 0)),
                _ => return DefWindowProcW(h, m, w, l),
            }
        }
        // una letra salta al siguiente icono que empieza con ella
        WM_CHAR if !OCULTOS.get() => if let Some(c) = char::from_u32(w.0 as u32).filter(|c| c.is_alphanumeric()) {
            let c = c.to_lowercase().next();
            con(|e| {
                let n = e.items.len();
                let i0 = e.items.iter().position(|i| Some(&i.ruta) == e.cur.as_ref()).map_or(0, |i| i + 1);
                if let Some(i) = (0..n).map(|k| (i0 + k) % n).find(|i| e.items[*i].nombre.to_lowercase().chars().next() == c) { e.uno(i); e.todo(); }
            });
        },
        WM_MOUSEACTIVATE => return LRESULT(MA_ACTIVATE as isize),
        WM_CLOSE => {} // Alt+F4 sobre el escritorio no lo cierra
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
