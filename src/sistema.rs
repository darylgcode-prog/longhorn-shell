//! Todo lo que toca Windows: barra original, colores de ventana, inicio automático. Siempre reversible.
use std::path::PathBuf;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn ws(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
pub fn escala() -> f32 { unsafe { GetDpiForSystem() as f32 / 96.0 } }

pub fn carpeta() -> PathBuf {
    let p = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_else(|| ".".into())).join("LonghornShell");
    let _ = std::fs::create_dir_all(&p);
    p
}
pub fn leer(n: &str) -> Option<String> { std::fs::read_to_string(carpeta().join(n)).ok() }
pub fn guardar(n: &str, v: &str) { let _ = std::fs::write(carpeta().join(n), v); }
pub fn borrar(n: &str) { let _ = std::fs::remove_file(carpeta().join(n)); }

/// ¿Hay de verdad un programa ajeno a pantalla completa? Windows a veces avisa por nuestras propias
/// ventanas (el fondo vivo, la cascada) y no siempre avisa cuando termina.
pub fn pantalla_llena() -> bool {
    unsafe {
        let f = GetForegroundWindow();
        if f.is_invalid() { return false; }
        let mut c = [0u16; 32];
        let n = GetClassNameW(f, &mut c) as usize;
        let c = String::from_utf16_lossy(&c[..n]);
        // Alt+Tab, la vista de tareas y el menú de Windows también tapan todo, pero no son un juego
        if matches!(c.as_str(), "Progman" | "WorkerW" | "XamlExplorerHostIslandWindow" | "MultitaskingViewFrame" | "ForegroundStaging" | "TaskSwitcherWnd") || c.starts_with("Longhorn") { return false; }
        let mut q = RECT::default();
        let _ = GetWindowRect(f, &mut q);
        // una maximizada común respeta nuestra barra y no llega hasta abajo
        q.left <= 0 && q.top <= 0 && q.right >= GetSystemMetrics(SM_CXSCREEN) && q.bottom >= GetSystemMetrics(SM_CYSCREEN)
    }
}
/// Le dice a Windows que esta ventana grande no es un programa a pantalla completa.
pub fn no_es_completa(h: HWND) { unsafe { let _ = SetPropW(h, w!("NonRudeHWND"), Some(HANDLE(1 as _))); } }
/// La barra de Windows, saltándose la ventana con que recibimos los iconos de la bandeja.
pub fn barra_original() -> Option<HWND> {
    unsafe {
        let mut antes = None;
        while let Ok(h) = FindWindowExW(None, antes, w!("Shell_TrayWnd"), None) {
            if titulo(h) != "LonghornBandeja" { return Some(h); }
            antes = Some(h);
        }
        None
    }
}
/// ¿La ventana que se está usando es de un programa abierto como administrador (y nosotros no)?
pub fn frente_elevado() -> bool {
    unsafe {
        use windows::Win32::Security::*;
        let elevado = |p: HANDLE| {
            let (mut t, mut e, mut n) = (HANDLE::default(), TOKEN_ELEVATION::default(), 0u32);
            if OpenProcessToken(p, TOKEN_QUERY, &mut t).is_err() { return true; }
            let r = GetTokenInformation(t, TokenElevation, Some(&mut e as *mut _ as *mut _), size_of::<TOKEN_ELEVATION>() as u32, &mut n).is_err() || e.TokenIsElevated != 0;
            let _ = CloseHandle(t);
            r
        };
        static YO: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *YO.get_or_init(|| elevado(GetCurrentProcess())) { return false; }
        let mut pid = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid));
        if pid == 0 { return false; }
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return true };
        let r = elevado(p);
        let _ = CloseHandle(p);
        r
    }
}
/// Ruta del programa dueño de un proceso.
pub fn programa_de(pid: u32) -> String {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let (mut b, mut n) = ([0u16; 1024], 1024u32);
        let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        if r.is_ok() { String::from_utf16_lossy(&b[..n as usize]) } else { String::new() }
    }
}
/// Suelta la tecla Windows sin que se abra su menú. La tecla neutra debe llegar antes que la soltada real.
pub fn soltar_tapada(v: VIRTUAL_KEY, scan: u32) -> bool {
    let una = |k: VIRTUAL_KEY, s: u32, f: KEYBD_EVENT_FLAGS| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, wScan: s as u16, dwFlags: f, dwExtraInfo: NUESTRA, ..Default::default() } } };
    let n = VIRTUAL_KEY(0xE8);
    let t = [una(n, 0, Default::default()), una(n, 0, KEYEVENTF_KEYUP), una(v, scan, KEYEVENTF_KEYUP | KEYEVENTF_EXTENDEDKEY)];
    unsafe { SendInput(&t, size_of::<INPUT>() as i32) == 3 }
}

