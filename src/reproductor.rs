//! Reproductor de video y música para incrustar en otra ventana (el visor o la vista previa).
//! Decodifica Windows (Media Engine, sobre Direct3D 11), con su aceleración por hardware.
//! Antes se usaba MFPlay, que dibuja con EVR y Direct3D 9: en equipos con dos tarjetas gráficas se caía dentro de
//! d3d9.dll y se llevaba todo Longhorn.
use crate::{explorador::vista::{boton_nav, pildora}, gfx::*, imagenes::{self, Tipo}, sistema::*};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Power::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const CIAN: u32 = 0xFF8FD8FF;
const BARRA: f32 = 52.0;
const WM_EVENTO: u32 = WM_USER + 44;
/// Lo que el reproductor le pide a la ventana que lo contiene (en WPARAM, un PIDE_*).
pub const WM_PIDE: u32 = WM_USER + 45;
pub const PIDE_COMPLETA: usize = 1;
pub const PIDE_ANTERIOR: usize = 2;
pub const PIDE_SIGUIENTE: usize = 3;
pub const PIDE_FIN: usize = 4;
pub const PIDE_OTRO: usize = 5;

pub fn es_video(p: &Path) -> bool { matches!(imagenes::ext(p).as_str(), "mp4" | "m4v" | "mkv" | "mov" | "avi" | "webm" | "wmv" | "mpg" | "mpeg" | "3gp" | "mts" | "m2ts" | "asf") }
pub fn es_audio(p: &Path) -> bool { matches!(imagenes::ext(p).as_str(), "mp3" | "flac" | "wav" | "m4a" | "aac" | "wma" | "ogg" | "opus") }
pub fn sirve(p: &Path) -> bool { es_video(p) || es_audio(p) }

pub enum Orden { Alternar, Saltar(f64), Volumen(f32), Mudo, Pausa }
#[derive(Clone, Copy, PartialEq)]
enum Z { Play, Ant, Sig, Pista, Vel, Ciclo, Mudo, Vol, Completa }
#[derive(Clone, Copy, PartialEq)]
enum Est { Abriendo, Listo, Error }

struct C {
    h: HWND, pant: HWND, barra: HWND, padre: HWND, s: f32, pl: Option<IMFMediaEngine>,
    /// Donde dibuja Direct3D. Es una ventana aparte, nueva para cada video: sobre ella ya no se puede pintar con GDI.
    cuadro: Option<HWND>,
    /// Distingue los avisos de este archivo de los que quedaron en cola del anterior.
    turno: u32, suave: bool, retomar: f64,
    ruta: PathBuf, est: Est, video: bool,
    dur: f64, pos: f64, anda: bool, fin: bool, vol: f32, mudo: bool, vel: f32, ciclo: bool, lista: bool, completa: bool, raton: u64, vista: bool,
    zonas: Vec<(R, Z)>, sobre: Option<Z>, arr: Option<Z>, 
}
type Rep = Rc<RefCell<C>>;
thread_local! { static CS: RefCell<Vec<Rep>> = const { RefCell::new(vec![]) }; }
fn de(h: HWND) -> Option<Rep> { CS.with(|c| c.borrow().iter().find(|x| x.try_borrow().is_ok_and(|x| x.h == h || x.pant == h || x.barra == h)).cloned()) }
fn tick() -> u64 { unsafe { windows::Win32::System::SystemInformation::GetTickCount64() } }

