//! Lo que Windows 11 deja cambiar de su propio aspecto, incluida su ventana de Configuración.
//! Esa ventana es de Microsoft: desde afuera acepta borde, esquinas y transparencia; por dentro la tiñen
//! el modo claro u oscuro y el color de énfasis. No se toca ningún archivo del sistema.
use crate::{sistema::*, tema};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use std::sync::Mutex;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const PERSONAL: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize";
const DWM: &str = "Software\\Microsoft\\Windows\\DWM";
const ACENTO: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Accent";
const ESCRITORIO: &str = "Control Panel\\Desktop";
/// Todo lo que se puede llegar a escribir, para devolverlo.
const NUMEROS: [(&str, &str); 9] = [
    (PERSONAL, "AppsUseLightTheme"), (PERSONAL, "SystemUsesLightTheme"), (PERSONAL, "EnableTransparency"), (DWM, "AccentColor"), (DWM, "ColorizationColor"), (DWM, "ColorizationAfterglow"),
    (ACENTO, "AccentColorMenu"), (ACENTO, "StartColorMenu"), (ESCRITORIO, "AutoColorization"),
];

fn numero(k: &str, n: &str) -> Option<u32> {
    let (k, n, mut v, mut t) = (ws(k), ws(n), 0u32, 4u32);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(n.as_ptr()), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as *mut _), Some(&mut t)) }.is_ok().then_some(v)
}
fn bytes(k: &str, n: &str) -> Option<Vec<u8>> {
    let (k, n, mut v, mut t) = (ws(k), ws(n), vec![0u8; 64], 64u32);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(n.as_ptr()), RRF_RT_REG_BINARY, None, Some(v.as_mut_ptr() as *mut _), Some(&mut t)) }.is_ok().then(|| { v.truncate(t as usize); v })
}
fn poner(k: &str, n: &str, tipo: REG_VALUE_TYPE, v: &[u8]) {
    let (k, n) = (ws(k), ws(n));
    unsafe { let _ = RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(n.as_ptr()), tipo.0, Some(v.as_ptr() as *const _), v.len() as u32); }
}
fn poner_n(k: &str, n: &str, v: u32) { poner(k, n, REG_DWORD, &v.to_le_bytes()); }
fn quitar(k: &str, n: &str) { let (k, n) = (ws(k), ws(n)); unsafe { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(n.as_ptr())); } }
/// Las ventanas abiertas se enteran del cambio. En otro hilo: alguna puede tardar en contestar.
fn avisar() {
    std::thread::spawn(|| unsafe {
        let t = ws("ImmersiveColorSet");
        SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(t.as_ptr() as isize), SMTO_ABORTIFHUNG, 200, None);
    });
}
fn respaldar() {
    if leer("windows_previo.json").is_some() { return; }
    let n: Vec<Value> = NUMEROS.iter().map(|(k, n)| json!(numero(k, n))).collect();
    guardar("windows_previo.json", &json!({ "numeros": n, "paleta": bytes(ACENTO, "AccentPalette") }).to_string());
}
pub fn hay_respaldo() -> bool { leer("windows_previo.json").is_some() }
/// Devuelve los colores de Windows a como estaban antes del primer cambio hecho desde aquí.
pub fn devolver() {
    let Some(v) = leer("windows_previo.json").and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return };
    for (i, (k, n)) in NUMEROS.iter().enumerate() { match v["numeros"][i].as_u64() { Some(x) => poner_n(k, n, x as u32), None => quitar(k, n) } }
    match v["paleta"].as_array() { Some(p) => poner(ACENTO, "AccentPalette", REG_BINARY, &p.iter().map(|x| x.as_u64().unwrap_or(0) as u8).collect::<Vec<_>>()), None => quitar(ACENTO, "AccentPalette") }
    borrar("windows_previo.json");
    avisar();
}