fn estado_barra(nuevo: Option<u32>) -> u32 {
    unsafe {
        let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, ..Default::default() };
        if let Some(h) = barra_original() { d.hWnd = h; }
        match nuevo {
            Some(n) => { d.lParam = LPARAM(n as isize); SHAppBarMessage(ABM_SETSTATE, &mut d) as u32 }
            None => SHAppBarMessage(ABM_GETSTATE, &mut d) as u32,
        }
    }
}

/// Oculta la barra de Windows. Guarda antes su estado para poder devolverla igual.
pub fn ocultar_barra() {
    if barra_original().is_none() { return; }
    if leer("barra.txt").is_none() { guardar("barra.txt", &estado_barra(None).to_string()); }
    estado_barra(Some(ABS_AUTOHIDE));
    mantener_oculta();
}
pub fn mantener_oculta() {
    unsafe {
        if let Some(h) = barra_original() {
            if IsWindowVisible(h).as_bool() { let _ = ShowWindow(h, SW_HIDE); }
        }
    }
}
/// Deja Windows como estaba. Se puede llamar varias veces.
pub fn restaurar() {
    crate::escritorio::iconos_windows(true);
    carpetas(false);
    unsafe {
        if let Some(h) = barra_original() { let _ = ShowWindow(h, SW_SHOW); }
        if let Some(e) = leer("barra.txt").and_then(|t| t.trim().parse().ok()) {
            estado_barra(Some(e));
            borrar("barra.txt");
        }
        crate::barra2::devolver_windows();
        let esq = esquinas_ajenas() != 0;
        for v in ventanas() { tema_ventana(v, false); if esq { esquinar(v, false); } crate::windows11::desvestir(v); }
    }
}

pub fn abrir(archivo: &str, args: &str) {
    let (a, b) = (ws(archivo), ws(args));
    unsafe { ShellExecuteW(None, w!("open"), PCWSTR(a.as_ptr()), if args.is_empty() { PCWSTR::null() } else { PCWSTR(b.as_ptr()) }, None, SW_SHOWNORMAL); }
}
pub fn yo() -> String { std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default() }

/// Proceso guardián: si el programa muere de golpe, devuelve la barra de Windows.
pub fn lanzar_guardia() {
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new(yo()).args(["--guardia", &std::process::id().to_string()]).creation_flags(0x0800_0000).spawn();
}
pub fn guardia(pid: u32) {
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) { WaitForSingleObject(h, INFINITE); }
        // si otra versión ya tomó el relevo, no hay nada que devolver
        if barra_nuestra().is_none() { restaurar(); }
    }
}

pub fn ventanas() -> Vec<HWND> {
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
        let v = &mut *(l.0 as *mut Vec<HWND>);
        if es_de_barra(h) { v.push(h); }
        true.into()
    }
    let mut v: Vec<HWND> = vec![];
    unsafe { let _ = EnumWindows(Some(cb), LPARAM(&mut v as *mut _ as isize)); }
    v
}
unsafe fn es_de_barra(h: HWND) -> bool {
    if !IsWindowVisible(h).as_bool() || GetWindowTextLengthW(h) == 0 { return false; }
    let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
    if ex & WS_EX_TOOLWINDOW.0 != 0 { return false; }
    let duenio = GetWindow(h, GW_OWNER).map(|o| !o.is_invalid()).unwrap_or(false);
    if (duenio || ex & WS_EX_NOACTIVATE.0 != 0) && ex & WS_EX_APPWINDOW.0 == 0 { return false; }
    let mut oculta = 0u32;
    let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut oculta as *mut _ as *mut _, 4);
    if oculta != 0 { return false; }
    let mut c = [0u16; 64];
    let n = GetClassNameW(h, &mut c) as usize;
    !matches!(String::from_utf16_lossy(&c[..n]).as_str(), "LonghornCascada" | "Progman" | "WorkerW" | "Shell_TrayWnd")
}
pub fn titulo(h: HWND) -> String {
    let mut b = [0u16; 256];
    let n = unsafe { GetWindowTextW(h, &mut b) } as usize;
    String::from_utf16_lossy(&b[..n])
}
pub fn icono_ventana(h: HWND) -> Option<HICON> {
    unsafe {
        for t in [2usize, 0, 1] {
            let mut x = 0usize;
            SendMessageTimeoutW(h, WM_GETICON, WPARAM(t), LPARAM(0), SMTO_ABORTIFHUNG, 40, Some(&mut x));
            if x != 0 { return Some(HICON(x as *mut _)); }
        }
        for i in [GCLP_HICONSM, GCLP_HICON] {
            let x = GetClassLongPtrW(h, i);
            if x != 0 { return Some(HICON(x as *mut _)); }
        }
        None
    }
}

