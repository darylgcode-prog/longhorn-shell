//! Lectura de carpetas, comprimidos y búsqueda. Todo en hilos; la ventana recibe los resultados.
use std::cmp::Ordering;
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

pub enum Dato { Lista(Vec<Entrada>), Hallados(Vec<Entrada>, bool, usize), Fallo(String), /** no se pudo entrar porque falta identificarse (en la red) o la contraseña (en un comprimido) */ Llave(String) }
pub struct Mensaje { pub panel: u32, pub gen: u32, pub dato: Dato }
pub static BUZON: Mutex<Vec<(isize, Mensaje)>> = Mutex::new(Vec::new());

fn enviar(h: isize, m: Mensaje) {
    BUZON.lock().unwrap().push((h, m));
    unsafe { let _ = PostMessageW(Some(HWND(h as *mut _)), WM_CARGA, WPARAM(0), LPARAM(0)); }
}

impl Entrada {
    /// Le cambia el nombre (o el lugar) sin volver a leerla del disco.
    pub fn mudar(&mut self, a: PathBuf) { self.nombre = a.file_name().unwrap_or_default().to_string_lossy().into_owned(); self.min = self.nombre.to_lowercase(); self.ruta = a; }
}
fn de_disco(e: &std::fs::DirEntry, ocultos: bool) -> Option<Entrada> { de_datos(e.path(), &e.metadata().ok()?, ocultos) }
fn de_datos(ruta: PathBuf, m: &std::fs::Metadata, ocultos: bool) -> Option<Entrada> {
    let a = m.file_attributes();
    if !ocultos && a & 6 != 0 { return None; }
    let nombre = ruta.file_name()?.to_string_lossy().into_owned();
    // un enlace a carpeta también se abre como carpeta
    Some(Entrada { min: nombre.to_lowercase(), nombre, dir: a & 16 != 0, tam: if a & 16 != 0 { 0 } else { m.file_size() }, fecha: m.last_write_time(), ruta, nube: a & 0x0044_1000 != 0, ..Default::default() })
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
                use crate::comprimidos::{self, Falla};
                let dato = match comprimidos::listar(z, d) {
                    Ok(v) => Dato::Lista(v.into_iter().map(|x| Entrada { min: x.nombre.to_lowercase(), nombre: x.nombre, dir: x.dir, tam: x.tam, fecha: x.fecha, ruta: x.ruta.into(), zip: true, ..Default::default() }).collect()),
                    // la contraseña se pide con el botón que sale junto al aviso
                    Err(e @ Falla::Clave(_)) => Dato::Llave(e.texto()),
                    Err(e) => Dato::Fallo(format!("No se pudo abrir el comprimido: {}", e.texto())),
                };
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
/// Marca de una fecha que ya viene en hora local: no se convierte de nuevo.
pub const LOCAL: u64 = 1 << 62;

/// Primer nombre sin usar: «x», «x (2)», «x (3)»…
pub fn libre(p: &Path, dir: bool) -> PathBuf {
    if p.symlink_metadata().is_err() { return p.into(); }
    let (base, ext) = if dir { (p.file_name(), None) } else { (p.file_stem(), p.extension()) };
    let base = base.unwrap_or_default().to_string_lossy().into_owned();
    let ext = ext.map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (2..).map(|n| p.with_file_name(format!("{base} ({n}){ext}"))).find(|q| q.symlink_metadata().is_err()).unwrap()
}

// ---------- búsqueda ----------
struct Indice {
    raices: Vec<PathBuf>, v: RwLock<Vec<Entrada>>, listo: AtomicBool, parar: AtomicBool, nacido: Instant,
    /** el disco cambió después de leerlo */ viejo: AtomicBool, /** milésimas que tomó leerlo entero */ tardo: AtomicU32, /** búsquedas que lo están usando */ usan: AtomicU32,
}
impl Indice {
    /// ¿Se puede buscar otra vez aquí sin volver a leer el disco?
    fn sirve(&self) -> bool {
        let edad = self.nacido.elapsed();
        // lo que se lee en un momento se relee a la menor duda; un disco entero se conserva más rato
        if self.listo.load(Relaxed) && self.tardo.load(Relaxed) < 600 { edad < Duration::from_secs(6) && !self.viejo.load(Relaxed) } else { edad < Duration::from_secs(90) }
    }
}
static INDICE: LazyLock<Mutex<Option<Arc<Indice>>>> = LazyLock::new(Default::default);
pub const TOPE: usize = 5000;

/// El índice de esas carpetas, y si ya estaba hecho.
fn indice(raices: Vec<PathBuf>) -> (Arc<Indice>, bool) {
    let mut i = INDICE.lock().unwrap();
    if let Some(a) = &*i {
        if a.raices == raices && a.sirve() { a.usan.fetch_add(1, Relaxed); return (a.clone(), true); }
        a.parar.store(true, Relaxed);
    }
    let n = Arc::new(Indice { raices: raices.clone(), v: Default::default(), listo: false.into(), parar: false.into(), nacido: Instant::now(), viejo: false.into(), tardo: 0.into(), usan: 1.into() });
    *i = Some(n.clone());
    let x = n.clone();
    std::thread::spawn(move || {
        // por niveles: lo más cercano aparece primero
        let mut cola: std::collections::VecDeque<PathBuf> = raices.into();
        let mut lote = vec![];
        while let Some(d) = cola.pop_front() {
            // reemplazado por otro, sigue solo mientras quede una búsqueda mirándolo
            if x.parar.load(Relaxed) && x.usan.load(Relaxed) == 0 { return; }
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                let enlace = e.file_type().is_ok_and(|t| t.is_symlink());
                if let Some(n) = de_disco(&e, false) { if n.dir && !enlace { cola.push_back(n.ruta.clone()); } lote.push(n); }
            }
            if lote.len() > 400 || cola.is_empty() { x.v.write().unwrap().append(&mut lote); }
            if x.v.read().unwrap().len() > 1_500_000 { break; }
        }
        x.v.write().unwrap().append(&mut lote);
        x.tardo.store(x.nacido.elapsed().as_millis().min(u32::MAX as u128) as u32, Relaxed);
        x.listo.store(true, Relaxed);
    });
    (n, false)
}
/// Una búsqueda en marcha: mientras exista, su índice se sigue armando.
struct Uso(Arc<Indice>);
impl Drop for Uso { fn drop(&mut self) { self.0.usan.fetch_sub(1, Relaxed); } }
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
/// Busca por nombre; todas las palabras deben aparecer. Va enviando resultados mientras indexa, y después se queda mirando
/// el disco: lo que se borra, cambia de nombre o aparece se refleja en los resultados. `clase`: ver `de_clase`.
pub fn buscar(h: isize, panel: u32, gen: Arc<AtomicU32>, raices: Vec<PathBuf>, q: &str, clase: u8) {
    let g = gen.fetch_add(1, Relaxed) + 1;
    let pal: Vec<String> = q.to_lowercase().split_whitespace().map(String::from).collect();
    std::thread::spawn(move || {
        let calza = |e: &Entrada| de_clase(e, clase) && pal.iter().all(|p| e.min.contains(p.as_str()));
        // vigilar antes de leer: así no se pierde un cambio ocurrido entre medio
        let mut vigia = Vigia::nuevo(&raices);
        let (ix, usado) = indice(raices.clone());
        let ix = Uso(ix);
        // un índice de hace rato puede nombrar cosas que ya no están; en la red preguntar una por una sería lento
        let dudar = usado && !raices.iter().any(|r| crate::vecindad::es_red(r));
        let (mut i, mut res, mut enviados, mut primera, mut fin) = (0, Vec::<Entrada>::new(), 0, true, false);
        let (mut idos, mut puestos) = (std::collections::HashSet::<PathBuf>::new(), std::collections::HashSet::<PathBuf>::new());
        loop {
            let mut avisar = false;
            if !fin {
                let listo = ix.0.listo.load(Relaxed);
                let mut n = vec![];
                {
                    let v = ix.0.v.read().unwrap();
                    while i < v.len() && res.len() + n.len() < TOPE { if calza(&v[i]) { n.push(v[i].clone()); } i += 1; }
                }
                n.retain(|e| !puestos.contains(&e.ruta) && (!(dudar || !idos.is_empty() && e.ruta.ancestors().any(|a| idos.contains(a))) || e.ruta.symlink_metadata().is_ok()));
                res.append(&mut n);
                fin = listo || res.len() >= TOPE;
                avisar = primera || fin || res.len() != enviados;
            }
            if gen.load(Relaxed) != g { return; }
            for c in vigia.leer() {
                ix.0.viejo.store(true, Relaxed);
                if !fin { if let Cambio::Quita(p) | Cambio::Nombre(p, _) = &c { idos.insert(p.clone()); } }
                avisar |= c.aplicar(&mut res, &raices, &calza, if fin { None } else { Some(&mut puestos) });
            }
            if avisar {
                enviados = res.len();
                primera = false;
                enviar(h, Mensaje { panel, gen: g, dato: Dato::Hallados(res.clone(), fin, i) });
            }
            if fin && vigia.0.is_empty() { return; }
            std::thread::sleep(Duration::from_millis(if fin { 200 } else { 120 }));
        }
    });
}

