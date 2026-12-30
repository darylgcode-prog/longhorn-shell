//! Comprimidos como carpetas: .zip, 7z, RAR, tar (y sus .gz, .xz, .bz2, .zst), ISO y los de un solo archivo.
//! Leerlos y extraerlos lo hace `rf-archive`, la pieza de comprimidos de rustyfiles
//! (github.com/gelenmedya/rustyfiles, licencia MIT, © Özer Güzel). Aquí va solo el puente con el Explorador:
//! cuáles se abren como carpeta, la lista de lo que guardan, sacar un archivo para abrirlo y extraer todo.
//! Las contraseñas quedan en la memoria mientras Longhorn está abierto y en ningún otro lado.
mod avisos;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, Once};

/// Por qué no se pudo.
#[derive(Debug, PartialEq)]
pub enum Falla { /** falta la contraseña; `true` si la que se dio no sirve */ Clave(bool), /** lo detuvo el usuario */ Parado, Otra(String) }
impl Falla {
    pub fn texto(&self) -> String {
        match self { Falla::Clave(false) => "Este comprimido está protegido con contraseña.".into(), Falla::Clave(true) => "La contraseña no es la correcta.".into(), Falla::Parado => "Se detuvo.".into(), Falla::Otra(t) => t.clone() }
    }
}

/// Algo de lo que hay en una carpeta del comprimido.
pub struct Dentro { pub nombre: String, pub dir: bool, pub tam: u64, /** como la de un archivo del disco; 0 si no se sabe */ pub fecha: u64, /** su ruta en el comprimido */ pub ruta: String }

/// Cuánto lleva una extracción. `parar` la detiene.
#[derive(Default)]
pub struct Avance { pub hecho: AtomicU64, pub total: AtomicU64, pub parar: AtomicBool }

struct Miembro { /** como viene en el comprimido: con ella se pide */ suya: String, /** con «/» y sin las de los bordes */ ruta: String, dir: bool, tam: u64, ms: i64 }
struct Guardada { z: PathBuf, sello: (u64, u64), v: Arc<Vec<Miembro>> }
static LISTAS: Mutex<Vec<Guardada>> = Mutex::new(Vec::new());
static CLAVES: Mutex<Vec<(PathBuf, rf_archive::Password)>> = Mutex::new(Vec::new());

fn traducir(t: &'static str) -> &'static str { avisos::AVISOS.iter().find(|p| p.0 == t).map_or(t, |p| p.1) }
fn listo() { static UNA: Once = Once::new(); UNA.call_once(|| rf_archive::tr::set_translator(traducir)); }

/// La etiqueta del comprimido («7Z», «RAR»…) si `p` es de los que se abren como carpeta. Solo mira el nombre.
pub fn clase(p: &Path) -> Option<&'static str> { clase_de(&p.file_name()?.to_string_lossy().to_lowercase()) }
fn clase_de(n: &str) -> Option<&'static str> {
    let (base, x) = n.rsplit_once('.')?;
    if base.is_empty() { return None; }
    Some(match x {
        "zip" | "cbz" => "ZIP", "7z" | "cb7" => "7Z", "rar" | "cbr" => "RAR", "iso" => "ISO",
        "tar" | "cbt" | "tgz" | "txz" | "tbz" | "tbz2" | "tzst" => "TAR",
        "gz" | "xz" | "bz2" | "zst" if base.ends_with(".tar") => "TAR",
        "gz" => "GZ", "xz" => "XZ", "bz2" => "BZ2", "zst" => "ZST",
        // uno partido en trozos se abre por el primero
        "001" => return clase_de(base).filter(|_| rf_archive::is_supported_name(n)),
        _ => return None,
    })
}
pub fn es(p: &Path) -> bool { clase(p).is_some() }
/// Los que dejan ver su lista sin descomprimir nada: a esos se les puede asomar el contenido.
pub fn liviano(p: &Path) -> bool { matches!(clase(p), Some("ZIP" | "7Z" | "RAR")) }