/// Transparencia de las superficies en tres pasos: 0 baja, 1 media, 2 alta.
pub fn nivel() -> u8 { (crate::partes::rige().vidrio * 100.0 / 34.0).min(2.0) as u8 }
/// El botón «Vidrio» del Explorador: si esa parte tiene transparencia propia, cambia solo esa.
pub fn girar_vidrio() {
    use crate::partes;
    let i = if partes::ver(3).vidrio.is_some() { 3 } else { partes::TODO };
    let n = partes::con_parte(3, nivel);
    partes::poner(i, partes::Parte { vidrio: Some((n + 1) % 3 * 50), ..partes::ver(i) });
}
/// Valor entre tres puntos: nada, medio y mucho vidrio.
fn entre(v: f32, p: [f32; 3]) -> f32 { if v < 0.5 { p[0] + (p[1] - p[0]) * v * 2.0 } else { p[1] + (p[2] - p[1]) * (v - 0.5) * 2.0 } }
/// Color de una superficie de vidrio según la transparencia elegida.
pub fn vid(c: u32) -> u32 {
    let v = crate::partes::rige().vidrio;
    // las superficies claras necesitan más cuerpo para que el texto oscuro se lea
    if crate::tema::piel() == crate::tema::Piel::Clara { return (entre(v, [252.0, 240.0, 216.0]) as u32) << 24 | (c & 0x00FF_FFFF); }
    (((c >> 24) as f32 * entre(v, [1.35, 1.0, 0.62])).min(250.0) as u32) << 24 | (c & 0x00FF_FFFF)
}
/// Superficie que de fábrica es opaca: solo deja ver detrás pasada la mitad.
pub fn cuerpo(c: u32) -> u32 { (entre(crate::partes::rige().vidrio, [255.0, 255.0, 150.0]) as u32) << 24 | (c & 0x00FF_FFFF) }

#[repr(C)]
struct Acento { estado: u32, banderas: u32, color: u32, anim: u32 }
#[repr(C)]
struct DatosAtributo { atributo: u32, datos: *mut core::ffi::c_void, tam: usize }

/// Desenfoque acrílico para las barras y el menú, que nunca se consideran «activos».
pub fn acrilico(h: HWND) {
    use crate::partes;
    partes::anotar_marco(h, partes::Marco::Acrilico);
    partes::con_parte(partes::parte_de(h), || unsafe {
        use windows::Win32::System::LibraryLoader::*;
        let Some(f) = GetModuleHandleW(w!("user32.dll")).ok().and_then(|m| GetProcAddress(m, s!("SetWindowCompositionAttribute"))) else { return };
        let f: unsafe extern "system" fn(HWND, *mut DatosAtributo) -> i32 = std::mem::transmute(f);
        let mut a = Acento { estado: 4, banderas: 2, color: 0x3000_0000 | if crate::diseno::colina() { 0x00FFF4EA } else { crate::tema::bgr(0xFF0C2038) }, anim: 0 };
        let mut d = DatosAtributo { atributo: 19, datos: &mut a as *mut _ as *mut _, tam: size_of::<Acento>() };
        f(h, &mut d);
    })
}
/// Vidrio para una ventana completa: usa el acrílico de Windows 11 22H2 o, si no existe, el anterior.
pub fn vidrio_ventana(h: HWND) {
    use crate::partes;
    partes::anotar_marco(h, partes::Marco::Vidrio);
    partes::con_parte(partes::parte_de(h), || unsafe {
        let m = windows::Win32::UI::Controls::MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 };
        let _ = DwmExtendFrameIntoClientArea(h, &m);
        let pon = |a: DWMWINDOWATTRIBUTE, v: u32| DwmSetWindowAttribute(h, a, &v as *const _ as *const _, 4);
        let _ = pon(DWMWA_USE_IMMERSIVE_DARK_MODE, !crate::diseno::colina() as u32);
        let _ = pon(DWMWA_WINDOW_CORNER_PREFERENCE, esquina());
        let _ = pon(DWMWA_BORDER_COLOR, crate::tema::bgr(0xFF6A9AC8));
        if pon(DWMWA_SYSTEMBACKDROP_TYPE, 3).is_err() { acrilico(h); }
    })
}
/// Windows solo ofrece rectas, poco redondas y redondas.
fn esquina() -> u32 { let e = crate::partes::rige().esquinas; if e < 0.2 { 1 } else if e < 0.65 { 3 } else { 2 } }
pub fn redondear(h: HWND) {
    use crate::partes;
    partes::anotar_marco(h, partes::Marco::Redondo);
    let v = partes::con_parte(partes::parte_de(h), esquina);
    unsafe { let _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &v as *const _ as *const _, 4); }
}

