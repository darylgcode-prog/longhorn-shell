//! Cuidado del equipo: cuánto espacio queda, limpieza de archivos temporales, qué programas parten con Windows y la
//! energía. Nada se borra sin mostrar antes qué y cuánto, y lo que se desactiva se vuelve a activar con el mismo clic.
use crate::{explorador::tam, gfx::*, sistema::*};
use std::cell::RefCell;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Registry::*;

fn seco() -> bool { cfg!(feature = "volcar") && std::env::var_os("LH_SECO").is_some() }
fn viejo(t: Option<Instant>, ms: u64) -> bool { t.is_none_or(|t| t.elapsed() > Duration::from_millis(ms)) }
fn miles(n: u64) -> String { let s = n.to_string(); let mut o = String::new(); for (i, c) in s.chars().enumerate() { if i > 0 && (s.len() - i) % 3 == 0 { o.push('.'); } o.push(c); } o }
pub fn cuenta(n: u64, uno: &str, varios: &str) -> String { if n == 1 { format!("1 {uno}") } else { format!("{} {varios}", miles(n)) } }

/// Un escudo con su visto bueno.
pub fn icono(g: &G, x: f32, y: f32) {
    let p = |d: f32| [(x + 11.0, y + 1.5 + d), (x + 19.5 - d, y + 4.5 + d * 0.6), (x + 19.0 - d, y + 11.0), (x + 15.5 - d * 0.5, y + 17.0 - d * 0.5), (x + 11.0, y + 20.5 - d), (x + 6.5 + d * 0.5, y + 17.0 - d * 0.5), (x + 3.0 + d, y + 11.0), (x + 2.5 + d, y + 4.5 + d * 0.6)];
    g.poligono(&p(0.0), 0xFF1F5FC8);
    g.poligono(&p(1.6), 0xFF6CB8FF);
    g.linea(x + 7.2, y + 10.8, x + 10.2, y + 13.8, 0xFFFFFFFF, 2.0);
    g.linea(x + 10.2, y + 13.8, x + 15.2, y + 7.6, 0xFFFFFFFF, 2.0);
}

// ---------- cómo está el equipo ----------
pub struct Disco { pub letra: String, pub libre: u64, pub total: u64 }
pub fn discos() -> Vec<Disco> {
    use windows::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives};
    let m = unsafe { GetLogicalDrives() };
    (0..26u8).filter(|i| m >> i & 1 == 1).filter_map(|i| {
        let d = format!("{}:\\", (b'A' + i) as char);
        let w = ws(&d);
        unsafe {
            // solo los discos fijos del equipo
            if GetDriveTypeW(PCWSTR(w.as_ptr())) != 3 { return None; }
            let (mut libre, mut total) = (0u64, 0u64);
            GetDiskFreeSpaceExW(PCWSTR(w.as_ptr()), Some(&mut libre), Some(&mut total), None).ok()?;
            (total > 0).then(|| Disco { letra: d[..2].to_string(), libre, total })
        }
    }).collect()
}
/// (en uso, total)
pub fn memoria() -> (u64, u64) {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe { let _ = GlobalMemoryStatusEx(&mut m); }
    (m.ullTotalPhys.saturating_sub(m.ullAvailPhys), m.ullTotalPhys)
}
/// (cuánta queda de 0 a 1, enchufado)
pub fn bateria() -> Option<(f32, bool)> {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut p = SYSTEM_POWER_STATUS::default();
    (unsafe { GetSystemPowerStatus(&mut p).is_ok() } && p.BatteryFlag & 128 == 0 && p.BatteryLifePercent <= 100).then(|| (p.BatteryLifePercent as f32 / 100.0, p.ACLineStatus == 1))
}

// ---------- limpieza ----------
pub const CLASES: [(&str, &str); 3] = [
    ("Archivos temporales", "que dejaron los programas, con más de un día sin tocarse"),
    ("Informes de errores", "de programas que fallaron, con más de un día"),
    ("Papelera de reciclaje", "que borraste y todavía se pueden recuperar"),
];
#[derive(Clone, Copy, Default)]
pub struct Clase { pub bytes: u64, pub cuantos: u64, pub listo: bool }
struct Limpieza { c: [Clase; 3], marcadas: [bool; 3], medido: Option<Instant>, midiendo: bool, limpiando: bool, /** «Borrar» pide un segundo clic */ armado: Option<Instant>, ultimo: Option<String> }
// la papelera parte sin marcar: lo que hay ahí todavía se puede querer de vuelta
static L: Mutex<Limpieza> = Mutex::new(Limpieza { c: [Clase { bytes: 0, cuantos: 0, listo: false }; 3], marcadas: [true, true, false], medido: None, midiendo: false, limpiando: false, armado: None, ultimo: None });

