//! Las tareas que cada programa ofrece en su botón de la barra, como «Nueva ventana de incógnito» de Chrome.
//! Windows las guarda, por usuario, en la carpeta de destinos personalizados. De cada archivo se lee solo la
//! sección «Tareas»: las listas de sitios y de archivos recientes no se abren ni se muestran.
use crate::sistema::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::SystemTime;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::PropertiesSystem::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

#[derive(Clone, Debug, PartialEq)]
pub struct Tarea { pub titulo: String, pub exe: String, pub args: String, pub dir: String }

const TITULO: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xF29F85E0_4FF9_1068_AB91_08002B27B3D9), pid: 2 };
/// Así empieza cada acceso directo guardado: el tamaño de su cabecera y la clase «acceso directo».
const ACCESO: [u8; 20] = [0x4C, 0, 0, 0, 0x01, 0x14, 0x02, 0, 0, 0, 0, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x46];
/// Así termina cada sección.
const FIN: [u8; 4] = [0xAB, 0xFB, 0xBF, 0xBA];
const TOPE_ARCHIVO: u64 = 2 << 20;
const TOPE_ARCHIVOS: usize = 600;
const TOPE_TAREAS: usize = 10;

fn buscar(d: &[u8], q: &[u8]) -> Option<usize> { d.windows(q.len()).position(|w| w == q) }
/// Dónde empieza cada acceso directo de la sección «Tareas».
fn cortes(d: &[u8]) -> Vec<usize> {
    let mut v = vec![];
    // cabecera: versión, cuántas secciones y un campo sin uso
    let mut i = 12;
    while i + 8 <= d.len() {
        let fin = buscar(&d[i..], &FIN).map_or(d.len(), |n| i + n);
        // 0 es una lista con nombre propio, 1 una de las de Windows y 2 las tareas
        if u32::from_le_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]]) == 2 {
            let mut j = (i + 8).min(fin);
            while let Some(n) = buscar(&d[j..fin], &ACCESO) {
                v.push(j + n);
                if v.len() >= TOPE_TAREAS { return v; }
                j += n + ACCESO.len();
            }
        }
        i = fin + FIN.len();
    }
    v
}
/// Un texto del menú: sin saltos, corto, y con el «&» a salvo de volverse atajo.
fn limpio(t: &str) -> String { t.chars().filter(|c| !c.is_control()).take(70).collect::<String>().trim().replace('&', "&&") }
unsafe fn acceso(d: &[u8]) -> Option<Tarea> {
    let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
    let s = SHCreateMemStream(Some(d))?;
    l.cast::<IPersistStream>().ok()?.Load(&s).ok()?;
    let texto = |f: &dyn Fn(&mut [u16]) -> Result<()>| { let mut b = [0u16; 2048]; if f(&mut b).is_err() { return String::new(); } String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]) };
    let exe = texto(&|b| l.GetPath(b, std::ptr::null_mut(), 0));
    let mut titulo = l.cast::<IPropertyStore>().ok().and_then(|p| p.GetValue(&TITULO).ok()).filter(|v| !v.is_empty()).map(|v| v.to_string()).unwrap_or_default();
    // algunos programas guardan «@archivo,-número»: el texto está dentro de ese archivo
    if titulo.starts_with('@') { let (u, mut b) = (ws(&titulo), [0u16; 256]); titulo = if SHLoadIndirectString(PCWSTR(u.as_ptr()), &mut b, None).is_ok() { String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]) } else { String::new() }; }
    if titulo.trim().is_empty() { titulo = texto(&|b| l.GetDescription(b)); }
    let titulo = limpio(&titulo);
    (!exe.is_empty() && !titulo.is_empty()).then(|| Tarea { titulo, exe, args: texto(&|b| l.GetArguments(b)), dir: texto(&|b| l.GetWorkingDirectory(b)) })
}
fn leer_archivo(d: &[u8]) -> Vec<Tarea> { cortes(d).into_iter().filter_map(|i| unsafe { acceso(&d[i..]) }).collect() }

