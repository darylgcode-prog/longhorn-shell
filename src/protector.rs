//! Protector de pantalla: la aurora de Longhorn en movimiento, con la hora. Windows lo arranca llamando a este
//! mismo programa con «/s»; no hay un archivo .scr aparte.
use crate::{cielo::Cielo, gfx::*, sistema::*, tema};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering::Relaxed};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::WindowsAndMessaging::*;

const ESC: &str = "Control Panel\\Desktop";
const ANTES: &str = "protector_antes.json";
const ESPERAS: [u32; 4] = [300, 600, 1200, 1800];
const DIAS: [&str; 7] = ["domingo", "lunes", "martes", "miércoles", "jueves", "viernes", "sábado"];
const MESES: [&str; 12] = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];
static FIN: AtomicBool = AtomicBool::new(false);
/// En la muestra chica y en las pruebas, tocar el mouse no lo cierra.
static QUIETO: AtomicBool = AtomicBool::new(false);
static X0: AtomicI32 = AtomicI32::new(i32::MIN);
static Y0: AtomicI32 = AtomicI32::new(0);

/// ¿Era una orden de protector? Windows manda «/s» para mostrarlo, «/p» para la muestra chica y «/c» para sus opciones.
pub fn atender(a: &[String]) -> bool {
    let Some(p) = a.first().map(|p| p.to_ascii_lowercase()) else { return false };
    let b = p.as_bytes();
    if b.len() < 2 || b[0] != b'/' || !(b.len() == 2 || b[2] == b':') { return false; }
    unsafe {
        match b[1] {
            b's' => correr(None, None),
            b'c' => { MessageBoxW(None, w!("La aurora no tiene opciones propias: sigue la hora del día y los colores de Longhorn."), w!("Protector de pantalla de Longhorn"), MB_ICONINFORMATION); }
            b'p' => if let Some(h) = p.get(3..).filter(|t| !t.is_empty()).map(str::to_string).or_else(|| a.get(1).cloned()).and_then(|t| t.parse::<isize>().ok()) { muestra(HWND(h as *mut _)); },
            _ => return false,
        }
    }
    true
}
/// Cubre todas las pantallas hasta que se toque el teclado o el mouse.
/// `prueba`: milisegundos que dura, sin quitar el teclado a nadie. `volcado`: en vez de mostrarse, dibuja un cuadro a ese archivo.
pub fn correr(prueba: Option<u64>, volcado: Option<&str>) {
    unsafe {
        let _real = Real::new();
        QUIETO.store(prueba.is_some(), Relaxed);
        clase(w!("LonghornProtector"), Some(wp));
        let ps = pantallas();
        let mut vs: Vec<(Option<HWND>, i32, i32, f32)> = vec![];
        if volcado.is_some() {
            let p = ps.iter().find(|p| p.3).or(ps.first()).map_or(([0, 0, 1920, 1080], 1.0), |p| (p.1, p.2));
            vs.push((None, p.0[2] - p.0[0], p.0[3] - p.0[1], p.1));
        } else {
            for p in &ps {
                let q = p.1;
                let ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | if prueba.is_some() { WS_EX_NOACTIVATE } else { WINDOW_EX_STYLE(0) };
                if let Ok(h) = CreateWindowExW(ex, w!("LonghornProtector"), w!("Protector de pantalla"), WS_POPUP, q[0], q[1], q[2] - q[0], q[3] - q[1], None, None, None, None) { vs.push((Some(h), q[2] - q[0], q[3] - q[1], p.2)); }
            }
            for v in &vs { let _ = ShowWindow(v.0.unwrap_or_default(), if prueba.is_some() { SW_SHOWNOACTIVATE } else { SW_SHOW }); }
            if prueba.is_none() { if let Some(h) = vs.first().and_then(|v| v.0) { let _ = SetForegroundWindow(h); } ShowCursor(false); }
        }
        let fin = prueba.map(|ms| Instant::now() + Duration::from_millis(ms));
        animar(&vs, &|| !FIN.load(Relaxed) && fin.is_none_or(|f| Instant::now() < f), volcado);
        for v in vs { if let Some(h) = v.0 { let _ = DestroyWindow(h); } }
    }
}
/// La muestra chica que el panel de Windows pone dentro de su monitor dibujado.
unsafe fn muestra(padre: HWND) {
    let mut c = RECT::default();
    if GetClientRect(padre, &mut c).is_err() || c.right <= 0 || c.bottom <= 0 { return; }
    QUIETO.store(true, Relaxed);
    clase(w!("LonghornProtector"), Some(wp));
    let Ok(h) = CreateWindowExW(WINDOW_EX_STYLE(0), w!("LonghornProtector"), None, WS_CHILD | WS_VISIBLE, 0, 0, c.right, c.bottom, Some(padre), None, None, None) else { return };
    animar(&[(Some(h), c.right, c.bottom, 0.0)], &|| IsWindow(Some(padre)).as_bool() && IsWindow(Some(h)).as_bool(), None);
}
/// El cielo se calcula una vez, más chico, y se estira en cada pantalla; la hora se dibuja encima, nítida.
unsafe fn animar(vs: &[(Option<HWND>, i32, i32, f32)], sigue: &dyn Fn() -> bool, volcado: Option<&str>) {
    let Some(&(_, w0, a0, _)) = vs.first() else { return };
    let (cw, ca) = if w0 > 700 { (w0 / 2, a0 / 2) } else { (w0, a0) };
    let Some((cdc, cbmp, cbits)) = dib(cw, ca) else { return };
    let cv = SelectObject(cdc, cbmp.into());
    let cpx = std::slice::from_raw_parts_mut(cbits, (cw * ca) as usize);
    let mut cielo = Cielo::nuevo(cw as usize, ca as usize);
    // un lienzo por pantalla, a su tamaño real
    let ls: Vec<_> = vs.iter().filter_map(|v| dib(v.1, v.2).map(|(dc, bmp, bits)| { let viejo = SelectObject(dc, bmp.into()); (dc, bmp, bits, viejo) })).collect();
    if ls.len() != vs.len() { return; }
    let rosa = leer("anime.txt").as_deref() == Some("1");
    let mut t = GetLocalTime().wMilliseconds as f32 * 0.7;
    let (mut antes, mut cuadros) = (Instant::now(), 0u32);
    while sigue() {
        let mut m = MSG::default();
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); }
        let ya = Instant::now();
        t += (ya - antes).as_secs_f32().min(0.2);
        antes = ya;
        let h = GetLocalTime();
        cielo.pintar(cpx, t, h.wHour as f32 + h.wMinute as f32 / 60.0, rosa, 2);
        for (v, l) in vs.iter().zip(&ls) {
            if (v.1, v.2) == (cw, ca) { let _ = BitBlt(l.0, 0, 0, cw, ca, Some(cdc), 0, 0, SRCCOPY); }
            else { SetStretchBltMode(l.0, HALFTONE); let _ = SetBrushOrgEx(l.0, 0, 0, None); let _ = StretchBlt(l.0, 0, 0, v.1, v.2, Some(cdc), 0, 0, cw, ca, SRCCOPY); }
            if v.3 > 0.0 { let g = G::en_memoria(l.2, v.1, v.2, v.3); hora(&g, v.1 as f32 / v.3, v.2 as f32 / v.3); }
            if let Some(h) = v.0 { let d = GetDC(Some(h)); let _ = BitBlt(d, 0, 0, v.1, v.2, Some(l.0), 0, 0, SRCCOPY); ReleaseDC(Some(h), d); }
        }
        cuadros += 1;
        if let Some(r) = volcado { if cuadros == 3 { let l = &ls[0]; let _ = std::fs::write(r, std::slice::from_raw_parts(l.2 as *const u8, (vs[0].1 * vs[0].2 * 4) as usize)); eprintln!("{}x{} cuadro en {} ms", vs[0].1, vs[0].2, ya.elapsed().as_millis()); break; } }
        std::thread::sleep(Duration::from_millis(50).saturating_sub(ya.elapsed()).max(Duration::from_millis(5)));
    }
    for l in ls { SelectObject(l.0, l.3); let _ = DeleteObject(l.1.into()); let _ = DeleteDC(l.0); }
    SelectObject(cdc, cv);
    let _ = DeleteObject(cbmp.into());
    let _ = DeleteDC(cdc);
}
/// La hora y la fecha. Cambian de lugar cada minuto: así nada queda marcado en la pantalla.
fn hora(g: &G, w: f32, a: f32) {
    let t = unsafe { GetLocalTime() };
    let k = (t.wHour as u32 * 60 + t.wMinute as u32 + 7).wrapping_mul(2_654_435_761) >> 8;
    let (x, y) = (48.0 + (k % 1000) as f32 / 1000.0 * (w - 560.0).max(0.0), 40.0 + (k / 1000 % 1000) as f32 / 1000.0 * (a - 260.0).max(0.0));
    // con su sombra: de día el cielo es claro y las letras blancas se perderían
    tema::crudo(|| for (d, c1, c2) in [(2.0, 0x48081830, 0x60081830), (0.0, 0xF4FFFFFF, 0xF0FFFFFF)] {
        g.texto_v(&format!("{}:{:02}", t.wHour, t.wMinute), r(x + d * 0.5, y + d, 480.0, 120.0), 88.0, c1, false, Al::Izq);
        g.texto_v(&format!("{} {} de {}", DIAS[t.wDayOfWeek as usize % 7], t.wDay, MESES[(t.wMonth as usize).clamp(1, 12) - 1]), r(x + 6.0 + d * 0.4, y + 116.0 + d * 0.6, 480.0, 36.0), 23.0, c2, true, Al::Izq);
    });
}
unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let fin = || if !QUIETO.load(Relaxed) { FIN.store(true, Relaxed) };
    match m {
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => { let mut ps = PAINTSTRUCT::default(); let _ = BeginPaint(h, &mut ps); let _ = EndPaint(h, &ps); }
        WM_SETCURSOR if !QUIETO.load(Relaxed) => { SetCursor(None); return LRESULT(1); }
        WM_KEYDOWN | WM_SYSKEYDOWN | WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_MOUSEWHEEL | WM_CLOSE => fin(),
        // un roce no cuenta: hay que moverlo de verdad
        WM_MOUSEMOVE => {
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            if X0.load(Relaxed) == i32::MIN { X0.store(p.x, Relaxed); Y0.store(p.y, Relaxed); } else if (p.x - X0.load(Relaxed)).abs() + (p.y - Y0.load(Relaxed)).abs() > 12 { fin(); }
        }
        WM_ACTIVATEAPP if w.0 == 0 => fin(),
        // ya está en marcha: que Windows no lance otro
        WM_SYSCOMMAND if w.0 & 0xFFF0 == SC_SCREENSAVE as usize => {}
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}

