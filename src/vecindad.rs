//! La red de la casa o la oficina: unidades de red, ubicaciones guardadas, equipos y sus carpetas compartidas.
//! Las contraseñas las pide Windows en su propia ventana: por aquí no pasan.
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::NetworkManagement::WNet::*;
use windows::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_USER};
use crate::archivos::Lugar;
use crate::sistema::ws;

/// Llegó cuánto le cabe a una unidad de red: la ventana vuelve a leer sus unidades.
pub const WM_RED: u32 = WM_USER + 48;

/// Clases de sitio, en el orden en que se muestran.
pub const UNIDAD: u8 = 1;
/// Una unidad de red que Windows recuerda pero no tiene conectada.
pub const SUELTA: u8 = 2;
pub const UBICACION: u8 = 3;
pub const EQUIPO: u8 = 4;
pub const COMPARTIDA: u8 = 5;

#[derive(Clone)]
pub struct Sitio { pub nombre: String, pub ruta: String, pub clase: u8 }
pub struct Unidad { pub letra: String, pub remoto: String, pub conectada: bool }

impl Unidad {
    /// Como la llama Windows: «fotos (\\servidor) (Z:)».
    pub fn rotulo(&self) -> String {
        match partes(&self.remoto) { Some((s, c)) if !c.is_empty() => format!("{c} (\\\\{s}) ({})", self.letra), _ => format!("Red ({})", self.letra) }
    }
    /// Por dónde se entra: su letra si está conectada; si no, su dirección, que al abrirla la vuelve a conectar.
    pub fn ruta(&self) -> PathBuf { if self.conectada || self.remoto.is_empty() { format!("{}\\", self.letra).into() } else { self.remoto.clone().into() } }
    pub fn clase(&self) -> u8 { if self.conectada { UNIDAD } else { SUELTA } }
}

/// «\\servidor\carpeta\…» → (servidor, carpeta). La carpeta viene vacía si solo se nombra el equipo.
pub fn partes(t: &str) -> Option<(&str, &str)> {
    let t = t.strip_prefix("\\\\")?;
    if t.starts_with(['?', '.']) { return None; }
    let mut p = t.split('\\').filter(|x| !x.is_empty());
    let s = p.next()?;
    Some((s, p.next().unwrap_or("")))
}
/// ¿Está en la red? Se sabe sin salir a preguntarle a nadie.
pub fn es_red(p: &Path) -> bool {
    let t = p.to_string_lossy();
    if partes(&t).is_some() { return true; }
    if falsa() { return t.starts_with("Y:"); }
    t.as_bytes().get(1) == Some(&b':') && unsafe { GetDriveTypeW(PCWSTR(ws(&format!("{}\\", &t[..2])).as_ptr())) } == 4
}
/// Datos inventados para ver el dibujo sin tocar la red de nadie (y sin mostrar los discos de verdad).
pub fn falsa() -> bool { cfg!(feature = "volcar") && std::env::var_os("LH_RED_FALSA").is_some() }