/// Esquinas de las ventanas de los demás programas: 0 las de Windows, 1 rectas, 2 pequeñas, 3 redondas.
static ESQUINAS: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(9);
pub fn esquinas_ajenas() -> usize {
    use std::sync::atomic::Ordering::Relaxed;
    let mut n = ESQUINAS.load(Relaxed);
    if n == 9 { n = leer("esquinas.txt").and_then(|t| t.trim().parse().ok()).filter(|n| *n < 4).unwrap_or(0); ESQUINAS.store(n, Relaxed); }
    n as usize
}
pub fn poner_esquinas_ajenas(n: usize) {
    ESQUINAS.store(n.min(3) as u8, std::sync::atomic::Ordering::Relaxed);
    guardar("esquinas.txt", &n.min(3).to_string());
    for v in ventanas() { esquinar(v, true); }
}
/// Windows 11 deja pedir la forma de las esquinas ventana por ventana, también en las ajenas.
pub fn esquinar(h: HWND, si: bool) {
    unsafe {
        let mut p = 0;
        GetWindowThreadProcessId(h, Some(&mut p));
        // las nuestras ya llevan su forma, y la Configuración de Windows la suya si se eligió una
        if p == std::process::id() || (si && crate::windows11::esquinas() != 0 && crate::windows11::es_config(h)) { return; }
        let v: u32 = if si { [0, 1, 3, 2][esquinas_ajenas()] } else { 0 };
        let _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &v as *const _ as *const _, 4);
    }
}

/// Mientras vive, este hilo ve las pantallas en píxeles reales. Longhorn trabaja con la escala de la
/// pantalla principal; lo que va en otra pantalla, o las cubre todas, necesita las medidas verdaderas.
pub struct Real(DPI_AWARENESS_CONTEXT);
impl Real { pub fn new() -> Real { Real(unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) }) } }
impl Drop for Real { fn drop(&mut self) { unsafe { SetThreadDpiAwarenessContext(self.0); } } }
/// Una pantalla: identificador, rectángulo (izquierda, arriba, derecha, abajo), escala y si es la principal.
pub type Pantalla = (isize, [i32; 4], f32, bool);
/// Todas las pantallas, en píxeles reales. Se llama con un `Real` vivo.
pub fn pantallas() -> Vec<Pantalla> {
    use windows::Win32::Graphics::Gdi::*;
    unsafe extern "system" fn una(m: HMONITOR, _: HDC, _: *mut RECT, d: LPARAM) -> BOOL {
        let v = &mut *(d.0 as *mut Vec<Pantalla>);
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(m, &mut i).as_bool() {
            let (mut x, mut y) = (96, 96);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
            let q = i.rcMonitor;
            v.push((m.0 as isize, [q.left, q.top, q.right, q.bottom], x as f32 / 96.0, i.dwFlags & 1 != 0));
        }
        BOOL(1)
    }
    let mut v: Vec<Pantalla> = vec![];
    unsafe { let _ = EnumDisplayMonitors(None, None, Some(una), LPARAM(&mut v as *mut _ as isize)); }
    v
}

