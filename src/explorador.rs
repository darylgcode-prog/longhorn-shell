//! Explorador Longhorn 2030: ventana de vidrio con pestañas, dos paneles, miniaturas,
//! vista previa, búsqueda instantánea, comprimidos como carpetas y renombrado en lote.
use crate::{archivos::*, barra::carpeta_icono, campo::Campo, gfx::*, imagenes::{self, Tipo}, ops, portapapeles as pp, sistema::*};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU32;
use std::sync::Arc;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Ole::RevokeDragDrop;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

mod panorama;
mod pilas;
pub(crate) mod vista;
use vista::wp;
use crate::reproductor as rep;
use crate::estilo::{self, Estilo};

const WM_CINE: u32 = WM_USER + 46;

const TIT: f32 = 40.0; // pestañas
const NAV: f32 = 50.0;
const HER: f32 = 34.0;
const LAT: f32 = 204.0;
const DET: f32 = 74.0;
const BOT: f32 = 46.0; // ancho de los botones de ventana
const FILA: f32 = 28.0;
const CAB: f32 = 26.0; // títulos de columnas
const CW: f32 = 116.0;
const CH: f32 = 122.0;

const LUGARES: [(&str, GUID); 6] = [
    ("Escritorio", FOLDERID_Desktop), ("Documentos", FOLDERID_Documents), ("Descargas", FOLDERID_Downloads),
    ("Imágenes", FOLDERID_Pictures), ("Música", FOLDERID_Music), ("Videos", FOLDERID_Videos),
];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Z {
    Pest(usize), CerrarPest(usize), MasPest, Min, Max, Cerrar, Atras, Adelante, Miga(usize), Barra, Buscar, BorrarBusq,
    EColor(u8), EPropio, EForma(u8), EEmb(u8), EFoto(u8), EWin, EQuitar, EGuardar,
    Pilas, PModo(u8), Pila(usize, usize), Abanico(usize, usize), PTodos, PCerrar, PVolver,
    Pano, Linea, Tarea(u8), Filtro(u8), Franja,
    Nueva, Renombrar, Eliminar, Cuad, Lista, Dos, Previa, Terminal, Vidrio, Extraer, Equipo, Papelera, Lugar(usize), Unidad(usize),
    Col(Col), Tarjeta(usize), Aceptar, Cancelar, Fondo, Entrada, Tapa,
    Red, UnidadRed, Llave(usize), /** detener la extracción */ NoExtraer,
    /** la barra de desplazamiento de un panel */ Riel(usize), Orden, /** los botones que no cupieron */ Mas,
}
#[derive(Clone, Copy, PartialEq)]
enum Foco { Archivos, Buscar, Dir, Nombre }

struct Panel {
    id: u32, gen: Arc<AtomicU32>, lugar: Lugar, hist: Vec<Lugar>, pos: usize, ents: Vec<Entrada>, cur: Option<usize>, ancla: usize,
    desp: f32, meta: f32, busq: Campo, cargando: bool, fallo: Option<String>, /** el fallo es que falta identificarse en la red */ llave: bool, tras: Option<String>, area: R, revisados: usize,
    /// con filtro, `ents` tiene solo lo visible y `todas` la lista completa
    filtro: u8, todas: Vec<Entrada>, cuenta: [usize; 5], pano: panorama::Pano,
    pilas: pilas::Pilas, /** viendo un montón por dentro: cómo se agrupó y cuál */ grupo: Option<(u8, String)>,
}
struct Pestana { p: Vec<Panel>, foco: usize }
struct Unidad { ruta: PathBuf, texto: String, total: u64, libre: u64, /** de la red: su clase en `vecindad`; 0 si es un disco de este equipo */ red: u8 }
/// Ventana «Personalizar carpeta».
struct Aspecto { rutas: Vec<PathBuf>, e: Estilo, error: Option<String> }
struct Dialogo { campo: Campo, v: Vec<Entrada>, error: Option<String> }

#[derive(Default)]
struct Latido { fin: std::sync::atomic::AtomicBool, espera: std::sync::atomic::AtomicBool }
const WM_LATIDO: u32 = WM_USER + 47;
#[cfg(feature = "volcar")]
const WM_PRUEBA_SOLTAR: u32 = WM_USER + 95;
impl Drop for E { fn drop(&mut self) { self.parar(); } }

/// Lo que hay que hacer sin tener tomado el estado (abre menús o reparte mensajes).
enum Ef { Ver(Vec<(PathBuf, bool)>, usize), Abrir(PathBuf), Menu(Vec<Entrada>, bool), MenuFondo, Arrastrar(Vec<PathBuf>), Aviso(String), Presentar(Vec<(PathBuf, bool)>, usize), Props(PathBuf), PedirColor, PedirFoto, Cerrar, Papelera, Terminal(PathBuf), Eliminar(Vec<PathBuf>, bool), Pegar(PathBuf), Zip(PathBuf, PathBuf), Extraer(PathBuf), /** identificarse en un sitio de la red */ Conectar(String), /** la ventana de Windows para conectar (o desconectar) una unidad de red */ UnidadRed(bool), MenuRed(Entrada), /** pedir la contraseña de un comprimido para ver su lista */ Clave(PathBuf), PropsDe(Vec<PathBuf>), MenuOrden, MenuMas }

/// Avisan a la ventana que un hilo de comprimidos dejó algo dicho, o que la extracción avanzó.
const WM_EXTRAE: u32 = WM_USER + 49;
/// La extracción que corre en esta ventana.
struct Extrae { z: PathBuf, a: Arc<crate::comprimidos::Avance> }
/// Para qué se pide la contraseña: se retoma al tenerla.
enum Que { Abrir(PathBuf), Extraer, Lista }
/// Lo que un hilo de comprimidos le cuenta a su ventana.
enum Comp { Clave(PathBuf, Que, /** la que había no sirvió */ bool), Fin(std::result::Result<PathBuf, crate::comprimidos::Falla>) }
static COMP: std::sync::Mutex<Vec<(isize, Comp)>> = std::sync::Mutex::new(Vec::new());
fn avisar_comp(h: isize, c: Comp) { COMP.lock().unwrap().push((h, c)); unsafe { let _ = PostMessageW(Some(HWND(h as *mut _)), WM_EXTRAE, WPARAM(0), LPARAM(0)); } }

