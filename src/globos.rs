//! Los avisos de los demás programas (correo, mensajes…) salen como globos propios en la esquina,
//! en lugar del cartel de Windows 11. El aviso sigue quedando en el centro de notificaciones de Windows.
//! Todo se lee y se muestra en este equipo: nada sale de aquí.
use crate::{barra, diseno, gfx::*, lateral, sistema::*, tema};
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::Duration;
use windows::core::*;
use windows::Storage::Streams::DataReader;
use windows::UI::Notifications::Management::*;
use windows::UI::Notifications::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Globo { titulo: String, texto: String, app: String, icono: Option<Pix>, id: String }
static COLA: Mutex<Vec<Globo>> = Mutex::new(vec![]);
static ACTIVO: AtomicU8 = AtomicU8::new(9);
const W: f32 = 340.0;
thread_local! {
    static V: Cell<HWND> = Cell::default();
    static ESPERA: RefCell<Vec<Globo>> = const { RefCell::new(vec![]) };
    static AHORA: RefCell<Option<(Globo, Vec<String>)>> = const { RefCell::new(None) };
    static CRUZ: Cell<bool> = const { Cell::new(false) };
}

pub fn activo() -> bool {
    let mut n = ACTIVO.load(Relaxed);
    if n == 9 { n = (leer("globos.txt").as_deref() != Some("0")) as u8; ACTIVO.store(n, Relaxed); }
    n == 1
}
pub fn poner(si: bool) { ACTIVO.store(si as u8, Relaxed); guardar("globos.txt", if si { "1" } else { "0" }); }