// ---------- registro del usuario (HKEY_CURRENT_USER) ----------
pub fn reg_leer(k: &str, n: &str) -> Option<String> { reg_leer_tipo(k, n).map(|v| v.0) }
/// El texto y si lleva variables como %SystemRoot%.
pub fn reg_leer_tipo(k: &str, n: &str) -> Option<(String, bool)> {
    let (k, n, mut b, mut t, mut tipo) = (ws(k), ws(n), vec![0u16; 2048], 4096u32, REG_VALUE_TYPE(0));
    unsafe { RegGetValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(n.as_ptr()), RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND, Some(&mut tipo), Some(b.as_mut_ptr() as *mut _), Some(&mut t)) }.ok().ok()?;
    Some((String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]), tipo == REG_EXPAND_SZ))
}
pub fn reg_num(k: &str, n: &str) -> Option<u32> {
    let (k, n, mut v, mut t) = (ws(k), ws(n), 0u32, 4u32);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(n.as_ptr()), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as *mut _), Some(&mut t)) }.is_ok().then_some(v)
}
/// `expande`: el texto lleva variables como %SystemRoot%.
pub fn reg_poner(k: &str, n: &str, v: &str, expande: bool) {
    let (k, n, v) = (ws(k), ws(n), ws(v));
    unsafe { let _ = RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(n.as_ptr()), if expande { REG_EXPAND_SZ.0 } else { REG_SZ.0 }, Some(v.as_ptr() as *const _), (v.len() * 2) as u32); }
}
pub fn reg_poner_num(k: &str, n: &str, v: u32) {
    let (k, n) = (ws(k), ws(n));
    unsafe { let _ = RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(n.as_ptr()), REG_DWORD.0, Some(&v as *const _ as *const _), 4); }
}
pub fn reg_quitar(k: &str, n: &str) { let (k, n) = (ws(k), ws(n)); unsafe { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(n.as_ptr())); } }
/// Lo que había en el registro antes de un cambio nuestro, guardado una sola vez para poder devolverlo.
pub fn reg_recordar(archivo: &str, claves: &[(String, String)]) {
    if leer(archivo).is_some() { return; }
    let v: Vec<serde_json::Value> = claves.iter().map(|(k, n)| { let t = reg_leer_tipo(k, n); serde_json::json!({ "k": k, "n": n, "t": t.as_ref().map(|t| &t.0), "x": t.is_some_and(|t| t.1), "d": reg_num(k, n) }) }).collect();
    guardar(archivo, &serde_json::Value::Array(v).to_string());
}
/// Devuelve lo recordado: lo que no existía se quita.
pub fn reg_devolver(archivo: &str) -> bool {
    let Some(v) = leer(archivo).and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) else { return false };
    for x in v.as_array().into_iter().flatten() {
        let (Some(k), Some(n)) = (x["k"].as_str(), x["n"].as_str()) else { continue };
        match (x["t"].as_str(), x["d"].as_u64()) { (Some(t), _) => reg_poner(k, n, t, x["x"].as_bool() == Some(true)), (_, Some(d)) => reg_poner_num(k, n, d as u32), _ => reg_quitar(k, n) }
    }
    borrar(archivo);
    true
}

pub fn quiere_titulos() -> bool { leer("titulos.txt").as_deref() != Some("0") }
pub fn poner_titulos(si: bool) { guardar("titulos.txt", if si { "1" } else { "0" }); for v in ventanas() { if !si || con_titulo(v) { tema_ventana(v, si); } } crate::tema::renovar(); }
/// Título azul en las ventanas ajenas (Windows 11 permite pedirlo por ventana).
pub fn tema_ventana(h: HWND, si: bool) {
    unsafe {
        let pon = |a: DWMWINDOWATTRIBUTE, v: u32| { let _ = DwmSetWindowAttribute(h, a, &v as *const _ as *const _, 4); };
        let d = 0xFFFF_FFFFu32;
        let colina = crate::diseno::colina();
        pon(DWMWA_CAPTION_COLOR, if si { crate::tema::bgr(if colina { 0xFF2468DE } else { 0xFF456B94 }) } else { d });
        pon(DWMWA_TEXT_COLOR, if si { 0x00FFFFFF } else { d });
        pon(DWMWA_BORDER_COLOR, if si { crate::tema::bgr(if colina { 0xFF1D55CC } else { 0xFF243F60 }) } else { d });
    }
}

pub fn teclas(vs: &[VIRTUAL_KEY]) {
    let una = |k: VIRTUAL_KEY, sube: bool| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, dwFlags: if sube { KEYEVENTF_KEYUP } else { Default::default() }, dwExtraInfo: NUESTRA, ..Default::default() } } };
    let mut v: Vec<INPUT> = vs.iter().map(|k| una(*k, false)).collect();
    v.extend(vs.iter().rev().map(|k| una(*k, true)));
    unsafe { SendInput(&v, size_of::<INPUT>() as i32); }
}

/// Marca de las teclas que manda este programa.
pub const NUESTRA: usize = 0x10A6;

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
/// Aquí anota Windows lo que se desactiva en Configuración > Aplicaciones > Inicio.
const APROBADAS: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");
fn vetado() -> bool {
    let (mut b, mut n) = ([0u8; 32], 32u32);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, APROBADAS, w!("LonghornShell"), RRF_RT_REG_BINARY, None, Some(b.as_mut_ptr() as *mut _), Some(&mut n)).is_ok() && b[0] & 1 == 1 }
}
pub fn inicio_auto() -> bool {
    unsafe { !vetado() && RegGetValueW(HKEY_CURRENT_USER, RUN, w!("LonghornShell"), RRF_RT_REG_SZ, None, None, None).is_ok() }
}
/// Al abrir: queda activado salvo que se haya apagado, y sigue al programa si cambió de carpeta o de nombre.
pub fn revisar_inicio() { if leer("inicio.txt").as_deref() != Some("0") && !vetado() { poner_inicio_auto(true); } }
/// Elección hecha en el menú.
pub fn elegir_inicio(si: bool) {
    guardar("inicio.txt", if si { "1" } else { "0" });
    if si { unsafe { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, APROBADAS, w!("LonghornShell")); } }
    poner_inicio_auto(si);
}
fn poner_inicio_auto(si: bool) {
    unsafe {
        if si {
            let v = ws(&format!("\"{}\"", yo()));
            let _ = RegSetKeyValueW(HKEY_CURRENT_USER, RUN, w!("LonghornShell"), REG_SZ.0, Some(v.as_ptr() as *const _), (v.len() * 2) as u32);
        } else {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, w!("LonghornShell"));
        }
    }
}