/// Un botón de la barra: su texto, qué hace, si se puede usar y si está marcado. Sin texto es una separación.
type Boton = (&'static str, Z, bool, bool);
/// Las formas de ordenar, con el nombre con que se guardan.
const ORDENES: [(&str, Col, &str); 4] = [("Nombre", Col::Nombre, "nombre"), ("Fecha", Col::Fecha, "fecha"), ("Tipo", Col::Tipo, "tipo"), ("Tamaño", Col::Tam, "tam")];
/// Lo más natural para cada una: los nombres de la A a la Z; lo más nuevo y lo más grande, primero.
fn de_menor(c: Col) -> bool { matches!(c, Col::Nombre | Col::Tipo) }
/// El orden guardado («fecha no»: por fecha, de mayor a menor). Si no se entiende, por nombre.
fn orden_guardado(t: Option<String>) -> (Col, bool) {
    let t = t.unwrap_or_default();
    let mut p = t.split_whitespace();
    let c = p.next().and_then(|n| ORDENES.iter().find(|o| o.2 == n)).map_or(Col::Nombre, |o| o.1);
    (c, match p.next() { Some("si") => true, Some("no") => false, _ => de_menor(c) })
}
/// Una fila del panel izquierdo tomada con el mouse para cambiarla de puesto.
struct Mueve { z: Z, y0: f32, /** se movió lo bastante: es un arrastre y no un clic */ va: bool, /** el puesto donde quedaría */ a: usize }
/// `x` cambiada al puesto `a` de la lista.
fn con_movida<T: Clone + PartialEq>(v: &[T], x: &T, a: usize) -> Vec<T> {
    let mut o: Vec<T> = v.iter().filter(|q| *q != x).cloned().collect();
    if o.len() < v.len() { o.insert(a.min(o.len()), x.clone()); }
    o
}
/// El orden guardado de «Lugares»: del 0 al 5 las carpetas de `LUGARES` y el 6 la Papelera. Si no es eso mismo, el de siempre.
fn orden_lugares(t: Option<String>) -> Vec<u8> {
    let v: Vec<u8> = t.unwrap_or_default().split(',').filter_map(|x| x.trim().parse().ok()).collect();
    let mut o = v.clone();
    o.sort();
    if o == (0..=6).collect::<Vec<u8>>() { v } else { (0..=6).collect() }
}

struct E {
    h: HWND, s: f32, w: f32, a: f32, pest: Vec<Pestana>, act: usize, zonas: Vec<(R, Z)>, sobre: Option<Z>, sobre_i: Option<(usize, usize)>, asomo: crate::asoma::Asomo, raton: (f32, f32),
    foco: Foco, dir: Campo, dlg: Option<Dialogo>, asp: Option<Aspecto>, previa: Option<(PathBuf, Option<Vec<String>>)>, unidades: Vec<Unidad>, lugares: Vec<Option<PathBuf>>,
    cuad: bool, col: Col, asc: bool, ocultos: bool, banda: Option<((f32, f32), Vec<bool>)>, baja: Option<(f32, f32, usize, bool)>, soltar: Option<(usize, Option<usize>)>,
    ef: Vec<Ef>, deshacer: Vec<Vec<(PathBuf, PathBuf)>>, animando: bool, tipeo: (String, u64), nc: Option<Z>, extrae: Option<Extrae>,
    /** la barra de desplazamiento tomada con el mouse: panel y desde qué parte de ella */ riel: Option<(usize, f32)>, /** botones que no cupieron en la barra: están en «…» */ resto: RefCell<Vec<Boton>>,
    mueve: Option<Mueve>, orden_lug: Vec<u8>, orden_uni: Vec<String>, /** dónde quedaron dibujadas las filas: y de la primera de «Lugares», y de la primera unidad, alto de cada unidad y cuántas se ven */ lat: Cell<(f32, f32, f32, usize)>,
    pilas: bool, modo_pilas: u8, abanico: Option<pilas::Abanico>,
    pano: bool, banda_si: bool, llegada: std::time::Instant, tirar: Option<(f32, f32, bool)>,
    cine: Option<HWND>, puesto: Option<(PathBuf, [i32; 4])>,
    /// `todo`: hay que redibujar la ventana entera y no solo la pared de fotos
    todo: Cell<bool>, mio: Cell<bool>, aparte: bool, paredes: Vec<usize>, lienzo: Option<vista::Lienzo>, latido: Option<Arc<Latido>>, reloj: std::time::Instant,
}

thread_local! {
    static VS: RefCell<Vec<(isize, std::rc::Rc<RefCell<E>>)>> = const { RefCell::new(vec![]) };
    static SOLO: Cell<bool> = const { Cell::new(false) };
    static ID: Cell<u32> = const { Cell::new(0) };
}
/// En modo suelto, el proceso termina con su última ventana.
pub fn cerrar_si_solo() {
    if SOLO.with(|s| s.get()) && VS.with(|v| v.borrow().is_empty()) && crate::visor::ninguna() { unsafe { PostQuitMessage(0); } }
}
pub fn modo_solo() { SOLO.with(|s| s.set(true)); }
fn de(h: HWND) -> Option<std::rc::Rc<RefCell<E>>> { VS.with(|v| v.borrow().iter().find(|x| x.0 == h.0 as isize).map(|x| x.1.clone())) }
pub fn conocida(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok().map(PathBuf::from);
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}
/// «shell:…», una ruta, un .zip, «Este equipo», «Red» o un equipo de la red («\\servidor»).
fn interpretar(t: &str) -> Option<Lugar> {
    let t = t.trim().trim_matches('"');
    let id = match t {
        "" => return None,
        "shell:MyComputerFolder" => return Some(Lugar::Equipo),
        "shell:NetworkPlacesFolder" => return Some(Lugar::Red(String::new())),
        "shell:Personal" => Some(FOLDERID_Documents), "shell:My Pictures" => Some(FOLDERID_Pictures),
        "shell:My Music" => Some(FOLDERID_Music), "shell:Downloads" => Some(FOLDERID_Downloads), _ => None,
    };
    if let Some(i) = id { return conocida(&i).map(Lugar::Dir); }
    if t.eq_ignore_ascii_case("este equipo") { return Some(Lugar::Equipo); }
    if t.eq_ignore_ascii_case("red") { return Some(Lugar::Red(String::new())); }
    // %VARIABLES% como en Windows
    let mut o = String::new();
    let mut partes = t.split('%');
    o.push_str(partes.next().unwrap_or(""));
    while let Some(v) = partes.next() {
        match (std::env::var(v), partes.next()) { (Ok(x), Some(r)) => { o.push_str(&x); o.push_str(r); } (_, r) => { o.push('%'); o.push_str(v); if let Some(r) = r { o.push('%'); o.push_str(r); } } }
    }
    if o.len() == 2 && o.ends_with(':') { o.push('\\'); }
    // a la red no se le pregunta aquí: un equipo apagado dejaría la ventana pegada. Si no existe, lo dirá al abrirlo
    let o = if o.starts_with("//") { o.replace('/', "\\") } else { o };
    if let Some((_, c)) = crate::vecindad::partes(&o) {
        let o = o.trim_end_matches('\\');
        return Some(if c.is_empty() { Lugar::Red(o.into()) } else if crate::comprimidos::es(Path::new(o)) { Lugar::Zip(o.into(), String::new()) } else { Lugar::Dir(o.into()) });
    }
    let p = PathBuf::from(o);
    if !p.is_absolute() { return None; }
    if p.is_file() { return if crate::comprimidos::es(&p) { Some(Lugar::Zip(p, String::new())) } else { p.parent().map(|d| Lugar::Dir(d.into())) }; }
    if p.is_dir() { Some(Lugar::Dir(p)) } else { None }
}

impl Panel {
    fn nuevo(l: Lugar) -> Panel {
        let id = ID.with(|i| { i.set(i.get() + 1); i.get() });
        Panel { id, gen: Default::default(), lugar: l.clone(), hist: vec![l], pos: 0, ents: vec![], cur: None, ancla: 0, desp: 0.0, meta: 0.0, busq: Default::default(), cargando: true, fallo: None, llave: false, tras: None, area: R::default(), revisados: 0, filtro: 0, todas: vec![], cuenta: [0; 5], pano: Default::default(), pilas: Default::default(), grupo: None }
    }
    fn lista(&self, cuad: bool) -> R { if cuad { self.area } else { r(self.area.x, self.area.y + CAB, self.area.w, self.area.h - CAB) } }
    fn cols(&self) -> usize { (((self.area.w - 20.0) / CW) as usize).max(1) }
    fn rect(&self, i: usize, cuad: bool) -> R {
        let a = self.lista(cuad);
        if cuad {
            let c = self.cols();
            let paso = (a.w - 20.0) / c as f32;
            r(a.x + 8.0 + (i % c) as f32 * paso + (paso - CW) / 2.0, a.y + 8.0 + (i / c) as f32 * CH - self.desp, CW, CH - 4.0)
        } else { r(a.x + 6.0, a.y + 2.0 + i as f32 * FILA - self.desp, a.w - 20.0, FILA) }
    }
    fn alto(&self, cuad: bool) -> f32 { if self.pilas.alto > 0.0 { self.pilas.alto } else if cuad { self.ents.len().div_ceil(self.cols()) as f32 * CH + 16.0 } else { self.ents.len() as f32 * FILA + 8.0 } }
    fn visibles(&self, cuad: bool) -> std::ops::Range<usize> {
        let a = self.lista(cuad);
        let n = self.ents.len();
        let (c, h) = if cuad { (self.cols(), CH) } else { (1, FILA) };
        let i = ((self.desp - 10.0).max(0.0) / h) as usize * c;
        i.min(n)..(i + ((a.h / h) as usize + 3) * c).min(n)
    }
    fn en(&self, x: f32, y: f32, cuad: bool) -> Option<usize> {
        if !self.lista(cuad).contiene(x, y) { return None; }
        self.visibles(cuad).find(|i| self.rect(*i, cuad).contiene(x, y))
    }
    fn limitar(&mut self, cuad: bool) {
        let m = (self.alto(cuad) - self.lista(cuad).h).max(0.0);
        self.meta = self.meta.clamp(0.0, m);
        self.desp = self.desp.clamp(0.0, m);
    }
    /// La barra de desplazamiento: por dónde corre (lo que se puede pulsar) y dónde va. Nada si todo cabe.
    fn riel(&self, cuad: bool) -> Option<(R, R)> {
        let (l, al) = (self.lista(cuad), self.alto(cuad));
        if al <= l.h { return None; }
        let t = (l.h * l.h / al).max(30.0);
        Some((r(l.x + l.w - 14.0, l.y + 1.0, 13.0, l.h - 2.0), r(l.x + l.w - 9.0, l.y + 4.0 + (l.h - t - 8.0) * self.desp / (al - l.h), 5.0, t)))
    }
    /// Lleva el borde de arriba de la barra a `y`, y la lista con ella.
    fn llevar_riel(&mut self, y: f32, cuad: bool) {
        let Some((_, b)) = self.riel(cuad) else { return };
        let l = self.lista(cuad);
        let f = ((y - l.y - 4.0) / (l.h - b.h - 8.0).max(1.0)).clamp(0.0, 1.0);
        self.desp = f * (self.alto(cuad) - l.h);
        self.meta = self.desp;
    }
    /// Cambia los resultados por otros más nuevos: lo elegido sigue elegido, sea uno o muchos.
    fn recambiar(&mut self, mut v: Vec<Entrada>) {
        let ruta = |i: Option<usize>| i.and_then(|i| self.ents.get(i)).map(|e| e.ruta.clone());
        let (cur, ancla) = (ruta(self.cur), ruta(Some(self.ancla)));
        let sel: std::collections::HashSet<&Path> = self.ents.iter().filter(|e| e.sel).map(|e| e.ruta.as_path()).collect();
        for e in &mut v { e.sel = sel.contains(e.ruta.as_path()); }
        let en = |r: Option<PathBuf>| r.and_then(|r| v.iter().position(|e| e.ruta == r));
        self.cur = en(cur);
        self.ancla = en(ancla).or(self.cur).unwrap_or(0);
        self.ents = v;
    }
    fn mostrar(&mut self, i: usize, cuad: bool) {
        let (a, q) = (self.lista(cuad), self.rect(i, cuad));
        let y = q.y + self.desp - a.y;
        if y < self.meta + 4.0 { self.meta = y - 6.0 }
        if y + q.h > self.meta + a.h - 4.0 { self.meta = y + q.h - a.h + 6.0 }
        self.limitar(cuad);
    }
    fn elegir(&mut self, i: usize, ctrl: bool, may: bool) {
        if may {
            let (a, b) = (self.ancla.min(i), self.ancla.max(i));
            for (k, e) in self.ents.iter_mut().enumerate() { e.sel = (a..=b).contains(&k) || (ctrl && e.sel); }
        } else {
            if ctrl { if let Some(e) = self.ents.get_mut(i) { e.sel ^= true; } } else { for (k, e) in self.ents.iter_mut().enumerate() { e.sel = k == i; } }
            self.ancla = i;
        }
        self.cur = Some(i);
    }
    fn sel(&self) -> Vec<Entrada> { self.ents.iter().filter(|e| e.sel).cloned().collect() }
    fn rutas_sel(&self) -> Vec<PathBuf> { self.ents.iter().filter(|e| e.sel && !e.zip).map(|e| e.ruta.clone()).collect() }
    fn cargar(&mut self, h: HWND, ocultos: bool) { self.cargando = true; self.fallo = None; self.llave = false; cargar(h.0 as isize, self.id, self.gen.clone(), self.lugar.clone(), ocultos); }
}
impl Drop for Panel { fn drop(&mut self) { self.gen.fetch_add(1, std::sync::atomic::Ordering::Relaxed); } }

pub fn abrir_ventana(ruta: Option<&str>) {
    let mut act = 0;
    let mut v: Vec<Lugar> = ruta.and_then(interpretar).into_iter().collect();
    if v.is_empty() && ruta.is_none() && VS.with(|v| v.borrow().is_empty()) {
        // primera ventana: vuelven las pestañas de la última vez
        if let Some(t) = leer("sesion.txt") {
            let mut l = t.lines();
            act = l.next().and_then(|n| n.parse().ok()).unwrap_or(0);
            // las pestañas que estaban en la red vuelven también: no se comprueban aquí, se abren aparte sin congelar el arranque
            v = l.filter_map(interpretar).collect();
        }
    }
    if v.is_empty() { v.push(Lugar::Equipo); }
    if let Err(e) = crear(v, act) {
        let u = ws(&format!("No se pudo abrir el explorador:\n{}", e.message()));
        unsafe { MessageBoxW(None, PCWSTR(u.as_ptr()), w!("Longhorn"), MB_ICONERROR); }
    }
}
pub fn abrir_equipo() { let _ = crear(vec![Lugar::Equipo], 0); }
/// Abre la carpeta con el cuadro de personalizar ya puesto.
pub fn personalizar_en(d: &Path, rutas: Vec<PathBuf>) {
    abrir_ventana(d.to_str());
    if let Some(e) = VS.with(|v| v.borrow().last().map(|v| v.1.clone())) { let mut e = e.borrow_mut(); e.personalizar(rutas); e.pintar(); }
}
fn crear(v: Vec<Lugar>, act: usize) -> Result<()> {
    crate::sonidos::tocar(crate::sonidos::S::Abrir);
    unsafe {
        clase(w!("LonghornExplorador"), Some(wp));
        let s = escala();
        // sin WS_SYSMENU, Windows no dibuja sus botones debajo de los nuestros
        let h = CreateWindowExW(WS_EX_APPWINDOW, w!("LonghornExplorador"), w!("Explorador"), WS_POPUP | WS_THICKFRAME | WS_CAPTION | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_CLIPCHILDREN,
            (90.0 * s) as i32, (60.0 * s) as i32, (1120.0 * s) as i32, (720.0 * s) as i32, None, None, None, None)?;
        let n = v.len();
        let orden = orden_guardado(leer("orden.txt"));
        let mut e = E {
            h, s, w: 0.0, a: 0.0, pest: v.into_iter().map(|l| Pestana { p: vec![Panel::nuevo(l)], foco: 0 }).collect(), act: act.min(n - 1), zonas: vec![], sobre: None, sobre_i: None, asomo: Default::default(), raton: (-1.0, -1.0),
            foco: Foco::Archivos, dir: Default::default(), dlg: None, asp: None, previa: None, unidades: vec![], lugares: LUGARES.iter().map(|l| conocida(&l.1)).collect(),
            cuad: leer("vista.txt").as_deref() != Some("lista"), pano: leer("vista.txt").as_deref() == Some("pano"), pilas: leer("vista.txt").as_deref() == Some("pilas"), modo_pilas: leer("pilas.txt").and_then(|t| pilas::MODOS.iter().position(|m| m.1 == t)).unwrap_or(0) as u8, abanico: None, banda_si: leer("franja.txt").as_deref() != Some("no"), llegada: std::time::Instant::now(), tirar: None, cine: None, puesto: None, todo: Cell::new(true), mio: Cell::new(false), aparte: false, paredes: vec![], lienzo: None, latido: None, reloj: std::time::Instant::now(), col: orden.0, asc: orden.1, ocultos: false, banda: None, baja: None, soltar: None,
            ef: vec![], deshacer: vec![], animando: false, tipeo: Default::default(), nc: None, extrae: None,
            riel: None, resto: Default::default(), mueve: None, orden_lug: orden_lugares(leer("lateral.txt")), orden_uni: leer("unidades.txt").map(|t| t.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()).unwrap_or_default(), lat: Cell::new((0.0, 0.0, 30.0, 0)),
        };
        e.leer_unidades();
        for t in &mut e.pest { for p in &mut t.p { p.cargar(h, false); } }
        e.titular();
        e.animar();
        VS.with(|v| v.borrow_mut().push((h.0 as isize, std::rc::Rc::new(RefCell::new(e)))));
        vidrio_ventana(h);
        let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        medir(h);
        ops::Receptor::registrar(h, soltar_en);
        // en las pruebas se abre al fondo, detrás de todo: no tapa ni le quita el teclado a lo que se está usando
        if crate::marco::quieta() { let _ = SetWindowPos(h, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE); } else { let _ = ShowWindow(h, SW_SHOW); let _ = SetForegroundWindow(h); }
        Ok(())
    }
}
fn guardar_sesion(h: HWND) {
    let Some(e) = de(h) else { return };
    let Ok(e) = e.try_borrow() else { return };
    let v: Vec<String> = e.pest.iter().map(|t| match &t.p[0].lugar { Lugar::Zip(z, _) => z.display().to_string(), l => l.texto() }).collect();
    guardar("sesion.txt", &format!("{}\n{}", e.act, v.join("\n")));
}
/// Al salir del programa o apagar el equipo las ventanas no se cierran una a una.
pub fn guardar_todo() {
    let v: Vec<isize> = VS.with(|v| v.borrow().iter().map(|x| x.0).collect());
    if let Some(h) = v.last() { guardar_sesion(HWND(*h as *mut _)); }
}
fn medir(h: HWND) {
    if let Some(e) = de(h) { if let Ok(mut e) = e.try_borrow_mut() {
        let mut c = RECT::default();
        unsafe { let _ = GetClientRect(h, &mut c); }
        (e.w, e.a) = (c.right as f32 / e.s, c.bottom as f32 / e.s);
        e.repartir();
        e.pintar();
    } }
}

fn soltar_en(h: HWND, p: POINT, fin: bool) -> Option<PathBuf> {
    let e = de(h)?;
    let mut e = e.try_borrow_mut().ok()?;
    let mut q = p;
    unsafe { let _ = ScreenToClient(h, &mut q); }
    let (x, y) = (q.x as f32 / e.s, q.y as f32 / e.s);
    let mut dest = None;
    let mut marca = None;
    let mut lado = None;
    let cuad = e.cuad;
    if e.previa.is_none() && !e.modal() {
        for (k, pa) in e.pest[e.act].p.iter().enumerate() {
            if !pa.area.contiene(x, y) { continue; }
            if let Some(i) = (if e.pano_en(pa) || e.pilas_en(pa) { None } else { pa.en(x, y, cuad) }).filter(|i| pa.ents[*i].dir && !pa.ents[*i].zip) { dest = Some(pa.ents[i].ruta.clone()); marca = Some((k, Some(i))); }
            else { dest = pa.lugar.dir().cloned(); marca = dest.as_ref().map(|_| (k, None)); }
        }
        let z = e.zona(x, y);
        lado = z.filter(|z| matches!(z, Z::Lugar(_) | Z::Unidad(_) | Z::Tarjeta(_) | Z::Papelera));
        match z {
            Some(Z::Papelera) => dest = Some(ops::PAPELERA.into()),
            Some(Z::Lugar(i)) => dest = e.lugares[i].clone(),
            Some(Z::Unidad(i) | Z::Tarjeta(i)) => dest = e.unidades.get(i).map(|u| u.ruta.clone()),
            Some(Z::Pest(i)) => dest = e.pest[i].p[0].lugar.dir().cloned(),
            _ => {}
        }
    }
    let nueva = if fin { None } else { marca };
    // la fila del panel izquierdo donde caería se enciende
    let lado = if fin { None } else { lado };
    if nueva != e.soltar || lado != e.sobre { e.soltar = nueva; e.sobre = lado; e.pintar(); }
    dest
}

pub(crate) fn tam(b: u64) -> String {
    let mut v = b as f64;
    if b < 1024 { return format!("{b} bytes"); }
    for u in ["", "KB", "MB", "GB", "TB"] { if v < 1024.0 { return format!("{v:.1} {u}").replace('.', ","); } v /= 1024.0; }
    format!("{v:.0} PB")
}
pub(crate) fn fecha(t: u64) -> String {
    if t & !LOCAL == 0 { return String::new(); }
    let q = t & !LOCAL;
    let f = FILETIME { dwLowDateTime: q as u32, dwHighDateTime: (q >> 32) as u32 };
    let (mut u, mut l) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe {
        use windows::Win32::System::Time::*;
        let _ = FileTimeToSystemTime(&f, &mut u);
        if t & LOCAL != 0 { l = u } else { let _ = SystemTimeToTzSpecificLocalTime(None, &u, &mut l); }
    }
    format!("{:02}/{:02}/{} {:02}:{:02}", l.wDay, l.wMonth, l.wYear, l.wHour, l.wMinute)
}
fn tipo(e: &Entrada) -> String {
    use crate::vecindad as red;
    match e.red { red::UNIDAD => return "Unidad de red".into(), red::SUELTA => return "Sin conectar".into(), red::UBICACION => return "Acceso de red".into(), red::EQUIPO => return "Equipo de red".into(), red::COMPARTIDA => return "Carpeta de red".into(), _ => {} }
    if e.dir { return "Carpeta".into(); }
    match crate::comprimidos::clase(Path::new(&e.nombre)) { Some("ISO") => return "Imagen de disco".into(), Some(c) => return format!("Comprimido {c}"), None => {} }
    let x = imagenes::ext(Path::new(&e.nombre));
    if x.is_empty() { "Archivo".into() } else { format!("Archivo {}", x.to_uppercase()) }
}

impl E {
    /// Solo cambió la pared de fotos.
    fn pintar_pared(&self) { self.mio.set(true); unsafe { let _ = InvalidateRect(Some(self.h), None, false); } }
    fn pintar(&self) { self.todo.set(true); unsafe { let _ = InvalidateRect(Some(self.h), None, false); } }
    fn t(&self) -> &Pestana { &self.pest[self.act] }
    fn p(&self) -> &Panel { let t = self.t(); &t.p[t.foco] }
    fn pm(&mut self) -> &mut Panel { let t = &mut self.pest[self.act]; &mut t.p[t.foco] }
    fn leer_unidades(&mut self) {
        use crate::vecindad as red;
        let m = unsafe { GetLogicalDrives() };
        let h = self.h;
        let mut de_red = red::unidades();
        self.unidades = (0..26u8).filter(|i| m & (1 << i) != 0 && !red::falsa()).map(|i| {
            let ruta = format!("{}:\\", (b'A' + i) as char);
            let u = ws(&ruta);
            let (mut l, mut t, mut b) = (0u64, 0u64, [0u16; 64]);
            let clase = unsafe { GetDriveTypeW(PCWSTR(u.as_ptr())) };
            // las de red pueden tardar mucho en contestar: su espacio se averigua aparte y llega después
            if clase == 4 {
                (t, l) = red::espacio(h, &ruta);
                let texto = match de_red.iter().position(|x| x.letra.eq_ignore_ascii_case(&ruta[..2])) { Some(k) => de_red.remove(k).rotulo(), None => format!("Red ({})", &ruta[..2]) };
                return Unidad { texto, ruta: ruta.into(), total: t, libre: l, red: red::UNIDAD };
            }
            unsafe {
                let _ = GetDiskFreeSpaceExW(PCWSTR(u.as_ptr()), Some(&mut l), Some(&mut t), None);
                let _ = GetVolumeInformationW(PCWSTR(u.as_ptr()), Some(&mut b), None, None, None, None);
            }
            let n = String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]);
            let n = if n.is_empty() { match clase { 2 => "Extraíble", 5 => "CD o DVD", _ => "Disco local" }.into() } else { n };
            Unidad { texto: format!("{n} ({})", &ruta[..2]), ruta: ruta.into(), total: t, libre: l, red: 0 }
        }).collect();
        // las que Windows recuerda pero no tiene conectadas: al abrirlas se vuelven a conectar
        for x in de_red {
            let ruta = x.ruta();
            let (total, libre) = if x.conectada { red::espacio(h, &ruta.to_string_lossy()) } else { (0, 0) };
            self.unidades.push(Unidad { texto: x.rotulo(), ruta, total, libre, red: x.clase() });
        }
        self.unidades.extend(red::ubicaciones().into_iter().map(|s| Unidad { texto: s.nombre, ruta: s.ruta.into(), total: 0, libre: 0, red: red::UBICACION }));
        // en el orden que se les dio en el panel; las que no estaban entonces van al final, como vengan
        let o = &self.orden_uni;
        self.unidades.sort_by_key(|u| { let r = u.ruta.to_string_lossy(); o.iter().position(|x| x.eq_ignore_ascii_case(&r)).unwrap_or(usize::MAX) });
    }
    fn titular(&self) { let u = ws(&self.p().lugar.nombre()); unsafe { let _ = SetWindowTextW(self.h, PCWSTR(u.as_ptr())); } }
    fn repartir(&mut self) {
        let y = TIT + NAV + HER + self.alto_banda();
        let (x0, w, h) = (LAT, (self.w - LAT - 8.0).max(50.0), (self.a - y - DET).max(40.0));
        let cuad = self.cuad;
        for t in &mut self.pest {
            let n = t.p.len();
            let an = (w - (n - 1) as f32 * 8.0) / n as f32;
            for (i, p) in t.p.iter_mut().enumerate() { p.area = r(x0 + i as f32 * (an + 8.0), y + if n > 1 { 28.0 } else { 0.0 }, an, h - if n > 1 { 28.0 } else { 0.0 }); p.limitar(cuad); }
        }
    }
    fn ir(&mut self, l: Lugar) {
        estilo::releer();
        let (h, o) = (self.h, self.ocultos);
        let p = self.pm();
        if p.lugar != l || !p.busq.vacio() {
            // al subir, queda elegida la carpeta de la que se viene
            p.tras = if p.lugar.padre().as_ref() == Some(&l) { Some(p.lugar.nombre()) } else { None };
            if p.lugar != l { p.hist.truncate(p.pos + 1); p.hist.push(l.clone()); p.pos = p.hist.len() - 1; }
            p.lugar = l;
            p.ents.clear();
            (p.desp, p.meta, p.cur, p.ancla) = (0.0, 0.0, None, 0);
            (p.filtro, p.todas, p.cuenta, p.pano, p.pilas, p.grupo) = (0, vec![], [0; 5], Default::default(), Default::default(), None);
            self.llegada = std::time::Instant::now();
            self.animar();
        }
        let p = self.pm();
        p.busq = Default::default();
        p.cargar(h, o);
        self.foco = Foco::Archivos;
        self.previa = None;
        if self.p().lugar == Lugar::Equipo { self.leer_unidades(); }
        self.titular();
    }
    fn historia(&mut self, d: isize) {
        let p = self.pm();
        let n = p.pos as isize + d;
        if n < 0 || n as usize >= p.hist.len() { return; }
        let (h, pos) = (p.hist.clone(), n as usize);
        self.ir(h[pos].clone());
        let p = self.pm();
        p.hist = h;
        p.pos = pos;
    }
    fn pestana(&mut self, l: Lugar, ir: bool) {
        let mut p = Panel::nuevo(l);
        p.cargar(self.h, self.ocultos);
        self.pest.insert(self.act + 1, Pestana { p: vec![p], foco: 0 });
        if ir { self.cambiar(self.act + 1); }
        self.repartir();
    }
    fn cambiar(&mut self, i: usize) { self.act = i; self.foco = Foco::Archivos; self.previa = None; self.sobre_i = None; self.asomo.soltar(); self.titular(); }
    fn cerrar_pest(&mut self, i: usize) {
        if self.pest.len() == 1 { self.ef.push(Ef::Cerrar); return; }
        self.pest.remove(i);
        let n = if self.act > i || self.act >= self.pest.len() { self.act - 1 } else { self.act };
        self.cambiar(n);
    }
    fn abrir(&mut self, e: Entrada, pestana: bool) {
        let z = self.p().lugar.clone();
        let l = match &z {
            Lugar::Zip(z, d) if e.zip => if e.dir { Lugar::Zip(z.clone(), format!("{d}{}/", e.nombre)) } else { self.ef.push(Ef::Zip(z.clone(), e.ruta)); return; },
            _ if e.red == crate::vecindad::EQUIPO => Lugar::Red(e.ruta.to_string_lossy().into_owned()),
            _ if e.dir => Lugar::Dir(e.ruta),
            _ if crate::comprimidos::es(&e.ruta) => Lugar::Zip(e.ruta, String::new()),
            _ if crate::visor::sirve(&e.ruta) => {
                // el visor recorre las imágenes y videos en el mismo orden que se ve aquí
                let v: Vec<_> = self.p().ents.iter().filter(|q| !q.dir && crate::visor::juntos(&e.ruta, &q.ruta)).map(|q| (q.ruta.clone(), q.nube)).collect();
                let i = v.iter().position(|q| q.0 == e.ruta).unwrap_or(0);
                self.ef.push(Ef::Ver(v, i));
                return;
            }
            _ => { self.ef.push(Ef::Abrir(e.ruta)); return; }
        };
        if pestana { self.pestana(l, false) } else { self.ir(l) }
    }
    fn abrir_sel(&mut self) {
        let v = self.p().sel();
        if v.len() == 1 { self.abrir(v.into_iter().next().unwrap(), false); }
        else if v.len() > 1 && v.iter().all(|e| !e.dir && !e.zip && crate::visor::sirve(&e.ruta)) { self.ef.push(Ef::Ver(v.into_iter().map(|e| (e.ruta, e.nube)).collect(), 0)); }
        // con varios elegidos se abren los archivos, con un tope para no lanzar cientos por error
        else { for e in v.into_iter().filter(|e| !e.dir && !e.zip).take(15) { self.ef.push(Ef::Abrir(e.ruta)); } }
    }
    fn buscar(&mut self) {
        let (h, o) = (self.h.0 as isize, self.ocultos);
        // buscar en «Este equipo» no sale a la red: sería eterno
        let todas: Vec<PathBuf> = self.unidades.iter().filter(|u| u.total > 0 && u.red == 0).map(|u| u.ruta.clone()).collect();
        let p = self.pm();
        let q = p.busq.texto();
        (p.meta, p.desp, p.cur) = (0.0, 0.0, None);
        if q.trim().is_empty() { let h = self.h; self.pm().cargar(h, o); return; }
        let raices = match &p.lugar { Lugar::Equipo => todas, Lugar::Dir(d) => vec![d.clone()], Lugar::Zip(..) | Lugar::Red(_) => return };
        (p.cargando, p.fallo) = (true, None);
        buscar(h, p.id, p.gen.clone(), raices, &q, 0);
    }
    fn modal(&self) -> bool { self.dlg.is_some() || self.asp.is_some() }
    /// El mouse se mueve con una fila del panel izquierdo tomada: decide si ya es un arrastre y a qué puesto iría.
    fn mover_fila(&mut self, y: f32) {
        let (yl, yu, alto, ver) = self.lat.get();
        let Some(m) = &mut self.mueve else { return };
        if !m.va && (y - m.y0).abs() > 6.0 { m.va = true; }
        if !m.va { return; }
        m.a = match m.z {
            Z::Unidad(_) => (((y - alto / 2.0 - yu) / alto).round().max(0.0) as usize).min(ver.saturating_sub(1)),
            _ => (((y - 14.5 - yl) / 30.0).round().max(0.0) as usize).min(6),
        };
        self.pintar();
    }
    /// Se soltó la fila: queda en su puesto nuevo y el orden se guarda.
    fn dejar_fila(&mut self, m: Mueve) {
        match m.z {
            Z::Unidad(i) if i < self.unidades.len() => {
                let u = self.unidades.remove(i);
                let a = m.a.min(self.unidades.len());
                self.unidades.insert(a, u);
                self.orden_uni = self.unidades.iter().map(|u| u.ruta.to_string_lossy().into_owned()).collect();
                guardar("unidades.txt", &self.orden_uni.join("\n"));
            }
            Z::Lugar(_) | Z::Papelera => {
                let k = if let Z::Lugar(i) = m.z { i as u8 } else { 6 };
                self.orden_lug = con_movida(&self.orden_lug, &k, m.a);
                guardar("lateral.txt", &self.orden_lug.iter().map(|k| k.to_string()).collect::<Vec<_>>().join(","));
            }
            _ => {}
        }
        self.sobre = None;
    }
    fn personalizar(&mut self, rutas: Vec<PathBuf>) {
        if rutas.is_empty() { return; }
        self.previa = None;
        // en el escritorio lo natural es que se vea también ahí
        let e = estilo::de(&rutas[0]).map(|e| (*e).clone()).unwrap_or_else(|| Estilo { win: rutas.iter().any(|r| estilo::en_escritorio(r)), ..Default::default() });
        self.asp = Some(Aspecto { e, rutas, error: None });
    }
    fn renombrar(&mut self) {
        let v: Vec<Entrada> = self.p().sel().into_iter().filter(|e| !e.zip).collect();
        if v.is_empty() { return; }
        let mut c = Campo::default();
        if v.len() == 1 {
            c.poner(&v[0].nombre);
            let n = if v[0].dir { usize::MAX } else { v[0].ruta.file_stem().map(|s| s.to_string_lossy().chars().count()).unwrap_or(usize::MAX) };
            c.elegir(0, n);
        } else { c.poner("Archivo {n}"); c.elegir(0, 7); }
        self.dlg = Some(Dialogo { campo: c, v, error: None });
        self.foco = Foco::Nombre;
        self.previa = None;
    }
    fn aceptar(&mut self) {
        let Some(d) = &mut self.dlg else { return };
        let v = pares(d);
        match crate::archivos::renombrar(&v) {
            Ok(()) => {
                invalidar_indice();
                let t = v.first().and_then(|p| p.1.file_name()).map(|n| n.to_string_lossy().into_owned());
                self.deshacer.push(v);
                self.dlg = None;
                self.foco = Foco::Archivos;
                let ult = self.deshacer.last().unwrap();
                let p = &mut self.pest[self.act];
                let p = &mut p.p[p.foco];
                if p.busq.vacio() { p.tras = t; } else {
                    // en los resultados puede haber otro con el mismo nombre: se cambia justo el que se renombró
                    for (a, b) in ult { for e in p.ents.iter_mut().filter(|e| e.ruta == *a) { e.mudar(b.clone()); } }
                }
            }
            Err(e) => d.error = Some(e),
        }
    }
    fn nueva(&mut self) {
        let Some(d) = self.p().lugar.dir().cloned() else { return };
        let q = libre(&d.join("Nueva carpeta"), true);
        match std::fs::create_dir(&q) {
            Ok(_) => self.pm().tras = q.file_name().map(|n| n.to_string_lossy().into_owned()),
            Err(e) => self.ef.push(Ef::Aviso(format!("No se pudo crear la carpeta:\n{e}"))),
        }
    }
    fn dos(&mut self) {
        let t = &mut self.pest[self.act];
        if t.p.len() == 2 { let f = t.foco; t.p.remove(1 - f); t.foco = 0; }
        else { let mut p = Panel::nuevo(t.p[0].lugar.clone()); p.cargar(self.h, self.ocultos); t.p.push(p); t.foco = 1; }
        self.sobre_i = None;
        self.asomo.soltar();
        self.repartir();
    }
    fn ver_previa(&mut self, alternar: bool) {
        if alternar && self.previa.is_some() { self.previa = None; return; }
        let p = self.p();
        let Some(e) = p.cur.and_then(|i| p.ents.get(i)).filter(|e| !e.zip) else { return };
        let txt = !e.dir && !e.nube && (matches!(imagenes::ext(&e.ruta).as_str(), "txt" | "md" | "rs" | "toml" | "json" | "js" | "ts" | "py" | "c" | "h" | "cpp" | "cs" | "java" | "html" | "css" | "xml" | "yml" | "yaml" | "ini" | "cfg" | "conf" | "log" | "csv" | "bat" | "cmd" | "ps1" | "sh" | "sql" | "srt"));
        let l = if txt { lineas(&e.ruta) } else { None };
        self.previa = Some((e.ruta.clone(), l));
    }
    /// Si la vista previa es de un video o una canción, dónde va el reproductor (en píxeles).
    fn meta_cine(&self) -> Option<(PathBuf, [i32; 4])> {
        let (ruta, _) = self.previa.as_ref()?;
        if !rep::sirve(ruta) || self.modal() || self.p().ents.iter().any(|e| e.ruta == *ruta && (e.nube || e.dir)) { return None; }
        let a = vista::hueco_previa(self.w, self.a);
        let p = |v: f32| (v * self.s).round() as i32;
        Some((ruta.clone(), [p(a.x), p(a.y), p(a.w), p(a.h - 22.0)]))
    }
    fn mover(&mut self, k: VIRTUAL_KEY, ctrl: bool, may: bool) {
        if self.pano_en(self.p()) {
            self.pm().mover_pano(k);
            self.animar();
            if self.previa.is_some() { self.ver_previa(false); }
            return;
        }
        let cuad = self.cuad;
        let p = self.pm();
        let n = p.ents.len();
        if n == 0 { return; }
        let (c, pag) = if cuad { (p.cols(), p.cols() * ((p.area.h / CH) as usize).max(1)) } else { (1, ((p.area.h - CAB) / FILA) as usize) };
        let i = p.cur;
        let a = i.unwrap_or(0);
        let j = match k {
            VK_LEFT if cuad => a.saturating_sub(1), VK_RIGHT if cuad => a + 1,
            VK_UP => if a >= c { a - c } else { a }, VK_DOWN => if a + c < n { a + c } else if a / c < (n - 1) / c { n - 1 } else { a },
            VK_HOME => 0, VK_END => n - 1, VK_PRIOR => a.saturating_sub(pag), VK_NEXT => a + pag, _ => a,
        }.min(n - 1);
        let j = if i.is_none() && !matches!(k, VK_END) { 0 } else { j };
        if ctrl && !may { p.cur = Some(j) } else { p.elegir(j, ctrl, may) }
        p.mostrar(j, cuad);
        self.animar();
        if self.previa.is_some() { self.ver_previa(false); }
    }
    fn animar(&mut self) {
        if self.animando { return; }
        self.animando = true;
        self.reloj = std::time::Instant::now();
        let l = Arc::new(Latido::default());
        self.latido = Some(l.clone());
        let h = self.h.0 as isize;
        // marca el paso con el refresco del monitor; no manda otro aviso hasta que se dibujó el anterior
        std::thread::spawn(move || {
            use std::{sync::atomic::Ordering::Relaxed, time::{Duration, Instant}};
            while !l.fin.load(Relaxed) {
                let t = Instant::now();
                let bien = unsafe { windows::Win32::Graphics::Dwm::DwmFlush().is_ok() };
                if !bien || t.elapsed() < Duration::from_millis(2) { std::thread::sleep(Duration::from_millis(15)); }
                if !l.espera.swap(true, Relaxed) && unsafe { PostMessageW(Some(HWND(h as *mut _)), WM_LATIDO, WPARAM(0), LPARAM(0)).is_err() } { return; }
            }
        });
    }
    fn parar(&mut self) { if let Some(l) = self.latido.take() { l.fin.store(true, std::sync::atomic::Ordering::Relaxed); } }
    fn paso(&mut self) {
        let (mut sigue, mut resto) = (false, false);
        let ms = (self.reloj.elapsed().as_secs_f32() * 1000.0).min(50.0);
        self.reloj = std::time::Instant::now();
        // el avance depende del tiempo y no de cuántos cuadros alcance a dibujar el equipo
        let k = |tau: f32| 1.0 - (-ms / tau).exp();
        for p in &mut self.pest[self.act].p {
            let d = p.pano.meta - p.pano.pos;
            if d.abs() < 0.003 { p.pano.pos = p.pano.meta } else { p.pano.pos += d * k(95.0); sigue = true; }
            let d = p.meta - p.desp;
            if d != 0.0 { resto = true; }
            if d.abs() < 0.6 { p.desp = p.meta } else { p.desp += d * k(38.0); sigue = true; }
        }
        // la aurora de la franja al entrar a una carpeta
        if self.alto_banda() > 0.0 && !juego() && !self.pano_en(self.p()) && self.llegada.elapsed().as_millis() < 1550 { sigue = true; resto = true; }
        if self.abriendo() { sigue = true; resto = true; }
        if !sigue { self.animando = false; self.parar(); }
        if resto || self.lienzo.is_none() { self.pintar(); } else { self.pintar_pared(); }
    }
    fn recibir(&mut self, m: Mensaje) {
        let (cuad, col, asc) = (self.cuad, self.col, self.asc);
        for t in &mut self.pest { for p in &mut t.p {
            if p.id != m.panel || p.gen.load(std::sync::atomic::Ordering::Relaxed) != m.gen { continue; }
            p.llave = matches!(m.dato, Dato::Llave(_));
            match m.dato {
                Dato::Fallo(t) | Dato::Llave(t) => { p.fallo = Some(t); p.cargando = false; p.ents.clear(); p.cur = None; }
                Dato::Lista(v) => {
                    let mut v = p.filtrar(v);
                    // conservar selección y cursor al refrescar
                    let sel: std::collections::HashSet<&str> = p.ents.iter().filter(|e| e.sel).map(|e| e.nombre.as_str()).collect();
                    let cur = p.tras.clone().or_else(|| p.cur.and_then(|i| p.ents.get(i)).map(|e| e.nombre.clone()));
                    ordenar(&mut v, col, asc);
                    if p.filtro > 0 { ordenar(&mut p.todas, col, asc); }
                    let existe = p.tras.as_ref().is_some_and(|t| v.iter().any(|e| e.nombre == *t));
                    for e in &mut v { e.sel = if existe { Some(&e.nombre) == p.tras.as_ref() } else { sel.contains(e.nombre.as_str()) }; }
                    p.cur = cur.and_then(|c| v.iter().position(|e| e.nombre == c));
                    p.ents = v;
                    if !p.pano.sucio || p.hay_pano() { p.pano.sucio = true; }
                    p.cargando = false;
                    p.fallo = None;
                    if existe { p.tras = None; if let Some(i) = p.cur { p.ancla = i; p.mostrar(i, cuad); p.desp = p.meta; } }
                    p.limitar(cuad);
                }
                Dato::Hallados(v, fin, n) => {
                    let mut v = p.filtrar(v);
                    ordenar(&mut v, col, asc);
                    p.recambiar(v);
                    p.cargando = !fin;
                    p.revisados = n;
                    p.limitar(cuad);
                }
            }
            return;
        } }
    }
    /// Ordena todo por esa columna y lo recuerda para la próxima vez.
    fn ordenar_por(&mut self, c: Col, asc: bool) {
        (self.col, self.asc) = (c, asc);
        let n = ORDENES.iter().find(|o| o.1 == c).map_or("nombre", |o| o.2);
        guardar("orden.txt", &format!("{n} {}", if asc { "si" } else { "no" }));
        self.reordenar();
        let cuad = self.cuad;
        let p = self.pm();
        // sin nada elegido se vuelve al principio, donde quedó lo primero del nuevo orden
        match p.cur { Some(i) => p.mostrar(i, cuad), None => p.meta = 0.0 }
        self.animar();
    }
    /// Las opciones de «Ordenar por», con lo que está puesto ahora.
    fn ordenes(&self, dentro: bool) -> Vec<(&'static str, bool, bool, bool)> {
        let mut v: Vec<_> = ORDENES.iter().map(|o| (o.0, true, self.col == o.1, dentro)).collect();
        v.extend([("", false, false, dentro), ("De menor a mayor", true, self.asc, dentro), ("De mayor a menor", true, !self.asc, dentro)]);
        v
    }
    fn elegir_orden(&mut self, t: &str) {
        match t {
            "De menor a mayor" => self.ordenar_por(self.col, true),
            "De mayor a menor" => self.ordenar_por(self.col, false),
            _ => if let Some(o) = ORDENES.iter().find(|o| o.0 == t) { self.ordenar_por(o.1, de_menor(o.1)) },
        }
    }
    /// Las propiedades de lo elegido; sin nada elegido, las de la carpeta que se está viendo.
    fn propiedades(&mut self) {
        let p = self.p();
        // en Pilas los archivos no están a la vista
        let mut v = if self.pilas_en(p) { vec![] } else { p.rutas_sel() };
        if v.is_empty() { v.extend(match &p.lugar { Lugar::Zip(z, _) => Some(z.clone()), l => l.dir().cloned() }); }
        if !v.is_empty() { self.ef.push(Ef::PropsDe(v)); }
    }
    fn reordenar(&mut self) {
        let (c, a) = (self.col, self.asc);
        for t in &mut self.pest { for p in &mut t.p {
            let cur = p.cur.and_then(|i| p.ents.get(i)).map(|e| e.ruta.clone());
            ordenar(&mut p.ents, c, a);
            ordenar(&mut p.todas, c, a);
            p.pano.sucio = true;
            p.cur = cur.and_then(|r| p.ents.iter().position(|e| e.ruta == r));
            p.ancla = p.cur.unwrap_or(0);
        } }
    }
    fn migas(&self) -> Vec<Lugar> {
        let mut v = vec![self.p().lugar.clone()];
        while let Some(p) = v.last().unwrap().padre() { v.push(p); }
        v.reverse();
        v
    }
    fn accion(&mut self, z: Z) {
        match z {
            Z::Pest(i) => self.cambiar(i),
            Z::CerrarPest(i) => self.cerrar_pest(i),
            Z::MasPest => { self.pestana(Lugar::Equipo, true); }
            Z::Atras => self.historia(-1),
            Z::Adelante => self.historia(1),
            Z::Miga(i) => if let Some(l) = self.migas().get(i).cloned() { self.ir(l) },
            Z::Barra => { let t = self.p().lugar.texto(); self.dir.poner(&t); self.dir.todo(); self.foco = Foco::Dir; }
            Z::Buscar => self.foco = Foco::Buscar,
            Z::BorrarBusq => { self.pm().busq = Default::default(); self.foco = Foco::Archivos; self.buscar(); }
            Z::Nueva => self.nueva(),
            Z::Renombrar => self.renombrar(),
            Z::Eliminar => { let v = self.p().rutas_sel(); if !v.is_empty() { self.ef.push(Ef::Eliminar(v, false)); } }
            Z::Pilas | Z::PModo(_) | Z::Pila(..) | Z::Abanico(..) | Z::PTodos | Z::PCerrar | Z::PVolver => self.accion_pilas(z),
            Z::Pano => {
                if self.pilas { self.pilas = false; self.volver_pilas(); }
                self.pano ^= true;
                guardar("vista.txt", if self.pano { "pano" } else { "cuad" });
                if self.pano { for t in &mut self.pest { for p in &mut t.p { p.pano = Default::default(); } } } else { self.cuad = true; self.repartir(); }
                self.animar();
            }
            Z::Linea => {}
            Z::Tarea(i) => self.tarea(i),
            Z::Filtro(f) => { self.pm().poner_filtro(f); self.sobre_i = None; self.asomo.soltar(); self.animar(); }
            Z::Franja => { self.banda_si ^= true; guardar("franja.txt", if self.banda_si { "si" } else { "no" }); self.repartir(); }
            Z::Cuad | Z::Lista => {
                self.pano = false;
                if self.pilas { self.pilas = false; self.abanico = None; for t in &mut self.pest { for p in &mut t.p { p.pilas = Default::default(); } } }
                self.cuad = z == Z::Cuad;
                guardar("vista.txt", if self.cuad { "cuad" } else { "lista" });
                self.repartir();
                let c = self.cuad;
                let p = self.pm();
                if let Some(i) = p.cur { p.mostrar(i, c); p.desp = p.meta; }
            }
            Z::Dos => self.dos(),
            Z::Previa => self.ver_previa(true),
            Z::Terminal => { let d = self.p().lugar.dir().cloned().or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from)); if let Some(d) = d { self.ef.push(Ef::Terminal(d)); } }
            Z::Vidrio => girar_vidrio(),
            Z::Extraer => if let Lugar::Zip(z, _) = &self.p().lugar { let z = z.clone(); self.ef.push(Ef::Extraer(z)); },
            Z::Equipo => self.ir(Lugar::Equipo),
            Z::Red => self.ir(Lugar::Red(String::new())),
            Z::UnidadRed => self.ef.push(Ef::UnidadRed(true)),
            Z::Llave(k) => match self.t().p.get(k).map(|p| p.lugar.clone()) {
                Some(Lugar::Zip(z, _)) => self.ef.push(Ef::Clave(z)),
                Some(l) => if let Some(r) = crate::vecindad::llave_de(&l) { self.ef.push(Ef::Conectar(r)) },
                None => {}
            },
            Z::NoExtraer => if let Some(x) = &self.extrae { x.a.parar.store(true, std::sync::atomic::Ordering::Relaxed); },
            Z::Papelera => self.ef.push(Ef::Papelera),
            Z::Lugar(i) => if let Some(p) = self.lugares[i].clone() { self.ir(Lugar::Dir(p)) },
            Z::Unidad(i) | Z::Tarjeta(i) => if let Some(u) = self.unidades.get(i) { let u = u.ruta.clone(); self.ir(Lugar::Dir(u)) },
            Z::Col(c) => { let a = if self.col == c { !self.asc } else { de_menor(c) }; self.ordenar_por(c, a); }
            Z::Orden => self.ef.push(Ef::MenuOrden),
            Z::Mas => self.ef.push(Ef::MenuMas),
            Z::Riel(_) => {}
            Z::Aceptar => self.aceptar(),
            Z::EPropio => self.ef.push(Ef::PedirColor),
            Z::EFoto(2) => self.ef.push(Ef::PedirFoto),
            Z::EColor(_) | Z::EForma(_) | Z::EEmb(_) | Z::EFoto(_) | Z::EWin | Z::EQuitar => if let Some(a) = &mut self.asp {
                a.error = None;
                match z {
                    Z::EColor(i) => a.e.color = (i > 0).then(|| estilo::COLORES[i as usize]),
                    Z::EForma(i) => a.e.forma = i,
                    Z::EEmb(i) => a.e.emblema = i,
                    Z::EFoto(0) => a.e.fotos.clear(),
                    Z::EFoto(_) => { a.e.fotos = estilo::fotos_de(&a.rutas[0]); if a.e.fotos.is_empty() { a.error = Some("Esta carpeta no tiene fotos adentro. Puedes elegir una de otro lugar.".into()); } }
                    Z::EWin => a.e.win ^= true,
                    _ => a.e = Estilo::default(),
                }
            },
            Z::EGuardar => if let Some(a) = self.asp.take() { if let Some(t) = estilo::poner(&a.rutas, &a.e) { self.ef.push(Ef::Aviso(t)); } }
            Z::Cancelar => { self.dlg = None; self.asp = None; self.foco = Foco::Archivos; }
            Z::Fondo => { self.previa = None; }
            Z::Min | Z::Max | Z::Cerrar | Z::Entrada | Z::Tapa => {}
        }
    }
    fn zona(&self, x: f32, y: f32) -> Option<Z> { self.zonas.iter().rev().find(|z| z.0.contiene(x, y)).map(|z| z.1) }
    fn item(&self, x: f32, y: f32) -> Option<(usize, usize)> {
        if self.previa.is_some() || self.modal() { return None; }
        self.t().p.iter().enumerate().find_map(|(k, p)| if self.pilas_en(p) { None } else if self.pano_en(p) { p.en_pano(x, y) } else { p.en(x, y, self.cuad) }.map(|i| (k, i)))
    }
    fn teclado(&mut self, k: VIRTUAL_KEY, ctrl: bool, may: bool, alt: bool) -> bool {
        if self.asp.is_some() {
            match k { VK_RETURN => self.accion(Z::EGuardar), VK_ESCAPE => self.accion(Z::Cancelar), _ => return !alt }
            return true;
        }
        if self.dlg.is_some() {
            match k { VK_RETURN => self.aceptar(), VK_ESCAPE => self.accion(Z::Cancelar), _ => { let d = self.dlg.as_mut().unwrap(); d.error = None; return d.campo.tecla(k, ctrl, may); } }
            return true;
        }
        if alt { match k { VK_LEFT => self.historia(-1), VK_RIGHT => self.historia(1), VK_UP => if let Some(l) = self.p().lugar.padre() { self.ir(l) }, VK_D => self.accion(Z::Barra), VK_F4 => self.ef.push(Ef::Cerrar), VK_RETURN => if self.foco == Foco::Archivos { self.propiedades() }, _ => return false } return true; }
        if ctrl { match k {
            VK_T => { self.accion(Z::MasPest); return true; }
            VK_W => { self.cerrar_pest(self.act); return true; }
            VK_TAB => { let n = self.pest.len(); self.cambiar((self.act + if may { n - 1 } else { 1 }) % n); return true; }
            VK_L => { self.accion(Z::Barra); return true; }
            VK_F => { self.foco = Foco::Buscar; return true; }
            _ => {}
        } }
        if self.foco == Foco::Archivos && !alt {
            if self.abanico.is_some() && matches!(k, VK_ESCAPE | VK_BACK) { self.accion(Z::PCerrar); return true; }
            if self.p().grupo.is_some() && matches!(k, VK_ESCAPE | VK_BACK) { self.accion(Z::PVolver); return true; }
            // los archivos no están a la vista: ninguna tecla debe elegirlos ni borrarlos
            if self.pilas_en(self.p()) && (matches!(k, VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_HOME | VK_END | VK_PRIOR | VK_NEXT | VK_RETURN | VK_DELETE | VK_SPACE | VK_F2) || ctrl && k == VK_A) { return true; }
        }
        match self.foco {
            Foco::Buscar => match k {
                VK_ESCAPE => { self.accion(Z::BorrarBusq); return true; }
                VK_RETURN | VK_DOWN => { self.foco = Foco::Archivos; if self.p().cur.is_none() { self.mover(VK_HOME, false, false); } return true; }
                _ => { let a = self.p().busq.texto(); let r = self.pm().busq.tecla(k, ctrl, may); if self.p().busq.texto() != a { self.buscar(); } return r; }
            },
            Foco::Dir => match k {
                VK_ESCAPE => { self.foco = Foco::Archivos; return true; }
                VK_RETURN => {
                    let t = self.dir.texto();
                    match interpretar(&t) { Some(l) => self.ir(l), None => self.ef.push(Ef::Aviso(format!("No se encuentra «{t}»."))) }
                    return true;
                }
                _ => return self.dir.tecla(k, ctrl, may),
            },
            _ => {}
        }
        let zip = matches!(self.p().lugar, Lugar::Zip(..));
        match k {
            VK_ESCAPE => if self.previa.is_some() { self.previa = None } else if !self.p().busq.vacio() { self.accion(Z::BorrarBusq) } else { for e in &mut self.pm().ents { e.sel = false } },
            VK_SPACE if self.tipeo.0.is_empty() || self.previa.is_some() || tick() > self.tipeo.1 + 900 => { self.ver_previa(true); self.tipeo.0.clear(); }
            VK_RETURN => { self.previa = None; self.abrir_sel() }
            VK_BACK => if let Some(l) = self.p().lugar.padre() { self.ir(l) },
            VK_F2 => self.renombrar(),
            VK_F3 => self.dos(),
            VK_F5 => { invalidar_indice(); imagenes::olvidar("m:"); self.leer_unidades(); if self.p().busq.vacio() { let (h, o) = (self.h, self.ocultos); self.pm().cargar(h, o) } else { self.buscar() } }
            VK_DELETE => { let v = self.p().rutas_sel(); if !v.is_empty() { self.ef.push(Ef::Eliminar(v, may)) } }
            VK_TAB if self.t().p.len() == 2 => { let t = &mut self.pest[self.act]; t.foco = 1 - t.foco; self.titular(); }
            VK_A if ctrl => for e in &mut self.pm().ents { e.sel = true },
            VK_C | VK_X if ctrl => {
                let v = self.p().rutas_sel();
                if !v.is_empty() { pp::poner_archivos(&v, k == VK_X) } else if zip { self.ef.push(Ef::Aviso("Para copiar desde un comprimido, usa «Extraer todo» primero.".into())) }
            }
            VK_V if ctrl => if let Some(d) = self.p().lugar.dir().cloned() { self.ef.push(Ef::Pegar(d)) },
            VK_Z if ctrl => if let Some(v) = self.deshacer.pop() {
                let inv: Vec<_> = v.into_iter().map(|(a, b)| (b, a)).collect();
                if let Err(e) = crate::archivos::renombrar(&inv) { self.ef.push(Ef::Aviso(format!("No se pudo deshacer:\n{e}"))) }
            },
            VK_H if ctrl => { self.ocultos ^= true; let (h, o) = (self.h, self.ocultos); for t in &mut self.pest { for p in &mut t.p { if p.busq.vacio() { p.cargar(h, o) } } } }
            VK_N if ctrl && may => self.nueva(),
            VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_HOME | VK_END | VK_PRIOR | VK_NEXT => self.mover(k, ctrl, may),
            _ => return false,
        }
        true
    }
    fn letra(&mut self, c: char) {
        match self.foco {
            Foco::Nombre => if let Some(d) = &mut self.dlg { d.campo.caracter(c); d.error = None; },
            Foco::Buscar => if self.pm().busq.caracter(c) { self.buscar(); },
            Foco::Dir => { self.dir.caracter(c); }
            Foco::Archivos => {
                if c.is_control() || (c == ' ' && self.tipeo.0.is_empty()) { return; }
                if self.pilas_en(self.p()) { return; }
                // escribir salta al archivo que empieza así
                if tick() > self.tipeo.1 + 900 { self.tipeo.0.clear(); }
                self.tipeo.0.extend(c.to_lowercase());
                self.tipeo.1 = tick();
                let (t, cuad) = (self.tipeo.0.clone(), self.cuad);
                let p = self.pm();
                if let Some(i) = p.ents.iter().position(|e| e.nombre.to_lowercase().starts_with(&t)) { p.elegir(i, false, false); p.mostrar(i, cuad); p.centrar(i); self.animar(); }
            }
        }
    }
}
fn tick() -> u64 { unsafe { windows::Win32::System::SystemInformation::GetTickCount64() } }
fn pares(d: &Dialogo) -> Vec<(PathBuf, PathBuf)> {
    if d.v.len() == 1 { vec![(d.v[0].ruta.clone(), d.v[0].ruta.with_file_name(d.campo.texto().trim().trim_end_matches('.')))] } else { en_lote(&d.v, &d.campo.texto()) }
}
/// Primeras líneas de un archivo de texto (UTF-8, UTF-16 o ANSI).
fn lineas(p: &Path) -> Option<Vec<String>> {
    use std::io::Read;
    let mut b = vec![];
    std::fs::File::open(p).ok()?.take(48 * 1024).read_to_end(&mut b).ok()?;
    let t = if b.starts_with(&[0xFF, 0xFE]) { String::from_utf16_lossy(&b[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()) }
        else { match std::str::from_utf8(&b) { Ok(s) => s.trim_start_matches('\u{feff}').to_string(), Err(e) if e.error_len().is_none() => String::from_utf8_lossy(&b[..e.valid_up_to()]).into(), Err(_) => b.iter().map(|c| *c as char).collect() } };
    Some(t.lines().take(200).map(|l| l.replace('\t', "    ").chars().take(400).collect()).collect())
}

fn ejecutar(h: HWND) {
    loop {
        let Some(e) = de(h) else { return };
        let v = match e.try_borrow_mut() { Ok(mut e) => std::mem::take(&mut e.ef), Err(_) => return };
        if v.is_empty() { return; }
        for x in v {
            match x {
                Ef::Ver(v, i) => crate::visor::abrir_lista(v, i),
                Ef::Presentar(v, i) => crate::visor::presentar(v, i),
                Ef::Props(d) => ops::propiedades(h, &d),
                Ef::PropsDe(v) => ops::propiedades_de(h, &v),
                Ef::MenuOrden => {
                    let v = e.borrow().ordenes(false);
                    if let Some(i) = ops::menu_marcas(h, &v) { let mut e = e.borrow_mut(); e.elegir_orden(v[i].0); e.pintar(); }
                }
                Ef::MenuMas => {
                    let v = e.borrow().resto.borrow().clone();
                    let m: Vec<_> = v.iter().map(|b| (b.0, b.2, b.3, false)).collect();
                    if let Some(i) = ops::menu_marcas(h, &m) { let mut e = e.borrow_mut(); e.accion(v[i].1); e.pintar(); }
                }
                Ef::PedirColor => {
                    let a = e.borrow().asp.as_ref().and_then(|a| a.e.color).unwrap_or(estilo::COLORES[0]);
                    if let Some(c) = pedir_color(h, a) { let mut e = e.borrow_mut(); if let Some(a) = &mut e.asp { a.e.color = Some(c); } e.pintar(); }
                }
                Ef::PedirFoto => if let Some(f) = pedir_foto(h) { let mut e = e.borrow_mut(); if let Some(a) = &mut e.asp { a.e.fotos = vec![f]; a.error = None; } e.pintar(); }
                Ef::Abrir(p) => ops::abrir_archivo(h, &p),
                Ef::Papelera => abrir("explorer.exe", "shell:RecycleBinFolder"),
                Ef::Conectar(r) => {
                    // el usuario y la contraseña los pide Windows en su ventana
                    let n = crate::vecindad::conectar(h, &r);
                    let mut e = e.borrow_mut();
                    match n {
                        0 => { let (hh, o) = (e.h, e.ocultos); for t in &mut e.pest { for p in &mut t.p { if p.llave { p.cargar(hh, o) } } } }
                        1223 => {}
                        n => e.ef.push(Ef::Aviso(format!("No se pudo conectar:\n{}", crate::vecindad::mensaje(n)))),
                    }
                    e.pintar();
                }
                Ef::UnidadRed(c) => {
                    crate::vecindad::dialogo(h, c);
                    let mut e = e.borrow_mut();
                    e.leer_unidades();
                    let (hh, o) = (e.h, e.ocultos);
                    for t in &mut e.pest { for p in &mut t.p { if matches!(p.lugar, Lugar::Red(_)) { p.cargar(hh, o) } } }
                    e.pintar();
                }
                Ef::MenuRed(q) => {
                    let ruta = q.ruta.to_string_lossy().into_owned();
                    // solo se pueden quitar los que anotó Longhorn; los que ve Windows vuelven a salir solos
                    let anotado = q.red == crate::vecindad::EQUIPO && crate::vecindad::recordado(&ruta);
                    let n = ops::menu_simple(h, &[("Abrir", true), ("Abrir en pestaña nueva", true), ("", false), ("Abrir en el Explorador de Windows", true), ("Quitar de esta lista", anotado)]);
                    let mut e = e.borrow_mut();
                    match n {
                        Some(0) => e.abrir(q, false), Some(1) => e.abrir(q, true), Some(3) => e.ef.push(Ef::Abrir(q.ruta)),
                        Some(4) => { crate::vecindad::olvidar(&ruta); let (hh, o) = (e.h, e.ocultos); for t in &mut e.pest { for p in &mut t.p { if p.lugar == Lugar::Red(String::new()) { p.cargar(hh, o) } } } }
                        _ => {}
                    }
                    e.pintar();
                }
                Ef::Terminal(d) => ops::terminal(&d),
                // lo que se está reproduciendo queda tomado: se suelta antes de borrar
                Ef::Eliminar(v, s) => { let c = de(h).and_then(|e| { let mut e = e.borrow_mut(); e.previa = None; e.puesto = None; e.cine.take() }); if let Some(c) = c { rep::cerrar(c); } ops::eliminar(h, v, s) }
                Ef::Pegar(d) => ops::pegar(h, &d),
                Ef::Arrastrar(v) => ops::arrastrar(h, &v),
                Ef::Cerrar => unsafe { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); },
                Ef::Aviso(t) => { let u = ws(&t); unsafe { MessageBoxW(Some(h), PCWSTR(u.as_ptr()), w!("Explorador"), MB_ICONINFORMATION); } }
                Ef::Zip(z, d) => { let hh = h.0 as isize; std::thread::spawn(move || {
                    let h = HWND(hh as *mut _);
                    match crate::comprimidos::sacar_uno(&z, &d.to_string_lossy()) {
                        Ok(p) if crate::visor::sirve(&p) => { let _ = std::process::Command::new(yo()).arg(&p).spawn(); }
                        Ok(p) => { unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); } ops::abrir_archivo(h, &p) }
                        Err(crate::comprimidos::Falla::Clave(mala)) => avisar_comp(hh, Comp::Clave(z, Que::Abrir(d), mala)),
                        Err(e) => aviso_hilo(&format!("No se pudo abrir desde el comprimido:\n{}", e.texto())),
                    }
                }); }
                Ef::Extraer(z) => {
                    if e.borrow().extrae.is_some() { let u = ws("Espera a que termine la extracción que está en curso."); unsafe { MessageBoxW(Some(h), PCWSTR(u.as_ptr()), w!("Explorador"), MB_ICONINFORMATION); } continue; }
                    let a = Arc::new(crate::comprimidos::Avance::default());
                    { let mut e = e.borrow_mut(); e.extrae = Some(Extrae { z: z.clone(), a: a.clone() }); e.pintar(); }
                    let hh = h.0 as isize;
                    std::thread::spawn(move || {
                        // el avance se avisa cada tanto, no por cada trozo
                        let mut antes = std::time::Instant::now();
                        let r = crate::comprimidos::extraer(&z, &a, || if antes.elapsed().as_millis() > 90 { antes = std::time::Instant::now(); unsafe { let _ = PostMessageW(Some(HWND(hh as *mut _)), WM_EXTRAE, WPARAM(0), LPARAM(0)); } });
                        avisar_comp(hh, match r { Err(crate::comprimidos::Falla::Clave(mala)) => Comp::Clave(z, Que::Extraer, mala), r => Comp::Fin(r) });
                    });
                }
                Ef::Clave(z) => pedir_clave(h, z, Que::Lista, false),
                Ef::Menu(v, buscando) => {
                    let carpeta = v.len() == 1 && v[0].dir;
                    let mut ex: Vec<&str> = vec![];
                    if carpeta { ex.push("Abrir en pestaña nueva"); ex.push("Abrir en el otro panel"); }
                    if v.len() == 1 && buscando { ex.push("Ir a su carpeta"); }
                    if v.iter().all(|e| e.dir && !e.zip && e.ruta.parent().is_some()) { ex.push(if carpeta { "Personalizar carpeta…" } else { "Personalizar carpetas…" }); }
                    if !crate::barra::hwnd().is_invalid() && v.iter().all(|e| !e.zip) { ex.push("Anclar a la barra"); }
                    let rutas: Vec<PathBuf> = v.iter().map(|e| e.ruta.clone()).collect();
                    let o = ops::menu(h, &rutas, carpeta, &ex);
                    let Some(e) = de(h) else { return };
                    let mut e = e.borrow_mut();
                    match o {
                        ops::Eleccion::Renombrar => e.renombrar(),
                        ops::Eleccion::Navegar => e.ir(Lugar::Dir(rutas[0].clone())),
                        ops::Eleccion::Eliminar => e.ef.push(Ef::Eliminar(rutas, false)),
                        ops::Eleccion::Extra(i) => match ex[i] {
                            "Abrir en pestaña nueva" => e.pestana(Lugar::Dir(rutas[0].clone()), false),
                            t if t.starts_with("Personalizar") => e.personalizar(rutas),
                            "Anclar a la barra" => crate::ancla::anclar(&rutas),
                            "Ir a su carpeta" => if let Some(d) = rutas[0].parent() { e.ir(Lugar::Dir(d.into())); e.pm().tras = Some(v[0].nombre.clone()); },
                            _ => { if e.t().p.len() == 1 { e.dos(); } else { let t = e.act; e.pest[t].foco ^= 1; } e.ir(Lugar::Dir(rutas[0].clone())); }
                        },
                        _ => {}
                    }
                    e.pintar();
                }
                Ef::MenuFondo => {
                    let (d, zip) = { let e = e.borrow(); (e.p().lugar.dir().cloned(), matches!(e.p().lugar, Lugar::Zip(..))) };
                    let s = d.is_some();
                    let mut v = vec![("Nueva carpeta", s, false, false), ("Nuevo documento de texto", s, false, false), ("", false, false, false), ("Pegar", s, false, false), ("Ordenar por", true, false, false)];
                    v.extend(e.borrow().ordenes(true));
                    v.extend([("Abrir terminal aquí", s), ("Mostrar u ocultar archivos ocultos", true), ("Extraer todo", zip), ("", false), ("Mostrar u ocultar la franja de tareas", true), ("Personalizar esta carpeta…", d.as_ref().is_some_and(|d| d.parent().is_some())), ("Propiedades", s || zip)].map(|(t, a)| (t, a, false, false)));
                    let Some(n) = ops::menu_marcas(h, &v) else { continue };
                    let mut e = e.borrow_mut();
                    match (v[n].0, d) {
                        ("Nueva carpeta", _) => e.nueva(),
                        ("Nuevo documento de texto", Some(d)) => { let p = libre(&d.join("Nuevo documento.txt"), false); match std::fs::File::create_new(&p) { Ok(_) => e.pm().tras = p.file_name().map(|n| n.to_string_lossy().into_owned()), Err(x) => e.ef.push(Ef::Aviso(format!("No se pudo crear:\n{x}"))) } }
                        ("Pegar", Some(d)) => e.ef.push(Ef::Pegar(d)),
                        ("Abrir terminal aquí", _) => e.accion(Z::Terminal),
                        ("Mostrar u ocultar archivos ocultos", _) => { e.teclado(VK_H, true, false, false); }
                        ("Extraer todo", _) => e.accion(Z::Extraer),
                        ("Mostrar u ocultar la franja de tareas", _) => { e.accion(Z::Franja); e.llegada = std::time::Instant::now(); e.animar(); }
                        ("Personalizar esta carpeta…", Some(d)) => e.personalizar(vec![d]),
                        ("Propiedades", _) => e.propiedades(),
                        (t, _) if v[n].3 => e.elegir_orden(t),
                        _ => {}
                    }
                }
            }
        }
    }
}
fn pedir_color(h: HWND, c: u32) -> Option<u32> {
    use windows::Win32::UI::Controls::Dialogs::*;
    let giro = |c: u32| (c & 255) << 16 | (c & 0xFF00) | (c >> 16 & 255);
    unsafe {
        let mut q = estilo::COLORES.map(|c| COLORREF(giro(c))).to_vec();
        q.resize(16, COLORREF(0xFFFFFF));
        let mut d = CHOOSECOLORW { lStructSize: size_of::<CHOOSECOLORW>() as u32, hwndOwner: h, rgbResult: COLORREF(giro(c)), lpCustColors: q.as_mut_ptr(), Flags: CC_FULLOPEN | CC_RGBINIT, ..Default::default() };
        ChooseColorW(&mut d).as_bool().then(|| giro(d.rgbResult.0))
    }
}
fn pedir_foto(h: HWND) -> Option<PathBuf> {
    use windows::Win32::UI::Controls::Dialogs::*;
    unsafe {
        let mut b = [0u16; 2048];
        let f = ws("Imágenes\0*.jpg;*.jpeg;*.png;*.bmp;*.gif;*.webp;*.heic;*.avif;*.tif;*.tiff\0");
        let mut d = OPENFILENAMEW { lStructSize: size_of::<OPENFILENAMEW>() as u32, hwndOwner: h, lpstrFilter: PCWSTR(f.as_ptr()), lpstrFile: PWSTR(b.as_mut_ptr()), nMaxFile: 2048, lpstrTitle: w!("Foto para la carpeta"), Flags: OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER | OFN_HIDEREADONLY, ..Default::default() };
        GetOpenFileNameW(&mut d).as_bool().then(|| PathBuf::from(String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)])))
    }
}
/// Lo que dejaron dicho los hilos de comprimidos para esta ventana; si no hay nada, solo avanzó la extracción.
fn atender_comp(h: HWND) {
    let v: Vec<Comp> = { let mut c = COMP.lock().unwrap(); let (m, o): (Vec<_>, Vec<_>) = std::mem::take(&mut *c).into_iter().partition(|x| x.0 == h.0 as isize); *c = o; m.into_iter().map(|x| x.1).collect() };
    let Some(e) = de(h) else { return };
    let mut v = v.into_iter();
    while let Some(c) = v.next() {
        let Ok(mut e) = e.try_borrow_mut() else {
            // la ventana está ocupada: lo que falta se atiende en un rato, en el mismo orden
            let mut q = COMP.lock().unwrap();
            for (i, x) in std::iter::once(c).chain(v).enumerate() { q.insert(i, (h.0 as isize, x)); }
            unsafe { SetTimer(Some(h), 9, 120, None); }
            return;
        };
        match c {
            Comp::Fin(r) => {
                let z = e.extrae.take().map(|x| x.z);
                match r {
                    // quien miraba el comprimido pasa a la carpeta recién hecha; a los demás se les avisa
                    Ok(d) => if matches!(&e.p().lugar, Lugar::Zip(q, _) if Some(q) == z.as_ref()) { e.ir(Lugar::Dir(d)) } else { e.ef.push(Ef::Aviso(format!("Extraído en:\n{}", d.display()))) },
                    Err(crate::comprimidos::Falla::Parado) => {}
                    Err(f) => e.ef.push(Ef::Aviso(format!("No se pudo extraer:\n{}", f.texto()))),
                }
            }
            Comp::Clave(z, que, mala) => { if matches!(que, Que::Extraer) { e.extrae = None; } drop(e); pedir_clave(h, z, que, mala); }
        }
    }
    if let Ok(e) = e.try_borrow() { e.pintar(); }
    ejecutar(h);
}
/// Pide la contraseña de un comprimido y retoma lo que se estaba haciendo. Queda en la memoria mientras Longhorn siga abierto.
fn pedir_clave(h: HWND, z: PathBuf, que: Que, mala: bool) {
    let hh = h.0 as isize;
    let nombre = z.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    crate::entrada::pedir_secreto(if mala { "Esa no era: prueba otra contraseña" } else { "Contraseña del comprimido" }, &nombre, move |t| {
        if t.is_empty() { return; }
        crate::comprimidos::poner_clave(&z, t);
        let h = HWND(hh as *mut _);
        let Some(e) = de(h) else { return };
        if let Ok(mut e) = e.try_borrow_mut() {
            match que {
                Que::Abrir(d) => e.ef.push(Ef::Zip(z, d)),
                Que::Extraer => e.ef.push(Ef::Extraer(z)),
                Que::Lista => { let (hh, o) = (e.h, e.ocultos); for t in &mut e.pest { for p in &mut t.p { if p.llave { p.cargar(hh, o) } } } }
            }
        }
        ejecutar(h);
    });
}
fn aviso_hilo(t: &str) { let u = ws(t); unsafe { MessageBoxW(None, PCWSTR(u.as_ptr()), w!("Explorador"), MB_ICONINFORMATION | MB_SETFOREGROUND); } }