/// En las pruebas se limpia una carpeta de mentira y la papelera ni se mira.
fn de_prueba() -> Option<PathBuf> { if cfg!(feature = "volcar") { std::env::var_os("LH_TEMP_EN").map(PathBuf::from) } else { None } }
fn raices(n: usize) -> Vec<PathBuf> {
    if let Some(p) = de_prueba() { return if n == 0 { vec![p] } else { vec![] }; }
    match n {
        0 => vec![std::env::temp_dir()],
        1 => std::env::var_os("LOCALAPPDATA").map(PathBuf::from).map(|l| vec![l.join("CrashDumps"), l.join("Microsoft\\Windows\\WER\\ReportArchive"), l.join("Microsoft\\Windows\\WER\\ReportQueue")]).unwrap_or_default(),
        _ => vec![],
    }
}
fn bajo(p: &Path) -> String { let mut t = p.to_string_lossy().to_lowercase().replace('/', "\\"); while t.ends_with('\\') { t.pop(); } t }
/// ¿`hijo` es `padre` o queda dentro de él?
fn dentro(hijo: &Path, padre: &Path) -> bool { let (h, p) = (bajo(hijo), bajo(padre)); h == p || h.starts_with(&format!("{p}\\")) }
/// Una carpeta donde se puede limpiar: existe, no es un disco entero y no contiene la carpeta personal, la de Windows ni
/// la de los programas (por si la variable de los temporales apuntara a un lugar que no corresponde).
fn segura(d: &Path) -> bool {
    let fuera = |v: &str| std::env::var_os(v).map(PathBuf::from).is_none_or(|x| !dentro(&x, d));
    d.is_absolute() && d.components().count() >= 3 && d.is_dir() && fuera("USERPROFILE") && fuera("SystemRoot") && fuera("ProgramFiles") && fuera("ProgramData")
}
/// Lo que se puede borrar bajo `d`: archivos (y después carpetas vacías) sin cambios desde `limite`. Los accesos a otras
/// carpetas no se siguen ni se tocan. Las carpetas quedan anotadas de adentro hacia afuera.
fn viejos(d: &Path, limite: SystemTime, v: &mut Vec<(PathBuf, u64)>, dirs: &mut Vec<PathBuf>, fondo: u32) {
    if fondo > 40 { return; }
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let Ok(m) = e.metadata() else { continue };
        let a = m.file_attributes();
        if a & 0x400 != 0 { continue; }
        let antiguo = m.modified().is_ok_and(|t| t < limite);
        if a & 0x10 != 0 { let p = e.path(); viejos(&p, limite, v, dirs, fondo + 1); if antiguo { dirs.push(p); } }
        else if antiguo { v.push((e.path(), m.len())); }
    }
}
fn limite() -> SystemTime { SystemTime::now() - Duration::from_secs(86_400) }
fn recoger(n: usize) -> (Vec<(PathBuf, u64)>, Vec<PathBuf>) {
    let (mut v, mut dirs) = (vec![], vec![]);
    for d in raices(n).iter().filter(|d| segura(d)) { viejos(d, limite(), &mut v, &mut dirs, 0); }
    (v, dirs)
}
/// (bytes, elementos)
fn papelera() -> (u64, u64) {
    use windows::Win32::UI::Shell::{SHQueryRecycleBinW, SHQUERYRBINFO};
    if de_prueba().is_some() { return (0, 0); }
    let mut i = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    if unsafe { SHQueryRecycleBinW(None, &mut i) }.is_err() { return (0, 0); }
    let (b, k) = (i.i64Size, i.i64NumItems);
    (b.max(0) as u64, k.max(0) as u64)
}
pub fn medir() {
    { let mut l = L.lock().unwrap(); if l.midiendo || l.limpiando { return; } l.midiendo = true; }
    std::thread::spawn(|| {
        let mut c = [Clase::default(); 3];
        for (n, x) in c.iter_mut().enumerate().take(2) { let v = recoger(n).0; *x = Clase { bytes: v.iter().map(|x| x.1).sum(), cuantos: v.len() as u64, listo: true }; }
        let (b, k) = papelera();
        c[2] = Clase { bytes: b, cuantos: k, listo: true };
        let mut l = L.lock().unwrap();
        let l = &mut *l;
        (l.c, l.medido, l.midiendo) = (c, Some(Instant::now()), false);
    });
}
/// Lo que hay para borrar de cada clase y cómo fue la última limpieza. Mientras se mira, se vuelve a medir cada tanto.
pub fn limpieza() -> ([Clase; 3], Option<String>) {
    let (c, u, toca) = { let l = L.lock().unwrap(); (l.c, l.ultimo.clone(), viejo(l.medido, 90_000)) };
    if toca { medir(); }
    (c, u)
}
pub fn marcada(n: usize) -> bool { L.lock().unwrap().marcadas.get(n).copied().unwrap_or(false) }
pub fn marcar(n: usize) { let mut l = L.lock().unwrap(); if let Some(m) = l.marcadas.get_mut(n) { *m = !*m; } l.armado = None; }
fn total(l: &Limpieza) -> (u64, u64) { (0..3).filter(|n| l.marcadas[*n]).fold((0, 0), |a, n| (a.0 + l.c[n].bytes, a.1 + l.c[n].cuantos)) }
fn armado(l: &Limpieza) -> bool { l.armado.is_some_and(|t| t.elapsed() < Duration::from_secs(8)) }
pub fn boton_limpiar(_: usize) -> &'static str { let l = L.lock().unwrap(); if l.limpiando { "Limpiando…" } else if armado(&l) { "¿Seguro?" } else { "Borrar" } }
pub fn titulo_borrar() -> String { let l = L.lock().unwrap(); if l.limpiando { "Limpiando…".into() } else { format!("Borrar lo marcado: {}", tam(total(&l).0)) } }
pub fn detalle_borrar() -> String {
    let l = L.lock().unwrap();
    let (b, k) = total(&l);
    if l.limpiando { "Puede tardar un momento".into() }
    else if !l.c.iter().all(|c| c.listo) { "Todavía estoy midiendo".into() }
    else if k == 0 { "No hay nada marcado para borrar".into() }
    else if armado(&l) { format!("Se van a borrar {} ({}) y no se pueden recuperar. Clic otra vez para confirmar", cuenta(k, "elemento", "elementos"), tam(b)) }
    else { format!("{}. Antes de borrar te pregunto si estás seguro", cuenta(k, "elemento", "elementos")) }
}
pub fn resumen_limpieza() -> String {
    let (c, _) = limpieza();
    let l = L.lock().unwrap();
    if c.iter().all(|c| c.listo) { format!("Se pueden liberar {} con lo que está marcado", tam(total(&l).0)) } else { "Midiendo cuánto se puede liberar…".into() }
}
/// El primer clic pregunta; el segundo borra lo marcado. Lo que esté en uso se queda donde está.
pub fn limpiar(_: usize) {
    let marcadas = {
        let mut l = L.lock().unwrap();
        if l.limpiando || !l.c.iter().all(|c| c.listo) || total(&l).1 == 0 { return; }
        if !armado(&l) { l.armado = Some(Instant::now()); return; }
        (l.armado, l.limpiando) = (None, true);
        l.marcadas
    };
    std::thread::spawn(move || {
        let (mut bytes, mut hechos, mut quedan, mut plan) = (0u64, 0u64, 0u64, String::new());
        for n in (0..2).filter(|n| marcadas[*n]) {
            let (v, dirs) = recoger(n);
            if seco() { plan += &format!("{n}: {} archivos, {} carpetas\n", v.len(), dirs.len()); continue; }
            for (p, t) in v { if std::fs::remove_file(&p).is_ok() { bytes += t; hechos += 1; } else { quedan += 1; } }
            // solo desaparecen las carpetas que quedaron vacías
            for p in dirs { let _ = std::fs::remove_dir(&p); }
        }
        if marcadas[2] && de_prueba().is_none() {
            let (b, k) = papelera();
            if seco() { plan += &format!("2: papelera, {k} elementos\n"); }
            // sin preguntar otra vez, sin ventana de avance y sin sonido: ya se confirmó aquí
            else if k > 0 && unsafe { windows::Win32::UI::Shell::SHEmptyRecycleBinW(None, None, 7) }.is_ok() { bytes += b; hechos += k; }
        }
        if seco() { guardar("seco.txt", &plan); }
        let mut l = L.lock().unwrap();
        let l = &mut *l;
        (l.limpiando, l.medido) = (false, None);
        l.ultimo = Some(if seco() { "Prueba: no se borró nada".into() } else { format!("Se liberaron {} ({}){}", tam(bytes), cuenta(hechos, "elemento", "elementos"), match quedan { 0 => String::new(), q => format!(". {} y se quedaron", cuenta(q, "estaba en uso", "estaban en uso")) }) });
    });
}
/// Escribe en un texto todo lo que se borraría, archivo por archivo, y lo abre en el Bloc de notas. No borra nada.
pub fn ver_lista(_: usize) {
    let marcadas = L.lock().unwrap().marcadas;
    std::thread::spawn(move || {
        let mut t = String::from("Esto es lo que se borraría con «Borrar lo marcado», en Cuidado del equipo.\r\nTodavía no se ha borrado nada.\r\n");
        for n in (0..2).filter(|n| marcadas[*n]) {
            let v = recoger(n).0;
            t += &format!("\r\n== {} ==\r\n{}, {}\r\n", CLASES[n].0, cuenta(v.len() as u64, "archivo", "archivos"), tam(v.iter().map(|x| x.1).sum()));
            for (p, b) in v.iter().take(4000) { t += &format!("{}\t{}\r\n", p.display(), tam(*b)); }
            if v.len() > 4000 { t += &format!("… y {} más\r\n", miles(v.len() as u64 - 4000)); }
        }
        if marcadas[2] { let (b, k) = papelera(); t += &format!("\r\n== {} ==\r\n{}, {}\r\n(Para ver qué hay dentro, abre la Papelera)\r\n", CLASES[2].0, cuenta(k, "elemento", "elementos"), tam(b)); }
        guardar("limpieza.txt", &t);
        if !seco() { crate::marco::lanzar(&format!("--bloc \"{}\"", carpeta().join("limpieza.txt").display())); }
    });
}