fn cadena(p: PWSTR) -> String { if p.is_null() { String::new() } else { unsafe { p.to_string().unwrap_or_default() } } }
/// (nombre local, nombre remoto) de lo que hay dentro de `en`; sin él, según el `alcance`.
fn enumerar(alcance: NET_RESOURCE_SCOPE, en: Option<&NETRESOURCEW>) -> std::result::Result<Vec<(String, String)>, u32> {
    unsafe {
        let mut h = HANDLE::default();
        let n = WNetOpenEnumW(alcance, RESOURCETYPE_DISK, WNET_OPEN_ENUM_USAGE(0), en.map(|x| x as *const _), &mut h);
        if n != NO_ERROR { return Err(n.0); }
        let mut v = vec![];
        // u64 para que quede alineado como pide la estructura
        let mut b = vec![0u64; 4096];
        loop {
            let (mut cuantos, mut t) = (u32::MAX, (b.len() * 8) as u32);
            if WNetEnumResourceW(h, &mut cuantos, b.as_mut_ptr() as *mut _, &mut t) != NO_ERROR { break; }
            for x in std::slice::from_raw_parts(b.as_ptr() as *const NETRESOURCEW, cuantos as usize) { v.push((cadena(x.lpLocalName), cadena(x.lpRemoteName))); }
        }
        let _ = WNetCloseEnum(h);
        Ok(v)
    }
}
/// A dónde apunta una letra de red («Z:»). Windows lo tiene anotado: no sale a la red.
fn remoto(letra: &str) -> String {
    let (mut b, mut n) = ([0u16; 600], 600u32);
    let u = ws(letra);
    unsafe { let _ = WNetGetConnectionW(PCWSTR(u.as_ptr()), Some(PWSTR(b.as_mut_ptr())), &mut n); }
    String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)])
}
/// Las unidades de red: las conectadas y las que Windows recuerda pero no logró conectar.
pub fn unidades() -> Vec<Unidad> {
    if falsa() { return vec![Unidad { letra: "Y:".into(), remoto: "\\\\localhost\\Fotos".into(), conectada: true }, Unidad { letra: "Z:".into(), remoto: "\\\\localhost\\Respaldo".into(), conectada: false }]; }
    let m = unsafe { GetLogicalDrives() };
    let mut v: Vec<Unidad> = (0..26u8).filter(|i| m & (1 << i) != 0).map(|i| format!("{}:", (b'A' + i) as char))
        .filter(|l| unsafe { GetDriveTypeW(PCWSTR(ws(&format!("{l}\\")).as_ptr())) } == 4)
        .map(|l| Unidad { remoto: remoto(&l), letra: l, conectada: true }).collect();
    for (l, r) in enumerar(RESOURCE_REMEMBERED, None).unwrap_or_default() {
        if l.len() == 2 && !v.iter().any(|u| u.letra.eq_ignore_ascii_case(&l)) { v.push(Unidad { letra: l.to_uppercase(), remoto: r, conectada: false }); }
    }
    v
}
/// Las «ubicaciones de red» guardadas en Windows que llevan a una carpeta. Hay que tener COM andando.
pub fn ubicaciones() -> Vec<Sitio> {
    if falsa() { return vec![Sitio { nombre: "Música del salón".into(), ruta: "\\\\localhost\\Musica".into(), clase: UBICACION }]; }
    let Some(d) = crate::explorador::conocida(&FOLDERID_NetHood) else { return vec![] };
    let Ok(l) = std::fs::read_dir(d) else { return vec![] };
    l.flatten().filter_map(|e| {
        let p = e.path();
        // cada ubicación es una carpetita con su acceso directo adentro
        let (acc, n) = if p.is_dir() { (p.join("target.lnk"), p.file_name()?) } else if crate::imagenes::ext(&p) == "lnk" { (p.clone(), p.file_stem()?) } else { return None };
        let r = crate::ancla::acceso(&acc)?.0.to_string_lossy().into_owned();
        // las que llevan a un sitio web o FTP no son carpetas: esas se quedan en el Explorador de Windows
        if r.is_empty() { return None; }
        Some(Sitio { nombre: n.to_string_lossy().into_owned(), ruta: r, clase: UBICACION })
    }).collect()
}
unsafe fn texto(i: &IShellItem, s: SIGDN) -> Option<String> {
    let p = i.GetDisplayName(s).ok()?;
    let t = p.to_string().ok();
    CoTaskMemFree(Some(p.0 as *const _));
    t
}
/// Los equipos que Windows ve en la red, los mismos de su carpeta «Red». Puede tardar unos segundos; hay que tener COM andando.
pub fn equipos() -> Vec<Sitio> {
    if falsa() { return vec![Sitio { nombre: "PC-SALA".into(), ruta: "\\\\localhost".into(), clase: EQUIPO }, Sitio { nombre: "PORTATIL".into(), ruta: "\\\\127.0.0.1".into(), clase: EQUIPO }]; }
    unsafe fn ver() -> Result<Vec<Sitio>> {
        let c: IShellItem = SHGetKnownFolderItem(&FOLDERID_NetworkFolder, KF_FLAG_DEFAULT, None)?;
        let en: IEnumShellItems = c.BindToHandler(None, &BHID_EnumItems)?;
        let mut v: Vec<Sitio> = vec![];
        loop {
            let (mut a, mut n) = ([None], 0);
            if en.Next(&mut a, Some(&mut n)).is_err() || n == 0 { break; }
            let Some(i) = a[0].take() else { continue };
            let (Some(nm), Some(r)) = (texto(&i, SIGDN_NORMALDISPLAY), texto(&i, SIGDN_DESKTOPABSOLUTEPARSING)) else { continue };
            // impresoras, televisores y demás aparatos no guardan carpetas: solo cuentan los que se abren como «\\equipo»
            if partes(&r).is_some_and(|p| p.1.is_empty()) && !v.iter().any(|x| x.ruta.eq_ignore_ascii_case(&r)) { v.push(Sitio { nombre: nm, ruta: r, clase: EQUIPO }); }
        }
        Ok(v)
    }
    unsafe { ver() }.unwrap_or_default()
}
/// Las carpetas que comparte un equipo («\\servidor»). Las ocultas, que terminan en $, no se muestran.
pub fn compartidas(equipo: &str) -> std::result::Result<Vec<Sitio>, u32> {
    // el segundo equipo inventado pide identificarse, para ver ese aviso
    if falsa() && equipo.ends_with(".1") { return Err(1326); }
    if falsa() { return Ok(["Fotos", "Películas", "Respaldo"].iter().map(|c| Sitio { nombre: c.to_string(), ruta: format!("{equipo}\\{c}"), clase: COMPARTIDA }).collect()); }
    let mut u = ws(equipo);
    // 2 y 2: es un servidor y se le pide lo que contiene
    let nr = NETRESOURCEW { dwScope: RESOURCE_GLOBALNET, dwType: RESOURCETYPE_DISK, dwDisplayType: 2, dwUsage: 2, lpRemoteName: PWSTR(u.as_mut_ptr()), ..Default::default() };
    Ok(enumerar(RESOURCE_GLOBALNET, Some(&nr))?.into_iter().filter_map(|(_, r)| {
        let c = partes(&r)?.1.to_string();
        (!c.is_empty() && !c.ends_with('$')).then(|| Sitio { nombre: c, ruta: r, clase: COMPARTIDA })
    }).collect())
}
/// Lo que está a mano sin buscar: las unidades de red, las ubicaciones guardadas y los equipos a los que ya se entró.
pub fn cercanos() -> Vec<Sitio> {
    let mut v: Vec<Sitio> = unidades().into_iter().map(|u| Sitio { nombre: u.rotulo(), ruta: u.ruta().to_string_lossy().into_owned(), clase: u.clase() }).collect();
    v.extend(ubicaciones());
    v.extend(recordados());
    v
}

