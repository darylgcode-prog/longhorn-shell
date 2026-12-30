//! Lectura de carpetas, comprimidos y búsqueda. Todo en hilos; la ventana recibe los resultados.
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::io;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, LazyLock, Mutex, RwLock};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::WaitForSingleObject;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const WM_CARGA: u32 = WM_USER + 30;

#[derive(Clone, PartialEq, Debug)]
pub enum Lugar { Equipo, /** «Red» (vacío) o un equipo de la red («\\servidor») */ Red(String), Dir(PathBuf), Zip(PathBuf, String) }

impl Lugar {
    pub fn nombre(&self) -> String {
        match self {
            Lugar::Equipo => "Este equipo".into(),
            Lugar::Red(s) => if s.is_empty() { "Red".into() } else { s.trim_start_matches('\\').to_string() },
            // una carpeta compartida se llama como ella, no con la dirección entera
            Lugar::Dir(p) => p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| { let t = p.to_string_lossy(); match crate::vecindad::partes(&t) { Some((_, c)) if !c.is_empty() => c.to_string(), _ => t.trim_end_matches('\\').to_string() } }),
            Lugar::Zip(z, d) => d.trim_end_matches('/').rsplit('/').next().filter(|s| !s.is_empty()).map(String::from).unwrap_or_else(|| Lugar::Dir(z.clone()).nombre()),
        }
    }
    pub fn padre(&self) -> Option<Lugar> {
        match self {
            Lugar::Equipo => None,
            Lugar::Red(s) => if s.is_empty() { None } else { Some(Lugar::Red(String::new())) },
            // sobre una carpeta compartida está su equipo; sobre un disco, «Este equipo»
            Lugar::Dir(p) => Some(match p.parent().filter(|q| !q.as_os_str().is_empty()) {
                Some(q) => Lugar::Dir(q.into()),
                None => match crate::vecindad::partes(&p.to_string_lossy()) { Some((s, _)) => Lugar::Red(format!("\\\\{s}")), None => Lugar::Equipo },
            }),
            Lugar::Zip(z, d) => {
                let t = d.trim_end_matches('/');
                if t.is_empty() { return z.parent().map(|p| Lugar::Dir(p.into())); }
                Some(Lugar::Zip(z.clone(), t.rfind('/').map(|i| t[..=i].to_string()).unwrap_or_default()))
            }
        }
    }
    pub fn texto(&self) -> String {
        match self {
            Lugar::Equipo => "Este equipo".into(),
            Lugar::Red(s) => if s.is_empty() { "Red".into() } else { s.clone() },
            Lugar::Dir(p) => p.to_string_lossy().into_owned(),
            Lugar::Zip(z, d) => format!("{}\\{}", z.display(), d.replace('/', "\\")).trim_end_matches('\\').into(),
        }
    }
    pub fn dir(&self) -> Option<&PathBuf> { if let Lugar::Dir(p) = self { Some(p) } else { None } }
}

#[derive(Clone, Default)]
pub struct Entrada {
    pub nombre: String, min: String, pub dir: bool, pub tam: u64, pub fecha: u64, pub ruta: PathBuf,
    /** está solo en la nube: leerlo obligaría a descargarlo */ pub nube: bool, pub sel: bool,
    /** dentro de un comprimido, o un sitio de la red: no es un archivo con el que se pueda operar */ pub zip: bool,
    /** en «Red», qué clase de sitio es (las de `vecindad`); 0 en todo lo demás */ pub red: u8,
}

pub enum Dato { Lista(Vec<Entrada>), Hallados(Vec<Entrada>, bool, usize), Fallo(String), /** no se pudo entrar porque falta identificarse */ Llave(String) }
pub struct Mensaje { pub panel: u32, pub gen: u32, pub dato: Dato }
pub static BUZON: Mutex<Vec<(isize, Mensaje)>> = Mutex::new(Vec::new());

fn enviar(h: isize, m: Mensaje) {
    BUZON.lock().unwrap().push((h, m));
    unsafe { let _ = PostMessageW(Some(HWND(h as *mut _)), WM_CARGA, WPARAM(0), LPARAM(0)); }
}