// ---------- programas que parten con Windows ----------
#[derive(Clone, Default)]
pub struct Arranque { pub nombre: String, pub detalle: String, icono: String, pub activo: bool, /** se cambia sin permiso de administrador */ pub mio: bool, clave: String, carpeta: bool }
thread_local! { static ARR: RefCell<(Vec<Arranque>, Option<Instant>)> = RefCell::default(); }
const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
/// Aquí anota Windows lo que se desactiva en Configuración > Aplicaciones > Inicio y en el Administrador de tareas.
const APROBADAS: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\";
fn inventados() -> bool { cfg!(feature = "volcar") && std::env::var_os("LH_ARRANQUE_FALSO").is_some() }

unsafe fn valores(raiz: HKEY, clave: &str, vista: REG_SAM_FLAGS) -> Vec<(String, Vec<u8>)> {
    let (mut k, mut o) = (HKEY::default(), vec![]);
    if RegOpenKeyExW(raiz, PCWSTR(ws(clave).as_ptr()), None, KEY_READ | vista, &mut k).is_err() { return o; }
    for i in 0..500 {
        let (mut n, mut nn) = ([0u16; 512], 512u32);
        let (mut d, mut dn) = (vec![0u8; 8192], 8192u32);
        let r = RegEnumValueW(k, i, Some(PWSTR(n.as_mut_ptr())), &mut nn, None, None, Some(d.as_mut_ptr()), Some(&mut dn));
        if r == ERROR_MORE_DATA { continue; }
        if r.is_err() { break; }
        d.truncate(dn as usize);
        o.push((String::from_utf16_lossy(&n[..nn as usize]), d));
    }
    let _ = RegCloseKey(k);
    o
}
fn texto(d: &[u8]) -> String { String::from_utf16_lossy(&d.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<u16>>()).trim_end_matches('\0').trim().to_string() }
/// Lo desactivado queda anotado con un número impar; lo que no está anotado, parte.
fn apagados(raiz: HKEY, cual: &str) -> Vec<String> { unsafe { valores(raiz, &format!("{APROBADAS}{cual}"), KEY_WOW64_64KEY) }.into_iter().filter(|(_, d)| d.first().is_some_and(|b| b & 1 == 1)).map(|(n, _)| n.to_lowercase()).collect() }
fn detalle(que: &str, mio: bool, activo: bool) -> String { format!("{que}  ·  {}{}", if mio { "solo en tu cuenta" } else { "para todos los usuarios" }, if activo { "" } else { "  ·  desactivado" }) }
fn leer_arranque() -> Vec<Arranque> {
    use windows::Win32::UI::Shell::{FOLDERID_CommonStartup, FOLDERID_Startup};
    if inventados() {
        return [("Mensajero de ejemplo", "mensajero.exe", true, true), ("Música de ejemplo", "musica.exe", false, true), ("Controlador de sonido", "sonido.exe", true, false), ("Nube de ejemplo", "Acceso directo en la carpeta Inicio", true, true)]
            .into_iter().map(|(n, q, activo, mio)| Arranque { nombre: n.into(), detalle: detalle(q, mio, activo), activo, mio, clave: n.into(), ..Default::default() }).collect();
    }
    let mut v = vec![];
    for (raiz, vista, cual, mio) in [(HKEY_CURRENT_USER, KEY_WOW64_64KEY, "Run", true), (HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY, "Run", false), (HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY, "Run32", false)] {
        let no = apagados(raiz, cual);
        for (n, d) in unsafe { valores(raiz, RUN, vista) } {
            // el de Longhorn tiene su propio interruptor en «Escritorio y barra»
            if n.is_empty() || n == "LonghornShell" { continue; }
            let orden = crate::ejecutar::expandir(&texto(&d));
            if orden.is_empty() { continue; }
            let prog = crate::ajustes::partir_orden(&orden).0;
            let archivo = Path::new(&prog).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
            let activo = !no.contains(&n.to_lowercase());
            v.push(Arranque { detalle: detalle(&archivo, mio, activo), nombre: n.clone(), icono: prog, activo, mio, clave: n, carpeta: false });
        }
    }
    for (id, raiz, mio) in [(&FOLDERID_Startup, HKEY_CURRENT_USER, true), (&FOLDERID_CommonStartup, HKEY_LOCAL_MACHINE, false)] {
        let Some(d) = crate::explorador::conocida(id) else { continue };
        let no = apagados(raiz, "StartupFolder");
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if n.eq_ignore_ascii_case("desktop.ini") || e.file_type().is_ok_and(|t| t.is_dir()) { continue; }
            let activo = !no.contains(&n.to_lowercase());
            v.push(Arranque { nombre: Path::new(&n).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(), detalle: detalle("Acceso directo en la carpeta Inicio", mio, activo), icono: e.path().display().to_string(), activo, mio, clave: n, carpeta: true });
        }
    }
    v.sort_by_key(|a| a.nombre.to_lowercase());
    v
}
pub fn arranque() -> Vec<Arranque> {
    if ARR.with_borrow(|a| viejo(a.1, 5000)) { let v = leer_arranque(); ARR.with_borrow_mut(|a| *a = (v, Some(Instant::now()))); }
    ARR.with_borrow(|a| a.0.clone())
}
pub fn resumen_arranque() -> String {
    let v = arranque();
    let no = v.iter().filter(|a| !a.activo).count() as u64;
    format!("{}{}", match v.len() as u64 - no { 0 => "Ninguno parte con Windows".to_string(), 1 => "1 parte con Windows".into(), n => format!("{n} parten con Windows") }, match no { 0 => String::new(), 1 => "; 1 desactivado".into(), n => format!("; {n} desactivados") })
}
pub fn icono_arranque(n: usize) -> Option<String> { ARR.with_borrow(|a| a.0.get(n).map(|x| x.icono.clone())) }
pub fn arranca(n: usize) -> bool { ARR.with_borrow(|a| a.0.get(n).is_some_and(|x| x.activo)) }
/// Lo que vale para todos los usuarios pide permiso de administrador: eso se cambia en el Administrador de tareas.
pub fn en_tareas(_: usize) { if !seco() { abrir("taskmgr.exe", "/0 /startup"); } }
/// Activa o desactiva: el programa sigue instalado y su entrada queda donde estaba; solo se anota si parte o no.
pub fn alternar(n: usize) {
    let Some(a) = ARR.with_borrow(|x| x.0.get(n).cloned()) else { return };
    if !a.mio { return en_tareas(n); }
    let si = !a.activo;
    let cual = if a.carpeta { "StartupFolder" } else { "Run" };
    if seco() || inventados() {
        guardar("seco.txt", &format!("{cual}\n{}\n{}", a.clave, if si { "activar" } else { "desactivar" }));
        // en la prueba el cambio solo se ve en la pantalla, y se queda un rato
        ARR.with_borrow_mut(|x| { if let Some(q) = x.0.get_mut(n) { q.activo = si; q.detalle = if si { q.detalle.replace("  ·  desactivado", "") } else { format!("{}  ·  desactivado", q.detalle) }; } x.1 = Some(Instant::now() + Duration::from_secs(3600)); });
        return;
    }
    let mut d = [0u8; 12];
    d[0] = if si { 2 } else { 3 };
    // al desactivar se anota cuándo, como hace Windows
    if !si { let t = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |t| t.as_nanos() / 100) as u64 + 116_444_736_000_000_000; d[4..].copy_from_slice(&t.to_le_bytes()); }
    let (k, v) = (ws(&format!("{APROBADAS}{cual}")), ws(&a.clave));
    unsafe { let _ = RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(v.as_ptr()), REG_BINARY.0, Some(d.as_ptr() as *const _), 12); }
    ARR.with_borrow_mut(|x| x.1 = None);
}