/// Dónde se anotan los equipos a los que se entró desde Longhorn, el más nuevo primero.
const NOTA: &str = "red.txt";
/// La nota con un equipo más; `None` si ya estaba o si eso no es un equipo.
fn con(nota: &str, ruta: &str) -> Option<String> {
    let e = format!("\\\\{}", partes(ruta)?.0);
    if nota.lines().any(|l| l.eq_ignore_ascii_case(&e)) { return None; }
    Some(std::iter::once(e.as_str()).chain(nota.lines()).take(30).collect::<Vec<_>>().join("\n"))
}
/// La nota sin ese equipo.
fn sin(nota: &str, ruta: &str) -> String { nota.lines().filter(|l| !l.eq_ignore_ascii_case(ruta)).collect::<Vec<_>>().join("\n") }
fn de_nota(nota: &str) -> Vec<Sitio> {
    nota.lines().filter(|l| partes(l).is_some_and(|p| p.1.is_empty())).map(|l| Sitio { nombre: l.trim_start_matches('\\').to_string(), ruta: l.to_string(), clase: EQUIPO }).collect()
}
/// Los equipos a los que ya se entró. Con la red marcada como pública, o por una VPN, Windows no los busca: así quedan a mano igual.
pub fn recordados() -> Vec<Sitio> { de_nota(&crate::sistema::leer(NOTA).unwrap_or_default()) }
pub fn recordado(ruta: &str) -> bool { recordados().iter().any(|x| x.ruta.eq_ignore_ascii_case(ruta)) }
/// Anota el equipo de una dirección a la que se pudo entrar.
pub fn recordar(ruta: &str) {
    if falsa() { return; }
    if let Some(t) = con(&crate::sistema::leer(NOTA).unwrap_or_default(), ruta) { crate::sistema::guardar(NOTA, &t); }
}
pub fn olvidar(ruta: &str) { crate::sistema::guardar(NOTA, &sin(&crate::sistema::leer(NOTA).unwrap_or_default(), ruta)); }