pub fn modo() -> usize { (numero(PERSONAL, "AppsUseLightTheme") == Some(0)) as usize }
pub fn poner_modo(n: usize) {
    respaldar();
    for k in ["AppsUseLightTheme", "SystemUsesLightTheme"] { poner_n(PERSONAL, k, (n == 0) as u32); }
    avisar();
}
pub fn translucido() -> bool { numero(PERSONAL, "EnableTransparency") != Some(0) }
pub fn poner_translucido(si: bool) { respaldar(); poner_n(PERSONAL, "EnableTransparency", si as u32); avisar(); }
/// Color de énfasis de Windows, 0xFFRRGGBB.
pub fn acento() -> u32 { let c = numero(DWM, "AccentColor").unwrap_or(0xFFD4_7800); 0xFF00_0000 | (c & 255) << 16 | (c & 0xFF00) | (c >> 16 & 255) }
/// Claros hacia el blanco y oscuros hacia el negro, como la paleta que arma Windows.
fn mezcla(c: u32, k: f32) -> [u8; 3] {
    let f = |s: u32| { let v = (c >> s & 255) as f32; (if k > 0.0 { v + (255.0 - v) * k } else { v * (1.0 + k) }).round() as u8 };
    [f(16), f(8), f(0)]
}
pub fn poner_acento(c: u32) {
    respaldar();
    let al_reves = |q: [u8; 3]| 0xFF00_0000 | (q[2] as u32) << 16 | (q[1] as u32) << 8 | q[0] as u32;
    let mut p = vec![];
    for k in [0.68, 0.45, 0.2, 0.0, -0.2, -0.4, -0.6] { p.extend(mezcla(c, k)); p.push(255); }
    // el octavo es el complementario, que Windows usa poco
    p.extend([0x88, 0x17, 0x98, 0]);
    poner(ACENTO, "AccentPalette", REG_BINARY, &p);
    poner_n(ACENTO, "AccentColorMenu", al_reves(mezcla(c, 0.0)));
    poner_n(ACENTO, "StartColorMenu", al_reves(mezcla(c, -0.2)));
    poner_n(DWM, "AccentColor", al_reves(mezcla(c, 0.0)));
    for k in ["ColorizationColor", "ColorizationAfterglow"] { poner_n(DWM, k, 0xC400_0000 | c & 0xFF_FFFF); }
    poner_n(ESCRITORIO, "AutoColorization", 0);
    avisar();
}
/// El color vigente de Longhorn, con la fuerza que necesita un botón de Windows.
pub fn color_nuestro() -> u32 { tema::traducir(0xFF1D6FB8, tema::vigente()) }

// ---------- la ventana de Configuración de Windows ----------
static OPACIDAD: AtomicU8 = AtomicU8::new(0);
static BORDE: AtomicU8 = AtomicU8::new(9);
static ESQUINAS: AtomicU8 = AtomicU8::new(9);
static WIN_I: AtomicU8 = AtomicU8::new(9);
static WIN_R: AtomicU8 = AtomicU8::new(9);
fn cargar() {
    if OPACIDAD.load(Relaxed) != 0 { return; }
    let v: Value = leer("windows11.json").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let n = |k: &str, a: u64, b: u64, d: u64| v[k].as_u64().unwrap_or(d).clamp(a, b) as u8;
    BORDE.store(n("borde", 0, 1, 0), Relaxed);
    ESQUINAS.store(n("esquinas", 0, 2, 0), Relaxed);
    WIN_I.store(n("win_i", 0, 1, 0), Relaxed);
    WIN_R.store(n("win_r", 0, 1, 1), Relaxed);
    OPACIDAD.store(n("opacidad", 50, 100, 100), Relaxed);
}
fn anotar() {
    guardar("windows11.json", &json!({ "opacidad": OPACIDAD.load(Relaxed), "borde": BORDE.load(Relaxed), "esquinas": ESQUINAS.load(Relaxed), "win_i": WIN_I.load(Relaxed), "win_r": WIN_R.load(Relaxed) }).to_string());
    for h in ventanas() { vestir(h); }
}
/// De 0 (sólida) a 1 (la mitad): más que eso no se podría leer.
pub fn transparencia() -> Option<f32> { cargar(); Some((100 - OPACIDAD.load(Relaxed)) as f32 / 50.0) }
pub fn poner_transparencia(x: f32) { cargar(); OPACIDAD.store(100 - (x.clamp(0.0, 1.0) * 50.0).round() as u8, Relaxed); anotar(); }
pub fn borde() -> bool { cargar(); BORDE.load(Relaxed) == 1 }
pub fn poner_borde(si: bool) { cargar(); BORDE.store(si as u8, Relaxed); anotar(); }
pub fn esquinas() -> usize { cargar(); ESQUINAS.load(Relaxed) as usize }
pub fn poner_esquinas(n: usize) { cargar(); ESQUINAS.store(n.min(2) as u8, Relaxed); anotar(); }
/// ¿Win+I abre la Configuración de Longhorn?
pub fn win_i() -> bool { cargar(); WIN_I.load(Relaxed) == 1 }
pub fn poner_win_i(si: bool) { cargar(); WIN_I.store(si as u8, Relaxed); anotar(); }
/// ¿Win+R y «Ejecutar…» abren el cuadro de Longhorn? Viene encendido.
pub fn win_r() -> bool { cargar(); WIN_R.load(Relaxed) == 1 }
pub fn poner_win_r(si: bool) { cargar(); WIN_R.store(si as u8, Relaxed); anotar(); }

