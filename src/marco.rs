//! Marco común de los accesorios: fondo del diseño en uso, título con icono y botones, y bordes para cambiar el tamaño.
//! Cada accesorio corre en su propio proceso («longhorn.exe --calculadora»): al cerrar su ventana, termina.
use crate::{diseno, explorador::vista::{borde_max, equis, punto}, gfx::*, sistema::*, tema};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const TIT: f32 = 34.0;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Boton { Cerrar, Maximizar, Minimizar }

fn fija(h: HWND) -> bool { unsafe { GetWindowLongW(h, GWL_STYLE) as u32 & WS_MAXIMIZEBOX.0 == 0 } }
/// En las pruebas se puede pedir que las ventanas no le quiten el teclado a nadie.
pub fn quieta() -> bool { cfg!(feature = "volcar") && std::env::var_os("LH_QUIETA").is_some() }
/// Crea la ventana centrada en la pantalla donde está el mouse. `fija`: de un solo tamaño y sin maximizar.
pub unsafe fn crear(nombre: PCWSTR, wp: WNDPROC, titulo: &str, w: f32, a: f32, fija: bool) -> Option<HWND> {
    clase(nombre, wp);
    let s = escala();
    let mut p = POINT::default();
    let _ = GetCursorPos(&mut p);
    let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY), &mut m);
    let t = m.rcWork;
    let (pw, pa) = (((w * s) as i32).min(t.right - t.left - 16), ((a * s) as i32).min(t.bottom - t.top - 16));
    let tw = ws(titulo);
    let estilo = WS_POPUP | WS_THICKFRAME | WS_CAPTION | WS_MINIMIZEBOX | if fija { WINDOW_STYLE(0) } else { WS_MAXIMIZEBOX };
    let h = CreateWindowExW(WS_EX_APPWINDOW, nombre, PCWSTR(tw.as_ptr()), estilo, t.left + (t.right - t.left - pw) / 2, t.top + (t.bottom - t.top - pa) / 2, pw, pa, None, None, None, None).ok()?;
    vidrio_ventana(h);
    let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
    Some(h)
}
pub unsafe fn mostrar(h: HWND) {
    // (la primera llamada a ShowWindow de un programa no respeta «sin activar»; esta sí, y la deja al fondo)
    if quieta() { let _ = SetWindowPos(h, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE); return; }
    let _ = ShowWindow(h, if IsIconic(h).as_bool() { SW_RESTORE } else { SW_SHOW });
    if !SetForegroundWindow(h).as_bool() || GetForegroundWindow() != h { teclas(&[windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY(0xE8)]); let _ = SetForegroundWindow(h); }
}
/// El icono de la ventana (el que muestra la barra), dibujado en una caja de 22 x 22.
pub unsafe fn poner_icono(h: HWND, d: impl Fn(&G)) {
    for (cual, n) in [(1usize, 32i32), (0, 16)] {
        let Some((dc, bmp, bits)) = dib(n, n) else { continue };
        { let g = G::en_memoria(bits, n, n, n as f32 / 22.0); tema::crudo(|| tema::con_piel(tema::Piel::Vidrio, || d(&g))); let _ = g.lienzo(); }
        let ceros = vec![0u8; ((n + 15) / 16 * 2 * n) as usize];
        let mascara = CreateBitmap(n, n, 1, 1, Some(ceros.as_ptr() as *const _));
        if let Ok(i) = CreateIconIndirect(&ICONINFO { fIcon: TRUE, xHotspot: 0, yHotspot: 0, hbmMask: mascara, hbmColor: bmp }) { SendMessageW(h, WM_SETICON, Some(WPARAM(cual)), Some(LPARAM(i.0 as isize))); }
        let _ = DeleteObject(mascara.into());
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(dc);
    }
}
/// Fondo y título. Deja anotados los botones en `z`.
pub fn dibujar(g: &G, h: HWND, w: f32, a: f32, titulo: &str, icono: impl Fn(&G, f32, f32), sobre: Option<Boton>, z: &mut Vec<(R, Boton)>) {
    let colina = diseno::colina();
    let zoom = unsafe { IsZoomed(h).as_bool() };
    if colina {
        tema::con_piel(tema::Piel::Vidrio, || { g.grad(r(0.0, 0.0, w, a), cuerpo(0xFFEAF2FD), cuerpo(0xFFD6E4F9)); diseno::titulo(g, r(0.0, 0.0, w, TIT)); });
    } else {
        g.grad(r(0.0, 0.0, w, a), vid(0xB0245080), vid(0xD0071628));
        g.halo(r(-140.0, -180.0, 520.0, 420.0), 0x702FA6F0);
        g.grad(r(0.0, 0.0, w, TIT), 0x40FFFFFF, 0x06FFFFFF);
    }
    tema::con_piel(tema::Piel::Vidrio, || {
        icono(g, 9.0, 6.0);
        g.texto_v(titulo, r(38.0, 0.0, w - 150.0, TIT), 13.5, 0xFFFFFFFF, true, Al::Izq);
        let bs: &[Boton] = if fija(h) { &[Boton::Cerrar, Boton::Minimizar] } else { &[Boton::Cerrar, Boton::Maximizar, Boton::Minimizar] };
        for (i, q) in bs.iter().enumerate() {
            let b = r(w - 42.0 - i as f32 * 34.0, 0.0, 34.0, TIT);
            let s = sobre == Some(*q);
            if colina { diseno::boton_ventana(g, b, i == 0, s); } else if s { g.redondo(r(b.x + 2.0, 5.0, 30.0, 24.0), 6.0, if i == 0 { 0xF0F08A70 } else { 0x70FFFFFF }, if i == 0 { 0xF0A8351A } else { 0x30FFFFFF }); }
            let (cx, cy) = (b.x + 17.0, 18.0);
            match q {
                Boton::Cerrar => equis(g, cx, cy, 4.3, 0xFFFFFFFF, 1.8),
                Boton::Maximizar if zoom => { g.borde(r(cx - 5.0, cy - 2.5, 8.0, 8.0), 1.5, 0xFFFFFFFF); g.linea(cx - 2.0, cy - 5.0, cx + 5.0, cy - 5.0, 0xFFFFFFFF, 1.2); g.linea(cx + 5.0, cy - 5.0, cx + 5.0, cy + 2.0, 0xFFFFFFFF, 1.2); }
                Boton::Maximizar => { g.borde(r(cx - 5.0, cy - 5.0, 10.0, 10.0), 1.5, 0xFFFFFFFF); g.linea(cx - 4.0, cy - 4.0, cx + 4.0, cy - 4.0, 0xFFFFFFFF, 1.6); }
                Boton::Minimizar => g.linea(cx - 4.5, 22.0, cx + 4.5, 22.0, 0xFFFFFFFF, 1.8),
            }
            z.push((b, *q));
        }
    });
}
pub unsafe fn pulsar(h: HWND, b: Boton) {
    match b {
        Boton::Cerrar => { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); }
        Boton::Maximizar => { let _ = ShowWindow(h, if IsZoomed(h).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }); }
        Boton::Minimizar => { let _ = ShowWindow(h, SW_MINIMIZE); }
    }
}
/// Lo que todas las ventanas contestan igual. `None`: el mensaje no era del marco. `min`: tamaño mínimo.
pub unsafe fn atender(h: HWND, m: u32, w: WPARAM, l: LPARAM, min: (f32, f32)) -> Option<LRESULT> {
    match m {
        // sin marco de Windows, pero con sus bordes para cambiar el tamaño y acoplarla
        WM_NCCALCSIZE if w.0 != 0 => { let (x, y) = borde_max(h); let q = &mut (*(l.0 as *mut NCCALCSIZE_PARAMS)).rgrc[0]; q.left += x; q.right -= x; q.bottom -= y; if IsZoomed(h).as_bool() { q.top += y; } Some(LRESULT(0)) }
        WM_NCACTIVATE => Some(DefWindowProcW(h, m, WPARAM(1), LPARAM(-1))),
        WM_GETMINMAXINFO => {
            let (s, i) = (escala(), &mut *(l.0 as *mut MINMAXINFO));
            let (bx, by) = borde_max(h);
            i.ptMinTrackSize = POINT { x: (min.0 * s) as i32 + bx * 2, y: (min.1 * s) as i32 + by };
            if fija(h) { i.ptMaxTrackSize = i.ptMinTrackSize; }
            Some(LRESULT(0))
        }
        WM_ERASEBKGND => Some(LRESULT(1)),
        WM_NCHITTEST => {
            let d = DefWindowProcW(h, m, w, l);
            if d.0 as u32 != HTCLIENT { return Some(if fija(h) { LRESULT(HTBORDER as isize) } else { d }); }
            let (x, y) = punto(h, l);
            let s = escala();
            let (x, y) = (x as f32 / s, y as f32 / s);
            let mut c = RECT::default();
            let _ = GetClientRect(h, &mut c);
            let botones = if fija(h) { 2.0 } else { 3.0 } * 34.0 + 8.0;
            Some(LRESULT(if y < TIT && x < c.right as f32 / s - botones { if y < 5.0 && !fija(h) && !IsZoomed(h).as_bool() { HTTOP } else { HTCAPTION } } else { HTCLIENT } as isize))
        }
        _ => None,
    }
}
/// Botón con texto, al estilo del diseño en uso. `fuerte`: el que se elige con Enter.
pub fn boton(g: &G, a: R, t: &str, sobre: bool, fuerte: bool) {
    if diseno::colina() {
        tema::con_piel(tema::Piel::Vidrio, || {
            if fuerte { g.redondo(a, 5.0, if sobre { 0xFF6AB0FF } else { 0xFF4C9BFA }, 0xFF1B59D2); g.borde(a, 5.0, 0xFF12409C); g.texto(t, a, 12.5, 0xFFFFFFFF, true, Al::Cen); }
            else { g.redondo(a, 5.0, 0xFFFFFFFF, if sobre { 0xFFD4E6FF } else { 0xFFE9F0FA }); g.borde(a, 5.0, if sobre { 0xFF5C9CF4 } else { 0xFFB4C8E6 }); g.texto(t, a, 12.5, 0xFF0F2A55, false, Al::Cen); }
        });
    } else {
        g.redondo(a, 7.0, if fuerte { 0x906CC6FF } else if sobre { 0x706CC6FF } else { 0x34FFFFFF }, if fuerte { 0x70237CB8 } else if sobre { 0x48237CB8 } else { 0x14FFFFFF });
        g.borde(a, 7.0, if sobre || fuerte { 0x90A6E0FF } else { 0x38DDF2FF });
        g.texto(t, a, 12.5, 0xFFFFFFFF, fuerte, Al::Cen);
    }
}
/// Caja donde se escribe o se muestra algo: blanca en Colina, oscura en Longhorn.
pub fn caja(g: &G, a: R, viva: bool) {
    if diseno::colina() { tema::con_piel(tema::Piel::Vidrio, || { g.redondo(a, 5.0, 0xFFFFFFFF, 0xFFFFFFFF); g.borde(a, 5.0, if viva { 0xFF2C7CE8 } else { 0xFF9DBDEA }); }); }
    else { g.redondo(a, 8.0, 0xA0020812, 0x800A2038); g.borde(a, 8.0, if viva { 0xF08FD8FF } else { 0x70CBEBFF }); }
}
/// Abre otro accesorio: este mismo programa con una orden.
pub fn lanzar(orden: &str) { abrir(&yo(), orden); }