/// Teclas que se atienden antes de convertirlas en letras.
pub fn tecla(m: &MSG) -> bool {
    if !matches!(m.message, WM_KEYDOWN | WM_SYSKEYDOWN) { return false; }
    let Some(e) = de(m.hwnd) else { return false };
    let baja = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) < 0 };
    let (ctrl, alt) = (baja(VK_CONTROL), baja(VK_MENU));
    // AltGr llega como Ctrl+Alt: sirve para escribir @ y no es un atajo
    if ctrl && alt { return false; }
    let r = { let Ok(mut e) = e.try_borrow_mut() else { return false }; let r = e.teclado(VIRTUAL_KEY(m.wParam.0 as u16), ctrl, baja(VK_SHIFT), alt); if r { e.pintar(); } r };
    drop(e);
    ejecutar(m.hwnd);
    r
}

/// Lo que ocupa el botón «…».
const MAS: f32 = 34.0;
/// Cuántos botones caben en `ancho`. Si no caben todos, se deja lugar para «…».
fn caben(an: &[f32], ancho: f32) -> usize {
    if an.iter().sum::<f32>() <= ancho { return an.len(); }
    let mut x = MAS;
    an.iter().take_while(|a| { x += **a; x <= ancho }).count()
}

#[cfg(test)]
mod pruebas_vista {
    use super::*;
    fn una(p: &str) -> Entrada { let mut e = Entrada::default(); e.mudar(p.into()); e }
    fn panel(n: usize) -> Panel {
        let mut p = Panel::nuevo(Lugar::Dir("C:\\x".into()));
        p.area = r(200.0, 100.0, 600.0, 400.0);
        p.ents = (0..n).map(|i| una(&format!("C:\\x\\{i}.txt"))).collect();
        p
    }
    #[test]
    fn la_barra_lleva_la_lista_de_punta_a_punta() {
        assert!(panel(3).riel(false).is_none(), "si todo cabe no hay barra");
        for cuad in [false, true] {
            let mut p = panel(500);
            let (via, b) = p.riel(cuad).unwrap();
            assert!(b.x >= via.x && b.x + b.w <= via.x + via.w && b.h >= 30.0);
            // arrastrada hasta abajo muestra lo último, y la barra queda donde se la dejó
            p.llevar_riel(9000.0, cuad);
            let l = p.lista(cuad);
            assert!((p.desp - (p.alto(cuad) - l.h)).abs() < 0.01 && p.meta == p.desp);
            assert!(p.visibles(cuad).contains(&499));
            let medio = l.y + l.h / 2.0;
            p.llevar_riel(medio, cuad);
            assert!((p.riel(cuad).unwrap().1.y - medio).abs() < 0.5);
            p.llevar_riel(-50.0, cuad);
            assert_eq!(p.desp, 0.0);
        }
    }
    #[test]
    fn lo_elegido_no_se_pierde_al_llegar_mas_resultados() {
        let mut p = panel(6);
        for i in [1, 3, 4] { p.elegir(i, true, false); }
        // llegan otros antes y el 3 ya no está
        let mut v = std::mem::take(&mut panel(6).ents);
        v.remove(3);
        v.insert(0, una("C:\\x\\nuevo"));
        p.recambiar(v);
        assert_eq!(p.sel().iter().map(|e| e.nombre.as_str()).collect::<Vec<_>>(), ["1.txt", "4.txt"]);
        assert_eq!((p.cur, p.ancla), (Some(4), 4));
        assert_eq!(p.ents[4].nombre, "4.txt");
    }
    #[test]
    fn los_botones_que_no_caben_van_al_menu() {
        let an = [100.0, 80.0, 10.0, 90.0];
        assert_eq!(caben(&an, 280.0), 4);
        assert_eq!(caben(&an, 279.0), 3);
        assert_eq!(caben(&an, 220.0), 2);
        assert_eq!(caben(&an, 60.0), 0);
        assert_eq!(caben(&[], 60.0), 0);
    }
    #[test]
    fn el_orden_se_recuerda() {
        assert_eq!(orden_guardado(None), (Col::Nombre, true));
        assert_eq!(orden_guardado(Some("fecha no".into())), (Col::Fecha, false));
        assert_eq!(orden_guardado(Some("fecha si".into())), (Col::Fecha, true));
        assert_eq!(orden_guardado(Some("tam".into())), (Col::Tam, false));
        assert_eq!(orden_guardado(Some("cualquier cosa".into())), (Col::Nombre, true));
    }
}
#[cfg(test)]
mod pruebas_red {
    use super::*;
    #[test]
    fn la_red_se_escribe_sin_salir_a_buscarla() {
        // ninguno de estos equipos existe: si se saliera a buscarlos, la prueba tardaría
        assert_eq!(interpretar("Red"), Some(Lugar::Red(String::new())));
        assert_eq!(interpretar("\\\\no-existe-lh"), Some(Lugar::Red("\\\\no-existe-lh".into())));
        assert_eq!(interpretar("\\\\no-existe-lh\\"), Some(Lugar::Red("\\\\no-existe-lh".into())));
        assert_eq!(interpretar("//no-existe-lh/fotos/"), Some(Lugar::Dir("\\\\no-existe-lh\\fotos".into())));
        assert_eq!(interpretar("\\\\no-existe-lh\\fotos\\viaje.zip"), Some(Lugar::Zip("\\\\no-existe-lh\\fotos\\viaje.zip".into(), String::new())));
    }
    #[test]
    fn el_panel_izquierdo_cambia_de_orden() {
        // «Descargas» (2) al primer puesto, la Papelera (6) al medio, y soltar más allá del final deja al último
        assert_eq!(con_movida(&[0u8, 1, 2, 3, 4, 5, 6], &2, 0), [2, 0, 1, 3, 4, 5, 6]);
        assert_eq!(con_movida(&[0u8, 1, 2, 3, 4, 5, 6], &6, 3), [0, 1, 2, 6, 3, 4, 5]);
        assert_eq!(con_movida(&[0u8, 1, 2], &0, 9), [1, 2, 0]);
        // lo que no está en la lista no la cambia
        assert_eq!(con_movida(&[0u8, 1, 2], &7, 1), [0, 1, 2]);
        // el orden guardado solo vale si trae los siete, una vez cada uno
        assert_eq!(orden_lugares(Some("2,0,1,3,4,5,6".into())), [2, 0, 1, 3, 4, 5, 6]);
        for malo in ["", "2,0,1", "0,1,2,3,4,5,5", "0,1,2,3,4,5,6,7", "hola"] { assert_eq!(orden_lugares(Some(malo.into())), [0, 1, 2, 3, 4, 5, 6], "{malo}"); }
        assert_eq!(orden_lugares(None), [0, 1, 2, 3, 4, 5, 6]);
    }
    #[test]
    fn de_una_carpeta_compartida_se_sube_a_su_equipo() {
        let c = Lugar::Dir("\\\\nas\\fotos\\2024".into());
        assert_eq!(c.padre(), Some(Lugar::Dir("\\\\nas\\fotos".into())));
        let raiz = c.padre().unwrap();
        assert_eq!(raiz.nombre(), "fotos");
        assert_eq!(raiz.padre(), Some(Lugar::Red("\\\\nas".into())));
        assert_eq!(Lugar::Red("\\\\nas".into()).nombre(), "nas");
        assert_eq!(Lugar::Red("\\\\nas".into()).padre(), Some(Lugar::Red(String::new())));
        assert_eq!(Lugar::Red(String::new()).padre(), None);
        // los discos siguen colgando de «Este equipo»
        assert_eq!(Lugar::Dir("C:\\".into()).padre(), Some(Lugar::Equipo));
        // y lo que se guarda de una pestaña vuelve a ser el mismo lugar
        for l in [Lugar::Red(String::new()), Lugar::Red("\\\\nas".into()), raiz] { assert_eq!(interpretar(&l.texto()), Some(l)); }
    }
}
