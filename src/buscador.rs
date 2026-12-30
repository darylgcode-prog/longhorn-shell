//! Buscar: una ventana para encontrar archivos y carpetas por su nombre. Tsuno acompaña y va contando cómo le va.
use crate::{anime::{self, Pose}, archivos::{self, Dato, Entrada, Mensaje, BUZON, WM_CARGA}, campo::Campo, explorador, gfx::*, imagenes, marco::{self, Boton}, ops, portapapeles, sistema::*, tema};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::{atomic::{AtomicU32, Ordering::Relaxed}, Arc};
use std::time::Instant;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{InvalidateRect, UpdateWindow};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads};
use windows::Win32::UI::WindowsAndMessaging::*;

const W: f32 = 940.0;
const H: f32 = 620.0;
const IZQ: f32 = 252.0;
const FILA: f32 = 28.0;
const CLASES: [&str; 6] = ["Todo", "Documentos", "Imágenes", "Música y videos", "Carpetas", "Programas"];
const DONDE: [&str; 5] = ["Mis cosas", "Escritorio", "Documentos", "Descargas", "Todo el equipo"];
const COLS: [&str; 4] = ["Nombre", "Está en", "Tamaño", "Cambiado"];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Z { Marco(Boton), Campo, Borrar, Clase(usize), Donde(usize), Buscar, Fila(usize), Col(usize), Riel }

#[derive(Default)]
struct E {
    h: HWND, c: Campo, clase: usize, donde: usize, gen: Arc<AtomicU32>,
    res: Vec<Entrada>, revisados: usize, buscando: bool, /** ya se pidió buscar algo */ hecha: bool,
    sel: Option<usize>, desp: f32, /** la columna que ordena, y si va de mayor a menor */ orden: Option<(usize, bool)>,
    z: Vec<(R, Z)>, sobre: Option<Z>, lista: R, lleva: bool, nace: Option<Instant>, /** lo último que mostró Tsuno */ dicho: (u8, String),
}
thread_local! { static ES: RefCell<E> = RefCell::default(); }