#[implement(IMFMediaEngineNotify)]
struct Aviso(isize, u32);
impl IMFMediaEngineNotify_Impl for Aviso_Impl {
    fn EventNotify(&self, e: u32, _: usize, _: u32) -> Result<()> {
        // llega desde otro hilo: solo se deja anotado
        unsafe { let _ = PostMessageW(Some(HWND(self.0 as *mut _)), WM_EVENTO, WPARAM(e as usize), LPARAM(self.1 as isize)); }
        Ok(())
    }
}
type Partir = unsafe extern "system" fn(u32, u32) -> HRESULT;
type Atributos = unsafe extern "system" fn(*mut Option<IMFAttributes>, u32) -> HRESULT;
type Gestor = unsafe extern "system" fn(*mut u32, *mut Option<IMFDXGIDeviceManager>) -> HRESULT;
/// Se busca al usarla: las ediciones «N» de Windows no la traen y el programa debe abrir igual.
fn plataforma() -> Option<(Atributos, Gestor)> {
    static P: std::sync::OnceLock<Option<(Atributos, Gestor)>> = std::sync::OnceLock::new();
    *P.get_or_init(|| unsafe {
        let l = LoadLibraryExW(w!("mfplat.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let partir = std::mem::transmute::<_, Partir>(GetProcAddress(l, s!("MFStartup"))?);
        let atributos = std::mem::transmute::<_, Atributos>(GetProcAddress(l, s!("MFCreateAttributes"))?);
        let gestor = std::mem::transmute::<_, Gestor>(GetProcAddress(l, s!("MFCreateDXGIDeviceManager"))?);
        partir(MF_VERSION, 0).ok().ok()?;
        Some((atributos, gestor))
    })
}
/// La tarjeta gráfica para decodificar y dibujar. Sin ella el video igual funciona, a cargo del procesador.
unsafe fn tarjeta(gestor: Gestor) -> Option<IMFDXGIDeviceManager> {
    let mut d = None;
    D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_VIDEO_SUPPORT | D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d), None, None).ok()?;
    let d = d?;
    // la usan a la vez los hilos de Media Foundation
    let _ = d.cast::<ID3D11Multithread>().ok()?.SetMultithreadProtected(true);
    let (mut n, mut g) = (0, None);
    gestor(&mut n, &mut g).ok().ok()?;
    let g = g?;
    g.ResetDevice(&d, n).ok()?;
    Some(g)
}
unsafe fn motor(h: HWND, cuadro: Option<HWND>, turno: u32, suave: bool) -> Option<IMFMediaEngine> {
    let (atributos, gestor) = plataforma()?;
    let mut a = None;
    atributos(&mut a, 4).ok().ok()?;
    let a = a?;
    let cb: IMFMediaEngineNotify = Aviso(h.0 as isize, turno).into();
    a.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &cb).ok()?;
    if let Some(q) = cuadro {
        a.SetUINT64(&MF_MEDIA_ENGINE_PLAYBACK_HWND, q.0 as usize as u64).ok()?;
        if !suave { if let Some(g) = tarjeta(gestor) { a.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &g).ok()?; } }
    }
    let f: IMFMediaEngineClassFactory = CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER).ok()?;
    f.CreateInstance(if cuadro.is_some() { 0 } else { MF_MEDIA_ENGINE_AUDIOONLY.0 as u32 }, &a).ok()
}
/// Ajusta la imagen a su ventana.
fn encuadrar(c: &Rep) {
    let (p, q) = { let e = c.borrow(); (e.pl.clone(), e.cuadro) };
    let (Some(p), Some(q)) = (p, q) else { return };
    unsafe {
        let mut a = RECT::default();
        let _ = GetClientRect(q, &mut a);
        if let Ok(p) = p.cast::<IMFMediaEngineEx>() { let _ = p.UpdateVideoStream(None, Some(&a), Some(&MFARGB { rgbAlpha: 255, ..Default::default() })); }
    }
}