/// La ventana es un marco genérico; quien manda es el proceso de lo que lleva adentro.
/// `None`: el marco ya está pero su contenido todavía no llegó, así que aún no se sabe.
fn que_es(h: HWND) -> Option<bool> {
    unsafe {
        let mut c = [0u16; 40];
        let n = GetClassNameW(h, &mut c) as usize;
        if String::from_utf16_lossy(&c[..n]) != "ApplicationFrameWindow" { return Some(false); }
        let d = FindWindowExW(Some(h), None, w!("Windows.UI.Core.CoreWindow"), None).ok()?;
        let mut pid = 0;
        GetWindowThreadProcessId(d, Some(&mut pid));
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return Some(false) };
        let (mut b, mut t) = ([0u16; 400], 400u32);
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut t).is_ok();
        let _ = CloseHandle(p);
        Some(ok && String::from_utf16_lossy(&b[..t as usize]).to_lowercase().ends_with("\\systemsettings.exe"))
    }
}
pub fn es_config(h: HWND) -> bool { que_es(h) == Some(true) }
fn aplicar(h: HWND, opacidad: u8, borde: bool, esquinas: usize) {
    unsafe {
        let pon = |a: DWMWINDOWATTRIBUTE, v: u32| { let _ = DwmSetWindowAttribute(h, a, &v as *const _ as *const _, 4); };
        // apagado, vuelve lo que ponga «Pintar los títulos»
        if borde { pon(DWMWA_BORDER_COLOR, tema::bgr(0xFF2F8FD8)); } else if !quiere_titulos() { pon(DWMWA_BORDER_COLOR, 0xFFFF_FFFF); }
        pon(DWMWA_WINDOW_CORNER_PREFERENCE, [0, 1, 3][esquinas.min(2)]);
        let e = GetWindowLongW(h, GWL_EXSTYLE);
        let capa = WS_EX_LAYERED.0 as i32;
        if opacidad < 100 {
            if e & capa == 0 { SetWindowLongW(h, GWL_EXSTYLE, e | capa); }
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), (opacidad as u32 * 255 / 100) as u8, LWA_ALPHA);
        } else if e & capa != 0 {
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
            SetWindowLongW(h, GWL_EXSTYLE, e & !capa);
        }
    }
}
pub fn vestir(h: HWND) { cargar(); if es_config(h) { aplicar(h, OPACIDAD.load(Relaxed), borde(), esquinas()); } }
/// Ventanas ya miradas y cuántas veces; `RESUELTA` cuando ya se sabe qué son.
static MIRADAS: Mutex<Vec<(isize, u8)>> = Mutex::new(vec![]);
const RESUELTA: u8 = 255;
/// La barra pasa por aquí con las ventanas abiertas, varias veces por segundo. Una Configuración recién
/// abierta se viste en cuanto se la reconoce: su contenido llega un momento después que el marco.
pub fn repasar(hs: &[HWND]) {
    cargar();
    let (o, b, e) = (OPACIDAD.load(Relaxed), borde(), esquinas());
    let mut v = MIRADAS.lock().unwrap();
    // con todo de fábrica no hay nada que poner
    if o == 100 && !b && e == 0 { v.clear(); return; }
    v.retain(|x| hs.iter().any(|h| h.0 as isize == x.0));
    for h in hs {
        let k = h.0 as isize;
        let i = v.iter().position(|x| x.0 == k).unwrap_or_else(|| { v.push((k, 0)); v.len() - 1 });
        if v[i].1 == RESUELTA { continue; }
        v[i].1 = match que_es(*h) {
            Some(si) => { if si { aplicar(*h, o, b, e); } RESUELTA }
            // unos diez segundos de espera, y se deja
            None => if v[i].1 >= 25 { RESUELTA } else { v[i].1 + 1 },
        };
    }
}
/// Al salir, la ventana queda como la hizo Microsoft.
pub fn desvestir(h: HWND) { if es_config(h) { aplicar(h, 100, false, 0); } }