fn de_disco(e: &std::fs::DirEntry, ocultos: bool) -> Option<Entrada> {
    let m = e.metadata().ok()?;
    let a = m.file_attributes();
    if !ocultos && a & 6 != 0 { return None; }
    let nombre = e.file_name().to_string_lossy().into_owned();
    // un enlace a carpeta también se abre como carpeta
    Some(Entrada { min: nombre.to_lowercase(), nombre, dir: a & 16 != 0, tam: if a & 16 != 0 { 0 } else { m.file_size() }, fecha: m.last_write_time(), ruta: e.path(), nube: a & 0x0044_1000 != 0, ..Default::default() })
}

/// Lista una carpeta y se queda vigilándola hasta que `gen` cambie.
pub fn cargar(h: isize, panel: u32, gen: Arc<AtomicU32>, l: Lugar, ocultos: bool) {
    let g = gen.fetch_add(1, Relaxed) + 1;
    std::thread::spawn(move || {
        let p = match &l {
            Lugar::Equipo => return enviar(h, Mensaje { panel, gen: g, dato: Dato::Lista(vec![]) }),
            Lugar::Red(s) => {
                use crate::vecindad as red;
                let lista = |v: Vec<red::Sitio>| Dato::Lista(v.into_iter().map(|x| Entrada { min: x.nombre.to_lowercase(), nombre: x.nombre, dir: true, ruta: x.ruta.into(), zip: true, red: x.clase, ..Default::default() }).collect());
                unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
                let dato = if s.is_empty() {
                    // lo propio sale al tiro; los equipos de la red se suman cuando contestan
                    let mut v = red::cercanos();
                    if !v.is_empty() { enviar(h, Mensaje { panel, gen: g, dato: lista(v.clone()) }); }
                    for e in red::equipos() { if !v.iter().any(|x| x.ruta.eq_ignore_ascii_case(&e.ruta)) { v.push(e); } }
                    lista(v)
                } else {
                    match red::compartidas(s) { Ok(v) => { red::recordar(s); lista(v) } Err(n) if red::pide_llave(n) => Dato::Llave(red::mensaje(n)), Err(n) => Dato::Fallo(red::mensaje(n)) }
                };
                unsafe { windows::Win32::System::Com::CoUninitialize(); }
                return enviar(h, Mensaje { panel, gen: g, dato });
            }
            Lugar::Zip(z, d) => {
                let dato = match listar_zip(z, d) { Ok(v) => Dato::Lista(v), Err(e) => Dato::Fallo(format!("No se pudo abrir el comprimido: {e}")) };
                return enviar(h, Mensaje { panel, gen: g, dato });
            }
            Lugar::Dir(p) => p.clone(),
        };
        let u: Vec<u16> = std::os::windows::ffi::OsStrExt::encode_wide(p.as_os_str()).chain([0]).collect();
        // vigilar antes de leer: así no se pierde un cambio ocurrido entre medio
        let v = unsafe { FindFirstChangeNotificationW(PCWSTR(u.as_ptr()), false, FILE_NOTIFY_CHANGE(0x1 | 0x2 | 0x4 | 0x8 | 0x10)) };
        loop {
            let dato = match std::fs::read_dir(&p) {
                Ok(d) => {
                    // un equipo al que se pudo entrar queda anotado en «Red»
                    if p.as_os_str().as_encoded_bytes().starts_with(b"\\\\") { crate::vecindad::recordar(&p.to_string_lossy()); }
                    Dato::Lista(d.flatten().filter_map(|e| de_disco(&e, ocultos)).collect())
                }
                Err(e) => {
                    // en la red, lo que falta puede ser identificarse: se ofrece conectar. Por dentro de una carpeta compartida ya es cosa de permisos
                    let n = e.raw_os_error().unwrap_or(0) as u32;
                    let raiz = p.parent().map_or(true, |q| q.as_os_str().is_empty());
                    if crate::vecindad::es_red(&p) && crate::vecindad::pide_llave(n) && (n != 5 || raiz) { Dato::Llave(crate::vecindad::mensaje(n)) }
                    else { Dato::Fallo(match e.kind() {
                        _ if crate::vecindad::es_red(&p) && matches!(n, 51 | 53 | 59 | 64 | 67 | 121 | 1203 | 1219 | 1222 | 1231 | 1232 | 1256) => crate::vecindad::mensaje(n),
                        io::ErrorKind::NotFound => "Esta carpeta ya no existe.".into(),
                        io::ErrorKind::PermissionDenied => "No tienes permiso para ver esta carpeta.".into(),
                        _ => e.to_string(),
                    }) }
                }
            };
            if gen.load(Relaxed) != g { break; }
            let fallo = matches!(dato, Dato::Fallo(_) | Dato::Llave(_));
            enviar(h, Mensaje { panel, gen: g, dato });
            let Ok(v) = v else { return };
            if fallo { break; }
            loop {
                if gen.load(Relaxed) != g { unsafe { let _ = FindCloseChangeNotification(v); } return; }
                if unsafe { WaitForSingleObject(v, 400) } == WAIT_OBJECT_0 { break; }
            }
            // muchos cambios seguidos (una copia grande) se agrupan en una sola lectura
            std::thread::sleep(Duration::from_millis(180));
            unsafe { let _ = FindNextChangeNotification(v); }
        }
        if let Ok(v) = v { unsafe { let _ = FindCloseChangeNotification(v); } }
    });
}