/// Crea el reproductor dentro de `padre`. `lista` agrega los botones de anterior y siguiente.
pub fn crear(padre: HWND, lista: bool) -> Option<HWND> {
    unsafe {
        clase(w!("LonghornCine"), Some(wp));
        clase(w!("LonghornPantalla"), Some(wp_pantalla));
        clase(w!("LonghornCuadro"), Some(wp_cuadro));
        clase(w!("LonghornControles"), Some(wp_barra));
        let hija = WS_CHILD | WS_CLIPSIBLINGS | WS_CLIPCHILDREN;
        let h = CreateWindowExW(Default::default(), w!("LonghornCine"), None, hija, 0, 0, 10, 10, Some(padre), None, None, None).ok()?;
        let barra = CreateWindowExW(Default::default(), w!("LonghornControles"), None, hija | WS_VISIBLE, 0, 0, 10, 10, Some(h), None, None, None).ok()?;
        let pant = CreateWindowExW(Default::default(), w!("LonghornPantalla"), None, hija | WS_VISIBLE, 0, 0, 10, 10, Some(h), None, None, None).ok()?;
        let _ = SetWindowPos(barra, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        let vol = leer("volumen.txt").and_then(|v| v.trim().parse().ok()).unwrap_or(0.8f32).clamp(0.0, 1.0);
        CS.with(|c| c.borrow_mut().push(Rc::new(RefCell::new(C {
            h, pant, barra, padre, s: escala(), pl: None, cuadro: None, turno: 0, suave: false, retomar: 0.0, ruta: PathBuf::new(), est: Est::Abriendo, video: false, dur: 0.0, pos: 0.0, anda: false, fin: false, vol, mudo: false, vel: 1.0,
            ciclo: false, lista, completa: false, raton: tick(), vista: true, zonas: vec![], sobre: None, arr: None,
        }))));
        SetTimer(Some(h), 1, 66, None);
        Some(h)
    }
}
pub fn cerrar(h: HWND) { unsafe { let _ = DestroyWindow(h); } }
/// Suelta el archivo, para poder borrarlo o renombrarlo.
pub fn soltar(h: HWND) {
    let Some(c) = de(h) else { return };
    let (p, q) = { let mut e = c.borrow_mut(); e.turno = e.turno.wrapping_add(1); e.ruta = PathBuf::new(); (e.pl.take(), e.cuadro.take()) };
    unsafe {
        if let Some(p) = p { let _ = p.Shutdown(); }
        if let Some(q) = q { let _ = DestroyWindow(q); }
    }
}
pub fn abrir(h: HWND, ruta: &Path) { empezar(h, ruta, false, 0.0) }
/// `suave` es sin tarjeta gráfica; `retomar`, el segundo desde donde seguir.
fn empezar(h: HWND, ruta: &Path, suave: bool, retomar: f64) {
    let Some(c) = de(h) else { return };
    soltar(h);
    let (pant, turno) = {
        let mut e = c.borrow_mut();
        (e.ruta, e.est, e.video, e.dur, e.pos, e.anda, e.fin, e.arr) = (ruta.into(), Est::Abriendo, false, 0.0, 0.0, false, false, None);
        (e.raton, e.vista, e.suave, e.retomar) = (tick(), true, suave, retomar);
        (e.pant, e.turno)
    };
    unsafe {
        let _ = ShowWindow(h, SW_SHOWNA);
        let q = if es_video(ruta) {
            let mut a = RECT::default();
            let _ = GetClientRect(pant, &mut a);
            CreateWindowExW(Default::default(), w!("LonghornCuadro"), None, WS_CHILD | WS_CLIPSIBLINGS, 0, 0, a.right.max(1), a.bottom.max(1), Some(pant), None, None, None).ok()
        } else { None };
        c.borrow_mut().cuadro = q;
        let p = motor(h, q, turno, suave);
        let bien = p.as_ref().is_some_and(|p| {
            let (v, m, vel) = { let e = c.borrow(); (e.vol, e.mudo, e.vel) };
            let _ = p.SetVolume(v as f64);
            let _ = p.SetMuted(m);
            let _ = p.SetDefaultPlaybackRate(vel as f64);
            let _ = p.SetAutoPlay(true);
            p.SetSource(&BSTR::from(ruta.as_os_str().to_string_lossy().as_ref())).is_ok()
        });
        let mut e = c.borrow_mut();
        e.pl = p;
        if !bien { e.est = Est::Error; }
        drop(e);
        repintar(&c);
    }
}
/// Mueve el reproductor (en píxeles). En pantalla completa los controles flotan y se esconden solos.
pub fn colocar(h: HWND, x: i32, y: i32, w: i32, a: i32, completa: bool) {
    let Some(c) = de(h) else { return };
    { let mut e = c.borrow_mut(); if e.completa != completa { e.completa = completa; e.raton = tick(); } }
    unsafe { let _ = SetWindowPos(h, Some(HWND_TOP), x, y, w, a, SWP_NOACTIVATE); }
    ordenar(&c);
}
pub fn orden(h: HWND, o: Orden) {
    let Some(c) = de(h) else { return };
    let (p, pos, dur, v, m, anda, fin) = { let mut e = c.borrow_mut(); e.raton = tick(); (e.pl.clone(), e.pos, e.dur, e.vol, e.mudo, e.anda, e.fin) };
    let Some(p) = p else { return };
    unsafe {
        match o {
            Orden::Alternar => { if fin && !anda { ir(&c, 0.0); } let _ = if anda { p.Pause() } else { p.Play() }; let mut e = c.borrow_mut(); if fin { e.pos = 0.0; e.fin = false; } e.anda = !anda; }
            Orden::Pausa => { let _ = p.Pause(); c.borrow_mut().anda = false; }
            Orden::Saltar(d) => ir(&c, (pos + d).clamp(0.0, (dur - 0.2).max(0.0))),
            Orden::Volumen(d) => volumen(&c, v + d),
            Orden::Mudo => { let _ = p.SetMuted(!m); c.borrow_mut().mudo = !m; }
        }
    }
    repintar(&c);
}
fn ir(c: &Rep, t: f64) {
    let p = { let mut e = c.borrow_mut(); e.pos = t; e.fin = false; e.pl.clone() };
    if let Some(p) = p { unsafe { let _ = p.SetCurrentTime(t); } }
}
fn volumen(c: &Rep, v: f32) {
    let v = v.clamp(0.0, 1.0);
    let p = { let mut e = c.borrow_mut(); (e.vol, e.mudo) = (v, false); e.pl.clone() };
    if let Some(p) = p { unsafe { let _ = p.SetMuted(false); let _ = p.SetVolume(v as f64); } }
    guardar("volumen.txt", &format!("{v:.2}"));
}
fn repintar(c: &Rep) {
    let (b, p, v) = { let e = c.borrow(); (e.barra, e.pant, e.video && e.est == Est::Listo) };
    unsafe { let _ = InvalidateRect(Some(b), None, false); if !v { let _ = InvalidateRect(Some(p), None, false); } }
}
fn ordenar(c: &Rep) {
    let (h, p, b, s, com, vista) = { let e = c.borrow(); (e.h, e.pant, e.barra, e.s, e.completa, e.vista) };
    unsafe {
        let mut q = RECT::default();
        let _ = GetClientRect(h, &mut q);
        let a = (BARRA * s) as i32;
        let _ = SetWindowPos(p, None, 0, 0, q.right, (q.bottom - if com { 0 } else { a }).max(1), SWP_NOACTIVATE | SWP_NOZORDER);
        let _ = SetWindowPos(b, Some(HWND_TOP), 0, q.bottom - a, q.right, a, SWP_NOACTIVATE | if com && !vista { SWP_HIDEWINDOW } else { SWP_SHOWWINDOW });
        let _ = InvalidateRect(Some(b), None, false);
        let _ = InvalidateRect(Some(p), None, false);
        let q = c.borrow().cuadro;
        if let Some(q) = q {
            let mut a = RECT::default();
            let _ = GetClientRect(p, &mut a);
            let _ = SetWindowPos(q, None, 0, 0, a.right.max(1), a.bottom.max(1), SWP_NOACTIVATE | SWP_NOZORDER);
        }
    }
    encuadrar(c);
}

unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_ERASEBKGND => return LRESULT(1),
        WM_DESTROY => {
            soltar(h);
            CS.with(|c| c.borrow_mut().retain(|x| x.borrow().h != h));
            return LRESULT(0);
        }
        _ => {}
    }
    let Some(c) = de(h) else { return DefWindowProcW(h, m, w, l) };
    match m {
        WM_EVENTO => {
            let t = MF_MEDIA_ENGINE_EVENT(w.0 as i32);
            let (p, turno) = { let e = c.borrow(); (e.pl.clone(), e.turno) };
            let Some(p) = p else { return LRESULT(0) };
            if l.0 as u32 != turno { return LRESULT(0); }
            match t {
                MF_MEDIA_ENGINE_EVENT_ERROR | MF_MEDIA_ENGINE_EVENT_STREAMRENDERINGERROR | MF_MEDIA_ENGINE_EVENT_RESOURCELOST => {
                    let (video, suave, ruta, pos) = { let e = c.borrow(); (e.cuadro.is_some(), e.suave, e.ruta.clone(), e.pos.max(e.retomar)) };
                    // si falló la tarjeta gráfica (o se desconectó), sigue sin ella
                    if video && !suave { empezar(h, &ruta, true, pos); return LRESULT(0); }
                    if t == MF_MEDIA_ENGINE_EVENT_ERROR || t == MF_MEDIA_ENGINE_EVENT_RESOURCELOST {
                        let q = { let mut e = c.borrow_mut(); (e.est, e.anda) = (Est::Error, false); e.cuadro };
                        if let Some(q) = q { let _ = ShowWindow(q, SW_HIDE); }
                    }
                }
                MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA | MF_MEDIA_ENGINE_EVENT_DURATIONCHANGE | MF_MEDIA_ENGINE_EVENT_FORMATCHANGE | MF_MEDIA_ENGINE_EVENT_PLAYING => {
                    let (d, hay) = (p.GetDuration(), p.HasVideo().as_bool());
                    let (q, seguir) = {
                        let mut e = c.borrow_mut();
                        let hay = hay && e.cuadro.is_some();
                        (e.dur, e.video, e.est) = (if d.is_finite() { d } else { 0.0 }, hay, Est::Listo);
                        if t == MF_MEDIA_ENGINE_EVENT_PLAYING { e.anda = !p.IsPaused().as_bool(); e.fin = false; }
                        (e.cuadro.filter(|_| hay), if t == MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA { std::mem::take(&mut e.retomar) } else { 0.0 })
                    };
                    if let Some(q) = q { let _ = ShowWindow(q, SW_SHOWNA); encuadrar(&c); }
                    if seguir > 0.0 { ir(&c, seguir); }
                }
                MF_MEDIA_ENGINE_EVENT_PAUSE => c.borrow_mut().anda = false,
                MF_MEDIA_ENGINE_EVENT_ENDED => {
                    if c.borrow().fin { return LRESULT(0); }
                    let (ciclo, padre) = { let mut e = c.borrow_mut(); (e.anda, e.fin, e.pos) = (false, true, e.dur); (e.ciclo, e.padre) };
                    if ciclo { ir(&c, 0.0); let _ = p.Play(); } else { let _ = PostMessageW(Some(padre), WM_PIDE, WPARAM(PIDE_FIN), LPARAM(0)); }
                }
                _ => return LRESULT(0),
            }
            repintar(&c);
        }
        WM_TIMER => {
            let (p, anda, arr, video, com, vista, raton, pant) = { let e = c.borrow(); (e.pl.clone(), e.anda, e.arr, e.video, e.completa, e.vista, e.raton, e.pant) };
            if anda && arr != Some(Z::Pista) {
                if let Some(p) = p { if !p.IsSeeking().as_bool() { c.borrow_mut().pos = p.GetCurrentTime(); } }
                // la pantalla no se apaga mientras se mira un video
                SetThreadExecutionState(if video { ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED } else { ES_SYSTEM_REQUIRED });
                repintar(&c);
                if !video { let _ = InvalidateRect(Some(pant), None, false); }
            }
            let ver = !com || !anda || arr.is_some() || tick() - raton < 2200;
            if ver != vista { c.borrow_mut().vista = ver; ordenar(&c); }
        }
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}

