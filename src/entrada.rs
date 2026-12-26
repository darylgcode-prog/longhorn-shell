//! Cuadrito para escribir una línea: tareas, notas o la ciudad del clima.
use crate::{campo::Campo, explorador::vista::pildora, gfx::*, sistema::*};
use std::cell::RefCell;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

struct D { titulo: String, pista: String, c: Campo, fin: Option<Box<dyn FnOnce(String)>>, /** a quién devolverle el teclado */ antes: isize, secreta: bool }
thread_local! { static ACT: RefCell<Option<(isize, D)>> = const { RefCell::new(None) }; }

pub fn pedir(titulo: &str, pista: &str, valor: &str, fin: impl FnOnce(String) + 'static) { abrir(titulo, pista, valor, false, fin) }
/// Lo escrito se ve como puntitos.
pub fn pedir_secreto(titulo: &str, pista: &str, fin: impl FnOnce(String) + 'static) { abrir(titulo, pista, "", true, fin) }
fn abrir(titulo: &str, pista: &str, valor: &str, secreta: bool, fin: impl FnOnce(String) + 'static) {
    unsafe {
        clase(w!("LonghornEntrada"), Some(wp));
        let antes = GetForegroundWindow().0 as isize;
        let s = escala();
        let (w, a) = ((360.0 * s) as i32, (112.0 * s) as i32);
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let (mw, ma) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let x = (p.x - w - (30.0 * s) as i32).clamp(8, (mw - w - 8).max(8));
        let y = (p.y - a / 2).clamp(8, (ma - a - (60.0 * s) as i32).max(8));
        let Ok(h) = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST, w!("LonghornEntrada"), w!("Longhorn"), WS_POPUP, x, y, w, a, None, None, None, None) else { return };
        acrilico(h);
        redondear(h);
        let mut c = Campo::default();
        c.poner(valor);
        c.todo();
        ACT.set(Some((h.0 as isize, D { titulo: titulo.into(), pista: pista.into(), c, fin: Some(Box::new(fin)), antes, secreta })));
        let _ = ShowWindow(h, SW_SHOW);
        let _ = SetForegroundWindow(h);
        let _ = SetFocus(Some(h));
    }
}
unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let rep = || { let _ = InvalidateRect(Some(h), None, false); };
    let volver = || { let a = ACT.with_borrow(|a| a.as_ref().map_or(0, |a| a.1.antes)); if a != 0 { let _ = SetForegroundWindow(HWND(a as *mut _)); } };
    let mio = |f: &mut dyn FnMut(&mut D)| ACT.with_borrow_mut(|a| if let Some((x, d)) = a { if *x == h.0 as isize { f(d) } });
    match m {
        WM_PAINT => mio(&mut |d| pintar(h, escala(), |g, w, a| {
            g.grad(r(0.0, 0.0, w, a), vid(0xB0245080), vid(0xC4071628));
            g.halo(r(-60.0, -90.0, 300.0, 200.0), 0x702FA6F0);
            g.borde(r(0.0, 0.0, w, a), 8.0, 0x90CBEBFF);
            g.texto_v(&d.titulo, r(16.0, 10.0, w - 32.0, 24.0), 15.0, 0xFFFFFFFF, true, Al::Izq);
            let c = r(16.0, 42.0, w - 32.0, 32.0);
            g.redondo(c, 8.0, 0xB0020812, 0x900A2038);
            g.borde(c, 8.0, 0xE08FD8FF);
            let mut v = d.c.clone();
            if d.secreta { v.poner(&"•".repeat(d.c.texto().chars().count())); }
            v.dibujar(g, r(c.x + 8.0, c.y + 2.0, c.w - 16.0, c.h - 4.0), 14.0, true, &d.pista);
            g.texto_v("Enter para aceptar   ·   Esc para cancelar", r(16.0, 82.0, w - 32.0, 18.0), 11.5, 0xFF9CCDEB, false, Al::Izq);
            let _ = pildora;
        })),
        WM_ERASEBKGND => return LRESULT(1),
        WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) {
            VK_ESCAPE => { volver(); let _ = DestroyWindow(h); }
            VK_RETURN => {
                let mut o = None;
                mio(&mut |d| o = d.fin.take().map(|f| (f, d.c.texto())));
                volver();
                let _ = DestroyWindow(h);
                if let Some((f, t)) = o { f(t); }
            }
            k => { let (c, s) = (GetKeyState(VK_CONTROL.0 as i32) < 0, GetKeyState(VK_SHIFT.0 as i32) < 0); if GetKeyState(VK_MENU.0 as i32) >= 0 { mio(&mut |d| { d.c.tecla(k, c, s); }); } rep(); }
        },
        WM_CHAR => { if let Some(c) = char::from_u32(w.0 as u32) { mio(&mut |d| { d.c.caracter(c); }); rep(); } }
        WM_ACTIVATE => if w.0 & 0xFFFF == 0 { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); },
        WM_DESTROY => ACT.with_borrow_mut(|a| if a.as_ref().is_some_and(|x| x.0 == h.0 as isize) { *a = None }),
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
