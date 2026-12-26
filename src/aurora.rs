//! El fondo Aurora vivo: una ventana sobre el fondo de Windows y detrás de todo lo demás.
//! Se detiene cuando nadie la ve, en modo juego y con batería.
use crate::{cielo::Cielo, gfx::dib, sistema::*};
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering::Relaxed};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Power::*;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::WindowsAndMessaging::*;

static VENTANA: AtomicIsize = AtomicIsize::new(0);
static TURNO: AtomicU32 = AtomicU32::new(0);
pub fn activa() -> bool { VENTANA.load(Relaxed) != 0 }

pub fn iniciar() {
    let n = TURNO.fetch_add(1, Relaxed) + 1;
    clase(w!("LonghornAurora"), Some(wp));
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        // al cambiar la resolución se arma de nuevo
        while n == TURNO.load(Relaxed) && vivir(n) {}
    });
}
pub fn quitar() { TURNO.fetch_add(1, Relaxed); }

fn medidor() -> Option<IAudioMeterInformation> {
    unsafe { let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?; e.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?.Activate(CLSCTX_ALL, None).ok() }
}
/// ¿Se vería? Un programa maximizado o a pantalla completa la tapa entera.
unsafe fn oculta(w: i32, a: i32) -> bool {
    if juego() { return true; }
    let f = GetForegroundWindow();
    if f.is_invalid() { return false; }
    if IsZoomed(f).as_bool() { return true; }
    let mut c = [0u16; 32];
    let n = GetClassNameW(f, &mut c) as usize;
    let c = String::from_utf16_lossy(&c[..n]);
    if c == "Progman" || c == "WorkerW" || c.starts_with("Longhorn") { return false; }
    let mut q = RECT::default();
    let _ = GetWindowRect(f, &mut q);
    q.left <= 0 && q.top <= 0 && q.right >= w && q.bottom >= a
}
fn hora() -> f32 {
    #[cfg(feature = "volcar")]
    if let Some(h) = std::fs::read_to_string("Z:\\tmp\\hora_prueba").ok().and_then(|t| t.trim().parse().ok()) { return h; }
    let t = unsafe { GetLocalTime() };
    t.wHour as f32 + t.wMinute as f32 / 60.0
}
unsafe fn vivir(n: u32) -> bool {
    let (w, a) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
    // en pantallas 4K se calcula a la mitad: en algo tan suave no se nota
    let k = if w > 2600 { 2 } else { 1 };
    let (cw, ca) = (w / k, a / k);
    let Some((dc, bmp, bits)) = dib(cw, ca) else { return false };
    let viejo = SelectObject(dc, bmp.into());
    let px = std::slice::from_raw_parts_mut(bits, (cw * ca) as usize);
    let mut cielo = Cielo::nuevo(cw as usize, ca as usize);
    let ini = Instant::now();
    // cada arranque muestra otro momento de las cintas
    let mut t = (GetLocalTime().wMilliseconds as f32) * 0.7;
    let mut rosa = leer("anime.txt").as_deref() == Some("1");
    let mut h_dia = hora();
    cielo.pintar(px, t, h_dia, rosa, 2);
    let Ok(h) = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT, w!("LonghornAurora"), w!("Aurora Longhorn"), WS_POPUP, 0, 0, w, a, None, None, None, None) else { return false };
    no_es_completa(h);
    VENTANA.store(h.0 as isize, Relaxed);
    DC.set((dc.0 as isize, cw, ca));
    let _ = SetWindowPos(h, Some(HWND_BOTTOM), 0, 0, w, a, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    let mut med = medidor();
    let (mut antes, mut seg, mut quieta) = (Instant::now(), 0u64, false);
    let sigue = loop {
        let mut m = MSG::default();
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); }
        if n != TURNO.load(Relaxed) { break false; }
        let s = ini.elapsed().as_secs();
        if s != seg {
            seg = s;
            if (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) != (w, a) { break true; }
            // detrás de todo: los pétalos y el escritorio van delante
            let _ = SetWindowPos(h, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            h_dia = hora();
            if s % 5 == 0 { rosa = leer("anime.txt").as_deref() == Some("1"); }
            if s % 15 == 0 { med = medidor(); }
            let mut p = SYSTEM_POWER_STATUS::default();
            quieta = GetSystemPowerStatus(&mut p).is_ok() && p.ACLineStatus == 0;
        }
        let ya = Instant::now();
        let dt = (ya - antes).as_secs_f32().min(0.2);
        antes = ya;
        if oculta(w, a) || quieta && s % 60 != 0 { std::thread::sleep(Duration::from_millis(400)); continue; }
        let p = med.as_ref().and_then(|m| m.GetPeakValue().ok()).unwrap_or(0.0).clamp(0.0, 1.0);
        // sube rápido con el golpe y baja lento
        cielo.latido += (p - cielo.latido) * if p > cielo.latido { 0.35 } else { 0.07 };
        t += dt * (1.0 + cielo.latido * 1.2);
        cielo.pintar(px, t, h_dia, rosa, 2);
        let _ = InvalidateRect(Some(h), None, false);
        let _ = UpdateWindow(h);
        #[cfg(feature = "volcar")]
        crate::transicion::traza(&format!("aurora {}", ya.elapsed().as_millis()));
        std::thread::sleep(Duration::from_millis(62).saturating_sub(ya.elapsed()).max(Duration::from_millis(8)));
    };
    VENTANA.store(0, Relaxed);
    let _ = DestroyWindow(h);
    SelectObject(dc, viejo);
    let _ = DeleteObject(bmp.into());
    let _ = DeleteDC(dc);
    sigue
}
thread_local! { static DC: std::cell::Cell<(isize, i32, i32)> = const { std::cell::Cell::new((0, 0, 0)) }; }
unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let q = BeginPaint(h, &mut ps);
            let (dc, w, a) = DC.get();
            let mut c = RECT::default();
            let _ = GetClientRect(h, &mut c);
            if dc != 0 {
                let dc = HDC(dc as *mut _);
                if c.right == w { let _ = BitBlt(q, 0, 0, w, a, Some(dc), 0, 0, SRCCOPY); } else { SetStretchBltMode(q, COLORONCOLOR); let _ = StretchBlt(q, 0, 0, c.right, c.bottom, Some(dc), 0, 0, w, a, SRCCOPY); }
            }
            let _ = EndPaint(h, &ps);
        }
        WM_CLOSE => {}
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
