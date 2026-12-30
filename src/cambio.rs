//! Cambio de ventanas con Alt+Tab: un cuadro con los iconos y el nombre de la elegida, como el de XP.
//! El gancho del teclado retiene Alt+Tab, así que el de Windows 11 no llega a salir.
use crate::{gfx::*, sistema::*};
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Lo enciende el gancho con el primer Alt+Tab y lo apaga cuando se suelta Alt.
pub static EN_CURSO: AtomicBool = AtomicBool::new(false);
static ACTIVO: AtomicU8 = AtomicU8::new(9);
struct Una { h: HWND, t: String, i: Option<Pix> }
thread_local! { static V: Cell<HWND> = Cell::default(); static LISTA: RefCell<Vec<Una>> = const { RefCell::new(vec![]) }; static SEL: Cell<usize> = const { Cell::new(0) }; }
const CELDA: f32 = 62.0;
const POR_FILA: usize = 8;
const MAX: usize = 24;

pub fn activo() -> bool {
    let mut n = ACTIVO.load(Relaxed);
    if n == 9 { n = (leer("alttab.txt").as_deref() != Some("0")) as u8; ACTIVO.store(n, Relaxed); }
    n == 1
}
pub fn poner(si: bool) { ACTIVO.store(si as u8, Relaxed); guardar("alttab.txt", if si { "1" } else { "0" }); }
pub fn abierto() -> bool { unsafe { IsWindowVisible(V.get()).as_bool() } }

/// El icono grande de la ventana; si no lo entrega, el chico.
fn icono(h: HWND, px: i32) -> Option<Pix> {
    unsafe {
        let mut x = 0usize;
        SendMessageTimeoutW(h, WM_GETICON, WPARAM(1), LPARAM(0), SMTO_ABORTIFHUNG, 40, Some(&mut x));
        if x == 0 { x = GetClassLongPtrW(h, GCLP_HICON); }
        let i = if x != 0 { Some(HICON(x as *mut _)) } else { icono_ventana(h) };
        i.and_then(|i| Pix::de_hicon(i, px))
    }
}
fn medidas(n: usize) -> (f32, f32, f32) {
    let (cols, filas) = (n.clamp(1, POR_FILA), n.div_ceil(POR_FILA).max(1));
    let w = (cols as f32 * CELDA + 28.0).max(340.0);
    (w, 12.0 + filas as f32 * CELDA + 40.0, (w - cols as f32 * CELDA) / 2.0)
}
/// Avanza `n` ventanas (negativo: hacia atrás). La primera vez abre el cuadro.
pub fn paso(n: isize) {
    unsafe {
        if abierto() {
            let c = LISTA.with_borrow(|l| l.len()) as isize;
            if c > 0 { SEL.set((SEL.get() as isize + n).rem_euclid(c) as usize); let _ = InvalidateRect(Some(V.get()), None, false); }
            return;
        }
        // vienen de la más reciente a la más antigua
        let px = (32.0 * escala()).round() as i32;
        let l: Vec<Una> = ventanas().into_iter().take(MAX).map(|h| Una { h, t: titulo(h), i: icono(h, px) }).collect();
        if l.is_empty() { return; }
        // con el escritorio delante, la primera ya es «la otra»
        let delante = l[0].h == GetForegroundWindow();
        SEL.set(if delante { n.rem_euclid(l.len() as isize) as usize } else if n > 0 { 0 } else { l.len() - 1 });
        let (w, a, _) = medidas(l.len());
        LISTA.set(l);
        let mut h = V.get();
        if !IsWindow(Some(h)).as_bool() {
            clase(w!("LonghornCambio"), Some(wp));
            let Ok(nueva) = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, w!("LonghornCambio"), w!("Cambiar de ventana"), WS_POPUP, 0, 0, 10, 10, None, None, None, None) else { return };
            acrilico(nueva);
            redondear(nueva);
            V.set(nueva);
            h = nueva;
        }
        let s = escala();
        let (pw, pa) = ((w * s) as i32, (a * s) as i32);
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), (GetSystemMetrics(SM_CXSCREEN) - pw) / 2, (GetSystemMetrics(SM_CYSCREEN) - pa) / 2, pw, pa, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        let _ = InvalidateRect(Some(h), None, false);
        // por si se pierde el aviso de que Alt se soltó (pasa con las ventanas de administrador)
        if EN_CURSO.load(Relaxed) { SetTimer(Some(h), 1, 120, None); }
    }
}
fn cerrar() -> Option<HWND> {
    EN_CURSO.store(false, Relaxed);
    unsafe { let _ = KillTimer(Some(V.get()), 1); let _ = ShowWindow(V.get(), SW_HIDE); }
    let l = LISTA.take();
    l.get(SEL.get()).map(|u| u.h)
}
/// Se soltó Alt: la elegida pasa al frente.
pub fn elegir() {
    if !abierto() { return; }
    let Some(h) = cerrar() else { return };
    unsafe {
        if IsIconic(h).as_bool() { let _ = ShowWindowAsync(h, SW_RESTORE); }
        // Windows solo cede el primer plano a quien generó la última tecla
        if !SetForegroundWindow(h).as_bool() || GetForegroundWindow() != h { teclas(&[VIRTUAL_KEY(0xE8)]); let _ = SetForegroundWindow(h); }
    }
}
pub fn cancelar() { if abierto() { cerrar(); } }

unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_PAINT => pintar(h, escala(), |g, w, a| LISTA.with_borrow(|l| {
            g.grad(r(0.0, 0.0, w, a), vid(0xD0245080), vid(0xE8071628));
            g.halo(r(-80.0, -90.0, 320.0, 220.0), 0x702FA6F0);
            g.grad(r(0.0, 0.0, w, 26.0), 0x30FFFFFF, 0x04FFFFFF);
            g.borde(r(0.0, 0.0, w, a), 8.0, 0x90CBEBFF);
            let x0 = medidas(l.len()).2;
            let sel = SEL.get();
            for (i, u) in l.iter().enumerate() {
                let c = r(x0 + (i % POR_FILA) as f32 * CELDA, 10.0 + (i / POR_FILA) as f32 * CELDA, CELDA, CELDA);
                if i == sel { g.redondo(c.meter(4.0), 8.0, 0x905CC2FF, 0x601B6FAE); g.borde(c.meter(4.0), 8.0, 0xD0B5E6FF); }
                let q = r(c.x + (CELDA - 32.0) / 2.0, c.y + (CELDA - 32.0) / 2.0, 32.0, 32.0);
                match &u.i {
                    Some(p) => g.imagen(p, q),
                    // sin icono: una ventanita
                    None => { g.redondo(q.meter(2.0), 3.0, 0xFFE8F3FF, 0xFFB9D4F0); g.rect(r(q.x + 2.0, q.y + 2.0, q.w - 4.0, 7.0), 0xFF2C7BD8); g.borde(q.meter(2.0), 3.0, 0xFF1B4E94); }
                }
            }
            g.rect(r(14.0, a - 40.0, w - 28.0, 1.0), 0x40CBEBFF);
            if let Some(u) = l.get(sel) { g.texto_v(&u.t, r(16.0, a - 36.0, w - 32.0, 28.0), 13.5, 0xFFFFFFFF, true, Al::Cen); }
        })),
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_TIMER => if GetAsyncKeyState(VK_MENU.0 as i32) >= 0 { elegir(); },
        WM_LBUTTONUP => {
            let (x, y) = raton(l, escala());
            let n = LISTA.with_borrow(|l| l.len());
            let x0 = medidas(n).2;
            if x >= x0 && y >= 10.0 {
                let i = ((y - 10.0) / CELDA) as usize * POR_FILA + ((x - x0) / CELDA) as usize;
                if i < n && (x - x0) / CELDA < POR_FILA as f32 { SEL.set(i); elegir(); }
            }
        }
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