struct Cabe { raiz: String, total: u64, libre: u64, visto: Option<Instant>, pidiendo: bool }
static ESPACIO: Mutex<Vec<Cabe>> = Mutex::new(Vec::new());
/// Cuánto le cabe a una unidad de red (total, libre). Preguntarlo puede tardar: se averigua aparte y, si cambió, se avisa a la ventana con `WM_RED`.
pub fn espacio(h: HWND, raiz: &str) -> (u64, u64) {
    if falsa() { return (4_000_000_000_000, 1_250_000_000_000); }
    let mut e = ESPACIO.lock().unwrap();
    let i = e.iter().position(|x| x.raiz == raiz).unwrap_or_else(|| { e.push(Cabe { raiz: raiz.into(), total: 0, libre: 0, visto: None, pidiendo: false }); e.len() - 1 });
    let c = &mut e[i];
    if !c.pidiendo && c.visto.map_or(true, |t| t.elapsed().as_secs() >= 30) {
        c.pidiendo = true;
        let (hh, raiz) = (h.0 as isize, raiz.to_string());
        std::thread::spawn(move || {
            let (mut l, mut t) = (0u64, 0u64);
            let u = ws(&raiz);
            unsafe { let _ = GetDiskFreeSpaceExW(PCWSTR(u.as_ptr()), Some(&mut l), Some(&mut t), None); }
            let mut e = ESPACIO.lock().unwrap();
            let Some(c) = e.iter_mut().find(|x| x.raiz == raiz) else { return };
            let cambio = (c.total, c.libre) != (t, l);
            (c.total, c.libre, c.visto, c.pidiendo) = (t, l, Some(Instant::now()), false);
            drop(e);
            if cambio { unsafe { let _ = PostMessageW(Some(HWND(hh as *mut _)), WM_RED, WPARAM(0), LPARAM(0)); } }
        });
    }
    (c.total, c.libre)
}

/// Qué hay que conectar para poder entrar a un lugar de la red: su carpeta compartida, o el equipo mismo.
pub fn llave_de(l: &Lugar) -> Option<String> {
    match l {
        Lugar::Red(s) if !s.is_empty() => Some(format!("{s}\\IPC$")),
        Lugar::Dir(p) => {
            let t = p.to_string_lossy();
            match partes(&t) {
                Some((s, c)) if !c.is_empty() => Some(format!("\\\\{s}\\{c}")),
                Some(_) => None,
                None => Some(remoto(t.get(..2)?)).filter(|r| !r.is_empty()),
            }
        }
        _ => None,
    }
}
/// Entra a un sitio que pide usuario y contraseña. Los pide Windows en su ventana; Longhorn no los ve ni los guarda.
pub fn conectar(h: HWND, remoto: &str) -> u32 {
    let mut u = ws(remoto);
    let nr = NETRESOURCEW { dwType: if remoto.ends_with("\\IPC$") { NET_RESOURCE_TYPE(0) } else { RESOURCETYPE_DISK }, lpRemoteName: PWSTR(u.as_mut_ptr()), ..Default::default() };
    unsafe { WNetAddConnection3W(Some(h), &nr, PCWSTR::null(), PCWSTR::null(), CONNECT_INTERACTIVE).0 }
}
/// Las ventanas de Windows para conectar o desconectar una unidad de red.
pub fn dialogo(h: HWND, conectar: bool) {
    unsafe { if conectar { let _ = WNetConnectionDialog(h, RESOURCETYPE_DISK.0); } else { let _ = WNetDisconnectDialog(Some(h), RESOURCETYPE_DISK.0); } }
}
/// ¿Ese error es que falta identificarse?
pub fn pide_llave(n: u32) -> bool { matches!(n, 5 | 86 | 1244 | 1326..=1331 | 1385 | 1907 | 1909 | 2202 | 2242) }
/// El error, dicho en simple.
pub fn mensaje(n: u32) -> String {
    match n {
        5 => "No tienes permiso para entrar ahí con el usuario actual.".into(),
        86 | 1244 | 1326..=1331 | 1385 | 1907 | 1909 | 2202 | 2242 => "Ese sitio de la red pide usuario y contraseña.".into(),
        51 | 53 | 59 | 64 | 67 | 121 | 1203 | 1222 | 1231 | 1232 | 1256 => "No se pudo llegar a ese sitio de la red. Puede estar apagado, o llamarse de otra manera.".into(),
        1219 => "Ya hay una conexión a ese equipo con otro usuario, y Windows permite uno solo a la vez.".into(),
        1223 => "Se canceló.".into(),
        6118 => "Windows no pudo ver la lista de equipos de la red.".into(),
        _ => std::io::Error::from_raw_os_error(n as i32).to_string(),
    }
}