// ---------- comprimidos ----------
fn listar_zip(z: &Path, dentro: &str) -> io::Result<Vec<Entrada>> {
    let mut a = zip::ZipArchive::new(io::BufReader::new(std::fs::File::open(z)?)).map_err(io::Error::other)?;
    let mut m: BTreeMap<String, Entrada> = BTreeMap::new();
    for i in 0..a.len() {
        let Ok(f) = a.by_index_raw(i) else { continue };
        let n = f.name().replace('\\', "/");
        let Some(resto) = n.strip_prefix(dentro) else { continue };
        let (nombre, dir) = match resto.find('/') { Some(k) => (&resto[..k], true), None => (resto, false) };
        if nombre.is_empty() || nombre == ".." { continue; }
        let fecha = f.last_modified().map(|t| fecha_dos(t.year() as i64, t.month() as i64, t.day() as i64, t.hour() as i64, t.minute() as i64)).unwrap_or(0);
        m.entry(nombre.into()).or_insert_with(|| Entrada { nombre: nombre.into(), min: nombre.to_lowercase(), dir, tam: if dir { 0 } else { f.size() }, fecha, ruta: PathBuf::from(&n), zip: true, ..Default::default() });
    }
    Ok(m.into_values().collect())
}
fn fecha_dos(y: i64, m: i64, d: i64, h: i64, mi: i64) -> u64 {
    // la hora del ZIP es local: se guarda con una marca para no convertirla de nuevo
    let (y2, m2) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    let dias = 365 * y2 + y2 / 4 - y2 / 100 + y2 / 400 + (153 * m2 + 2) / 5 + d - 1 - 584_694;
    ((dias * 86400 + h * 3600 + mi * 60) as u64 * 10_000_000) | LOCAL
}
pub const LOCAL: u64 = 1 << 62;

