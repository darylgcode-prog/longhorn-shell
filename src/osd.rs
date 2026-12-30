//! Indicador de volumen propio: sale al usar las teclas de volumen, en vez del de Windows 11.
use crate::{barra, gfx::*, medios, panel, sistema::*};
use std::cell::Cell;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::UI::WindowsAndMessaging::*;

const W: f32 = 300.0;
const H: f32 = 52.0;
static ACTIVO: AtomicU8 = AtomicU8::new(9);
thread_local! { static V: Cell<HWND> = Cell::default(); static NIVEL: Cell<Option<(f32, bool)>> = Cell::default(); }

/// Lo consulta el gancho del teclado en cada tecla: por eso se recuerda en memoria.
pub fn activo() -> bool {
    let mut n = ACTIVO.load(Relaxed);
    if n == 9 { n = (leer("osd.txt").as_deref() != Some("0")) as u8; ACTIVO.store(n, Relaxed); }
    n == 1
}
pub fn poner(si: bool) { ACTIVO.store(si as u8, Relaxed); guardar("osd.txt", if si { "1" } else { "0" }); }

/// 0 sube, 1 baja, 2 silencia. La tecla no llegó a Windows, así que el cambio lo hacemos aquí.
pub fn tecla(q: usize) {
    let Some((v, mudo)) = medios::volumen() else { return };
    match q {
        2 => medios::silenciar(!mudo),
        // de a dos puntos, como Windows; al subir, además vuelve el sonido
        _ => { let n = ((v * 50.0).round() + if q == 0 { 1.0 } else { -1.0 }).clamp(0.0, 50.0) / 50.0; medios::poner_volumen(n); if q == 1 && mudo { medios::silenciar(true); } }
    }
    mostrar();
}
pub fn mostrar() {
    unsafe {
        NIVEL.set(medios::volumen());
        let mut h = V.get();
        if !IsWindow(Some(h)).as_bool() {
            clase(w!("LonghornOsd"), Some(wp));
            let Ok(n) = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, w!("LonghornOsd"), w!("Volumen"), WS_POPUP, 0, 0, 10, 10, None, None, None, None) else { return };
            acrilico(n);
            redondear(n);
            V.set(n);
            h = n;
        }
        let s = escala();
        let (w, a) = ((W * s) as i32, (H * s) as i32);
        let mut b = RECT::default();
        // sin barra a la vista, se pone donde ella estaría
        if GetWindowRect(barra::hwnd(), &mut b).is_err() || b.right <= b.left { let (cx, cy) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)); b = RECT { left: 0, top: cy - (barra::ALTO * s) as i32, right: cx, bottom: cy }; }
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), b.left + (b.right - b.left - w) / 2, b.top - a - (16.0 * s) as i32, w, a, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        let _ = InvalidateRect(Some(h), None, false);
        SetTimer(Some(h), 1, 1700, None);
    }
}
unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_PAINT => pintar(h, escala(), |g, w, a| {
            g.grad(r(0.0, 0.0, w, a), vid(0xD0245080), vid(0xE8071628));
            g.halo(r(-60.0, -70.0, 240.0, 170.0), 0x702FA6F0);
            g.grad(r(0.0, 0.0, w, 20.0), 0x30FFFFFF, 0x04FFFFFF);
            g.borde(r(0.0, 0.0, w, a), 8.0, 0x90CBEBFF);
            let v = NIVEL.get();
            let mudo = v.is_none_or(|v| v.1 || v.0 <= 0.0);
            panel::parlante(g, 20.0, a / 2.0, mudo);
            panel::deslizador(g, r(52.0, 0.0, w - 52.0 - 62.0, a), v.map_or(0.0, |v| if v.1 { 0.0 } else { v.0 }), v.is_some());
            let t = match v { None => "Sin sonido".to_string(), Some(v) if v.1 => "Silencio".to_string(), Some(v) => format!("{:.0}%", v.0 * 100.0) };
            g.texto_v(&t, r(w - 62.0, 0.0, 50.0, a), 13.0, 0xFFFFFFFF, true, Al::Der);
        }),
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        // estorba un clic: se quita y deja pasar el siguiente
        WM_TIMER | WM_LBUTTONDOWN | WM_RBUTTONDOWN => { let _ = KillTimer(Some(h), 1); let _ = ShowWindow(h, SW_HIDE); }
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