/// Cuenta lo que se ve de la red, sin escribir ningún nombre.
#[cfg(feature = "volcar")]
pub fn volcar(ruta: &str) {
    use windows::Win32::System::Com::*;
    unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
    let t0 = Instant::now();
    let u = unidades();
    let mut s = format!("unidades de red: {} conectadas, {} recordadas sin conectar ({} ms)\n", u.iter().filter(|x| x.conectada).count(), u.iter().filter(|x| !x.conectada).count(), t0.elapsed().as_millis());
    s += &format!("  con direccion anotada: {} de {}; rotulos con forma «carpeta (\\\\equipo) (X:)»: {}\n", u.iter().filter(|x| partes(&x.remoto).is_some()).count(), u.len(), u.iter().filter(|x| x.rotulo().ends_with(&format!("({})", x.letra)) && x.rotulo().contains("(\\\\")).count());
    let t = Instant::now();
    s += &format!("ubicaciones de red: {} ({} ms)\n", ubicaciones().len(), t.elapsed().as_millis());
    let t = Instant::now();
    let e = equipos();
    s += &format!("equipos a la vista: {} ({} ms)\n", e.len(), t.elapsed().as_millis());
    // a los demás equipos no se les pregunta nada desde aquí: eso lo hace quien entra a ellos
    let t = Instant::now();
    s += &match compartidas("\\\\localhost") { Ok(v) => format!("este mismo equipo comparte: {} carpetas ({} ms)\n", v.len(), t.elapsed().as_millis()), Err(n) => format!("este mismo equipo: error {n} ({} ms)\n", t.elapsed().as_millis()) };
    let _ = std::fs::write(ruta, s);
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn separa_equipo_y_carpeta() {
        assert_eq!(partes("\\\\nas\\fotos\\2024"), Some(("nas", "fotos")));
        assert_eq!(partes("\\\\nas"), Some(("nas", "")));
        assert_eq!(partes("\\\\nas\\"), Some(("nas", "")));
        assert_eq!(partes("C:\\Users"), None);
        // las rutas largas de Windows no son de red
        assert_eq!(partes("\\\\?\\C:\\Users"), None);
    }
    #[test]
    fn las_unidades_se_llaman_como_en_windows() {
        let u = Unidad { letra: "Z:".into(), remoto: "\\\\nas\\fotos".into(), conectada: true };
        assert_eq!(u.rotulo(), "fotos (\\\\nas) (Z:)");
        assert_eq!(u.ruta(), PathBuf::from("Z:\\"));
        let s = Unidad { letra: "Y:".into(), remoto: "\\\\nas\\cine".into(), conectada: false };
        assert_eq!((s.ruta(), s.clase()), (PathBuf::from("\\\\nas\\cine"), SUELTA));
        assert_eq!(Unidad { letra: "X:".into(), remoto: String::new(), conectada: true }.rotulo(), "Red (X:)");
    }
    #[test]
    fn sabe_que_conectar() {
        assert_eq!(llave_de(&Lugar::Red("\\\\nas".into())).as_deref(), Some("\\\\nas\\IPC$"));
        assert_eq!(llave_de(&Lugar::Dir("\\\\nas\\fotos\\2024".into())).as_deref(), Some("\\\\nas\\fotos"));
        assert_eq!(llave_de(&Lugar::Red(String::new())), None);
        assert_eq!(llave_de(&Lugar::Equipo), None);
        assert!(pide_llave(1326) && pide_llave(5) && !pide_llave(53));
    }
    #[test]
    fn recuerda_los_equipos_sin_repetirlos() {
        let n = con("", "\\\\nas\\fotos\\2024").unwrap();
        assert_eq!(n, "\\\\nas");
        // da igual cómo se escriba: es el mismo equipo
        assert_eq!(con(&n, "\\\\NAS"), None);
        assert_eq!(con(&n, "C:\\Users"), None);
        let n = con(&n, "\\\\100.64.0.7\\cine").unwrap();
        assert_eq!(de_nota(&n).iter().map(|x| (x.nombre.as_str(), x.ruta.as_str(), x.clase)).collect::<Vec<_>>(), [("100.64.0.7", "\\\\100.64.0.7", EQUIPO), ("nas", "\\\\nas", EQUIPO)]);
        assert_eq!(sin(&n, "\\\\NAS"), "\\\\100.64.0.7");
        // una nota estropeada no inventa sitios
        assert!(de_nota("hola\nC:\\x\n\\\\nas\\fotos").is_empty());
    }
}