/// Un cambio en el disco, visto por el vigía.
#[derive(Debug, PartialEq)]
enum Cambio { Quita(PathBuf), Pon(PathBuf), Nombre(PathBuf, PathBuf), /** hubo demasiados y se perdió la cuenta */ Muchos }
impl Cambio {
    /// Pone al día los resultados. Devuelve si cambiaron. En `puestos` anota lo agregado, para que el índice no lo repita.
    fn aplicar(self, res: &mut Vec<Entrada>, raices: &[PathBuf], calza: &dyn Fn(&Entrada) -> bool, mut puestos: Option<&mut std::collections::HashSet<PathBuf>>) -> bool {
        let n = res.len();
        match self {
            Cambio::Quita(p) => { res.retain(|e| !e.ruta.starts_with(&p)); res.len() != n }
            Cambio::Muchos => { res.retain(|e| e.ruta.symlink_metadata().is_ok()); res.len() != n }
            Cambio::Nombre(a, b) => {
                if !res.iter().any(|e| e.ruta.starts_with(&a)) { return Cambio::Pon(b).aplicar(res, raices, calza, puestos); }
                // lo que estaba a la vista sigue ahí con su nombre nuevo, aunque ya no diga lo que se buscó
                res.retain(|e| e.ruta != b);
                for e in res.iter_mut() {
                    let Ok(r) = e.ruta.strip_prefix(&a) else { continue };
                    let n = if r.as_os_str().is_empty() { b.clone() } else { b.join(r) };
                    e.mudar(n);
                    if let Some(q) = &mut puestos { q.insert(e.ruta.clone()); }
                }
                true
            }
            Cambio::Pon(p) => {
                let Some(e) = p.symlink_metadata().ok().and_then(|m| de_datos(p.clone(), &m, false)) else { return false };
                if !e.dir && !calza(&e) { return false; }
                // lo que está dentro de una carpeta oculta no se busca
                let tapado = |q: &Path| q.symlink_metadata().is_ok_and(|m| m.file_attributes() & 6 != 0);
                if p.ancestors().skip(1).take_while(|q| !raices.iter().any(|r| r == q)).any(tapado) { return false; }
                // una carpeta traída de otro lado avisa solo por ella: lo de adentro se mira aparte
                let mut cola = if e.dir { vec![e.ruta.clone()] } else { vec![] };
                let mut v = vec![e];
                while let Some(d) = cola.pop() {
                    if v.len() > 5000 { break; }
                    for x in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                        let enlace = x.file_type().is_ok_and(|t| t.is_symlink());
                        if let Some(x) = de_disco(&x, false) { if x.dir && !enlace { cola.push(x.ruta.clone()); } v.push(x); }
                    }
                }
                let ya: std::collections::HashSet<PathBuf> = res.iter().map(|e| e.ruta.clone()).collect();
                for e in v.into_iter().filter(|e| calza(e) && !ya.contains(&e.ruta)) {
                    if res.len() >= TOPE { break; }
                    if let Some(q) = &mut puestos { q.insert(e.ruta.clone()); }
                    res.push(e);
                }
                res.len() != n
            }
        }
    }
}
/// Mira unas carpetas con todo lo que tienen adentro.
struct Vigia(Vec<Box<Ojo>>);
struct Ojo { raiz: PathBuf, h: HANDLE, o: windows::Win32::System::IO::OVERLAPPED, b: Vec<u32> }
impl Vigia {
    fn nuevo(raices: &[PathBuf]) -> Vigia { Vigia(raices.iter().filter_map(|r| Ojo::abrir(r)).collect()) }
    /// Lo que cambió desde la última vez, en orden. No espera.
    fn leer(&mut self) -> Vec<Cambio> {
        let mut v = vec![];
        self.0.retain_mut(|o| o.vaciar(&mut v));
        // los cambios suelen venir de a varios (renombrar pasa por un nombre provisorio): se espera un momento para verlos juntos
        if !v.is_empty() { std::thread::sleep(Duration::from_millis(40)); self.0.retain_mut(|o| o.vaciar(&mut v)); }
        v
    }
}
impl Ojo {
    fn abrir(raiz: &Path) -> Option<Box<Ojo>> {
        let u: Vec<u16> = std::os::windows::ffi::OsStrExt::encode_wide(raiz.as_os_str()).chain([0]).collect();
        let h = unsafe { CreateFileW(PCWSTR(u.as_ptr()), FILE_LIST_DIRECTORY.0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, None, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED, None) }.ok()?;
        let mut o = Box::new(Ojo { raiz: raiz.into(), h, o: Default::default(), b: vec![0; 16 * 1024] });
        o.pedir().then_some(o)
    }
    fn pedir(&mut self) -> bool {
        // la caja no se mueve de lugar: Windows escribe en `b` y en `o` cuando algo pasa
        unsafe { ReadDirectoryChangesW(self.h, self.b.as_mut_ptr() as *mut _, (self.b.len() * 4) as u32, true, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME, None, Some(&mut self.o), None) }.is_ok()
    }
    /// Lee todo lo que haya: cada aviso de Windows trae solo una parte.
    fn vaciar(&mut self, v: &mut Vec<Cambio>) -> bool {
        for _ in 0..50 { let n = v.len(); if !self.leer(v) { return false; } if v.len() == n { break; } }
        true
    }
    /// Devuelve si se puede seguir mirando.
    fn leer(&mut self, v: &mut Vec<Cambio>) -> bool {
        use windows::Win32::System::IO::GetOverlappedResult;
        let mut n = 0;
        match unsafe { GetOverlappedResult(self.h, &self.o, &mut n, false) } {
            Ok(()) => { if n == 0 { v.push(Cambio::Muchos) } else { let b = unsafe { std::slice::from_raw_parts(self.b.as_ptr() as *const u8, (n as usize).min(self.b.len() * 4)) }; descifrar_avisos(b, &self.raiz, v); } self.pedir() }
            Err(e) => e.code() == ERROR_IO_INCOMPLETE.to_hresult(),
        }
    }
}
impl Drop for Ojo {
    fn drop(&mut self) {
        use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult};
        // hasta que Windows suelte el pedido no se puede liberar la memoria donde escribe
        unsafe { let mut n = 0; if CancelIoEx(self.h, Some(&self.o)).is_ok() { let _ = GetOverlappedResult(self.h, &self.o, &mut n, true); } let _ = CloseHandle(self.h); }
    }
}
/// Los avisos de Windows vienen encadenados: cuánto falta para el siguiente, qué pasó, largo del nombre y el nombre.
fn descifrar_avisos(b: &[u8], raiz: &Path, v: &mut Vec<Cambio>) {
    let n = |i: usize| b.get(i..i + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as usize);
    let (mut i, mut antes) = (0, None);
    while let (Some(sigue), Some(que), Some(largo)) = (n(i), n(i + 4), n(i + 8)) {
        let Some(t) = b.get(i + 12..i + 12 + largo) else { break };
        let t: Vec<u16> = t.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let p = raiz.join(<std::ffi::OsString as std::os::windows::ffi::OsStringExt>::from_wide(&t));
        match que { 1 => v.push(Cambio::Pon(p)), 2 => v.push(Cambio::Quita(p)), 4 => antes = Some(p), 5 => v.push(match antes.take() { Some(a) => Cambio::Nombre(a, p), None => Cambio::Pon(p) }), _ => {} }
        if sigue == 0 { break; }
        i += sigue;
    }
    if let Some(a) = antes { v.push(Cambio::Quita(a)); }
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
mod pruebas_busqueda {
    use super::*;
    #[test]
    fn renombrar_se_ve_de_una_vez() {
        let d = std::env::temp_dir().join(format!("lh_vigia_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.txt"), b"x").unwrap();
        let mut g = Vigia::nuevo(&[d.clone()]);
        renombrar(&[(d.join("a.txt"), d.join("b.txt"))]).unwrap();
        let mut res = vec![de_datos(d.join("a.txt"), &d.join("b.txt").metadata().unwrap(), false).unwrap()];
        let fin = Instant::now() + Duration::from_secs(5);
        let mut v = vec![];
        while v.is_empty() && Instant::now() < fin { v = g.leer(); std::thread::sleep(Duration::from_millis(10)); }
        for c in v { c.aplicar(&mut res, &[d.clone()], &|_| true, None); }
        assert_eq!(res.iter().map(|e| e.ruta.clone()).collect::<Vec<_>>(), [d.join("b.txt")]);
        drop(g);
        std::fs::remove_dir_all(&d).unwrap();
    }
    /// Espera a que la búsqueda diga algo que cumpla `f`, y lo devuelve ordenado por nombre.
    fn hasta(h: isize, f: impl Fn(&[String]) -> bool) -> Vec<String> {
        let (fin, mut u) = (Instant::now() + Duration::from_secs(8), vec![]);
        while Instant::now() < fin {
            let mut b = BUZON.lock().unwrap();
            for x in b.iter().filter(|x| x.0 == h) { if let Dato::Hallados(v, _, _) = &x.1.dato { u = v.iter().map(|e| e.nombre.clone()).collect(); u.sort(); } }
            b.retain(|x| x.0 != h);
            drop(b);
            if f(&u) { return u; }
            std::thread::sleep(Duration::from_millis(20));
        }
        u
    }
    #[test]
    fn los_resultados_siguen_al_disco() {
        let d = std::env::temp_dir().join(format!("lh_busca_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("sub")).unwrap();
        for n in ["nota 1.txt", "nota 2.txt", "sub/nota 3.txt", "otra.txt"] { std::fs::write(d.join(n), b"x").unwrap(); }
        // el aviso va a una ventana que no existe: solo interesa lo que queda en el buzón
        let (h, gen) = (-771isize, Arc::new(AtomicU32::new(0)));
        buscar(h, 1, gen.clone(), vec![d.clone()], "nota", 0);
        assert_eq!(hasta(h, |v| v.len() == 3), ["nota 1.txt", "nota 2.txt", "nota 3.txt"]);
        std::fs::remove_file(d.join("nota 1.txt")).unwrap();
        assert_eq!(hasta(h, |v| v.len() == 2), ["nota 2.txt", "nota 3.txt"]);
        // una nueva aparece; una que no calza, no
        std::fs::write(d.join("ajena.txt"), b"x").unwrap();
        std::fs::write(d.join("sub/nota 9.txt"), b"x").unwrap();
        assert_eq!(hasta(h, |v| v.len() == 3), ["nota 2.txt", "nota 3.txt", "nota 9.txt"]);
        // renombrada desde el Explorador (pasa por un nombre provisorio): sigue a la vista con el nombre nuevo
        renombrar(&[(d.join("nota 2.txt"), d.join("informe.txt"))]).unwrap();
        assert_eq!(hasta(h, |v| v.contains(&"informe.txt".to_string())), ["informe.txt", "nota 3.txt", "nota 9.txt"]);
        // al irse una carpeta se va lo que tenía
        std::fs::remove_dir_all(d.join("sub")).unwrap();
        assert_eq!(hasta(h, |v| v.len() == 1), ["informe.txt"]);
        // y buscar de nuevo no trae fantasmas del índice anterior
        buscar(h, 1, gen.clone(), vec![d.clone()], "nota", 0);
        assert_eq!(hasta(h, |v| v.is_empty()), Vec::<String>::new());
        gen.fetch_add(1, Relaxed);
        std::thread::sleep(Duration::from_millis(350));
        // terminada la búsqueda, la carpeta queda suelta y se puede borrar
        std::fs::remove_dir_all(&d).unwrap();
        assert!(!d.exists());
    }
    #[test]
    fn los_avisos_de_windows_se_leen_en_orden() {
        let aviso = |que: u32, n: &str, ultimo: bool| { let t: Vec<u8> = n.encode_utf16().flat_map(|c| c.to_le_bytes()).collect(); let largo = (12 + t.len()).next_multiple_of(4); let mut b = vec![]; for x in [if ultimo { 0 } else { largo as u32 }, que, t.len() as u32] { b.extend(x.to_le_bytes()); } b.extend(t); b.resize(largo, 0); b };
        let b = [aviso(1, "a.txt", false), aviso(4, "b.txt", false), aviso(5, "ñandú.txt", false), aviso(2, "sub\\c.txt", true)].concat();
        let (r, mut v) = (Path::new("C:\\x"), vec![]);
        descifrar_avisos(&b, r, &mut v);
        assert_eq!(v, [Cambio::Pon(r.join("a.txt")), Cambio::Nombre(r.join("b.txt"), r.join("ñandú.txt")), Cambio::Quita(r.join("sub\\c.txt"))]);
        // cortado a la mitad no se lee de más
        let mut v = vec![];
        descifrar_avisos(&b[..20], r, &mut v);
        assert!(v.is_empty());
    }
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