fn sello(z: &Path) -> (u64, u64) { use std::os::windows::fs::MetadataExt; std::fs::metadata(z).map(|m| (m.last_write_time(), m.file_size())).unwrap_or_default() }
fn opciones(z: &Path) -> rf_archive::Options { rf_archive::Options { password: CLAVES.lock().unwrap().iter().find(|c| c.0 == z).map(|c| c.1.clone()), ..Default::default() } }
fn falla(e: anyhow::Error) -> Falla {
    for c in e.chain() {
        if let Some(p) = c.downcast_ref::<rf_archive::PasswordError>() { return Falla::Clave(*p == rf_archive::PasswordError::Wrong); }
        if c.downcast_ref::<rf_archive::Cancelled>().is_some() { return Falla::Parado; }
    }
    Falla::Otra(format!("{e:#}").chars().take(400).collect())
}

/// Guarda la contraseña de `z` mientras Longhorn siga abierto. Vacía la olvida.
pub fn poner_clave(z: &Path, t: String) {
    let mut c = CLAVES.lock().unwrap();
    c.retain(|x| x.0 != z);
    if !t.is_empty() { c.push((z.into(), rf_archive::Password::new(t))); }
    // con otra contraseña la lista puede ser otra (o por fin dejarse leer)
    LISTAS.lock().unwrap().retain(|g| g.z != z);
}

fn miembros(z: &Path) -> Result<Arc<Vec<Miembro>>, Falla> {
    listo();
    let s = sello(z);
    if let Some(g) = LISTAS.lock().unwrap().iter().find(|g| g.z == z && g.sello == s) { return Ok(g.v.clone()); }
    let v = rf_archive::list_with(z, &opciones(z)).map_err(falla)?;
    let v: Arc<Vec<Miembro>> = Arc::new(v.into_iter().map(|e| {
        let ruta = e.path.replace('\\', "/").trim_matches('/').to_string();
        Miembro { suya: e.path, ruta, dir: e.is_dir, tam: e.size, ms: e.modified_ms }
    }).collect());
    let mut l = LISTAS.lock().unwrap();
    l.retain(|g| g.z != z);
    l.push(Guardada { z: z.into(), sello: s, v: v.clone() });
    if l.len() > 3 { l.remove(0); }
    Ok(v)
}
/// De milisegundos desde 1970 a la cuenta de Windows (centésimas de microsegundo desde 1601).
fn fecha(ms: i64) -> u64 { if ms <= 0 { 0 } else { (ms as u64 + 11_644_473_600_000) * 10_000 } }

/// Lo que hay en la carpeta `dentro` del comprimido `z`: «» es su raíz y las demás terminan en «/».
pub fn listar(z: &Path, dentro: &str) -> Result<Vec<Dentro>, Falla> { Ok(de_miembros(&miembros(z)?, dentro)) }
fn de_miembros(v: &[Miembro], dentro: &str) -> Vec<Dentro> {
    let mut m: BTreeMap<String, Dentro> = BTreeMap::new();
    for e in v {
        let Some(resto) = e.ruta.strip_prefix(dentro) else { continue };
        // lo que está más adentro solo deja ver la carpeta por la que se entra
        let (nombre, dir, suyo) = match resto.find('/') { Some(k) => (&resto[..k], true, false), None => (resto, e.dir, true) };
        if nombre.is_empty() || nombre == "." || nombre == ".." { continue; }
        let d = m.entry(nombre.to_lowercase()).or_insert_with(|| Dentro { nombre: nombre.into(), dir, tam: 0, fecha: 0, ruta: e.suya.clone() });
        if dir { d.dir = true; d.tam = 0; }
        if suyo { d.fecha = fecha(e.ms); d.ruta = e.suya.clone(); if !d.dir { d.tam = e.tam; } }
    }
    m.into_values().collect()
}
/// Hasta `n` nombres de archivos del comprimido, para asomarlos. Nada se descomprime; si pide contraseña, ninguno.
pub fn nombres(z: &Path, n: usize) -> Vec<String> {
    if !liviano(z) { return vec![]; }
    miembros(z).map(|v| v.iter().filter(|e| !e.dir).filter_map(|e| e.ruta.rsplit('/').next().filter(|x| !x.is_empty()).map(String::from)).take(n).collect()).unwrap_or_default()
}