pub fn quitar_inicio_auto() { poner_inicio_auto(false); }

const TIPOS: [&str; 2] = ["Directory", "Drive"];
const VERBO: &str = "longhorn";
fn clave(t: &str) -> Vec<u16> { ws(&format!("Software\\Classes\\{t}\\shell")) }
/// Orden «open» propia de la cuenta, si existe.
unsafe fn orden_open(t: &str) -> Option<String> {
    let (mut b, mut n) = ([0u16; 1024], 2048u32);
    let k = ws(&format!("Software\\Classes\\{t}\\shell\\open\\command"));
    RegGetValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), None, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as *mut _), Some(&mut n)).ok().ok()?;
    Some(String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]))
}
unsafe fn verbo_actual(t: &str) -> Option<String> {
    let (mut b, mut n) = ([0u16; 128], 256u32);
    RegGetValueW(HKEY_CURRENT_USER, PCWSTR(clave(t).as_ptr()), None, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as *mut _), Some(&mut n)).ok().ok()?;
    Some(String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]))
}
unsafe fn poner_texto(k: &[u16], v: &str) {
    let v = ws(v);
    let _ = RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), None, REG_SZ.0, Some(v.as_ptr() as *const _), (v.len() * 2) as u32);
}
pub fn quiere_carpetas() -> bool { leer("carpetas.txt").as_deref() != Some("0") }
/// Hace que carpetas y discos se abran con este explorador. Solo toca la cuenta del usuario.
pub fn carpetas(si: bool) {
    unsafe {
        let mut cambio = false;
        for t in TIPOS {
            let nuestro = verbo_actual(t).as_deref() == Some(VERBO);
            let previo = format!("verbo_{t}.txt");
            if si {
                // otro programa pudo haber puesto el suyo: se anota para devolverlo
                if !nuestro { if let Some(v) = verbo_actual(t).filter(|v| !v.is_empty()) { guardar(&previo, &v); } }
                poner_texto(&ws(&format!("Software\\Classes\\{t}\\shell\\{VERBO}")), "Abrir en Longhorn");
                poner_texto(&ws(&format!("Software\\Classes\\{t}\\shell\\{VERBO}\\command")), &format!("\"{}\" \"%1\"", yo()));
                poner_texto(&clave(t), VERBO);
                // muchos programas piden «open» por su nombre. Si otro explorador ya lo usa, se respeta
                if orden_open(t).is_none_or(|o| o.is_empty() || o.to_lowercase().contains("longhorn")) {
                    let k = ws(&format!("Software\\Classes\\{t}\\shell\\open\\command"));
                    poner_texto(&k, &format!("\"{}\" \"%1\"", yo()));
                    // vacío: anula el que Windows trae para todo el equipo, sin tocarlo
                    let v = [0u16];
                    let _ = RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), w!("DelegateExecute"), REG_SZ.0, Some(v.as_ptr() as *const _), 2);
                }
                cambio = true;
            } else {
                if nuestro {
                    match leer(&previo) { Some(v) => poner_texto(&clave(t), &v), None => { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(clave(t).as_ptr()), None); } }
                    cambio = true;
                }
                borrar(&previo);
                if orden_open(t).is_some_and(|o| o.to_lowercase().contains("longhorn")) {
                    let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(ws(&format!("Software\\Classes\\{t}\\shell\\open")).as_ptr()));
                    cambio = true;
                }
                let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(ws(&format!("Software\\Classes\\{t}\\shell\\{VERBO}")).as_ptr()));
            }
        }
        if cambio { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None); }
    }
}