fn miles(n: usize) -> String { let s = n.to_string(); let mut o = String::new(); for (i, c) in s.chars().enumerate() { if i > 0 && (s.len() - i) % 3 == 0 { o.push('.'); } o.push(c); } o }
fn casa() -> Option<PathBuf> { std::env::var_os("USERPROFILE").map(PathBuf::from) }
fn discos() -> Vec<PathBuf> {
    use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
    let m = unsafe { GetLogicalDrives() };
    // los discos del equipo y los que se enchufan; no las unidades de red ni los lectores vacíos
    (0..26u8).filter(|i| m >> i & 1 == 1).map(|i| format!("{}:\\", (b'A' + i) as char)).filter(|d| matches!(unsafe { GetDriveTypeW(PCWSTR(ws(d).as_ptr())) }, 2 | 3)).map(PathBuf::from).collect()
}
fn raices(d: usize) -> Vec<PathBuf> {
    // en las pruebas se busca solo en una carpeta de mentira
    #[cfg(feature = "volcar")]
    if let Some(p) = std::env::var_os("LH_BUSCAR_EN") { return vec![PathBuf::from(p)]; }
    match d {
        0 => casa().into_iter().collect(),
        1 => explorador::conocida(&FOLDERID_Desktop).into_iter().collect(),
        2 => explorador::conocida(&FOLDERID_Documents).into_iter().collect(),
        3 => explorador::conocida(&FOLDERID_Downloads).into_iter().collect(),
        _ => discos(),
    }
}
fn buscar(e: &mut E) {
    let q = e.c.texto();
    (e.sel, e.desp) = (None, 0.0);
    if q.trim().is_empty() && e.clase == 0 {
        // sin nada que buscar se suelta lo que estuviera en marcha
        e.gen.fetch_add(1, Relaxed);
        e.res.clear();
        (e.buscando, e.hecha, e.revisados) = (false, false, 0);
        return;
    }
    (e.buscando, e.hecha) = (true, true);
    archivos::buscar(e.h.0 as isize, 1, e.gen.clone(), raices(e.donde), &q, e.clase as u8);
}
fn detener(e: &mut E) { e.gen.fetch_add(1, Relaxed); e.buscando = false; }
fn ordenar(e: &mut E) {
    let Some((c, baja)) = e.orden else { return };
    e.res.sort_by(|a, b| {
        let o = match c {
            0 => archivos::natural(&a.nombre.to_lowercase(), &b.nombre.to_lowercase()),
            1 => a.ruta.parent().cmp(&b.ruta.parent()),
            2 => a.tam.cmp(&b.tam),
            _ => a.fecha.cmp(&b.fecha),
        };
        if baja { o.reverse() } else { o }
    });
}
fn recibir(e: &mut E, m: Mensaje) {
    if m.gen != e.gen.load(Relaxed) { return; }
    if let Dato::Hallados(v, fin, n) = m.dato {
        // lo elegido sigue elegido aunque la lista crezca
        let elegido = e.sel.and_then(|i| e.res.get(i)).map(|x| x.ruta.clone());
        (e.res, e.revisados, e.buscando) = (v, n, !fin);
        ordenar(e);
        e.sel = elegido.and_then(|p| e.res.iter().position(|x| x.ruta == p));
    }
}
fn tope(e: &E) -> f32 { (e.res.len() as f32 * FILA - e.lista.h + 6.0).max(0.0) }
/// Mueve lo elegido y corre la lista para que se vea.
fn mover(e: &mut E, d: i32) {
    if e.res.is_empty() { return; }
    let i = match e.sel { None => if d > 0 { 0 } else { e.res.len() - 1 }, Some(i) => (i as i32 + d).clamp(0, e.res.len() as i32 - 1) as usize };
    e.sel = Some(i);
    let y = i as f32 * FILA;
    if y < e.desp { e.desp = y; }
    if y + FILA > e.desp + e.lista.h - 6.0 { e.desp = y + FILA - e.lista.h + 6.0; }
}
/// Una carpeta se abre en el Explorador de Longhorn; un archivo, con su programa.
fn abrir_ruta(h: HWND, p: &Path, carpeta: bool) {
    if !carpeta { return ops::abrir_archivo(h, p); }
    let mut t = p.display().to_string();
    // «C:\» entre comillas necesita la barra doble para que la comilla no se pierda
    if t.ends_with('\\') { t.push('\\'); }
    abrir(&yo(), &format!("\"{t}\""));
}
fn abrir_elegido(h: HWND, su_carpeta: bool) {
    let Some((p, dir)) = ES.with_borrow(|e| e.sel.and_then(|i| e.res.get(i)).map(|x| (x.ruta.clone(), x.dir))) else { return };
    if su_carpeta { if let Some(d) = p.parent() { abrir_ruta(h, d, true); } } else { abrir_ruta(h, &p, dir); }
}
/// La cara de Tsuno y lo que dice, según cómo va la búsqueda.
fn tsuno(e: &E) -> (Pose, String) {
    let t = e.nace.map_or(0, |t| t.elapsed().as_millis() / 400) as usize;
    let n = e.res.len();
    if !e.hecha { return (if t % 13 == 12 { Pose::Parpadeo } else { Pose::Normal }, "¿Qué se te perdió? Escribe una parte del nombre y yo lo busco.".into()); }
    if e.buscando { return (if t % 2 == 0 { Pose::Normal } else { Pose::Parpadeo }, format!("Buscando{} Ya revisé {} cosas{}", ".".repeat(1 + t % 3), miles(e.revisados), if n > 0 { format!(" y van {}.", miles(n)) } else { ".".into() })); }
    match n {
        0 => (Pose::Apuro, if e.donde == 4 { "No encontré nada con ese nombre. Prueba con otra palabra o con menos letras." } else { "No encontré nada con ese nombre. Prueba con otra palabra, o busca en «Todo el equipo»." }.into()),
        1 => (Pose::Feliz, "¡Lo encontré! Con doble clic te lo abro.".into()),
        n if n >= archivos::TOPE => (Pose::Normal, format!("Hay más de {} con ese nombre. Escribe algo más y afino la búsqueda.", miles(archivos::TOPE))),
        n => (Pose::Feliz, format!("¡Encontré {}! Doble clic en uno y te lo abro.", miles(n))),
    }
}
fn icono_de(h: HWND, e: &Entrada, s: f32) -> Option<Arc<Pix>> {
    let p = (20.0 * s).round() as i32;
    let x = imagenes::ext(Path::new(&e.nombre));
    if e.nube { return imagenes::pedir(h, format!("n:{p}:{}:{x}", e.dir), PathBuf::from(if e.dir { "carpeta".into() } else { format!("a.{x}") }), p, imagenes::Tipo::Nombre(e.dir)); }
    // estos llevan su propio icono; el resto lo comparte con los de su tipo
    let propio = matches!(x.as_str(), "exe" | "lnk" | "ico" | "url" | "scr" | "msi" | "cur") && !e.dir;
    imagenes::pedir(h, if propio { format!("i:{p}:{}", e.ruta.display()) } else { format!("i:{p}:{}:{x}", e.dir) }, e.ruta.clone(), p, imagenes::Tipo::Icono)
}
/// Dónde está, contado desde la carpeta personal cuando queda dentro de ella.
fn lugar(p: &Path, casa: Option<&Path>) -> String {
    let Some(d) = p.parent() else { return String::new() };
    match casa.and_then(|c| d.strip_prefix(c).ok()) { Some(r) if r.as_os_str().is_empty() => "Carpeta personal".into(), Some(r) => r.display().to_string(), None => d.display().to_string() }
}
pub fn icono(g: &G, x: f32, y: f32) {
    g.linea(x + 14.0, y + 14.0, x + 19.5, y + 19.5, 0xFF2B5FB8, 3.6);
    g.elipse(r(x + 2.0, y + 2.0, 14.0, 14.0), 0xFFF2FAFF, 0xFF9AD4FF);
    g.aro(r(x + 2.0, y + 2.0, 14.0, 14.0), 0xFF2B5FB8, 2.0);
}
/// Botones de elegir, de a dos por fila. Devuelve dónde termina.
fn rejilla(g: &G, z: &mut Vec<(R, Z)>, sobre: Option<Z>, y: f32, titulo: &str, nombres: &[&str], actual: usize, zona: fn(usize) -> Z) -> f32 {
    g.texto_v(titulo, r(14.0, y, IZQ - 28.0, 18.0), 12.5, 0xFFFFFFFF, true, Al::Izq);
    let an = (IZQ - 28.0 - 6.0) / 2.0;
    for (i, n) in nombres.iter().enumerate() {
        // el último, si queda solo, ocupa la fila entera
        let solo = i + 1 == nombres.len() && i % 2 == 0;
        let q = r(14.0 + (i % 2) as f32 * (an + 6.0), y + 22.0 + (i / 2) as f32 * 29.0, if solo { IZQ - 28.0 } else { an }, 25.0);
        if i == actual { g.redondo(q, 12.5, 0xD05CC2FF, 0xB01B6FAE); g.borde(q, 12.5, 0xF0BFE6FF); }
        else { if sobre == Some(zona(i)) { g.redondo(q, 12.5, 0x505CC2FF, 0x301B6FAE); } g.borde(q, 12.5, 0x70CBEBFF); }
        g.texto_v(n, r(q.x + 6.0, q.y, q.w - 12.0, q.h), 12.0, 0xFFFFFFFF, i == actual, Al::Cen);
        z.push((q, zona(i)));
    }
    y + 22.0 + nombres.len().div_ceil(2) as f32 * 29.0 + 8.0
}
fn dibujar(e: &mut E, g: &G, w: f32, a: f32) {
    let mut zm = vec![];
    marco::dibujar(g, e.h, w, a, "Buscar", icono, match e.sobre { Some(Z::Marco(b)) => Some(b), _ => None }, &mut zm);
    let mut z: Vec<(R, Z)> = zm.into_iter().map(|(a, b)| (a, Z::Marco(b))).collect();
    let (s, y0, aw) = (escala(), marco::TIT + 10.0, IZQ - 28.0);
    // ---- a la izquierda: qué, de qué tipo y dónde
    g.texto_v("Buscar por nombre", r(14.0, y0, aw, 18.0), 12.5, 0xFFFFFFFF, true, Al::Izq);
    let c = r(14.0, y0 + 22.0, aw, 30.0);
    marco::caja(g, c, true);
    e.c.dibujar(g, r(c.x + 8.0, c.y + 1.0, c.w - 38.0, c.h - 2.0), 13.5, true, "una parte del nombre");
    z.push((c, Z::Campo));
    if !e.c.vacio() {
        let b = r(c.x + c.w - 27.0, c.y + 3.0, 24.0, 24.0);
        if e.sobre == Some(Z::Borrar) { g.redondo(b, 5.0, 0x505CC2FF, 0x301B6FAE); }
        let (cx, cy) = (b.x + 12.0, b.y + 12.0);
        g.linea(cx - 4.0, cy - 4.0, cx + 4.0, cy + 4.0, 0xFFFFFFFF, 1.5);
        g.linea(cx + 4.0, cy - 4.0, cx - 4.0, cy + 4.0, 0xFFFFFFFF, 1.5);
        z.push((b, Z::Borrar));
    }
    let y = rejilla(g, &mut z, e.sobre, y0 + 64.0, "Qué busco", &CLASES, e.clase, Z::Clase);
    let y = rejilla(g, &mut z, e.sobre, y, "Dónde busco", &DONDE, e.donde, Z::Donde);
    let b = r(14.0, y + 2.0, aw, 30.0);
    marco::boton(g, b, if e.buscando { "Detener" } else { "Buscar" }, e.sobre == Some(Z::Buscar), !e.buscando);
    z.push((b, Z::Buscar));
    // ---- Tsuno y su globo
    let (pose, dice) = tsuno(e);
    let (yt, queda) = (b.y + b.h + 12.0, a - 12.0 - (b.y + b.h + 12.0));
    if queda >= 78.0 {
        // Tsuno va justo bajo su globo, y solo si cabe entera
        let alto_t = if queda >= 190.0 { (queda - 94.0).min(160.0) } else { 0.0 };
        let gl = r(14.0, yt, aw, 76.0);
        tema::con_piel(tema::Piel::Vidrio, || {
            if alto_t > 0.0 { g.poligono(&[(gl.x + 52.0, gl.y + gl.h - 2.0), (gl.x + 78.0, gl.y + gl.h - 2.0), (gl.x + 60.0, gl.y + gl.h + 13.0)], 0xFFEAF4FF); }
            g.redondo(gl, 11.0, 0xFFFFFFFF, 0xFFEAF4FF);
            g.borde(gl, 11.0, 0xFF8DB4E2);
            let ls = g.lineas(&dice, gl.w - 22.0, 12.5, 4);
            let y1 = gl.y + (gl.h - ls.len() as f32 * 16.5) / 2.0;
            for (i, l) in ls.iter().enumerate() { g.texto(l, r(gl.x + 11.0, y1 + i as f32 * 16.5, gl.w - 20.0, 16.5), 12.5, 0xFF1C2C44, false, Al::Izq); }
        });
        if alto_t > 0.0 {
            let ancho_t = alto_t * 330.0 / 374.0;
            if let Some(i) = anime::imagen(pose, (ancho_t * s).round() as i32) { g.imagen(&i, r(14.0 + (aw - ancho_t) / 2.0, gl.y + gl.h + 14.0, ancho_t, alto_t)); }
        }
    }
    e.dicho = (pose as u8, dice);
    // ---- a la derecha: lo encontrado
    let (lx, lw, ly) = (IZQ, w - IZQ - 12.0, marco::TIT + 10.0);
    let todo = r(lx, ly, lw, a - ly - 36.0);
    marco::caja(g, todo, false);
    let lista = r(lx + 2.0, ly + 28.0, lw - 4.0, todo.h - 30.0);
    e.lista = lista;
    e.desp = e.desp.clamp(0.0, tope(e));
    // columnas: el nombre y el lugar se reparten lo que dejan el tamaño y la fecha
    let riel = if tope(e) > 0.0 { 12.0 } else { 0.0 };
    let libre = lista.w - riel - 34.0 - 92.0 - 132.0;
    let anchos = [34.0 + libre * 0.56, libre * 0.44, 92.0, 132.0];
    let mut xs = [lista.x; 4];
    for i in 1..4 { xs[i] = xs[i - 1] + anchos[i - 1]; }
    for (i, n) in COLS.iter().enumerate() {
        let q = r(xs[i], ly + 2.0, anchos[i], 25.0);
        if e.sobre == Some(Z::Col(i)) { g.redondo(r(q.x + 2.0, q.y + 1.0, q.w - 4.0, q.h - 2.0), 5.0, 0x405CC2FF, 0x201B6FAE); }
        let t = match e.orden { Some((c, baja)) if c == i => format!("{n} {}", if baja { "▾" } else { "▴" }), _ => n.to_string() };
        g.texto_v(&t, r(q.x + if i == 0 { 10.0 } else { 6.0 }, q.y, q.w - 14.0, q.h), 12.0, 0xFFBFE6FF, true, if i == 2 { Al::Der } else { Al::Izq });
        z.push((q, Z::Col(i)));
    }
    g.rect(r(lista.x + 4.0, ly + 27.0, lista.w - 8.0, 1.0), 0x50CBEBFF);
    let hogar = casa();
    g.recorte(Some(lista));
    let (primera, ultima) = ((e.desp / FILA) as usize, (((e.desp + lista.h) / FILA) as usize + 1).min(e.res.len()));
    for i in primera..ultima {
        let x = &e.res[i];
        let q = r(lista.x + 3.0, lista.y + 3.0 + i as f32 * FILA - e.desp, lista.w - 6.0 - riel, FILA);
        if e.sel == Some(i) { g.redondo(r(q.x, q.y + 1.0, q.w, q.h - 2.0), 5.0, 0x905CC2FF, 0x701B6FAE); }
        else if e.sobre == Some(Z::Fila(i)) { g.redondo(r(q.x, q.y + 1.0, q.w, q.h - 2.0), 5.0, 0x405CC2FF, 0x281B6FAE); }
        if let Some(im) = icono_de(e.h, x, s) { g.imagen(&im, r(q.x + 7.0, q.y + 4.0, 20.0, 20.0)); }
        g.texto_v(&x.nombre, r(xs[0] + 34.0, q.y, anchos[0] - 40.0, q.h), 12.5, 0xFFFFFFFF, false, Al::Izq);
        g.texto_v(&lugar(&x.ruta, hogar.as_deref()), r(xs[1] + 6.0, q.y, anchos[1] - 12.0, q.h), 12.0, 0xFFBFDDF2, false, Al::Izq);
        if !x.dir { g.texto_v(&explorador::tam(x.tam), r(xs[2] + 6.0, q.y, anchos[2] - 14.0, q.h), 12.0, 0xFFBFDDF2, false, Al::Der); }
        g.texto_v(&explorador::fecha(x.fecha), r(xs[3] + 6.0, q.y, anchos[3] - 10.0, q.h), 12.0, 0xFFBFDDF2, false, Al::Izq);
        // solo la parte que se ve responde al mouse
        let (arriba, abajo) = (q.y.max(lista.y), (q.y + q.h).min(lista.y + lista.h));
        if abajo > arriba { z.push((r(q.x, arriba, q.w, abajo - arriba), Z::Fila(i))); }
    }
    g.recorte(None);
    if e.res.is_empty() {
        let t = if !e.hecha { "Lo que encuentre aparece aquí." } else if e.buscando { "Buscando…" } else { "Nada con ese nombre." };
        g.texto(t, r(lista.x, lista.y + lista.h * 0.36, lista.w, 24.0), 14.0, 0xFFBFDDF2, false, Al::Cen);
    }
    if riel > 0.0 {
        let c = r(lista.x + lista.w - 11.0, lista.y + 3.0, 8.0, lista.h - 6.0);
        g.redondo(c, 4.0, 0x30000000, 0x30000000);
        let largo = (c.h * lista.h / (e.res.len() as f32 * FILA + 6.0)).max(28.0);
        let q = r(c.x, c.y + (c.h - largo) * e.desp / tope(e), c.w, largo);
        g.redondo(q, 4.0, if e.lleva || e.sobre == Some(Z::Riel) { 0xF0BFE6FF } else { 0xA09CCDEB }, if e.lleva || e.sobre == Some(Z::Riel) { 0xF08FD8FF } else { 0xA05CA8D8 });
        z.push((r(c.x - 4.0, c.y, c.w + 7.0, c.h), Z::Riel));
    }
    // ---- al pie
    let n = e.res.len();
    let cuenta = if !e.hecha { String::new() } else { format!("{}{}", match n { 1 => "1 encontrado".to_string(), n => format!("{} encontrados", miles(n)) }, if e.buscando { format!(" · sigo buscando ({} revisados)", miles(e.revisados)) } else { String::new() }) };
    g.texto_v(&cuenta, r(lx + 4.0, a - 31.0, lw * 0.5, 24.0), 12.0, 0xFFFFFFFF, false, Al::Izq);
    g.texto_v("Enter abre · Ctrl+Enter abre su carpeta · F5 busca de nuevo", r(lx + lw * 0.5, a - 31.0, lw * 0.5 - 4.0, 24.0), 11.5, 0xFFBFDDF2, false, Al::Der);
    e.z = z;
}
/// Lleva la lista a donde apunta el mouse sobre el riel.
fn arrastrar(e: &mut E, y: f32) {
    let c = r(0.0, e.lista.y + 3.0, 0.0, e.lista.h - 6.0);
    let largo = (c.h * e.lista.h / (e.res.len() as f32 * FILA + 6.0)).max(28.0);
    e.desp = ((y - c.y - largo / 2.0) / (c.h - largo).max(1.0)).clamp(0.0, 1.0) * tope(e);
}
unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if ops::mensaje_menu(m, w, l) { return LRESULT(0); }
    if let Some(r) = marco::atender(h, m, w, l, (780.0, 500.0)) { return r; }
    let zona = || { let (x, y) = raton(l, escala()); ES.with_borrow(|e| e.z.iter().rev().find(|z| z.0.contiene(x, y)).map(|z| z.1)) };
    let rep = || { let _ = InvalidateRect(Some(h), None, false); };
    // se busca al dejar de escribir un momento, no con cada letra
    let pronto = || { SetTimer(Some(h), 2, 220, None); };
    match m {
        WM_PAINT => pintar(h, escala(), |g, w, a| ES.with_borrow_mut(|e| dibujar(e, g, w, a))),
        WM_CARGA => {
            let ms: Vec<Mensaje> = { let mut b = BUZON.lock().unwrap(); let (a, o) = std::mem::take(&mut *b).into_iter().partition(|x| x.0 == h.0 as isize); *b = o; a.into_iter().map(|x: (isize, Mensaje)| x.1).collect() };
            ES.with_borrow_mut(|e| for x in ms { recibir(e, x); });
            rep();
        }
        imagenes::WM_IMAGEN | WM_SIZE => rep(),
        WM_TIMER => match w.0 {
            2 => { let _ = KillTimer(Some(h), 2); ES.with_borrow_mut(buscar); rep(); }
            // Tsuno: solo se repinta si cambió de cara o de frase
            _ => if !IsIconic(h).as_bool() && ES.with_borrow(|e| { let (p, t) = tsuno(e); (p as u8, t) != e.dicho }) { rep(); },
        },
        WM_MOUSEMOVE => {
            if ES.with_borrow(|e| e.lleva) { let (_, y) = raton(l, escala()); ES.with_borrow_mut(|e| arrastrar(e, y)); rep(); }
            else { let z = zona(); if ES.with_borrow_mut(|e| std::mem::replace(&mut e.sobre, z)) != z { seguir_raton(h); rep(); } }
        }
        WM_MOUSELEAVE => { ES.with_borrow_mut(|e| e.sobre = None); rep(); }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let z = zona();
            match z {
                Some(Z::Campo) => {
                    let (x, _) = raton(l, escala());
                    let mut tmp = [0u32; 1];
                    let g = G::en_memoria(tmp.as_mut_ptr(), 1, 1, 1.0);
                    let f = |s: &str| if s.is_empty() { 0.0 } else { g.ancho(&format!("{s}|"), 13.5, false) - g.ancho("|", 13.5, false) };
                    crate::partes::vestir(h, || ES.with_borrow_mut(|e| e.c.clic(f, x - 24.0, GetKeyState(VK_SHIFT.0 as i32) < 0)));
                }
                Some(Z::Borrar) => ES.with_borrow_mut(|e| { e.c.poner(""); buscar(e); }),
                Some(Z::Clase(i)) => ES.with_borrow_mut(|e| { e.clase = i; buscar(e); }),
                Some(Z::Donde(i)) => ES.with_borrow_mut(|e| { e.donde = i; buscar(e); }),
                Some(Z::Fila(i)) => { ES.with_borrow_mut(|e| e.sel = Some(i)); if m == WM_LBUTTONDBLCLK { abrir_elegido(h, false); } }
                // un clic ordena de menor a mayor, otro al revés y el tercero vuelve al orden en que se encontraron
                Some(Z::Col(c)) => ES.with_borrow_mut(|e| {
                    e.orden = match e.orden { Some((x, false)) if x == c => Some((c, true)), Some((x, true)) if x == c => None, _ => Some((c, false)) };
                    if e.orden.is_some() { ordenar(e); (e.sel, e.desp) = (None, 0.0); } else { buscar(e); }
                }),
                Some(Z::Riel) => { SetCapture(h); let (_, y) = raton(l, escala()); ES.with_borrow_mut(|e| { e.lleva = true; arrastrar(e, y); }); }
                _ => {}
            }
            rep();
        }
        WM_LBUTTONUP => {
            if ES.with_borrow_mut(|e| std::mem::take(&mut e.lleva)) { let _ = ReleaseCapture(); }
            else {
                match zona() {
                    Some(Z::Marco(b)) => marco::pulsar(h, b),
                    // el botón busca de nuevo desde cero, por si algo cambió en el disco
                    Some(Z::Buscar) => ES.with_borrow_mut(|e| if e.buscando { detener(e) } else { archivos::invalidar_indice(); buscar(e) }),
                    _ => {}
                }
            }
            rep();
        }
        WM_CAPTURECHANGED => { ES.with_borrow_mut(|e| e.lleva = false); rep(); }
        WM_RBUTTONUP => if let Some(Z::Fila(i)) = zona() {
            ES.with_borrow_mut(|e| e.sel = Some(i));
            rep();
            let _ = UpdateWindow(h);
            let Some((p, dir)) = ES.with_borrow(|e| e.res.get(i).map(|x| (x.ruta.clone(), x.dir))) else { return LRESULT(0) };
            match ops::menu(h, &[p.clone()], dir, &["Abrir la carpeta donde está", "Copiar la ruta"]) {
                ops::Eleccion::Extra(0) => abrir_elegido(h, true),
                ops::Eleccion::Extra(_) => portapapeles::poner_texto(&p.display().to_string()),
                ops::Eleccion::Navegar => abrir_ruta(h, &p, true),
                _ => {}
            }
            // si desde el menú se borró o se movió, deja de aparecer
            if !p.exists() { ES.with_borrow_mut(|e| { e.res.retain(|x| x.ruta != p); e.sel = None; }); archivos::invalidar_indice(); }
            rep();
        },
        WM_MOUSEWHEEL => { let d = (w.0 >> 16) as i16 as f32 / 120.0; ES.with_borrow_mut(|e| e.desp = (e.desp - d * FILA * 3.0).clamp(0.0, tope(e))); rep(); }
        WM_CHAR => if let Some(c) = char::from_u32(w.0 as u32) { if ES.with_borrow_mut(|e| e.c.caracter(c)) { pronto(); rep(); } },
        WM_KEYDOWN => {
            let (ctrl, may, alt) = (GetKeyState(VK_CONTROL.0 as i32) < 0, GetKeyState(VK_SHIFT.0 as i32) < 0, GetKeyState(VK_MENU.0 as i32) < 0);
            match VIRTUAL_KEY(w.0 as u16) {
                VK_RETURN => if ES.with_borrow(|e| e.sel.is_some()) { abrir_elegido(h, ctrl) } else { let _ = KillTimer(Some(h), 2); ES.with_borrow_mut(buscar); },
                VK_ESCAPE => if ES.with_borrow(|e| e.c.vacio() && e.clase == 0) { let _ = DestroyWindow(h); return LRESULT(0); } else { ES.with_borrow_mut(|e| { e.c.poner(""); e.clase = 0; buscar(e); }); },
                VK_DOWN => ES.with_borrow_mut(|e| mover(e, 1)),
                VK_UP => ES.with_borrow_mut(|e| mover(e, -1)),
                VK_NEXT | VK_PRIOR => { let d = if w.0 as u16 == VK_NEXT.0 { 1 } else { -1 }; ES.with_borrow_mut(|e| { let n = ((e.lista.h / FILA) as i32 - 1).max(1); mover(e, d * n) }); }
                VK_F5 => { archivos::invalidar_indice(); ES.with_borrow_mut(buscar); }
                k => if !alt || ctrl {
                    let cambio = ES.with_borrow_mut(|e| { let antes = e.c.texto(); e.c.tecla(k, ctrl && !alt, may); antes != e.c.texto() });
                    if cambio { pronto(); }
                },
            }
            rep();
        }
        WM_CLOSE => { let _ = DestroyWindow(h); }
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
/// `texto`: lo que ya viene escrito, para buscarlo de inmediato.
pub fn abrir_con(texto: &str) {
    unsafe {
        // uno solo: si ya está abierto, pasa al frente
        if let Ok(v) = FindWindowW(w!("LonghornBuscar"), None) { if !v.is_invalid() { marco::mostrar(v); std::process::exit(0); } }
        let Some(h) = marco::crear(w!("LonghornBuscar"), Some(wp), "Buscar", W, H, false) else { return };
        ES.with_borrow_mut(|e| { e.h = h; e.nace = Some(Instant::now()); e.c.poner(texto.trim()); if !e.c.vacio() { buscar(e); } });
        marco::poner_icono(h, |g| icono(g, 0.0, 0.0));
        SetTimer(Some(h), 1, 400, None);
        marco::mostrar(h);
    }
}
/// Solo para pruebas: cuántas carpetas se recorren con cada «Dónde busco», sin nombres.
#[cfg(feature = "volcar")]
pub fn volcar() { for (i, n) in DONDE.iter().enumerate() { let v = raices(i); eprintln!("{n}: {} raíces, {} existen", v.len(), v.iter().filter(|d| d.is_dir()).count()); } }
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cuentas_y_lugares() {
        assert_eq!(miles(5), "5");
        assert_eq!(miles(1234), "1.234");
        assert_eq!(miles(1234567), "1.234.567");
        let casa = Path::new("C:\\Users\\Ana");
        assert_eq!(lugar(Path::new("C:\\Users\\Ana\\Documents\\a.txt"), Some(casa)), "Documents");
        assert_eq!(lugar(Path::new("C:\\Users\\Ana\\a.txt"), Some(casa)), "Carpeta personal");
        assert_eq!(lugar(Path::new("D:\\Fotos\\a.jpg"), Some(casa)), "D:\\Fotos");
    }
}
