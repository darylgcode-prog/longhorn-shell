//! Iconos de la bandeja (junto al reloj), recibidos como los recibe una barra de tareas.
//!
//! Los programas mandan su icono a la primera ventana de clase «Shell_TrayWnd». Aquí se pone una
//! oculta delante de la de Windows: anota cada icono y le pasa todo a la original, que sigue
//! funcionando y retoma el control al salir.
//!
//! Adaptado de Norbanner (`apps/shell/src/tray_host.rs`), licencia MIT,
//! Copyright (c) 2026 Norbanner contributors y Muelle contributors. Ver CREDITOS.md.
use crate::{gfx::*, sistema::*};
use std::sync::atomic::{AtomicIsize, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const TITULO: PCWSTR = w!("LonghornBandeja");
const FIRMA: u32 = 0x3475_3423;

/// `NOTIFYICONDATAW` como viaja entre procesos: los identificadores van en 32 bits.
#[repr(C)]
#[derive(Clone, Copy)]
struct Datos { tam: u32, h: u32, id: u32, que: u32, aviso: u32, icono: u32, texto: [u16; 128], estado: u32, mascara: u32, info: [u16; 256], version: u32, info_titulo: [u16; 64], info_que: u32, guid: GUID, globo: u32 }
#[repr(C)]
#[derive(Clone, Copy)]
struct Mensaje { firma: u32, orden: u32, d: Datos }

struct Icono { h: isize, id: u32, guid: Option<GUID>, aviso: u32, version: u32, oculto: bool, pid: u32, programa: String, texto: String, pix: Option<Arc<Pix>> }
impl Icono {
    fn es(&self, d: &Datos) -> bool { match (self.guid, guid(d)) { (Some(a), Some(b)) => a == b, _ => self.h == d.h as isize && self.id == d.id } }
    /// Volumen, red y batería ya tienen su lugar en nuestra barra. Se conserva «quitar hardware con seguridad».
    fn se_ve(&self) -> bool {
        !self.oculto && self.aviso != 0 && self.pix.is_some() && (!self.programa.to_lowercase().ends_with("\\explorer.exe") || self.guid == Some(GUID::from_u128(0x7820ae78_23e3_4229_82c1_e41cb67d5b9c)))
    }
}
static ICONOS: Mutex<Vec<Icono>> = Mutex::new(Vec::new());
static ANUNCIO: AtomicU64 = AtomicU64::new(0);
static VENTANA: AtomicIsize = AtomicIsize::new(0);
static HILO: AtomicU32 = AtomicU32::new(0);

/// Lo que dibuja la barra.
pub struct Visto { pub clave: (isize, u32), pub texto: String, pub pix: Arc<Pix> }
pub fn vistos() -> Vec<Visto> {
    ICONOS.lock().unwrap().iter().filter(|i| i.se_ve()).map(|i| Visto { clave: (i.h, i.id), texto: if i.texto.trim().is_empty() { std::path::Path::new(&i.programa).file_stem().map_or(String::new(), |s| s.to_string_lossy().into_owned()) } else { i.texto.clone() }, pix: i.pix.clone().unwrap() }).collect()
}

fn guid(d: &Datos) -> Option<GUID> { (d.que & 0x20 != 0 && d.guid != GUID::zeroed()).then_some(d.guid) }
fn leer_mensaje(b: &[u8]) -> Option<Mensaje> {
    if b.len() < 32 { return None; }
    unsafe {
        let mut m: Mensaje = std::mem::zeroed();
        std::ptr::copy_nonoverlapping(b.as_ptr(), &mut m as *mut _ as *mut u8, b.len().min(size_of::<Mensaje>()));
        (m.firma == FIRMA).then_some(m)
    }
}
fn nuevo(d: &Datos) -> Icono {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(HWND(d.h as isize as *mut _), Some(&mut pid)); }
    let mut i = Icono { h: d.h as isize, id: d.id, guid: guid(d), aviso: 0, version: 0, oculto: false, pid, programa: programa_de(pid), texto: String::new(), pix: None };
    cambiar(&mut i, d);
    i
}
/// Si su dibujo no se puede leer, sirve el icono del programa.
fn del_programa(ruta: &str) -> Option<Pix> {
    let (u, mut f) = (ws(ruta), SHFILEINFOW::default());
    unsafe {
        SHGetFileInfoW(PCWSTR(u.as_ptr()), Default::default(), Some(&mut f), size_of::<SHFILEINFOW>() as u32, SHGFI_ICON | SHGFI_SMALLICON);
        if f.hIcon.is_invalid() { return None; }
        let p = Pix::de_hicon(f.hIcon, 16);
        let _ = DestroyIcon(f.hIcon);
        p
    }
}
fn cambiar(i: &mut Icono, d: &Datos) {
    if d.que & 1 != 0 { i.aviso = d.aviso; }
    // el dibujo se copia ya: el programa puede destruir el suyo en cualquier momento
    if d.que & 2 != 0 { i.pix = if d.icono == 0 { None } else { Pix::de_hicon(HICON(d.icono as isize as *mut _), (16.0 * escala()).round() as i32).or_else(|| del_programa(&i.programa)).map(Arc::new) }; }
    if d.que & 4 != 0 { let t = { d.texto }; i.texto = String::from_utf16_lossy(&t[..t.iter().position(|c| *c == 0).unwrap_or(128)]); }
    if d.que & 8 != 0 && d.mascara & 1 != 0 { i.oculto = d.estado & 1 != 0; }
}
fn aplicar(m: &Mensaje) -> bool {
    let mut v = ICONOS.lock().unwrap();
    let k = v.iter().position(|i| i.es(&m.d));
    let bien = match (m.orden, k) {
        (0, Some(k)) => { v[k] = nuevo(&m.d); true }
        (0, None) => { v.push(nuevo(&m.d)); true }
        (1, Some(k)) => { cambiar(&mut v[k], &m.d); true }
        // puesto antes de que partiéramos: con esto ya se puede mostrar
        (1, None) => { if m.d.que & 1 != 0 && m.d.h != 0 { v.push(nuevo(&m.d)); } false }
        (2, Some(k)) => { v.remove(k); true }
        (4, Some(k)) => { v[k].version = m.d.version; true }
        (2 | 4, None) => false,
        _ => true,
    };
    drop(v);
    avisar();
    bien
}
fn avisar() { unsafe { let _ = PostMessageW(Some(HWND(BARRA.load(Relaxed) as *mut _)), crate::barra::WM_BANDEJA, WPARAM(0), LPARAM(0)); } }
static BARRA: AtomicIsize = AtomicIsize::new(0);