// ---------- energía ----------
#[derive(Clone)]
pub struct Plan { g: GUID, pub nombre: String, pub detalle: &'static str, pub activo: bool }
type Lee = unsafe extern "system" fn(*mut GUID) -> u32;
type Pone = unsafe extern "system" fn(*const GUID) -> u32;
thread_local! {
    static PLANES: RefCell<(Vec<Plan>, Option<Instant>)> = RefCell::default();
    static MODO: RefCell<(Option<usize>, Option<Instant>)> = RefCell::default();
    /// El «modo de energía» de Windows 10 y 11 no está en las funciones de siempre: se busca por su nombre, y si este
    /// Windows no lo trae, esa parte no se muestra.
    static CAPA: Option<(Lee, Pone)> = unsafe {
        use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
        LoadLibraryW(w!("powrprof.dll")).ok().and_then(|h| Some((std::mem::transmute::<_, Lee>(GetProcAddress(h, s!("PowerGetEffectiveOverlayScheme"))?), std::mem::transmute::<_, Pone>(GetProcAddress(h, s!("PowerSetActiveOverlayScheme"))?))))
    };
}
const CAPAS: [GUID; 3] = [GUID::from_u128(0x961cc777_2547_4f9d_8174_7d86181b8a7a), GUID::from_u128(0), GUID::from_u128(0xded574b5_45a0_4f42_8737_46345c09c238)];
pub const MODOS: [(&str, &str); 3] = [("Mejor eficiencia", "La batería dura más; el equipo va algo más lento"), ("Equilibrado", "Lo recomendado para todos los días"), ("Mejor rendimiento", "Más rápido; gasta más batería y puede calentar más")];
fn leer_planes() -> Vec<Plan> {
    use windows::Win32::System::Power::*;
    unsafe {
        let mut act: *mut GUID = std::ptr::null_mut();
        let activo = if PowerGetActiveScheme(None, &mut act).is_ok() && !act.is_null() { let g = *act; let _ = LocalFree(Some(HLOCAL(act as *mut _))); Some(g) } else { None };
        let mut v = vec![];
        for i in 0..32 {
            let (mut g, mut n) = (GUID::from_u128(0), size_of::<GUID>() as u32);
            if PowerEnumerate(None, None, None, ACCESS_SCHEME, i, Some(&mut g as *mut _ as *mut u8), &mut n).is_err() { break; }
            let (mut b, mut t) = ([0u16; 256], 512u32);
            if PowerReadFriendlyName(None, Some(&g), None, None, Some(b.as_mut_ptr() as *mut u8), &mut t).is_err() { continue; }
            let nombre = String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]);
            if nombre.is_empty() { continue; }
            let detalle = match g.data1 { 0x381b4222 => "Rinde cuando hace falta y ahorra cuando no", 0x8c5e7fda => "Más rápido; gasta más energía", 0xa1841308 => "Baja el rendimiento para que la batería dure", 0xe9a42b02 => "Todo el rendimiento, sin ningún ahorro", _ => "" };
            v.push(Plan { activo: Some(g) == activo, g, nombre, detalle });
        }
        v
    }
}
pub fn planes() -> Vec<Plan> {
    if PLANES.with_borrow(|p| viejo(p.1, 3000)) { let v = leer_planes(); PLANES.with_borrow_mut(|p| *p = (v, Some(Instant::now()))); }
    PLANES.with_borrow(|p| p.0.clone())
}
pub fn es_plan(n: usize) -> bool { PLANES.with_borrow(|p| p.0.get(n).is_some_and(|x| x.activo)) }
pub fn poner_plan(n: usize) {
    let Some(g) = PLANES.with_borrow(|p| p.0.get(n).map(|x| x.g)) else { return };
    if seco() { return guardar("seco.txt", &format!("plan {g:?}")); }
    unsafe { let _ = windows::Win32::System::Power::PowerSetActiveScheme(None, Some(&g)); }
    PLANES.with_borrow_mut(|p| p.1 = None);
    MODO.with_borrow_mut(|m| m.1 = None);
}
/// El modo de energía puesto ahora: 0 eficiencia, 1 equilibrado, 2 rendimiento, 3 otro. None si este Windows no lo tiene.
pub fn modo() -> Option<usize> {
    if MODO.with_borrow(|m| viejo(m.1, 2000)) {
        let v = CAPA.with(|c| *c).and_then(|(lee, _)| { let mut g = GUID::from_u128(0); (unsafe { lee(&mut g) } == 0).then(|| CAPAS.iter().position(|c| *c == g).unwrap_or(3)) });
        MODO.with_borrow_mut(|m| *m = (v, Some(Instant::now())));
    }
    MODO.with_borrow(|m| m.0)
}
pub fn es_modo(n: usize) -> bool { modo() == Some(n) }
pub fn poner_modo(n: usize) {
    let (Some((_, pone)), Some(g)) = (CAPA.with(|c| *c), CAPAS.get(n)) else { return };
    if seco() { return guardar("seco.txt", &format!("modo {n}")); }
    unsafe { pone(g); }
    MODO.with_borrow_mut(|m| m.1 = None);
}
pub fn resumen_energia() -> String {
    let plan = planes().into_iter().find(|p| p.activo).map(|p| p.nombre);
    let modo = modo().and_then(|m| MODOS.get(m)).map(|m| m.0.to_lowercase());
    match (plan, modo) { (Some(p), Some(m)) => format!("Plan {p}, en modo de {m}"), (Some(p), None) => format!("Plan {p}"), (None, Some(m)) => format!("En modo de {m}"), _ => "Planes y modo de energía".into() }
}