struct Archivo { cuando: Option<SystemTime>, largo: u64, tareas: Vec<Tarea> }
thread_local! { static VISTOS: RefCell<HashMap<PathBuf, Archivo>> = RefCell::default(); }
fn carpeta() -> Option<PathBuf> {
    #[cfg(feature = "volcar")]
    if let Some(d) = std::env::var_os("LH_TAREAS_EN") { return Some(d.into()); }
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("Microsoft\\Windows\\Recent\\CustomDestinations"))
}
/// Cómo llama Windows al archivo de un programa: una suma de comprobación de su nombre interno, en mayúsculas.
fn huella(app: &str) -> String {
    let mut c = u64::MAX;
    for b in app.to_uppercase().encode_utf16().flat_map(u16::to_le_bytes) {
        let mut v = (c ^ b as u64) & 0xFF;
        for _ in 0..8 { v = if v & 1 != 0 { (v >> 1) ^ 0x92C6_4265_D321_39A4 } else { v >> 1 }; }
        c = v ^ (c >> 8);
    }
    format!("{c:x}")
}
/// ¿La tarea abre ese mismo programa? Los instalados como paquete cambian de carpeta al actualizarse:
/// ahí basta con que la tarea lleve a su mismo paquete y que el archivo siga en su lugar.
fn suya(t: &Tarea, exe: &str, app: &str) -> bool {
    let o = t.exe.to_lowercase();
    if !exe.is_empty() && o == exe { return true; }
    let Some(f) = crate::ancla::familia(&o) else { return false };
    (crate::ancla::familia(exe).as_ref() == Some(&f) || app.split_once('!').is_some_and(|(p, _)| p == f)) && std::path::Path::new(&t.exe).exists()
}
/// Las tareas del programa con esa ruta (en minúsculas) y, si lo dice, ese nombre interno.
/// Solo cuentan las que abren ese mismo programa.
pub fn de(exe: &str, app: &str) -> Vec<Tarea> {
    let Some(lista) = carpeta().filter(|_| !exe.is_empty() || app.contains('!')).and_then(|d| std::fs::read_dir(d).ok()) else { return vec![] };
    let mut archivos: Vec<(PathBuf, Option<SystemTime>, u64)> = lista.flatten().take(TOPE_ARCHIVOS).filter_map(|e| {
        let p = e.path();
        if !p.extension().is_some_and(|x| x.eq_ignore_ascii_case("customDestinations-ms")) { return None; }
        let m = e.metadata().ok()?;
        (m.len() >= 32 && m.len() <= TOPE_ARCHIVO).then(|| (p, m.modified().ok(), m.len()))
    }).collect();
    // el más reciente manda si dos archivos traen la misma tarea
    archivos.sort_by(|a, b| b.1.cmp(&a.1));
    let mut v: Vec<Tarea> = vec![];
    VISTOS.with_borrow_mut(|m| {
        m.retain(|p, _| archivos.iter().any(|a| &a.0 == p));
        for (p, cuando, largo) in &archivos {
            let a = m.entry(p.clone()).or_insert_with(|| Archivo { cuando: None, largo: 0, tareas: vec![] });
            // solo se vuelve a leer el que cambió
            if a.cuando != *cuando || a.largo != *largo { *a = Archivo { cuando: *cuando, largo: *largo, tareas: std::fs::read(p).map(|d| leer_archivo(&d)).unwrap_or_default() }; }
        }
        // si la ventana dice quién es (cada perfil de Chrome tiene su nombre), valen las de su archivo
        let suyo = (!app.is_empty()).then(|| huella(app));
        for propias in [true, false] {
            for (p, ..) in &archivos {
                if propias && !p.file_stem().zip(suyo.as_ref()).is_some_and(|(f, s)| f.to_string_lossy().eq_ignore_ascii_case(s)) { continue; }
                for t in &m[p].tareas { if suya(t, exe, app) && !v.iter().any(|o| o.titulo == t.titulo) { v.push(t.clone()); } }
            }
            if !v.is_empty() { break; }
        }
    });
    v.truncate(TOPE_TAREAS);
    v
}
/// Abre la tarea: el mismo programa, con las opciones que él mismo dejó anotadas.
pub fn abrir(t: &Tarea) {
    let (e, a, d) = (ws(&t.exe), ws(&t.args), ws(&t.dir));
    unsafe { ShellExecuteW(None, w!("open"), PCWSTR(e.as_ptr()), PCWSTR(a.as_ptr()), if t.dir.is_empty() { PCWSTR::null() } else { PCWSTR(d.as_ptr()) }, SW_SHOWNORMAL); }
}

/// Para las pruebas: cuántas tareas tiene cada programa, sin mostrar a dónde llevan.
#[cfg(feature = "volcar")]
pub fn volcar(exe: Option<&str>) {
    let app = std::env::var("LH_TAREAS_APP").unwrap_or_default();
    unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
    match exe {
        Some(e) => for t in de(&e.to_lowercase(), &app) { eprintln!("«{}»  opciones: {}", t.titulo, t.args); },
        None => {
            // un programa cualquiera llena la memoria; de ahí se cuenta
            de("?", "");
            let mut n: HashMap<String, usize> = HashMap::new();
            VISTOS.with_borrow(|m| for a in m.values() { for t in &a.tareas { *n.entry(std::path::Path::new(&t.exe).file_name().map(|f| f.to_string_lossy().to_lowercase()).unwrap_or_default()).or_default() += 1; } });
            let mut v: Vec<_> = n.into_iter().collect();
            v.sort();
            eprintln!("{} archivos; tareas por programa: {v:?}", VISTOS.with_borrow(|m| m.len()));
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn seccion(tipo: u32, entradas: usize) -> Vec<u8> {
        let mut d = tipo.to_le_bytes().to_vec();
        if tipo == 0 { d.extend(2u16.to_le_bytes()); d.extend([b'a', 0, b'b', 0]); }
        d.extend((entradas as u32).to_le_bytes());
        for _ in 0..entradas { d.extend([0x01, 0x14, 0x02, 0, 0, 0, 0, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x46]); d.extend(ACCESO); d.extend([7; 40]); }
        d.extend(FIN);
        d
    }
    #[test]
    fn solo_la_seccion_de_tareas() {
        let mut d = [2u32.to_le_bytes(), 3u32.to_le_bytes(), 0u32.to_le_bytes()].concat();
        d.extend(seccion(0, 3));
        let antes = d.len();
        d.extend(seccion(2, 2));
        d.extend(seccion(1, 0));
        // las tres de la lista con nombre no cuentan; las dos tareas sí, cada una donde empieza su acceso
        assert_eq!(cortes(&d), vec![antes + 8 + 16, antes + 8 + 16 + 20 + 40 + 16]);
        assert!(cortes(&d[..10]).is_empty() && cortes(&[]).is_empty());
        // un archivo cortado a medias no rompe nada
        for n in 0..d.len() { let _ = cortes(&d[..n]); }
        let mut muchas = [2u32.to_le_bytes(), 1u32.to_le_bytes(), 0u32.to_le_bytes()].concat();
        muchas.extend(seccion(2, 40));
        assert_eq!(cortes(&muchas).len(), TOPE_TAREAS);
        assert_eq!(limpio("  Nueva\nventana & más  "), "Nuevaventana && más");
        // el archivo de Chrome se llama así en todos los Windows
        assert_eq!(huella("Chrome"), "5d696d521de238c3");
        assert_eq!(huella("chrome"), huella("CHROME"));
    }
}