/// El aviso de «archivo descargado de Internet» debe pasar también a lo extraído.
fn heredar_marca(z: &Path, destino: &Path) {
    let ads = |p: &Path| { let mut s = p.as_os_str().to_owned(); s.push(":Zone.Identifier"); PathBuf::from(s) };
    if let Ok(b) = std::fs::read(ads(z)) { let _ = std::fs::write(ads(destino), b); }
}
pub fn sacar_uno(z: &Path, dentro: &Path) -> io::Result<PathBuf> {
    let mut a = zip::ZipArchive::new(io::BufReader::new(std::fs::File::open(z)?)).map_err(io::Error::other)?;
    let n = dentro.to_string_lossy().replace('\\', "/");
    let i = (0..a.len()).find(|i| a.name_for_index(*i).is_some_and(|x| x.replace('\\', "/") == n)).ok_or(io::ErrorKind::NotFound)?;
    let mut f = a.by_index(i).map_err(io::Error::other)?;
    let nombre = f.enclosed_name().and_then(|p| p.file_name().map(PathBuf::from)).ok_or(io::ErrorKind::InvalidData)?;
    let d = std::env::temp_dir().join("LonghornZip").join(format!("{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()));
    std::fs::create_dir_all(&d)?;
    let o = d.join(nombre);
    io::copy(&mut f, &mut std::fs::File::create(&o)?)?;
    heredar_marca(z, &o);
    Ok(o)
}
/// Extrae todo en una carpeta nueva junto al comprimido. Devuelve la carpeta creada.
pub fn extraer(z: &Path) -> io::Result<PathBuf> {
    let mut a = zip::ZipArchive::new(io::BufReader::new(std::fs::File::open(z)?)).map_err(io::Error::other)?;
    let d = libre(&z.with_extension(""), true);
    std::fs::create_dir(&d)?;
    for i in 0..a.len() {
        let mut f = a.by_index(i).map_err(io::Error::other)?;
        // enclosed_name rechaza rutas que intenten salir de la carpeta
        let Some(n) = f.enclosed_name() else { continue };
        let o = d.join(n);
        if f.is_dir() { std::fs::create_dir_all(&o)?; continue; }
        if let Some(p) = o.parent() { std::fs::create_dir_all(p)?; }
        io::copy(&mut f, &mut std::fs::OpenOptions::new().write(true).create_new(true).open(&o)?)?;
        heredar_marca(z, &o);
    }
    Ok(d)
}
/// Primer nombre sin usar: «x», «x (2)», «x (3)»…
pub fn libre(p: &Path, dir: bool) -> PathBuf {
    if p.symlink_metadata().is_err() { return p.into(); }
    let (base, ext) = if dir { (p.file_name(), None) } else { (p.file_stem(), p.extension()) };
    let base = base.unwrap_or_default().to_string_lossy().into_owned();
    let ext = ext.map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (2..).map(|n| p.with_file_name(format!("{base} ({n}){ext}"))).find(|q| q.symlink_metadata().is_err()).unwrap()
}

// ---------- búsqueda ----------
struct Indice { raices: Vec<PathBuf>, v: RwLock<Vec<Entrada>>, listo: AtomicBool, parar: AtomicBool, nacido: Instant }
static INDICE: LazyLock<Mutex<Option<Arc<Indice>>>> = LazyLock::new(Default::default);
pub const TOPE: usize = 5000;

fn indice(raices: Vec<PathBuf>) -> Arc<Indice> {
    let mut i = INDICE.lock().unwrap();
    if let Some(a) = &*i {
        if a.raices == raices && a.nacido.elapsed() < Duration::from_secs(90) { return a.clone(); }
        a.parar.store(true, Relaxed);
    }
    let n = Arc::new(Indice { raices: raices.clone(), v: Default::default(), listo: false.into(), parar: false.into(), nacido: Instant::now() });
    *i = Some(n.clone());
    let x = n.clone();
    std::thread::spawn(move || {
        // por niveles: lo más cercano aparece primero
        let mut cola: std::collections::VecDeque<PathBuf> = raices.into();
        let mut lote = vec![];
        while let Some(d) = cola.pop_front() {
            if x.parar.load(Relaxed) { return; }
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                let enlace = e.file_type().is_ok_and(|t| t.is_symlink());
                if let Some(n) = de_disco(&e, false) { if n.dir && !enlace { cola.push_back(n.ruta.clone()); } lote.push(n); }
            }
            if lote.len() > 400 || cola.is_empty() { x.v.write().unwrap().append(&mut lote); }
            if x.v.read().unwrap().len() > 1_500_000 { break; }
        }
        x.v.write().unwrap().append(&mut lote);
        x.listo.store(true, Relaxed);
    });
    n
}
/// Los tipos que ofrece el buscador: 0 todo, 1 documentos, 2 imágenes, 3 música y videos, 4 carpetas, 5 programas.
pub fn de_clase(e: &Entrada, c: u8) -> bool {
    if c == 0 || c == 4 { return c == 0 || e.dir; }
    if e.dir { return false; }
    let x = e.min.rsplit_once('.').map_or("", |p| p.1);
    match c {
        1 => matches!(x, "doc" | "docx" | "pdf" | "txt" | "rtf" | "odt" | "xls" | "xlsx" | "csv" | "ods" | "ppt" | "pptx" | "odp" | "md" | "epub"),
        2 => matches!(x, "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "heic" | "tif" | "tiff" | "svg" | "ico" | "avif" | "jfif" | "psd"),
        3 => matches!(x, "mp3" | "wav" | "flac" | "m4a" | "ogg" | "wma" | "aac" | "opus" | "mp4" | "mkv" | "avi" | "mov" | "webm" | "wmv" | "m4v" | "mpg" | "mpeg" | "3gp"),
        _ => matches!(x, "exe" | "lnk" | "msi" | "bat" | "cmd" | "appref-ms"),
    }
}
/// Busca por nombre; todas las palabras deben aparecer. Va enviando resultados mientras indexa. `clase`: ver `de_clase`.
pub fn buscar(h: isize, panel: u32, gen: Arc<AtomicU32>, raices: Vec<PathBuf>, q: &str, clase: u8) {
    let g = gen.fetch_add(1, Relaxed) + 1;
    let pal: Vec<String> = q.to_lowercase().split_whitespace().map(String::from).collect();
    std::thread::spawn(move || {
        let ix = indice(raices);
        let (mut i, mut res, mut enviados, mut primera) = (0, Vec::new(), 0, true);
        loop {
            let listo = ix.listo.load(Relaxed);
            {
                let v = ix.v.read().unwrap();
                while i < v.len() && res.len() < TOPE {
                    if de_clase(&v[i], clase) && pal.iter().all(|p| v[i].min.contains(p.as_str())) { res.push(v[i].clone()); }
                    i += 1;
                }
            }
            if gen.load(Relaxed) != g { return; }
            let fin = listo || res.len() >= TOPE;
            if primera || fin || res.len() != enviados {
                enviados = res.len();
                primera = false;
                enviar(h, Mensaje { panel, gen: g, dato: Dato::Hallados(res.clone(), fin, i) });
            }
            if fin { return; }
            std::thread::sleep(Duration::from_millis(120));
        }
    });
}
pub fn invalidar_indice() { if let Some(i) = INDICE.lock().unwrap().take() { i.parar.store(true, Relaxed); } }

// ---------- orden ----------
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Col { Nombre, Fecha, Tipo, Tam }

/// «foto2» antes que «foto10».
pub fn natural(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(p), Some(q)) if p.is_ascii_digit() && q.is_ascii_digit() => {
                let num = |i: &mut std::iter::Peekable<std::str::Chars>| { let mut s = String::new(); while let Some(c) = i.next_if(|c| c.is_ascii_digit()) { if !(s.is_empty() && c == '0') { s.push(c) } } s };
                let (m, n) = (num(&mut x), num(&mut y));
                let o = m.len().cmp(&n.len()).then_with(|| m.cmp(&n));
                if o != Ordering::Equal { return o; }
            }
            (Some(p), Some(q)) => { if p != q { return p.cmp(&q); } x.next(); y.next(); }
        }
    }
}
pub fn ordenar(v: &mut [Entrada], c: Col, asc: bool) {
    // en «Red» cada clase va junta: unidades, ubicaciones y equipos
    v.sort_by(|a, b| a.red.cmp(&b.red).then(b.dir.cmp(&a.dir)).then_with(|| {
        let o = match c {
            Col::Nombre => Ordering::Equal,
            Col::Fecha => (a.fecha & !LOCAL).cmp(&(b.fecha & !LOCAL)),
            Col::Tam => a.tam.cmp(&b.tam),
            Col::Tipo => crate::imagenes::ext(&a.ruta).cmp(&crate::imagenes::ext(&b.ruta)),
        }.then_with(|| natural(&a.min, &b.min));
        if asc { o } else { o.reverse() }
    }));
}

