//! Miniatura en vivo de una ventana al pasar el mouse por su botón de la barra. La imagen la pone
//! Windows (DWM), así que se mueve de verdad y casi no gasta.
use crate::{barra, efectos, gfx::*, sistema::*};
use std::cell::{Cell, RefCell};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Default)]
struct M { h: Cell<HWND>, de: Cell<HWND>, mini: Cell<isize>, t: RefCell<String>, ic: RefCell<Option<std::rc::Rc<Pix>>>, sobre: Cell<u8>, espera: Cell<Option<(HWND, f32)>>, area: Cell<R>, tam: Cell<(i32, i32)>, paso: Cell<f32>, foto: RefCell<Option<Pix>> }
thread_local! { static ES: M = M::default(); }
const CAB: f32 = 28.0;
const M_: f32 = 8.0;

/// La barra avisa sobre qué ventana está el mouse (y el centro de su botón), o None.
pub fn sobre(v: Option<(HWND, f32, String, Option<std::rc::Rc<Pix>>)>) {
    if !efectos::on(efectos::K::Vistas) { return; }
    ES.with(|e| unsafe {
        let b = barra::hwnd();
        match v {
            Some((v, x, t, ic)) => {
                let _ = KillTimer(Some(b), 21);
                e.espera.set(Some((v, x)));
                *e.t.borrow_mut() = t;
                *e.ic.borrow_mut() = ic;
                // con una ya abierta, la siguiente aparece al tiro
                if visible() { mostrar(); } else { SetTimer(Some(b), 20, 380, None); }
            }
            None => { let _ = KillTimer(Some(b), 20); e.espera.set(None); if visible() { SetTimer(Some(b), 21, 260, None); } }
        }
    });
}
pub fn visible() -> bool { ES.with(|e| !e.h.get().is_invalid() && unsafe { IsWindowVisible(e.h.get()).as_bool() }) }
/// Relojes de la barra: 20 abre, 21 cierra.
pub fn reloj(n: usize) { unsafe { let _ = KillTimer(Some(barra::hwnd()), n); } if n == 20 { mostrar(); } else { cerrar(); } }
pub fn cerrar() {
    ES.with(|e| unsafe {
        let _ = KillTimer(Some(barra::hwnd()), 20);
        soltar(e);
        e.de.set(HWND::default());
        if !e.h.get().is_invalid() { let _ = ShowWindow(e.h.get(), SW_HIDE); }
    });
}
unsafe fn soltar(e: &M) { let m = e.mini.replace(0); if m != 0 { let _ = DwmUnregisterThumbnail(m); } }
fn mostrar() {
    ES.with(|e| unsafe {
        let Some((v, x)) = e.espera.get() else { return };
        if !IsWindow(Some(v)).as_bool() { return cerrar(); }
        let mut h = e.h.get();
        if h.is_invalid() {
            clase(w!("LonghornMiniatura"), Some(wp));
            let Ok(n) = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, w!("LonghornMiniatura"), None, WS_POPUP, 0, 0, 10, 10, None, None, None, None) else { return };
            acrilico(n);
            redondear(n);
            e.h.set(n);
            h = n;
        }
        let ya = visible();
        soltar(e);
        e.de.set(v);
        e.foto.take();
        let s = escala();
        let mut q = RECT::default();
        let _ = GetWindowRect(v, &mut q);
        let mut prop = (q.right - q.left).max(1) as f32 / (q.bottom - q.top).max(1) as f32;
        let mini = IsIconic(v).as_bool();
        if !mini {
            if let Ok(m) = DwmRegisterThumbnail(h, v) {
                e.mini.set(m);
                if let Ok(t) = DwmQueryThumbnailSourceSize(m) { if t.cx > 0 && t.cy > 0 { prop = t.cx as f32 / t.cy as f32; } }
            }
            // el simulador no tiene miniaturas de DWM
            #[cfg(feature = "volcar")]
            { *e.foto.borrow_mut() = crate::cascada::retratar(v, 260); }
        }
        let (mw, ma) = if mini { (200.0, 70.0) } else { let k = (236.0f32).min(150.0 * prop); (k.max(150.0), (k / prop).clamp(40.0, 150.0)) };
        let (w, a) = (mw + M_ * 2.0, ma + CAB + M_);
        e.area.set(r(M_, CAB, mw, ma));
        let mut b = RECT::default();
        let _ = GetWindowRect(barra::hwnd(), &mut b);
        let (pw, pa) = ((w * s) as i32, (a * s) as i32);
        let px = (b.left + (x * s) as i32 - pw / 2).clamp(b.left + 6, (b.right - pw - 6).max(b.left + 6));
        let y = b.top - pa - (8.0 * s) as i32;
        e.tam.set((px, y));
        let anima = !ya && efectos::mueve();
        e.paso.set(if anima { 0.0 } else { 1.0 });
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), px, y + if anima { (14.0 * s) as i32 } else { 0 }, pw, pa, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        poner(e, if anima { 0 } else { 255 });
        if anima { SetTimer(Some(h), 1, 15, None); }
        let _ = InvalidateRect(Some(h), None, false);
    });
}
unsafe fn poner(e: &M, op: u8) {
    if e.mini.get() == 0 { return; }
    let (s, a) = (escala(), e.area.get());
    let p = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY, rcDestination: RECT { left: (a.x * s) as i32, top: (a.y * s) as i32, right: ((a.x + a.w) * s) as i32, bottom: ((a.y + a.h) * s) as i32 }, opacity: op, fVisible: true.into(), ..Default::default() };
    let _ = DwmUpdateThumbnailProperties(e.mini.get(), &p);
}
fn equis(w: f32) -> R { r(w - 28.0, 4.0, 22.0, 20.0) }
unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let ancho = || ES.with(|e| e.area.get().w + M_ * 2.0);
    match m {
        WM_PAINT => pintar(h, escala(), |g, w, a| ES.with(|e| {
            g.grad(r(0.0, 0.0, w, a), vid(0xB0245080), vid(0xD0071628));
            g.halo(r(-50.0, -70.0, w, 150.0), 0x702FA6F0);
            g.redondo(r(3.0, 2.0, w - 6.0, 16.0), 7.0, 0x48FFFFFF, 0x04FFFFFF);
            if let Some(i) = &*e.ic.borrow() { g.imagen(i, r(9.0, 6.0, 16.0, 16.0)); }
            g.texto_v(&e.t.borrow(), r(30.0, 0.0, w - 62.0, CAB), 12.5, 0xFFFFFFFF, true, Al::Izq);
            let q = equis(w);
            if e.sobre.get() == 2 { g.redondo(q, 6.0, 0xF0F08A70, 0xF0A8351A); }
            crate::explorador::vista::equis(g, q.x + 11.0, q.y + 10.0, 3.6, 0xFFFFFFFF, 1.6);
            let v = e.area.get();
            g.redondo(v, 3.0, 0x60040E1C, 0x60040E1C);
            if let Some(f) = &*e.foto.borrow() { g.imagen(f, v); }
            else if e.mini.get() == 0 { g.texto_v(if IsIconic(e.de.get()).as_bool() { "Minimizada: clic para abrir" } else { "Sin vista previa" }, v, 12.0, 0xFFC9E6F8, false, Al::Cen); }
            g.borde(v.meter(-1.0), 3.0, if e.sobre.get() == 1 { 0xF0D5F0FF } else { 0x70CBEBFF });
            g.borde(r(0.0, 0.0, w, a), 8.0, 0x90CBEBFF);
        })),
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_TIMER => ES.with(|e| {
            let p = (e.paso.get() + 0.13).min(1.0);
            e.paso.set(p);
            let k = 1.0 - (1.0 - p).powi(3);
            let (x, y) = e.tam.get();
            let _ = SetWindowPos(h, None, x, y + ((1.0 - k) * 14.0 * escala()) as i32, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            poner(e, (k * 255.0) as u8);
            if p >= 1.0 { let _ = KillTimer(Some(h), 1); }
        }),
        WM_MOUSEMOVE => {
            let _ = KillTimer(Some(barra::hwnd()), 21);
            seguir_raton(h);
            let (x, y) = raton(l, escala());
            let z = if equis(ancho()).contiene(x, y) { 2 } else { 1 };
            if ES.with(|e| e.sobre.replace(z)) != z { let _ = InvalidateRect(Some(h), None, false); }
        }
        WM_MOUSELEAVE => { ES.with(|e| e.sobre.set(0)); SetTimer(Some(barra::hwnd()), 21, 220, None); let _ = InvalidateRect(Some(h), None, false); }
        WM_LBUTTONUP | WM_MBUTTONUP => {
            let v = ES.with(|e| e.de.get());
            let (x, y) = raton(l, escala());
            cerrar();
            if m == WM_MBUTTONUP || equis(ancho()).contiene(x, y) { barra::cerrar_ventana(v); } else { barra::activar(v, false); }
        }
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