// ---------- reenvío a la barra de Windows ----------
#[repr(C)]
#[derive(Clone, Copy)]
struct Abd64 { tam: u32, h: u32, aviso: u32, borde: u32, rc: RECT, l: usize }
#[repr(C)]
#[derive(Clone, Copy)]
struct Msg64 { abd: Abd64, orden: u32, _a: u32, memoria: usize, pid: u32, _b: u32 }
#[repr(C)]
#[derive(Clone, Copy)]
struct Abd32 { tam: u32, h: u32, aviso: u32, borde: u32, rc: RECT, l: u32 }
#[repr(C)]
#[derive(Clone, Copy)]
struct Msg32 { abd: Abd32, orden: u32, memoria: u32, pid: u32 }
const _: () = assert!(size_of::<Abd64>() == 40 && size_of::<Msg64>() == 64 && size_of::<Abd32>() == 36 && size_of::<Msg32>() == 48);

fn mandar(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
    let mut x = 0;
    // con límite: si el explorador de Windows se cuelga, los demás programas no esperan
    unsafe { (SendMessageTimeoutW(h, m, w, l, SMTO_ABORTIFHUNG, 2000, Some(&mut x)).0 != 0).then_some(LRESULT(x as isize)) }
}
fn mandar_datos(h: HWND, w: WPARAM, c: &COPYDATASTRUCT) -> Option<LRESULT> { mandar(h, WM_COPYDATA, w, LPARAM(c as *const _ as isize)) }
/// Los avisos de barras acopladas llevan memoria compartida del proceso que encontró primero (este):
/// hay que copiarla al de Windows y traer de vuelta su respuesta.
fn acoplamiento(w: WPARAM, c: &COPYDATASTRUCT) -> Option<LRESULT> {
    let h = barra_original()?;
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)); }
    if pid == 0 || c.lpData.is_null() { return mandar_datos(h, w, c); }
    let con = |memoria: usize, dueno: u32, tam: u32, envio: &mut dyn FnMut(usize) -> Option<LRESULT>| unsafe {
        if memoria == 0 { return envio(0); }
        let viejo = HANDLE(memoria as *mut _);
        let p = SHLockShared(viejo, dueno);
        if p.is_null() { return None; }
        let copia = SHAllocShared(Some(p), tam, pid);
        let _ = SHUnlockShared(p);
        if copia.is_invalid() { return None; }
        let r = envio(copia.0 as usize);
        let (a, b) = (SHLockShared(copia, pid), SHLockShared(viejo, dueno));
        if !a.is_null() && !b.is_null() { std::ptr::copy_nonoverlapping(a as *const u8, b as *mut u8, tam as usize); }
        for p in [a, b] { if !p.is_null() { let _ = SHUnlockShared(p); } }
        let _ = SHFreeShared(copia, pid);
        r
    };
    let r = match c.cbData as usize {
        64 => {
            let mut m = unsafe { std::ptr::read_unaligned(c.lpData as *const Msg64) };
            let (q, d) = (m.memoria, m.pid);
            con(q, d, 40, &mut |n| { m.memoria = n; if n != 0 { m.pid = pid; } mandar_datos(h, w, &COPYDATASTRUCT { dwData: 0, cbData: 64, lpData: &mut m as *mut _ as *mut _ }) })
        }
        48 => {
            let mut m = unsafe { std::ptr::read_unaligned(c.lpData as *const Msg32) };
            let (q, d) = (m.memoria as usize, m.pid);
            con(q, d, 36, &mut |n| { m.memoria = n as u32; if n != 0 { m.pid = pid; } mandar_datos(h, w, &COPYDATASTRUCT { dwData: 0, cbData: 48, lpData: &mut m as *mut _ as *mut _ }) })
        }
        _ => None,
    };
    r.or_else(|| mandar_datos(h, w, c))
}
unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_COPYDATA => {
            let Some(c) = (l.0 as *const COPYDATASTRUCT).as_ref() else { return LRESULT(0) };
            if c.dwData == 0 { return acoplamiento(w, c).unwrap_or(LRESULT(0)); }
            let nuestro = (c.dwData == 1 && !c.lpData.is_null()).then(|| leer_mensaje(std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize))).flatten().map(|m| aplicar(&m));
            let suyo = barra_original().and_then(|h| mandar(h, m, w, l));
            match nuestro { Some(b) => LRESULT((b || suyo.is_some_and(|r| r.0 != 0)) as isize), None => suyo.unwrap_or(LRESULT(0)) }
        }
        WM_TIMER => { primero(h); LRESULT(0) }
        WM_CLOSE => { let _ = DestroyWindow(h); LRESULT(0) }
        WM_DESTROY => { PostQuitMessage(0); LRESULT(0) }
        m if m == WM_COMMAND || (WM_USER..0x8000).contains(&m) => barra_original().and_then(|h| mandar(h, m, w, l)).unwrap_or(LRESULT(0)),
        _ => DefWindowProcW(h, m, w, l),
    }
}
/// Se mantiene delante de la barra de Windows y olvida los iconos de programas cerrados.
unsafe fn primero(h: HWND) {
    if !juego_solo() && FindWindowW(w!("Shell_TrayWnd"), None).ok() != Some(h) { let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE); }
    let mut v = ICONOS.lock().unwrap();
    let n = v.len();
    v.retain(|i| IsWindow(Some(HWND(i.h as *mut _))).as_bool());
    let menos = v.len() != n;
    drop(v);
    if menos { avisar(); }
}
/// En su propio hilo: mientras no conteste, los programas que ponen iconos quedan esperando.
pub fn iniciar(barra: HWND) {
    BARRA.store(barra.0 as isize, Relaxed);
    std::thread::spawn(|| unsafe {
        HILO.store(windows::Win32::System::Threading::GetCurrentThreadId(), Relaxed);
        clase(w!("Shell_TrayWnd"), Some(wp));
        let Ok(h) = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST, w!("Shell_TrayWnd"), TITULO, WS_POPUP, 0, 0, 0, 0, None, None, None, None) else { return };
        VENTANA.store(h.0 as isize, Relaxed);
        primero(h);
        // pide a todos que vuelvan a poner su icono, como hace Windows al reiniciar su explorador
        ANUNCIO.store(GetTickCount64(), Relaxed);
        let _ = SendNotifyMessageW(HWND_BROADCAST, RegisterWindowMessageW(w!("TaskbarCreated")), WPARAM(0), LPARAM(0));
        SetTimer(Some(h), 1, 1500, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 { DispatchMessageW(&m); }
        VENTANA.store(0, Relaxed);
    });
}
pub fn cerrar() {
    unsafe {
        let _ = PostMessageW(Some(HWND(VENTANA.load(Relaxed) as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0));
        for _ in 0..40 { if VENTANA.load(Relaxed) == 0 { break; } std::thread::sleep(std::time::Duration::from_millis(10)); }
    }
}
/// Ese «TaskbarCreated» lo mandamos nosotros, no es que Windows haya reiniciado su explorador.
pub fn anuncio_propio() -> bool { unsafe { GetTickCount64() - ANUNCIO.load(Relaxed) < 3000 } }

#[derive(Clone, Copy, PartialEq)]
pub enum Clic { Uno, Doble, Menu }
/// Le manda al programa los mismos avisos que le mandaría Windows.
pub fn clic(clave: (isize, u32), c: Clic) {
    let v = ICONOS.lock().unwrap();
    let Some(i) = v.iter().find(|i| (i.h, i.id) == clave) else { return };
    let (h, id, aviso, ver, pid) = (HWND(i.h as *mut _), i.id, i.aviso, i.version, i.pid);
    drop(v);
    unsafe {
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let _ = AllowSetForegroundWindow(pid);
        let manda = |e: u32| {
            let (w, l) = if ver >= 4 { ((p.y as u16 as usize) << 16 | p.x as u16 as usize, (id as usize & 0xFFFF) << 16 | e as usize & 0xFFFF) } else { (id as usize, e as usize) };
            let _ = SendNotifyMessageW(h, aviso, WPARAM(w), LPARAM(l as isize));
        };
        match c {
            Clic::Uno => { manda(WM_LBUTTONDOWN); manda(WM_LBUTTONUP); if ver >= 3 { manda(WM_USER); } }
            Clic::Doble => { manda(WM_LBUTTONDBLCLK); manda(WM_LBUTTONUP); }
            Clic::Menu => { manda(WM_RBUTTONDOWN); manda(WM_RBUTTONUP); if ver >= 3 { manda(WM_CONTEXTMENU); } }
        }
    }
}