// ---------- renombrar ----------
/// Cambia varios nombres a la vez sin pisar nada. Si algo falla, deja todo como estaba.
pub fn renombrar(pares: &[(PathBuf, PathBuf)]) -> std::result::Result<(), String> {
    let cl = |p: &Path| p.to_string_lossy().to_lowercase();
    let origen: std::collections::HashSet<String> = pares.iter().map(|p| cl(&p.0)).collect();
    let mut vistos = std::collections::HashSet::new();
    for (_, b) in pares {
        let n = b.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if n.trim().is_empty() || n.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) { return Err(format!("«{n}» no sirve como nombre. No se puede usar \\ / : * ? \" < > |")); }
        if !vistos.insert(cl(b)) { return Err(format!("Dos archivos quedarían con el nombre «{n}».")); }
        if !origen.contains(&cl(b)) && b.symlink_metadata().is_ok() { return Err(format!("Ya existe «{n}».")); }
    }
    let mover = |a: &Path, b: &Path| -> io::Result<()> {
        use std::os::windows::ffi::OsStrExt;
        let u = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<u16>>();
        let (x, y) = (u(a), u(b));
        // MoveFileExW sin REPLACE_EXISTING: nunca sobrescribe, a diferencia de std::fs::rename
        unsafe { MoveFileExW(PCWSTR(x.as_ptr()), PCWSTR(y.as_ptr()), MOVE_FILE_FLAGS(0)) }.map_err(|e| io::Error::other(e.message()))
    };
    // dos pasos con nombres provisorios: permite intercambiar a<->b
    let paso: Vec<(PathBuf, PathBuf, PathBuf)> = pares.iter().enumerate().filter(|(_, p)| p.0 != p.1)
        .map(|(i, (a, b))| (a.clone(), a.with_file_name(format!("~lh{}_{i}.tmp", std::process::id())), b.clone())).collect();
    let mut hecho: Vec<(PathBuf, PathBuf)> = vec![];
    for (a, b) in paso.iter().map(|p| (&p.0, &p.1)).chain(paso.iter().map(|p| (&p.1, &p.2))) {
        if let Err(e) = mover(a, b) {
            for (x, y) in hecho.iter().rev() { let _ = mover(y, x); }
            return Err(format!("No se pudo renombrar «{}»: {e}", a.file_name().unwrap_or_default().to_string_lossy()));
        }
        hecho.push((a.clone(), b.clone()));
    }
    // el aspecto de las carpetas sigue al nombre nuevo
    crate::estilo::mover(&paso.iter().map(|p| (p.0.clone(), p.2.clone())).collect::<Vec<_>>());
    Ok(())
}
/// «Foto {n}» -> «Foto 01.jpg»… conservando la extensión de cada archivo.
pub fn en_lote(v: &[Entrada], patron: &str) -> Vec<(PathBuf, PathBuf)> {
    let cifras = v.len().to_string().len();
    let patron = if patron.contains("{n}") || patron.contains("{nombre}") { patron.to_string() } else { format!("{patron} {{n}}") };
    v.iter().enumerate().map(|(i, e)| {
        let (base, ext) = if e.dir { (e.nombre.clone(), String::new()) } else { (e.ruta.file_stem().unwrap_or_default().to_string_lossy().into_owned(), e.ruta.extension().map(|x| format!(".{}", x.to_string_lossy())).unwrap_or_default()) };
        let n = patron.replace("{n}", &format!("{:0cifras$}", i + 1)).replace("{nombre}", &base);
        (e.ruta.clone(), e.ruta.with_file_name(format!("{}{ext}", n.trim())))
    }).collect()
}
#[cfg(test)]
mod pruebas_clase {
    use super::*;
    #[test]
    fn en_red_cada_clase_va_junta() {
        let e = |n: &str, red: u8| Entrada { nombre: n.into(), min: n.to_lowercase(), dir: true, zip: true, red, ..Default::default() };
        let mut v = vec![e("ZETA", 4), e("alfa", 4), e("fotos (\\\\nas) (Z:)", 1), e("Música del salón", 3), e("cine (\\\\nas) (Y:)", 2)];
        for asc in [true, false] {
            ordenar(&mut v, Col::Nombre, asc);
            assert_eq!(v.iter().map(|x| x.red).collect::<Vec<_>>(), [1, 2, 3, 4, 4]);
        }
    }
    #[test]
    fn cada_cosa_en_su_tipo() {
        let e = |n: &str, dir: bool| Entrada { nombre: n.into(), min: n.to_lowercase(), dir, ..Default::default() };
        assert!(de_clase(&e("Informe.PDF", false), 1) && !de_clase(&e("Informe.PDF", false), 2));
        assert!(de_clase(&e("foto.jpeg", false), 2) && de_clase(&e("tema.mp3", false), 3) && de_clase(&e("Juego.lnk", false), 5));
        // una carpeta llamada «fotos.jpg» sigue siendo una carpeta
        assert!(de_clase(&e("fotos.jpg", true), 4) && !de_clase(&e("fotos.jpg", true), 2) && !de_clase(&e("a.txt", false), 4));
        assert!(de_clase(&e("sin_extension", false), 0) && !de_clase(&e("sin_extension", false), 1));
    }
}