/// Solo recibe la imagen; el mouse pasa de largo a la ventana de abajo.
unsafe extern "system" fn wp_cuadro(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_ERASEBKGND => LRESULT(1),
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_PAINT => { let _ = ValidateRect(Some(h), None); LRESULT(0) }
        _ => DefWindowProcW(h, m, w, l),
    }
}
unsafe extern "system" fn wp_pantalla(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_ERASEBKGND { return LRESULT(1); }
    let Some(c) = de(h) else { return DefWindowProcW(h, m, w, l) };
    match m {
        WM_PAINT => {
            let v = { let e = c.borrow(); e.video && e.est == Est::Listo };
            if v { let _ = ValidateRect(Some(h), None); }
            else { let e = c.borrow(); pintar(h, e.s, |g, w, a| e.sin_video(g, w, a)); }
        }
        WM_SIZE => { let _ = InvalidateRect(Some(h), None, false); }
        WM_MOUSEMOVE => c.borrow_mut().raton = tick(),
        WM_LBUTTONUP => { let (k, est) = { let e = c.borrow(); (e.h, e.est) }; if est == Est::Error { let p = c.borrow().padre; let _ = PostMessageW(Some(p), WM_PIDE, WPARAM(PIDE_OTRO), LPARAM(0)); } else { orden(k, Orden::Alternar) } }
        WM_LBUTTONDBLCLK => { let p = c.borrow().padre; let _ = PostMessageW(Some(p), WM_PIDE, WPARAM(PIDE_COMPLETA), LPARAM(0)); }
        WM_SETCURSOR if { let e = c.borrow(); e.completa && !e.vista } => { SetCursor(None); return LRESULT(1); }
        imagenes::WM_IMAGEN => { let _ = InvalidateRect(Some(h), None, false); }
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}

unsafe extern "system" fn wp_barra(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_ERASEBKGND { return LRESULT(1); }
    let Some(c) = de(h) else { return DefWindowProcW(h, m, w, l) };
    let s = c.borrow().s;
    let zona = |x: f32, y: f32| c.borrow().zonas.iter().rev().find(|z| z.0.contiene(x, y)).map(|z| z.1);
    let mover = |z: Z, x: f32| {
        let a = c.borrow().zonas.iter().find(|q| q.1 == z).map(|q| q.0);
        let Some(a) = a else { return };
        let t = ((x - a.x - 6.0) / (a.w - 12.0)).clamp(0.0, 1.0);
        if z == Z::Pista { let d = c.borrow().dur; c.borrow_mut().pos = d * t as f64; } else { volumen(&c, t); }
        repintar(&c);
    };
    match m {
        WM_PAINT => { let r = c.try_borrow_mut(); match r { Ok(mut e) => pintar(h, s, |g, w, a| e.controles(g, w, a)), Err(_) => { let _ = ValidateRect(Some(h), None); } } }
        WM_MOUSEMOVE => {
            let (x, y) = raton(l, s);
            c.borrow_mut().raton = tick();
            let arr = c.borrow().arr;
            if let Some(z) = arr { mover(z, x); return LRESULT(0); }
            let z = zona(x, y);
            if c.borrow().sobre != z { c.borrow_mut().sobre = z; seguir_raton(h); repintar(&c); }
        }
        WM_MOUSELEAVE => { c.borrow_mut().sobre = None; repintar(&c); }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let (x, y) = raton(l, s);
            if let Some(z @ (Z::Pista | Z::Vol)) = zona(x, y) { c.borrow_mut().arr = Some(z); SetCapture(h); mover(z, x); }
        }
        WM_LBUTTONUP => {
            let (x, y) = raton(l, s);
            let a = c.borrow_mut().arr.take();
            if let Some(z) = a { let _ = ReleaseCapture(); if z == Z::Pista { let t = c.borrow().pos; ir(&c, t); } return LRESULT(0); }
            let (k, padre) = { let e = c.borrow(); (e.h, e.padre) };
            let pide = |n: usize| { let _ = PostMessageW(Some(padre), WM_PIDE, WPARAM(n), LPARAM(0)); };
            match zona(x, y) {
                Some(Z::Play) => orden(k, Orden::Alternar),
                Some(Z::Mudo) => orden(k, Orden::Mudo),
                Some(Z::Ant) => pide(PIDE_ANTERIOR),
                Some(Z::Sig) => pide(PIDE_SIGUIENTE),
                Some(Z::Completa) => pide(PIDE_COMPLETA),
                Some(Z::Ciclo) => { let mut e = c.borrow_mut(); e.ciclo ^= true; }
                Some(Z::Vel) => {
                    let (v, p) = { let mut e = c.borrow_mut(); const V: [f32; 5] = [1.0, 1.25, 1.5, 2.0, 0.5]; let i = V.iter().position(|v| *v == e.vel).unwrap_or(0); e.vel = V[(i + 1) % 5]; (e.vel, e.pl.clone()) };
                    // si el formato no admite esa velocidad, vuelve a la normal
                    if let Some(p) = p { let sirve = p.cast::<IMFMediaEngineEx>().is_ok_and(|p| p.IsPlaybackRateSupported(v as f64).as_bool()) && p.SetPlaybackRate(v as f64).is_ok();
                        if !sirve { let _ = p.SetPlaybackRate(1.0); c.borrow_mut().vel = 1.0; } }
                }
                _ => {}
            }
            repintar(&c);
        }
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}

fn reloj(t: f64) -> String { let t = t.max(0.0) as u64; if t >= 3600 { format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60) } else { format!("{}:{:02}", t / 60, t % 60) } }