/// Solo para pruebas: cuenta lo que hay de verdad, sin nombres, y no cambia nada.
#[cfg(feature = "volcar")]
pub fn volcar() {
    let d = discos();
    eprintln!("discos: {}; memoria en uso {:.0}%; batería {:?}", d.len(), { let (u, t) = memoria(); u as f64 * 100.0 / t.max(1) as f64 }, bateria().map(|b| ((b.0 * 100.0).round(), b.1)));
    let ya = Instant::now();
    for n in 0..2 { let (v, dirs) = recoger(n); eprintln!("{}: {} archivos ({}), {} carpetas viejas; raíces seguras {}/{}", CLASES[n].0, v.len(), tam(v.iter().map(|x| x.1).sum()), dirs.len(), raices(n).iter().filter(|d| segura(d)).count(), raices(n).len()); }
    let (b, k) = papelera();
    eprintln!("papelera: {k} elementos ({}); medir tardó {} ms", tam(b), ya.elapsed().as_millis());
    let a = arranque();
    eprintln!("arranque: {} ({} activos, {} cambiables aquí, {} de carpeta, {} con icono)", a.len(), a.iter().filter(|x| x.activo).count(), a.iter().filter(|x| x.mio).count(), a.iter().filter(|x| x.carpeta).count(), a.iter().filter(|x| !x.icono.is_empty() && Path::new(&x.icono).exists()).count());
    let p = planes();
    eprintln!("planes: {} ({} en uso, {} con detalle); modo de energía: {:?}", p.len(), p.iter().filter(|x| x.activo).count(), p.iter().filter(|x| !x.detalle.is_empty()).count(), modo());
}
/// Solo para pruebas: los iconos nuevos del menú Inicio, en grande, sobre claro y sobre oscuro.
#[cfg(feature = "volcar")]
pub fn volcar_iconos(ruta: &str) {
    let (w, a, s) = (560, 240, 4.0);
    let mut b = vec![0xFFF4F7FCu32; (w * a) as usize];
    {
        let g = G::en_memoria(b.as_mut_ptr(), w, a, s);
        g.rect(r(0.0, 30.0, 140.0, 30.0), 0xFF16304E);
        let v: [fn(&G, f32, f32); 5] = [crate::buscador::icono, crate::musica::icono, icono, |g, x, y| crate::diseno::icono_menu(g, 9, x, y), |g, x, y| crate::diseno::icono_menu(g, 10, x, y)];
        crate::tema::con_piel(crate::tema::Piel::Vidrio, || for (i, f) in v.iter().enumerate() { for k in 0..2 { f(&g, 4.0 + i as f32 * 27.0, 4.0 + k as f32 * 30.0); } });
    }
    let _ = std::fs::write(ruta, unsafe { std::slice::from_raw_parts(b.as_ptr() as *const u8, b.len() * 4) });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn solo_lo_viejo_y_solo_adentro() {
        assert!(dentro(Path::new("C:\\Users\\Ana\\AppData"), Path::new("c:\\users\\ana\\")) && dentro(Path::new("C:\\Users\\Ana"), Path::new("C:\\Users\\Ana")));
        assert!(!dentro(Path::new("C:\\Users\\Anabel"), Path::new("C:\\Users\\Ana")) && !dentro(Path::new("C:\\Users"), Path::new("C:\\Users\\Ana")));
        // ni un disco entero, ni una carpeta que contenga la personal o la de Windows
        assert!(!segura(Path::new("C:\\")) && !segura(Path::new("C:\\Users")) && !segura(Path::new("relativa\\temp")) && !segura(Path::new("C:\\no existe lh\\temp")));
        if let Some(w) = std::env::var_os("SystemRoot") { assert!(!segura(Path::new(&w))); }
        let d = std::env::temp_dir().join(format!("lh_cuidado_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("vieja\\adentro")).unwrap();
        std::fs::create_dir_all(d.join("nueva")).unwrap();
        assert!(segura(&d));
        let ayer = SystemTime::now() - Duration::from_secs(3 * 86_400);
        let poner = |p: &Path, viejo: bool| { std::fs::write(p, b"12345").unwrap(); if viejo { std::fs::File::options().write(true).open(p).unwrap().set_modified(ayer).unwrap(); } };
        poner(&d.join("viejo.tmp"), true);
        poner(&d.join("nuevo.tmp"), false);
        poner(&d.join("vieja\\adentro\\resto.log"), true);
        poner(&d.join("nueva\\en_uso.dat"), false);
        let (mut v, mut dirs) = (vec![], vec![]);
        viejos(&d, limite(), &mut v, &mut dirs, 0);
        let mut n: Vec<String> = v.iter().map(|x| x.0.file_name().unwrap().to_string_lossy().into_owned()).collect();
        n.sort();
        assert_eq!(n, ["resto.log", "viejo.tmp"]);
        assert_eq!(v.iter().map(|x| x.1).sum::<u64>(), 10);
        // las carpetas recién creadas no entran, aunque sus archivos sean viejos
        assert!(dirs.is_empty());
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(cuenta(1, "archivo", "archivos"), "1 archivo");
        assert_eq!(cuenta(12345, "archivo", "archivos"), "12.345 archivos");
        assert_eq!(texto(&[0x41, 0, 0x42, 0, 0, 0]), "AB");
    }
}