fn primero(d: &Path) -> Option<PathBuf> {
    for e in std::fs::read_dir(d).ok()?.flatten() {
        let p = e.path();
        if !p.is_dir() { return Some(p); }
        if let Some(q) = primero(&p) { return Some(q); }
    }
    None
}
/// Saca un archivo a una carpeta temporal para abrirlo. `dentro` es su ruta en el comprimido, como salió en la lista.
pub fn sacar_uno(z: &Path, dentro: &str) -> Result<PathBuf, Falla> {
    listo();
    let d = std::env::temp_dir().join("LonghornZip").join(format!("{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()));
    std::fs::create_dir_all(&d).map_err(|e| Falla::Otra(e.to_string()))?;
    let o = rf_archive::Options { only: vec![dentro.into()], only_case_sensitive: true, ..opciones(z) };
    let r = rf_archive::extract_with(z, &d, &o, &mut |_| {}, &|| false).map_err(falla).and_then(|_| primero(&d).ok_or_else(|| Falla::Otra("No se encontró ese archivo dentro del comprimido.".into())));
    if r.is_err() { let _ = std::fs::remove_dir_all(&d); }
    r
}
/// Borra `d` si no guarda ningún archivo (solo carpetas vacías). Si tiene algo, no toca nada.
fn quitar_vacias(d: &Path) {
    if primero(d).is_none() { let _ = std::fs::remove_dir_all(d); }
}
/// Para pruebas: dice qué trae un comprimido y si se deja extraer (a una carpeta temporal que luego se borra).
#[cfg(feature = "volcar")]
pub fn volcar(ruta: &str) {
    listo();
    let z = Path::new(ruta);
    println!("clase: {:?}", clase(z));
    match miembros(z) {
        Ok(v) => println!("lista: {} miembros ({} carpetas), {} bytes; en la raíz: {}", v.len(), v.iter().filter(|e| e.dir).count(), v.iter().map(|e| e.tam).sum::<u64>(), de_miembros(&v, "").len()),
        Err(e) => println!("lista: no se pudo: {}", e.texto()),
    }
    let d = std::env::temp_dir().join(format!("lh_comp_volcar_{}", std::process::id()));
    let r = rf_archive::extract_with(z, &d, &opciones(z), &mut |_| {}, &|| false).map_err(falla);
    match r { Ok(s) => println!("extraer: {} archivos, {} carpetas, {} bytes", s.files, s.dirs, s.bytes), Err(e) => println!("extraer: no se pudo: {}", e.texto()) }
    let _ = std::fs::remove_dir_all(&d);
}
/// Extrae todo en una carpeta nueva junto al comprimido, con su nombre («fotos.tar.gz» → «fotos», «fotos (2)»…).
/// Nada de lo que ya existe se pisa. `aviso` se llama cada tanto, con `a` al día. Devuelve la carpeta.
pub fn extraer(z: &Path, a: &Avance, mut aviso: impl FnMut()) -> Result<PathBuf, Falla> {
    listo();
    let d = rf_archive::named_dir(z, z.parent().unwrap_or(Path::new(".")));
    let r = rf_archive::extract_with(z, &d, &opciones(z), &mut |p| { a.hecho.store(p.done_bytes, Relaxed); a.total.store(p.total_bytes, Relaxed); aviso(); }, &|| a.parar.load(Relaxed)).map_err(falla);
    match r {
        Ok(_) => Ok(d),
        // detenido o sin contraseña no deja nada a medias; con otro tropiezo queda lo que alcanzó a salir, y si no salió nada, ni la carpeta
        Err(e) => { if matches!(e, Falla::Parado | Falla::Clave(_)) { let _ = std::fs::remove_dir_all(&d); } else { quitar_vacias(&d); } Err(e) }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn m(ruta: &str, dir: bool, tam: u64) -> Miembro { Miembro { suya: ruta.into(), ruta: ruta.trim_matches('/').into(), dir, tam, ms: 1_700_000_000_000 } }
    fn carpeta(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("lh_comp_{n}_{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
    /// Arma «fuente» con dos archivos y una carpeta, y la comprime como `nombre`.
    fn armar(d: &Path, nombre: &str, clave: Option<&str>) -> PathBuf {
        let f = d.join("fuente");
        std::fs::create_dir_all(f.join("fotos")).unwrap();
        std::fs::write(f.join("léeme.txt"), "hola desde Longhorn").unwrap();
        std::fs::write(f.join("fotos").join("uno.txt"), "uno").unwrap();
        let z = d.join(nombre);
        let o = rf_archive::CompressOptions { password: clave.map(String::from), ..Default::default() };
        let como = match clase(&z) { Some("7Z") => rf_archive::Format::SevenZ, Some("ZIP") => rf_archive::Format::Zip, _ if nombre.ends_with(".zst") => rf_archive::Format::TarZst, _ if nombre.ends_with(".gz") => rf_archive::Format::TarGz, _ => rf_archive::Format::Tar };
        rf_archive::compress_with(&[f.join("léeme.txt"), f.join("fotos")], &z, como, 5, &o, &mut |_| {}, &|| false).unwrap();
        z
    }
    #[test]
    fn sabe_cuales_se_abren_como_carpeta() {
        for (n, c) in [("a.zip", "ZIP"), ("Fotos.7Z", "7Z"), ("x.rar", "RAR"), ("disco.iso", "ISO"), ("r.tar", "TAR"), ("r.tar.gz", "TAR"), ("r.tgz", "TAR"), ("r.tar.zst", "TAR"), ("nota.txt.gz", "GZ"), ("c.cbr", "RAR"), ("p.7z.001", "7Z")] {
            assert_eq!(clase(Path::new(n)), Some(c), "{n}");
        }
        // lo que es de otro programa, o no es un comprimido, se abre como siempre
        for n in ["juego.jar", "app.apk", "p.7z.002", "foto.jpg", "sin_extension", ".gz", "datos.001"] { assert!(!es(Path::new(n)), "{n}"); }
        assert!(liviano(Path::new("a.7z")) && !liviano(Path::new("a.tar.gz")));
    }
    #[test]
    fn arma_las_carpetas_que_el_comprimido_no_nombra() {
        let v = [m("fotos/viaje/a.jpg", false, 10), m("fotos/b.jpg", false, 20), m("léeme.txt", false, 5), m("vacía/", true, 0)];
        let r = de_miembros(&v, "");
        assert_eq!(r.iter().map(|d| (d.nombre.as_str(), d.dir, d.tam)).collect::<Vec<_>>(), [("fotos", true, 0), ("léeme.txt", false, 5), ("vacía", true, 0)]);
        let f = de_miembros(&v, "fotos/");
        assert_eq!(f.iter().map(|d| (d.nombre.as_str(), d.dir, d.tam)).collect::<Vec<_>>(), [("b.jpg", false, 20), ("viaje", true, 0)]);
        assert_eq!(f[0].ruta, "fotos/b.jpg");
        assert!(de_miembros(&v, "no/").is_empty());
        // la fecha queda como la de un archivo del disco
        assert_eq!(fecha(0), 0);
        assert_eq!(fecha(1_700_000_000_000), 133_444_736_000_000_000);
    }
    #[test]
    fn un_7z_y_un_tar_se_recorren_y_se_extraen() {
        for nombre in ["cosas.7z", "cosas.tar.zst", "cosas.tar.gz", "cosas.tar", "cosas.zip"] {
            let d = carpeta(&nombre.replace('.', "_"));
            let z = armar(&d, nombre, None);
            let raiz = listar(&z, "").unwrap();
            assert_eq!(raiz.iter().map(|x| (x.nombre.as_str(), x.dir)).collect::<Vec<_>>(), [("fotos", true), ("léeme.txt", false)], "{nombre}");
            assert_eq!(raiz[1].tam, 19, "{nombre}");
            let dentro = listar(&z, "fotos/").unwrap();
            assert_eq!(dentro.len(), 1, "{nombre}");
            // un archivo suelto, para abrirlo
            let p = sacar_uno(&z, &dentro[0].ruta).unwrap();
            assert_eq!(std::fs::read_to_string(&p).unwrap(), "uno", "{nombre}");
            assert_eq!(p.file_name().unwrap(), "uno.txt");
            let _ = std::fs::remove_dir_all(p.parent().unwrap());
            // todo, en una carpeta nueva con su nombre; la segunda vez no pisa la primera
            let a = Avance::default();
            let mut veces = 0;
            let c = extraer(&z, &a, || veces += 1).unwrap();
            assert_eq!(c, d.join("cosas"), "{nombre}");
            assert_eq!(std::fs::read_to_string(c.join("léeme.txt")).unwrap(), "hola desde Longhorn");
            assert_eq!(std::fs::read_to_string(c.join("fotos").join("uno.txt")).unwrap(), "uno");
            assert_eq!(extraer(&z, &a, || {}).unwrap(), d.join("cosas (2)"), "{nombre}");
            let _ = std::fs::remove_dir_all(&d);
        }
    }
    #[test]
    fn con_contrasena_pide_y_despues_abre() {
        let d = carpeta("clave");
        // un .7z con contraseña esconde hasta los nombres: ni la lista sale sin ella
        let z = armar(&d, "secreto.7z", Some("prueba-longhorn"));
        assert_eq!(listar(&z, "").err(), Some(Falla::Clave(false)));
        assert!(nombres(&z, 3).is_empty());
        poner_clave(&z, "otra".into());
        assert_eq!(listar(&z, "").err(), Some(Falla::Clave(true)));
        // sin la contraseña, extraer todo no deja una carpeta a medias
        assert_eq!(extraer(&z, &Avance::default(), || {}), Err(Falla::Clave(true)));
        assert!(!d.join("secreto").exists());
        poner_clave(&z, "prueba-longhorn".into());
        let v = listar(&z, "").unwrap();
        let p = sacar_uno(&z, &v.iter().find(|x| !x.dir).unwrap().ruta).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "hola desde Longhorn");
        let _ = std::fs::remove_dir_all(p.parent().unwrap());
        assert_eq!(extraer(&z, &Avance::default(), || {}), Ok(d.join("secreto")));
        poner_clave(&z, String::new());
        // un .zip con contraseña deja ver los nombres; la pide al sacar algo
        let z = armar(&d, "secreto.zip", Some("prueba-longhorn"));
        let v = listar(&z, "").unwrap();
        let uno = v.iter().find(|x| !x.dir).unwrap().ruta.clone();
        assert_eq!(sacar_uno(&z, &uno), Err(Falla::Clave(false)));
        poner_clave(&z, "prueba-longhorn".into());
        let p = sacar_uno(&z, &uno).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "hola desde Longhorn");
        let _ = std::fs::remove_dir_all(p.parent().unwrap());
        poner_clave(&z, String::new());
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn detenida_no_deja_nada() {
        let d = carpeta("parar");
        let z = armar(&d, "cosas.7z", None);
        let a = Avance::default();
        a.parar.store(true, Relaxed);
        assert_eq!(extraer(&z, &a, || {}), Err(Falla::Parado));
        assert!(!d.join("cosas").exists());
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn los_avisos_salen_en_espanol() {
        listo();
        let d = carpeta("avisos");
        std::fs::write(d.join("roto.7z"), "esto no es un comprimido").unwrap();
        let Err(Falla::Otra(t)) = listar(&d.join("roto.7z"), "") else { panic!("debió fallar") };
        assert!(!t.contains("arşiv") && !t.contains("okunamadı"), "{t}");
        assert_eq!(traducir("Parola yanlış"), "Contraseña incorrecta");
        let _ = std::fs::remove_dir_all(&d);
    }
}