impl C {
    /// Música, apertura y errores: lo que se ve cuando no hay imagen de video.
    fn sin_video(&self, g: &G, w: f32, h: f32) {
        g.grad(r(0.0, 0.0, w, h), 0xFF0B2440, 0xFF030A14);
        // la aurora solo se mueve mientras suena
        let t = if self.pl.is_some() { self.pos as f32 } else { 0.0 };
        for i in 0..14 {
            let k = i as f32;
            let y = h * (0.62 + 0.10 * (t * 0.35 + k * 0.42).sin());
            let c = if i % 3 == 0 { 0x1830D8C0 } else { 0x189FE4FF };
            g.curva([-20.0, y + k * 7.0 - 40.0, w * 0.3, y - h * 0.22 * (t * 0.5 + k * 0.3).cos(), w * 0.65, y + h * 0.24 * (t * 0.4 + k * 0.25).sin(), w + 20.0, y - k * 8.0 + 20.0], c, 22.0 - k);
        }
        let n = self.ruta.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        match self.est {
            Est::Error => {
                g.texto_v("Windows no pudo reproducir este archivo", r(20.0, h / 2.0 - 34.0, w - 40.0, 26.0), 16.0, 0xFFFFFFFF, true, Al::Cen);
                g.texto_v("Puede faltar el códec. Haz clic para abrirlo con otro programa.", r(20.0, h / 2.0 - 4.0, w - 40.0, 22.0), 13.0, 0xFFC9E6F8, false, Al::Cen);
            }
            Est::Abriendo => g.texto_v("Abriendo…", r(0.0, 0.0, w, h), 14.0, 0xFFC9E6F8, false, Al::Cen),
            Est::Listo => {
                let d = (h * 0.52).min(w * 0.5).clamp(60.0, 300.0);
                let q = r((w - d) / 2.0, (h - d) / 2.0 - 26.0, d, d);
                g.halo(r(q.x - d * 0.3, q.y - d * 0.3, d * 1.6, d * 1.6), 0x804FC3FF);
                let px = (d * self.s) as i32;
                match imagenes::pedir(self.pant, format!("m:c{px}:{}", self.ruta.display()), self.ruta.clone(), px, Tipo::Miniatura).filter(|i| i.w > 90) {
                    Some(i) => { let q = g.encajar(&i, q); g.borde(q, 2.0, 0x90CBEBFF); }
                    None => {
                        g.elipse(q, 0xFF7FC4EE, 0xFF0E3F68);
                        g.elipse(r(q.x + d * 0.14, q.y + d * 0.04, d * 0.72, d * 0.42), 0x90FFFFFF, 0x08FFFFFF);
                        let k = d / 100.0;
                        let p = |x: f32, y: f32| (q.x + x * k, q.y + y * k);
                        for (a, b) in [((42.0, 68.0), (42.0, 30.0)), ((42.0, 30.0), (68.0, 24.0)), ((68.0, 24.0), (68.0, 62.0))] { let (a, b) = (p(a.0, a.1), p(b.0, b.1)); g.linea(a.0, a.1, b.0, b.1, 0xFFFFFFFF, 5.0 * k); }
                        for c in [(34.0, 68.0), (60.0, 62.0)] { let c = p(c.0 - 8.0, c.1 - 6.0); g.elipse(r(c.0, c.1, 17.0 * k, 13.0 * k), 0xFFFFFFFF, 0xFFFFFFFF); }
                    }
                }
                g.texto_v(&n, r(20.0, q.y + d + 22.0, w - 40.0, 26.0), 16.0, 0xFFFFFFFF, true, Al::Cen);
            }
        }
    }
    fn controles(&mut self, g: &G, w: f32, h: f32) {
        let mut z = vec![];
        g.grad(r(0.0, 0.0, w, h), 0xFF17385A, 0xFF06111F);
        g.grad(r(0.0, 0.0, w, h * 0.45), 0x38FFFFFF, 0x08FFFFFF);
        g.rect(r(0.0, 0.0, w, 1.0), 0x80BFE4FF);
        let cy = h / 2.0;
        let mut x = 30.0;
        // botón principal
        let a = r(x - 18.0, cy - 18.0, 36.0, 36.0);
        let s = self.sobre == Some(Z::Play);
        if s { g.halo(r(a.x - 12.0, a.y - 12.0, 60.0, 60.0), 0xC04FC3FF); }
        g.elipse(a, if s { 0xFFB9ECFF } else { 0xFF7FC4EE }, 0xFF145A92);
        g.elipse(r(a.x + 5.0, a.y + 1.5, 26.0, 15.0), 0xB8FFFFFF, 0x08FFFFFF);
        g.aro(a, 0xB0D6F3FF, 1.0);
        if self.anda { g.rect(r(x - 5.5, cy - 7.0, 4.0, 14.0), 0xFFFFFFFF); g.rect(r(x + 1.5, cy - 7.0, 4.0, 14.0), 0xFFFFFFFF); }
        else { g.poligono(&[(x - 4.5, cy - 8.0), (x - 4.5, cy + 8.0), (x + 8.5, cy)], 0xFFFFFFFF); }
        z.push((a, Z::Play));
        x += 26.0;
        if self.lista {
            for (q, der) in [(Z::Ant, false), (Z::Sig, true)] { boton_nav(g, x + 13.0, cy, 24.0, der, self.sobre == Some(q), true); z.push((r(x, cy - 14.0, 27.0, 28.0), q)); x += 29.0; }
        }
        // de derecha a izquierda; lo prescindible se oculta si no cabe
        let mut d = w - 12.0;
        let mut boton = |q: Z, an: f32, z: &mut Vec<(R, Z)>| { d -= an; let b = r(d, cy - 14.0, an - 3.0, 28.0); if self.sobre == Some(q) { pildora(g, b, 8.0, true); } z.push((b, q)); b };
        let b = boton(Z::Completa, 34.0, &mut z);
        let (bx, by) = (b.x + b.w / 2.0, cy);
        for (i, j) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let (px, py) = (bx + 7.0 * i, by + 6.0 * j);
            g.linea(px, py, px - 4.5 * i, py, 0xFFFFFFFF, 1.6); g.linea(px, py, px, py - 4.0 * j, 0xFFFFFFFF, 1.6);
        }
        if w > 430.0 {
            let v = boton(Z::Vol, 84.0, &mut z);
            let t = r(v.x + 6.0, cy - 2.0, v.w - 12.0, 4.0);
            let k = if self.mudo { 0.0 } else { self.vol };
            g.redondo(t, 2.0, 0xFF020812, 0xFF305878);
            if k > 0.0 { g.redondo(r(t.x, t.y, (t.w * k).max(4.0), 4.0), 2.0, 0xFFB5F0FF, 0xFF2C9AE0); }
            g.elipse(r(t.x + t.w * k - 5.5, cy - 5.5, 11.0, 11.0), 0xFFFFFFFF, 0xFF9CCDEB);
        }
        let b = boton(Z::Mudo, 32.0, &mut z);
        let (bx, by) = (b.x + 6.0, cy);
        g.poligono(&[(bx, by - 3.0), (bx + 4.0, by - 3.0), (bx + 9.0, by - 7.0), (bx + 9.0, by + 7.0), (bx + 4.0, by + 3.0), (bx, by + 3.0)], 0xFFFFFFFF);
        if self.mudo || self.vol == 0.0 { g.linea(bx + 12.0, by - 3.5, bx + 18.0, by + 3.5, 0xFFFFB59A, 1.6); g.linea(bx + 18.0, by - 3.5, bx + 12.0, by + 3.5, 0xFFFFB59A, 1.6); }
        else { g.curva([bx + 12.0, by - 4.0, bx + 15.0, by - 2.0, bx + 15.0, by + 2.0, bx + 12.0, by + 4.0], 0xFFFFFFFF, 1.5); if self.vol > 0.5 { g.curva([bx + 15.0, by - 7.0, bx + 20.0, by - 3.0, bx + 20.0, by + 3.0, bx + 15.0, by + 7.0], 0xFFFFFFFF, 1.5); } }
        if w > 520.0 {
            let b = boton(Z::Ciclo, 34.0, &mut z);
            let c = if self.ciclo { CIAN } else { 0xB0FFFFFF };
            let (cx, k) = (b.x + b.w / 2.0, 5.5);
            g.linea(cx - 7.0, cy - k + 4.0, cx - 7.0, cy - k, c, 1.6); g.linea(cx - 7.0, cy - k, cx + 6.0, cy - k, c, 1.6); g.linea(cx + 3.0, cy - k - 3.0, cx + 6.5, cy - k, c, 1.6); g.linea(cx + 3.0, cy - k + 3.0, cx + 6.5, cy - k, c, 1.6);
            g.linea(cx + 7.0, cy + k - 4.0, cx + 7.0, cy + k, c, 1.6); g.linea(cx + 7.0, cy + k, cx - 6.0, cy + k, c, 1.6); g.linea(cx - 3.0, cy + k - 3.0, cx - 6.5, cy + k, c, 1.6); g.linea(cx - 3.0, cy + k + 3.0, cx - 6.5, cy + k, c, 1.6);
            let b = boton(Z::Vel, 48.0, &mut z);
            g.texto_v(&format!("{}×", self.vel).replace('.', ","), b, 12.5, if self.vel == 1.0 { 0xFFE4F2FC } else { CIAN }, self.vel != 1.0, Al::Cen);
        }
        // tiempo y línea de avance
        let largo = if self.dur >= 3600.0 { 60.0 } else { 46.0 };
        g.texto_v(&reloj(self.pos), r(x + 2.0, cy - 12.0, largo, 24.0), 12.5, 0xFFFFFFFF, false, Al::Cen);
        d -= largo + 4.0;
        g.texto_v(&reloj(self.dur), r(d, cy - 12.0, largo, 24.0), 12.5, 0xFFC9E6F8, false, Al::Cen);
        let p = r(x + largo + 2.0, cy - 13.0, (d - x - largo - 6.0).max(20.0), 26.0);
        let t = r(p.x + 6.0, cy - 3.0, p.w - 12.0, 6.0);
        g.redondo(t, 3.0, 0xFF020812, 0xFF305878);
        let k = if self.dur > 0.0 { (self.pos / self.dur).clamp(0.0, 1.0) as f32 } else { 0.0 };
        if k > 0.0 { g.redondo(r(t.x, t.y, (t.w * k).max(6.0), 6.0), 3.0, 0xFFB5F0FF, 0xFF2C9AE0); }
        let act = self.sobre == Some(Z::Pista) || self.arr == Some(Z::Pista);
        let u = if act { 8.0 } else { 6.5 };
        if act { g.halo(r(t.x + t.w * k - 16.0, cy - 16.0, 32.0, 32.0), 0xA04FC3FF); }
        g.elipse(r(t.x + t.w * k - u, cy - u, u * 2.0, u * 2.0), 0xFFFFFFFF, 0xFF9CCDEB);
        z.push((p, Z::Pista));
        self.zonas = z;
    }
}
