//! Cartelito de Tsuno en la esquina, para cuando ella no está a la vista: recordatorios y versiones nuevas.
use crate::{alma::{self, Hacer}, anime, barra, explorador::vista::equis, gfx::*, lateral, sistema::*};
use std::cell::{Cell, RefCell};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const W: f32 = 330.0;
const H: f32 = 92.0;
thread_local! { static V: Cell<HWND> = Cell::default(); static QUE: RefCell<(String, Hacer)> = const { RefCell::new((String::new(), Hacer::Nada)) }; }
pub fn mostrar(t: &str, h: Hacer) {
    unsafe {
        if IsWindow(Some(V.get())).as_bool() { let _ = DestroyWindow(V.get()); }
        QUE.set((t.into(), h));
        clase(w!("LonghornAviso"), Some(wp));
        let s = escala();
        let (w, a) = ((W * s) as i32, (H * s) as i32);
        let x = GetSystemMetrics(SM_CXSCREEN) - if lateral::modo() == lateral::Modo::Fija { lateral::ocupa() } else { 0 } - w - (12.0 * s) as i32;
        let y = GetSystemMetrics(SM_CYSCREEN) - ((barra::ALTO + 12.0) * s) as i32 - a;
        let Ok(h) = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, w!("LonghornAviso"), w!("Tsuno"), WS_POPUP, x, y, w, a, None, None, None, None) else { return };
        acrilico(h);
        redondear(h);
        V.set(h);
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        // el recordatorio espera más: puede que no estés mirando
        SetTimer(Some(h), 1, 25_000, None);
    }
}
/// Cada segundo, mientras Tsuno no se ve.
pub fn pulso() { if unsafe { IsWindow(Some(V.get())).as_bool() } { return; } if let Some(n) = alma::sin_mostrar() { crate::sonidos::voz(&n.texto); mostrar(&n.texto, n.hacer); } }
unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let cruz = r(W - 30.0, 8.0, 22.0, 22.0);
    match m {
        WM_PAINT => pintar(h, escala(), |g, w, a| {
            g.grad(r(0.0, 0.0, w, a), vid(0xD0245080), vid(0xE8071628));
            g.halo(r(-60.0, -70.0, 260.0, 180.0), 0x702FA6F0);
            g.borde(r(0.0, 0.0, w, a), 8.0, 0x90CBEBFF);
            if let Some(i) = anime::imagen(anime::Pose::Feliz, (72.0 * g.s) as i32) { g.encajar(&i, r(8.0, 6.0, 72.0, 80.0)); }
            let v = QUE.with_borrow(|q| g.lineas(&q.0, w - 124.0, 13.0, 4));
            let y = (a - v.len() as f32 * 18.0) / 2.0;
            for (i, t) in v.iter().enumerate() { g.texto_v(t, r(88.0, y + i as f32 * 18.0, w - 118.0, 18.0), 13.0, 0xFFFFFFFF, true, Al::Izq); }
            equis(g, cruz.x + 11.0, cruz.y + 11.0, 3.6, 0xFFFFFFFF, 1.5);
        }),
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_TIMER => { let _ = DestroyWindow(h); }
        WM_LBUTTONUP => {
            let (x, y) = raton(l, escala());
            let que = QUE.with_borrow(|q| q.1.clone());
            let _ = DestroyWindow(h);
            if !cruz.contiene(x, y) { match que { Hacer::Actualizar => crate::renueva::actualizar(), Hacer::Carpeta(d) => crate::explorador::abrir_ventana(d.to_str()), _ => {} } }
        }
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