/// El cartel con que Windows muestra un aviso, si hay uno a la vista.
fn cartel() -> Option<HWND> {
    unsafe {
        let (f, alto) = (GetForegroundWindow(), GetSystemMetrics(SM_CYSCREEN));
        let mut antes = None;
        while let Ok(h) = FindWindowExW(None, antes, w!("Windows.UI.Core.CoreWindow"), None) {
            antes = Some(h);
            if h == f || !IsWindowVisible(h).as_bool() { continue; }
            let mut q = RECT::default();
            let _ = GetWindowRect(h, &mut q);
            // el centro de notificaciones es de la misma familia, pero más alto y con el teclado
            if q.bottom - q.top < 20 || q.bottom - q.top > alto * 45 / 100 { continue; }
            let mut oculta = 0u32;
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut oculta as *mut _ as *mut _, 4);
            if oculta != 0 { continue; }
            let t = titulo(h).to_lowercase();
            if !(t.contains("otific") || t.contains("enachricht")) { continue; }
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if programa_de(pid).to_lowercase().ends_with("\\shellexperiencehost.exe") { return Some(h); }
        }
        None
    }
}
/// Si el cartel trae botones propios o un campo para escribir (una llamada, un recordatorio, responder
/// un mensaje). Esos se dejan como los muestra Windows: en un globo no se podrían contestar.
/// `None`: todavía no se dibujó nada dentro.
fn con_botones(u: &IUIAutomation, h: HWND) -> Option<bool> {
    unsafe {
        let todos = u.ElementFromHandle(h).ok()?.FindAll(TreeScope_Descendants, &u.CreateTrueCondition().ok()?).ok()?;
        let n = todos.Length().ok()?;
        let mut textos = 0;
        for i in 0..n {
            let Ok(q) = todos.GetElement(i) else { continue };
            let t = q.CurrentControlType().unwrap_or_default();
            if t == UIA_EditControlTypeId || t == UIA_ComboBoxControlTypeId { return Some(true); }
            if t == UIA_TextControlTypeId { textos += 1; }
            if t == UIA_ButtonControlTypeId && !matches!(q.CurrentAutomationId().map(|b| b.to_string()).unwrap_or_default().as_str(), "SettingsButton" | "DismissButton") { return Some(true); }
        }
        if textos == 0 { None } else { Some(false) }
    }
}
fn globo_de(n: &UserNotification) -> Result<Globo> {
    let info = n.AppInfo().ok();
    let datos = info.as_ref().and_then(|i| i.DisplayInfo().ok());
    let app = datos.as_ref().and_then(|d| d.DisplayName().ok()).map(|s| s.to_string()).unwrap_or_default();
    let id = info.as_ref().and_then(|i| i.AppUserModelId().ok()).map(|s| s.to_string()).unwrap_or_default();
    let mut t: Vec<String> = vec![];
    if let Ok(b) = n.Notification()?.Visual()?.GetBinding(&KnownNotificationBindings::ToastGeneric()?) {
        for x in b.GetTextElements()? { let s = x.Text()?.to_string(); if !s.trim().is_empty() { t.push(s); } }
    }
    let icono = datos.and_then(|d| (|| -> Result<Vec<u8>> {
        let f = d.GetLogo(windows::Foundation::Size { Width: 48.0, Height: 48.0 })?.OpenReadAsync()?.join()?;
        let c = f.Size()?.min(2_000_000) as u32;
        let r = DataReader::CreateDataReader(&f)?;
        r.LoadAsync(c)?.join()?;
        let mut b = vec![0u8; c as usize];
        r.ReadBytes(&mut b)?;
        Ok(b)
    })().ok()).and_then(|b| Pix::de_bytes(&b));
    let titulo = if t.is_empty() { app.clone() } else { t.remove(0) };
    Ok(Globo { titulo, texto: t.join("\n"), app, icono, id })
}
/// Los avisos que llegaron recién y todavía no se mostraron.
fn nuevos(l: &UserNotificationListener, ya: &mut Vec<u32>) -> Result<Vec<Globo>> {
    let ahora = unsafe { let f = windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime(); (f.dwHighDateTime as i64) << 32 | f.dwLowDateTime as i64 };
    let mut o = vec![];
    for n in l.GetNotificationsAsync(NotificationKinds::Toast)?.join()? {
        let id = n.Id()?;
        if ya.contains(&id) { continue; }
        ya.push(id);
        // los de antes ya pasaron: quedan en el centro de notificaciones
        if ahora - n.CreationTime()?.UniversalTime > 8 * 10_000_000 { continue; }
        if let Ok(g) = globo_de(&n) { o.push(g); }
    }
    if ya.len() > 600 { ya.drain(..300); }
    Ok(o)
}
/// Un hilo mira si Windows saca un cartel de aviso; cuando lo hace, lo guarda y avisa a la barra.
pub fn iniciar() {
    std::thread::spawn(|| {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        // sin permiso para leer los avisos no se toca nada: Windows los sigue mostrando a su modo
        let Ok(l) = UserNotificationListener::Current() else { return };
        if l.GetAccessStatus() != Ok(UserNotificationListenerAccessStatus::Allowed) { return; }
        let Ok(u) = (unsafe { CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }) else { return };
        let mut ya: Vec<u32> = vec![];
        let _ = nuevos(&l, &mut ya);
        loop {
            std::thread::sleep(Duration::from_millis(150));
            if !activo() || juego_solo() { continue; }
            let Some(c) = cartel() else { continue };
            // se guarda de inmediato, para que no alcance a verse, y recién entonces se mira qué trae
            unsafe { let _ = ShowWindow(c, SW_HIDE); }
            let mut simple = None;
            for _ in 0..8 { simple = con_botones(&u, c).map(|b| !b); if simple.is_some() { break; } std::thread::sleep(Duration::from_millis(100)); }
            let mut n = vec![];
            // el aviso puede tardar un instante en figurar en la lista
            for _ in 0..5 { match nuevos(&l, &mut ya) { Ok(v) if v.is_empty() => std::thread::sleep(Duration::from_millis(150)), Ok(v) => { n = v; break; } Err(_) => break } }
            if simple == Some(true) && !n.is_empty() {
                COLA.lock().unwrap().extend(n);
                unsafe { let _ = PostMessageW(Some(HWND(crate::BARRA.load(Relaxed) as *mut _)), barra::WM_GLOBO, WPARAM(0), LPARAM(0)); }
            } else {
                // trae botones, o no se pudo leer: vuelve el cartel de Windows, y no se insiste con él
                unsafe { let _ = ShowWindow(c, SW_SHOWNA); }
                while cartel() == Some(c) { std::thread::sleep(Duration::from_millis(300)); }
            }
        }
    });
}
/// La barra avisa que llegó algo: se muestra ahora, o espera a que termine el que está.
pub fn llegar() {
    let n = std::mem::take(&mut *COLA.lock().unwrap());
    ESPERA.with_borrow_mut(|e| { e.extend(n); let sobra = e.len().saturating_sub(6); e.drain(..sobra); });
    if !abierto() { siguiente(); }
}
fn abierto() -> bool { unsafe { IsWindowVisible(V.get()).as_bool() } }
fn siguiente() {
    let Some(g) = ESPERA.with_borrow_mut(|e| if e.is_empty() { None } else { Some(e.remove(0)) }) else { unsafe { let _ = ShowWindow(V.get(), SW_HIDE); } AHORA.set(None); return };
    mostrar(g);
}
/// Solo para pruebas: un globo de ejemplo.
#[cfg(feature = "volcar")]
pub fn probar() { mostrar(Globo { titulo: "Camila".into(), texto: "¿Vienes a almorzar el domingo? Avísame para comprar todo con tiempo.".into(), app: "Mensajes".into(), icono: None, id: String::new() }); }
fn mostrar(g: Globo) {
    unsafe {
        let s = escala();
        let mut un = [0u32; 4];
        let lineas = { let q = G::en_memoria(un.as_mut_ptr(), 2, 2, s); q.lineas(&g.texto.replace('\n', " "), W - 70.0, 12.5, 4) };
        let alto = 16.0 + 20.0 + lineas.len() as f32 * 17.0 + if g.app.is_empty() || g.app == g.titulo { 10.0 } else { 26.0 };
        let alto = alto.max(62.0);
        AHORA.set(Some((g, lineas)));
        let mut h = V.get();
        if !IsWindow(Some(h)).as_bool() {
            clase(w!("LonghornGlobo"), Some(wp));
            let Ok(n) = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, w!("LonghornGlobo"), w!("Aviso"), WS_POPUP, 0, 0, 10, 10, None, None, None, None) else { return };
            acrilico(n);
            redondear(n);
            V.set(n);
            h = n;
        }
        let (w, a) = ((W * s) as i32, (alto * s) as i32);
        let x = GetSystemMetrics(SM_CXSCREEN) - if lateral::modo() == lateral::Modo::Fija { lateral::ocupa() } else { 0 } - w - (12.0 * s) as i32;
        let y = GetSystemMetrics(SM_CYSCREEN) - ((barra::ALTO + 12.0) * s) as i32 - a;
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), x, y, w, a, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        let _ = InvalidateRect(Some(h), None, false);
        SetTimer(Some(h), 1, 7000, None);
    }
}
unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_PAINT => pintar(h, escala(), |g, w, a| AHORA.with_borrow(|n| {
            let Some((n, lineas)) = n else { return };
            let colina = diseno::colina();
            // en Colina, el globo amarillo de siempre; en Longhorn, vidrio
            let (tinta, gris) = if colina { (0xFF000000, 0xFF5A5A48) } else { (0xFFFFFFFF, 0xFFC9E2F4) };
            if colina { tema::crudo(|| { g.grad(r(0.0, 0.0, w, a), 0xFFFFFFE8, 0xFFFFF4B8); g.borde(r(0.0, 0.0, w, a), 8.0, 0xFF8A8660); }); }
            else {
                g.grad(r(0.0, 0.0, w, a), vid(0xD0245080), vid(0xE8071628));
                g.halo(r(-60.0, -70.0, 260.0, 180.0), 0x702FA6F0);
                g.borde(r(0.0, 0.0, w, a), 8.0, 0x90CBEBFF);
            }
            let dib = || {
                match &n.icono {
                    Some(p) => { g.encajar(p, r(12.0, 12.0, 32.0, 32.0)); }
                    // sin icono del programa: la «i» de información
                    None => { g.elipse(r(12.0, 12.0, 32.0, 32.0), 0xFF6DB2F8, 0xFF1F62D8); g.texto("i", r(12.0, 12.0, 32.0, 32.0), 20.0, 0xFFFFFFFF, true, Al::Cen); }
                }
                g.texto(&n.titulo, r(54.0, 10.0, w - 54.0 - 30.0, 20.0), 13.5, tinta, true, Al::Izq);
                for (i, t) in lineas.iter().enumerate() { g.texto(t, r(54.0, 31.0 + i as f32 * 17.0, w - 66.0, 17.0), 12.5, tinta, false, Al::Izq); }
                if !n.app.is_empty() && n.app != n.titulo { g.texto(&n.app, r(54.0, a - 24.0, w - 66.0, 16.0), 11.0, gris, false, Al::Izq); }
                let (cx, cy) = (w - 17.0, 17.0);
                if CRUZ.get() { g.redondo(r(cx - 9.0, cy - 9.0, 18.0, 18.0), 4.0, 0x40808080, 0x40808080); }
                g.linea(cx - 3.6, cy - 3.6, cx + 3.6, cy + 3.6, tinta, 1.5);
                g.linea(cx + 3.6, cy - 3.6, cx - 3.6, cy + 3.6, tinta, 1.5);
            };
            if colina { tema::crudo(dib) } else { dib() }
        })),
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        // con el mouse encima no se va
        WM_MOUSEMOVE => {
            seguir_raton(h);
            let _ = KillTimer(Some(h), 1);
            let (x, y) = raton(l, escala());
            let mut q = RECT::default();
            let _ = GetClientRect(h, &mut q);
            let en = x > q.right as f32 / escala() - 30.0 && y < 30.0;
            if CRUZ.replace(en) != en { let _ = InvalidateRect(Some(h), None, false); }
        }
        WM_MOUSELEAVE => { CRUZ.set(false); SetTimer(Some(h), 1, 2500, None); let _ = InvalidateRect(Some(h), None, false); }
        WM_TIMER => { let _ = KillTimer(Some(h), 1); siguiente(); }
        WM_LBUTTONUP => {
            let id = AHORA.with_borrow(|n| n.as_ref().map(|n| n.0.id.clone())).unwrap_or_default();
            let _ = KillTimer(Some(h), 1);
            let cruz = CRUZ.get();
            siguiente();
            // el clic abre el programa que avisó; si no se sabe cuál, el centro de notificaciones
            if !cruz { if id.is_empty() { teclas(&[VK_LWIN, VK_N]); } else { abrir("explorer.exe", &format!("shell:AppsFolder\\{id}")); } }
        }
        WM_RBUTTONUP => { let _ = KillTimer(Some(h), 1); siguiente(); }
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