const RUTA: usize = 0x4C48;
fn barra_nuestra() -> Option<HWND> { unsafe { FindWindowW(w!("LonghornBarra"), None).ok().filter(|h| !h.is_invalid()) } }
/// Entrega una carpeta al Longhorn que ya está abierto. false si no hay ninguno.
pub fn entregar(ruta: &str) -> bool {
    use windows::Win32::System::DataExchange::COPYDATASTRUCT;
    let Some(h) = barra_nuestra() else { return false };
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        // sin este permiso, la ventana nueva se abriría detrás
        let _ = AllowSetForegroundWindow(pid);
        let u = ws(ruta);
        let d = COPYDATASTRUCT { dwData: RUTA, cbData: (u.len() * 2) as u32, lpData: u.as_ptr() as *mut _ };
        let mut x = 0;
        SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&d as *const _ as isize), SMTO_ABORTIFHUNG, 3000, Some(&mut x));
        x == 1
    }
}
pub fn recibir(l: LPARAM) -> Option<String> {
    use windows::Win32::System::DataExchange::COPYDATASTRUCT;
    unsafe {
        let d = (l.0 as *const COPYDATASTRUCT).as_ref()?;
        if d.dwData != RUTA || d.lpData.is_null() || d.cbData > 65536 { return None; }
        let v = std::slice::from_raw_parts(d.lpData as *const u8, d.cbData as usize);
        let v: Vec<u16> = v.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
        Some(String::from_utf16_lossy(&v))
    }
}
/// Cierra el Longhorn que esté corriendo para que esta versión tome su lugar.
pub fn relevar() {
    let Some(h) = barra_nuestra() else { return };
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, pid) {
            // las versiones nuevas se cierran solas y guardan sus pestañas; las viejas no conocen el aviso
            let _ = PostMessageW(Some(h), WM_USER + 12, WPARAM(0), LPARAM(0));
            if WaitForSingleObject(p, 2500) != WAIT_OBJECT_0 { let _ = TerminateProcess(p, 0); WaitForSingleObject(p, 2000); }
            let _ = CloseHandle(p);
        }
        // su guardián devuelve la barra de Windows: hay que dejarlo terminar antes de ocultarla
        for _ in 0..30 { if leer("barra.txt").is_none() { break; } std::thread::sleep(std::time::Duration::from_millis(100)); }
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
}

static JUEGO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static AUTO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Modo juego puesto a mano, o algo a pantalla completa: Longhorn no dibuja, no suena ni toca nada.
pub fn juego() -> bool { juego_a_mano() || juego_solo() }
pub fn juego_a_mano() -> bool { JUEGO.load(std::sync::atomic::Ordering::Relaxed) }
pub fn juego_solo() -> bool { AUTO.load(std::sync::atomic::Ordering::Relaxed) }
pub fn poner_juego_solo(si: bool) { AUTO.store(si, std::sync::atomic::Ordering::Relaxed); }
/// Un juego en pantalla completa exclusiva, según Windows.
pub fn juego_exclusivo() -> bool { unsafe { windows::Win32::UI::Shell::SHQueryUserNotificationState().is_ok_and(|e| e == windows::Win32::UI::Shell::QUNS_RUNNING_D3D_FULL_SCREEN) } }
/// Programas instalados en las carpetas de las tiendas de juegos.
pub fn ruta_de_juego(p: &str) -> bool {
    let p = p.to_lowercase();
    ["\\steamapps\\common\\", "\\epic games\\", "\\riot games\\", "\\xboxgames\\", "\\gog games\\", "\\gog galaxy\\games\\", "\\ea games\\", "\\origin games\\", "\\ubisoft game launcher\\games\\", "\\rockstar games\\", "\\battlestate games\\", "\\hoyoplay\\games\\", "\\roblox\\versions\\", "\\games\\", "\\juegos\\"].iter().any(|x| p.contains(x)) && !p.contains("\\launcher\\")
}
pub fn es_de_juego(h: HWND) -> bool {
    thread_local! { static VISTOS: std::cell::RefCell<Vec<(isize, u32, bool)>> = const { std::cell::RefCell::new(Vec::new()) }; }
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)); }
    if pid == 0 || pid == std::process::id() { return false; }
    if let Some(v) = VISTOS.with_borrow(|v| v.iter().find(|v| v.0 == h.0 as isize && v.1 == pid).map(|v| v.2)) { return v; }
    let r = ruta_de_juego(&programa_de(pid));
    VISTOS.with_borrow_mut(|v| { if v.len() > 200 { v.drain(..100); } v.push((h.0 as isize, pid, r)); });
    r
}
/// Solo se le pinta el título a quien tiene uno normal: nunca a un juego sin marco.
pub fn con_titulo(h: HWND) -> bool {
    unsafe {
        let mut q = RECT::default();
        let _ = GetWindowRect(h, &mut q);
        GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0 && !es_de_juego(h) && !(q.left <= 0 && q.top <= 0 && q.right >= GetSystemMetrics(SM_CXSCREEN) && q.bottom >= GetSystemMetrics(SM_CYSCREEN))
    }
}
pub fn poner_juego(si: bool) { JUEGO.store(si, std::sync::atomic::Ordering::Relaxed); }

