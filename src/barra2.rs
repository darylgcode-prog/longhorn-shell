//! La barra en las demás pantallas: Inicio, las ventanas que están en esa pantalla y la hora.
//! Reemplaza a la de Windows 11, que de otro modo sigue apareciendo ahí al tocar el borde de abajo.
//! Cada una se crea con las medidas reales de su pantalla, para verse nítida aunque use otra escala que la principal.
use crate::{barra, diseno, gfx::*, inicio, sistema::*};
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq)]
enum Z { Inicio, Ventana(isize), Reloj }
#[derive(Clone)]
struct Una { h: HWND, mon: isize, rc: [i32; 4], s: f32, zonas: Vec<(R, Z)>, encima: Option<Z>, tapada: bool }
thread_local! { static TODAS: RefCell<Vec<Una>> = const { RefCell::new(vec![]) }; static MOVIDA: Cell<bool> = const { Cell::new(false) }; }
static ACTIVO: AtomicU8 = AtomicU8::new(9);

pub fn activo() -> bool {
    let mut n = ACTIVO.load(Relaxed);
    if n == 9 { n = (leer("barra2.txt").as_deref() != Some("0")) as u8; ACTIVO.store(n, Relaxed); }
    n == 1
}
pub fn poner(si: bool) { ACTIVO.store(si as u8, Relaxed); guardar("barra2.txt", if si { "1" } else { "0" }); pulso(true); }

/// Las barras que Windows pone en las otras pantallas.
fn de_windows() -> Vec<HWND> {
    let mut v = vec![];
    unsafe { let mut antes = None; while let Ok(h) = FindWindowExW(None, antes, w!("Shell_SecondaryTrayWnd"), None) { v.push(h); antes = Some(h); } }
    v
}
/// Deja a la vista las barras de Windows de las otras pantallas. También lo usa el guardián.
pub fn devolver_windows() { for h in de_windows() { unsafe { if !IsWindowVisible(h).as_bool() { let _ = ShowWindow(h, SW_SHOWNOACTIVATE); } } } }