// ---------- el ajuste en Windows ----------
/// Lo que se anota en Windows para que nos llame. Ahí no caben espacios: si la ruta los tiene, va su nombre corto.
fn orden() -> String {
    let y = yo();
    if !y.contains(' ') { return y; }
    let (w, mut b) = (ws(&y), vec![0u16; 600]);
    let n = unsafe { windows::Win32::Storage::FileSystem::GetShortPathNameW(PCWSTR(w.as_ptr()), Some(&mut b)) } as usize;
    if n > 0 && n < b.len() { String::from_utf16_lossy(&b[..n]) } else { y }
}
pub fn activo() -> bool { reg_leer(ESC, "ScreenSaveActive").as_deref() == Some("1") && leer("protector.txt").is_some_and(|p| reg_leer(ESC, "SCRNSAVE.EXE").is_some_and(|q| q.eq_ignore_ascii_case(p.trim()))) }
pub fn poner(si: bool) {
    if !si { return devolver(); }
    reg_recordar(ANTES, &["SCRNSAVE.EXE", "ScreenSaveActive", "ScreenSaveTimeOut"].map(|n| (ESC.to_string(), n.to_string())));
    let o = orden();
    reg_poner(ESC, "SCRNSAVE.EXE", &o, false);
    guardar("protector.txt", &o);
    if reg_leer(ESC, "ScreenSaveTimeOut").and_then(|t| t.parse::<u32>().ok()).is_none_or(|t| t == 0) { poner_espera(1); }
    unsafe { let _ = SystemParametersInfoW(SPI_SETSCREENSAVEACTIVE, 1, None, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE); }
}
/// Vuelve el protector que había (o ninguno). No hace nada si nunca se cambió.
pub fn devolver() {
    borrar("protector.txt");
    if !reg_devolver(ANTES) { return; }
    let si = reg_leer(ESC, "ScreenSaveActive").as_deref() == Some("1") && reg_leer(ESC, "SCRNSAVE.EXE").is_some();
    unsafe {
        let _ = SystemParametersInfoW(SPI_SETSCREENSAVEACTIVE, si as u32, None, SPIF_SENDCHANGE);
        if let Some(t) = reg_leer(ESC, "ScreenSaveTimeOut").and_then(|t| t.parse::<u32>().ok()) { let _ = SystemParametersInfoW(SPI_SETSCREENSAVETIMEOUT, t, None, SPIF_SENDCHANGE); }
    }
}
/// Cuánto se espera sin uso: 5, 10, 20 o 30 minutos.
pub fn espera() -> usize { let t = reg_leer(ESC, "ScreenSaveTimeOut").and_then(|t| t.parse::<u32>().ok()).unwrap_or(600); ESPERAS.iter().position(|e| *e >= t).unwrap_or(3) }
pub fn poner_espera(n: usize) { unsafe { let _ = SystemParametersInfoW(SPI_SETSCREENSAVETIMEOUT, ESPERAS[n.min(3)], None, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE); } }
pub fn probar() { abrir(&yo(), "/s"); }