/// Fondo nuestro que está puesto ahora.
pub fn fondo_tipo() -> Option<&'static str> {
    leer("fondo_anterior.txt")?;
    Some(match leer("fondo_tipo.txt").as_deref() { Some("anime") => "anime", Some("colina") => "colina", Some("archivo") => "archivo", _ => "longhorn" })
}
unsafe fn recordar_fondo() {
    if leer("fondo_anterior.txt").is_some() { return; }
    let mut b = [0u16; 520];
    let _ = SystemParametersInfoW(SPI_GETDESKWALLPAPER, 520, Some(b.as_mut_ptr() as *mut _), Default::default());
    guardar("fondo_anterior.txt", &String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]));
}
fn aplicar_fondo(ruta: &str) { crate::transicion::cambiar(ruta); }
/// Pone una imagen cualquiera, recordando la que había antes de Longhorn.
/// Quien elige una imagen quiere verla: el fondo vivo la taparía.
fn sin_aurora() { use crate::efectos::*; if on(K::Aurora) { poner(K::Aurora, false); } }
pub fn poner_fondo_archivo(p: &std::path::Path) {
    unsafe {
        sin_aurora();
        recordar_fondo();
        guardar("fondo_tipo.txt", "archivo");
        guardar("fondo_ruta.txt", &p.to_string_lossy());
        aplicar_fondo(&p.to_string_lossy());
    }
}
/// Pone un fondo nuestro, o devuelve el que tenía el usuario.
pub fn poner_fondo(t: Option<&str>) {
    unsafe {
        sin_aurora();
        let ruta = match t {
            None => { let Some(a) = leer("fondo_anterior.txt") else { return }; borrar("fondo_anterior.txt"); a }
            Some(t) => {
                let p = carpeta().join(match t { "anime" => "fondo_anime.jpg", "colina" => "fondo_colina.jpg", _ => "fondo.bmp" });
                let ok = if t != "longhorn" { std::fs::write(&p, if t == "anime" { crate::anime::FONDO } else { crate::diseno::FONDO }).is_ok() } else { crate::tema::crudo(|| crate::gfx::fondo(&p, GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN))).is_ok() };
                if !ok { return; }
                recordar_fondo();
                guardar("fondo_tipo.txt", t);
                p.to_string_lossy().into_owned()
            }
        };
        aplicar_fondo(&ruta);
    }
}

/// Reserva un borde de la pantalla para que las ventanas maximizadas no lo tapen.
pub fn acoplar(h: HWND, borde: u32, grosor: i32, registrar: bool) {
    unsafe {
        let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: h, uCallbackMessage: WM_USER + 1, uEdge: borde, ..Default::default() };
        if registrar { SHAppBarMessage(ABM_NEW, &mut d); }
        let (w, a) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        d.rc = RECT { left: 0, top: 0, right: w, bottom: a };
        if borde == ABE_BOTTOM { d.rc.top = a - grosor } else { d.rc.left = w - grosor }
        SHAppBarMessage(ABM_QUERYPOS, &mut d);
        if borde == ABE_BOTTOM { d.rc.top = d.rc.bottom - grosor } else { d.rc.left = d.rc.right - grosor }
        SHAppBarMessage(ABM_SETPOS, &mut d);
        let q = d.rc;
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), q.left, q.top, q.right - q.left, q.bottom - q.top, SWP_NOACTIVATE);
    }
}
pub fn desacoplar(h: HWND) {
    unsafe {
        let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: h, ..Default::default() };
        SHAppBarMessage(ABM_REMOVE, &mut d);
    }
}

pub fn clase(nombre: PCWSTR, f: WNDPROC) {
    unsafe {
        let hi = windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap_or_default();
        let c = WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: f, hInstance: hi.into(), hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), hIcon: LoadIconW(Some(hi.into()), PCWSTR(1 as *const u16)).unwrap_or_default(), lpszClassName: nombre, ..Default::default() };
        RegisterClassW(&c);
    }
}
pub fn raton(l: LPARAM, s: f32) -> (f32, f32) {
    ((l.0 as i16) as f32 / s, ((l.0 >> 16) as i16) as f32 / s)
}
pub fn seguir_raton(h: HWND) {
    let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
    unsafe { let _ = TrackMouseEvent(&mut t); }
}