unsafe fn acoplar(h: HWND, q: [i32; 4], alto: i32, registrar: bool) {
    let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: h, uCallbackMessage: WM_USER + 1, uEdge: ABE_BOTTOM, ..Default::default() };
    if registrar { SHAppBarMessage(ABM_NEW, &mut d); }
    d.rc = RECT { left: q[0], top: q[3] - alto, right: q[2], bottom: q[3] };
    SHAppBarMessage(ABM_QUERYPOS, &mut d);
    d.rc.top = d.rc.bottom - alto;
    // si ya está donde debe, no se toca: cada cambio avisa a las demás barras, y se contestarían sin fin
    let mut hoy = RECT::default();
    let _ = GetWindowRect(h, &mut hoy);
    if !registrar && hoy == d.rc { return; }
    SHAppBarMessage(ABM_SETPOS, &mut d);
    let c = d.rc;
    let _ = SetWindowPos(h, Some(HWND_TOPMOST), c.left, c.top, c.right - c.left, c.bottom - c.top, SWP_NOACTIVATE);
}
/// La barra principal avisa en cada vuelta. Aquí se crean, mueven o quitan las de las otras pantallas.
pub fn pulso(cambio: bool) {
    let si = activo();
    if !si && TODAS.with_borrow(|t| t.is_empty()) { return; }
    let _real = Real::new();
    let ps: Vec<Pantalla> = if si { pantallas().into_iter().filter(|p| !p.3).collect() } else { vec![] };
    let ahora: Vec<Una> = TODAS.with_borrow(|t| t.clone());
    let movida = MOVIDA.replace(false);
    unsafe {
        // ninguna llamada a Windows va con la lista tomada: algunas vuelven a entrar a `wp`
        for u in ahora.iter().filter(|u| !ps.iter().any(|p| p.0 == u.mon)) {
            TODAS.with_borrow_mut(|t| t.retain(|x| x.h != u.h));
            desacoplar(u.h);
            let _ = DestroyWindow(u.h);
        }
        if !si { devolver_windows(); return; }
        for p in &ps {
            let alto = (barra::ALTO * p.2).round() as i32;
            match ahora.iter().find(|u| u.mon == p.0) {
                Some(u) => if u.rc != p.1 || u.s != p.2 || movida {
                    TODAS.with_borrow_mut(|t| if let Some(x) = t.iter_mut().find(|x| x.h == u.h) { x.rc = p.1; x.s = p.2; });
                    if !u.tapada { acoplar(u.h, p.1, alto, false); }
                }
                None => {
                    clase(w!("LonghornBarraDos"), Some(wp));
                    let Ok(h) = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, w!("LonghornBarraDos"), w!("Barra Longhorn"), WS_POPUP, p.1[0], p.1[3] - alto, p.1[2] - p.1[0], alto, None, None, None, None) else { continue };
                    acrilico(h);
                    TODAS.with_borrow_mut(|t| t.push(Una { h, mon: p.0, rc: p.1, s: p.2, zonas: vec![], encima: None, tapada: false }));
                    acoplar(h, p.1, alto, true);
                    let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
                }
            }
        }
        // la de Windows no debe asomarse donde ya está la nuestra
        for h in de_windows() { if IsWindowVisible(h).as_bool() { let _ = ShowWindow(h, SW_HIDE); } }
        // algo a pantalla completa en esa pantalla (un video, un juego): la barra se va detrás
        let f = GetForegroundWindow();
        let mut q = RECT::default();
        let _ = GetWindowRect(f, &mut q);
        let mut c = [0u16; 48];
        let n = GetClassNameW(f, &mut c) as usize;
        let c = String::from_utf16_lossy(&c[..n]);
        let comun = f.is_invalid() || matches!(c.as_str(), "Progman" | "WorkerW" | "XamlExplorerHostIslandWindow" | "MultitaskingViewFrame" | "ForegroundStaging" | "TaskSwitcherWnd") || c.starts_with("Longhorn");
        for u in TODAS.with_borrow(|t| t.clone()) {
            let llena = !comun && q.left <= u.rc[0] && q.top <= u.rc[1] && q.right >= u.rc[2] && q.bottom >= u.rc[3] && q.right - q.left <= (u.rc[2] - u.rc[0]) * 2;
            if llena != u.tapada {
                TODAS.with_borrow_mut(|t| if let Some(x) = t.iter_mut().find(|x| x.h == u.h) { x.tapada = llena; });
                let _ = SetWindowPos(u.h, Some(if llena { HWND_BOTTOM } else { HWND_TOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | if llena { SWP_HIDEWINDOW } else { SWP_SHOWWINDOW });
            }
            if cambio { let _ = InvalidateRect(Some(u.h), None, false); }
        }
    }
}
pub fn repintar() { for u in TODAS.with_borrow(|t| t.clone()) { unsafe { let _ = InvalidateRect(Some(u.h), None, false); } } }
/// Al salir: se quitan las nuestras y vuelven las de Windows.
pub fn quitar() {
    for u in TODAS.take() { unsafe { desacoplar(u.h); let _ = DestroyWindow(u.h); } }
    devolver_windows();
}

/// La pantalla donde está una ventana; si está minimizada, donde volvería a aparecer.
unsafe fn pantalla_de(v: HWND) -> isize {
    if IsIconic(v).as_bool() {
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        if GetWindowPlacement(v, &mut p).is_ok() { return MonitorFromRect(&p.rcNormalPosition, MONITOR_DEFAULTTONEAREST).0 as isize; }
    }
    MonitorFromWindow(v, MONITOR_DEFAULTTONEAREST).0 as isize
}
fn dibujar(u: &Una, g: &G, w: f32, h: f32) -> Vec<(R, Z)> {
    let mut z = vec![];
    barra::fondo(g, w, h);
    let ini = barra::boton_inicio(g, h, (inicio::abierto() && inicio::desde() == u.h) || u.encima == Some(Z::Inicio));
    z.push((ini, Z::Inicio));
    g.rect(r(102.0, 7.0, 1.0, h - 14.0), 0x60000000);
    g.rect(r(103.0, 7.0, 1.0, h - 14.0), 0x40FFFFFF);
    if diseno::colina() { diseno::bandeja(g, r(w - 80.0, 0.0, 80.0, h)); }
    let t = unsafe { GetLocalTime() };
    let rel = r(w - 72.0, 2.0, 64.0, h - 2.0);
    if u.encima == Some(Z::Reloj) { g.redondo(rel.meter(3.0), 4.0, 0x60FFFFFF, 0x20FFFFFF); }
    g.texto_v(&format!("{:02}:{:02}", t.wHour, t.wMinute), rel, 14.0, 0xFFFFFFFF, true, Al::Cen);
    z.push((rel, Z::Reloj));
    let l: Vec<_> = barra::abiertas().into_iter().filter(|v| unsafe { pantalla_de(v.0) } == u.mon).collect();
    let libre = w - 84.0 - 110.0;
    let ancho = (libre / l.len().max(1) as f32).min(172.0);
    for (i, v) in l.iter().enumerate() {
        let a = r(110.0 + i as f32 * ancho, 4.0, ancho - 3.0, h - 7.0);
        let id = Z::Ventana(v.0.0 as isize);
        barra::boton_ventana(g, a, v.3, u.encima == Some(id), v.2.as_deref(), &v.1);
        z.push((a, id));
    }
    z
}
fn zona(h: HWND, l: LPARAM) -> Option<Z> {
    TODAS.with_borrow(|t| { let u = t.iter().find(|u| u.h == h)?; let (x, y) = raton(l, u.s); u.zonas.iter().find(|z| z.0.contiene(x, y)).map(|z| z.1) })
}
fn sobre(h: HWND, z: Option<Z>) { let cambio = TODAS.with_borrow_mut(|t| t.iter_mut().find(|u| u.h == h).is_some_and(|u| std::mem::replace(&mut u.encima, z) != z)); if cambio { unsafe { let _ = InvalidateRect(Some(h), None, false); } } }
unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_PAINT => {
            let u = TODAS.with_borrow(|t| t.iter().find(|u| u.h == h).cloned());
            let mut z = None;
            pintar(h, u.as_ref().map_or(1.0, |u| u.s), |g, w, a| if let Some(u) = &u { z = Some(dibujar(u, g, w, a)); });
            if let Some(z) = z { TODAS.with_borrow_mut(|t| if let Some(u) = t.iter_mut().find(|u| u.h == h) { u.zonas = z; }); }
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => { seguir_raton(h); sobre(h, zona(h, l)); }
        WM_MOUSELEAVE => sobre(h, None),
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => match zona(h, l) {
            // lo abre la barra principal, que es la que maneja el menú
            Some(Z::Inicio) => { let _ = PostMessageW(Some(barra::hwnd()), barra::WM_INICIO, WPARAM(h.0 as usize), LPARAM(0)); }
            Some(Z::Reloj) => teclas(&[windows::Win32::UI::Input::KeyboardAndMouse::VK_LWIN, windows::Win32::UI::Input::KeyboardAndMouse::VK_N]),
            _ => {}
        },
        WM_LBUTTONUP => if let Some(Z::Ventana(v)) = zona(h, l) { barra::activar(HWND(v as *mut _), true); },
        WM_MBUTTONUP => if let Some(Z::Ventana(v)) = zona(h, l) { barra::cerrar_ventana(HWND(v as *mut _)); },
        WM_RBUTTONUP => if let Some(Z::Ventana(v)) = zona(h, l) { barra::menu_ventana(HWND(v as *mut _)); },
        // Windows avisa que algo cambió en esa pantalla: se acomoda en la próxima vuelta
        x if x == WM_USER + 1 => MOVIDA.set(true),
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
