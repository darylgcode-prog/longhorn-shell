//! Carpetas vivas: toman el color del tema, se abren cuando el mouse se les pone encima y asoman lo que guardan.
//! Los .zip son la carpeta de Longhorn con un cierre que se corre para abrirla. Solo se lee la lista de la carpeta
//! (o del .zip) que se está mirando, en un hilo aparte; lo que está solo en la nube no se toca.
use crate::efectos::{self, K};
use crate::estilo::{self, mezcla, Estilo};
use crate::gfx::*;
use crate::imagenes::{self, Tipo};
use crate::tema;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Instant;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// Color de las carpetas que no tienen uno propio: el del tema, o None para el ámbar de siempre.
pub fn tinte() -> Option<u32> { efectos::on(K::Tinte).then(|| tema::color(0xFF3F8CF0) & 0xFF_FFFF) }
/// Hay ánimo de abrirlas.
pub fn vivas() -> bool { efectos::on(K::Vivas) && efectos::anima() }

// ---------- cuánto está abierta cada una ----------
/// Tiempo que el mouse debe quedarse encima antes de que se abra: pasar de largo no abre nada.
const ESPERA: u128 = 90;
/// De una ventana: la carpeta que tiene el mouse encima se abre y las que lo perdieron se cierran.
#[derive(Default)]
pub struct Asomo { cual: Option<(PathBuf, Instant)>, v: Vec<(PathBuf, f32)>, t: Option<Instant> }
impl Asomo {
    /// Cambió lo que hay bajo el mouse (una carpeta, un .zip o nada). Devuelve si hay que echar a andar el reloj.
    pub fn sobre(&mut self, p: Option<&Path>) -> bool {
        if self.cual.as_ref().map(|c| c.0.as_path()) != p { self.cual = p.filter(|_| vivas()).map(|p| (p.to_path_buf(), Instant::now())); }
        self.vivo()
    }
    /// Un paso del reloj. Devuelve si sigue habiendo movimiento.
    pub fn paso(&mut self) -> bool {
        let ahora = Instant::now();
        let dt = self.t.replace(ahora).map_or(0.0, |t| ahora.duration_since(t).as_secs_f32().min(0.1));
        let abre = self.cual.as_ref().filter(|c| c.1.elapsed().as_millis() >= ESPERA).map(|c| c.0.clone());
        if let Some(p) = &abre { if !self.v.iter().any(|x| x.0 == *p) { self.v.push((p.clone(), 0.0)); } }
        for (p, v) in &mut self.v { *v = if Some(&*p) == abre.as_ref() { (*v + dt / 0.30).min(1.0) } else { *v - dt / 0.20 }; }
        self.v.retain(|x| x.1 > 0.0);
        let vivo = self.vivo();
        if !vivo { self.t = None; }
        vivo
    }
    /// Lo que se mostraba cambió de golpe (otra pestaña, otro filtro): todo cerrado, sin animar.
    pub fn soltar(&mut self) { *self = Asomo::default(); }
    fn vivo(&self) -> bool {
        let c = self.cual.as_ref().map(|c| &c.0);
        self.v.iter().any(|x| Some(&x.0) != c || x.1 < 1.0) || c.is_some_and(|c| !self.v.iter().any(|x| x.0 == *c))
    }
    /// Cuánto está abierta `p`: 0 cerrada, 1 del todo.
    pub fn valor(&self, p: &Path) -> f32 { if self.v.is_empty() { 0.0 } else { self.v.iter().find(|x| x.0 == p).map_or(0.0, |x| x.1) } }
    /// Las que se están moviendo, para volver a dibujarlas.
    pub fn rutas(&self) -> Vec<PathBuf> { self.v.iter().map(|x| x.0.clone()).collect() }
}
fn suave(v: f32) -> f32 { let v = v.clamp(0.0, 1.0); v * v * (3.0 - 2.0 * v) }
/// Llega pasándose un poco y vuelve, como un resorte.
fn rebote(v: f32) -> f32 { let u = v.clamp(0.0, 1.0) - 1.0; 1.0 + 2.2 * u * u * u + 1.2 * u * u }

// ---------- lo que guardan ----------
#[derive(Clone, Copy, PartialEq, Debug)]
enum Clase { /** tiene miniatura */ Vista, /** un archivo cualquiera */ Papel, /** solo se sabe el nombre: está en la nube o dentro de un .zip */ Nombre, Carpeta }
#[derive(Clone, Debug)]
pub struct Hoja { ruta: PathBuf, clase: Clase }
type Leidas = HashMap<PathBuf, (Option<Instant>, Option<Arc<Vec<Hoja>>>, bool)>;
static HOJAS: LazyLock<Mutex<Leidas>> = LazyLock::new(Default::default);

/// Hasta tres cosas de las que guarda la carpeta (o el .zip) `p`. Se leen aparte y se avisa a la ventana con WM_IMAGEN.
fn hojas(h: HWND, p: &Path, zip: bool) -> Option<Arc<Vec<Hoja>>> {
    let mut m = HOJAS.lock().unwrap();
    if m.len() > 300 { m.retain(|_, e| e.2); }
    let e = m.entry(p.to_path_buf()).or_insert((None, None, false));
    // lo leído sirve unos segundos: la carpeta puede haber cambiado
    if !e.2 && e.0.is_none_or(|t| t.elapsed().as_secs() >= 12) {
        e.2 = true;
        let (p, h) = (p.to_path_buf(), h.0 as isize);
        std::thread::spawn(move || {
            let v = Arc::new(if zip { del_zip(&p) } else { de_carpeta(&p) });
            if let Some(e) = HOJAS.lock().unwrap().get_mut(&p) { *e = (Some(Instant::now()), Some(v), false); }
            unsafe { let _ = PostMessageW(Some(HWND(h as *mut _)), imagenes::WM_IMAGEN, WPARAM(0), LPARAM(0)); }
        });
    }
    e.1.clone()
}
/// Atributos de Windows: oculto o de sistema; y los que dicen que el contenido no está en el disco.
const ESCONDIDO: u32 = 6;
const NUBE: u32 = 0x0044_1000;
fn de_carpeta(p: &Path) -> Vec<Hoja> {
    use std::os::windows::fs::MetadataExt;
    let (mut con, mut sin, mut dirs) = (vec![], vec![], vec![]);
    for e in std::fs::read_dir(p).into_iter().flatten().flatten().take(400) {
        let Ok(m) = e.metadata() else { continue };
        let a = m.file_attributes();
        if a & ESCONDIDO != 0 { continue; }
        let (ruta, nube) = (e.path(), a & NUBE != 0);
        if a & 16 != 0 { if dirs.len() < 3 { dirs.push(Hoja { ruta, clase: Clase::Carpeta }); } }
        else if !nube && imagenes::con_miniatura(&ruta) { con.push(Hoja { ruta, clase: Clase::Vista }); if con.len() >= 3 { break; } }
        else if sin.len() < 3 { sin.push(Hoja { ruta, clase: if nube { Clase::Nombre } else { Clase::Papel } }); }
    }
    con.into_iter().chain(sin).chain(dirs).take(3).collect()
}
/// De un .zip solo los nombres: nada se descomprime.
fn del_zip(p: &Path) -> Vec<Hoja> {
    use std::os::windows::fs::MetadataExt;
    if std::fs::metadata(p).map_or(true, |m| m.file_attributes() & NUBE != 0) { return vec![]; }
    let Ok(f) = std::fs::File::open(p) else { return vec![] };
    let Ok(mut a) = zip::ZipArchive::new(std::io::BufReader::new(f)) else { return vec![] };
    let mut v = vec![];
    for i in 0..a.len().min(400) {
        let Ok(e) = a.by_index_raw(i) else { continue };
        let n = e.name().replace('\\', "/");
        let Some(nombre) = n.rsplit('/').next().filter(|x| !x.is_empty() && *x != "..") else { continue };
        v.push(Hoja { ruta: PathBuf::from(nombre), clase: Clase::Nombre });
        if v.len() >= 3 { break; }
    }
    v
}
fn imagen(h: HWND, o: &Hoja, px: i32) -> Option<Arc<Pix>> {
    let x = imagenes::ext(&o.ruta);
    match o.clase {
        Clase::Vista => imagenes::pedir(h, format!("m:a{px}:{}", o.ruta.display()), o.ruta.clone(), px, Tipo::Miniatura),
        Clase::Papel => {
            // estos llevan su propio icono; el resto lo comparte con los de su tipo
            let propio = matches!(x.as_str(), "exe" | "lnk" | "ico" | "url" | "scr" | "msi" | "cur");
            imagenes::pedir(h, if propio { format!("i:{px}:{}", o.ruta.display()) } else { format!("i:{px}:false:{x}") }, o.ruta.clone(), px, Tipo::Icono)
        }
        Clase::Nombre => imagenes::pedir(h, format!("n:{px}:false:{x}"), PathBuf::from(format!("a.{x}")), px, Tipo::Nombre(false)),
        Clase::Carpeta => None,
    }
}
/// Lo que se dibuja asomando.
pub enum Cosa { Foto(Arc<Pix>), Papel(Option<Arc<Pix>>), Carpeta }
fn cosas(g: &G, h: HWND, p: &Path, zip: bool, d: f32) -> Vec<Cosa> {
    let px = (((d * g.s * 0.7) / 32.0).ceil() * 32.0).max(64.0) as i32;
    hojas(h, p, zip).map(|v| v.iter().map(|o| match o.clase {
        Clase::Carpeta => Cosa::Carpeta,
        // sin miniatura llega el icono, que es cuadrado: ese va sobre un papel
        Clase::Vista => match imagen(h, o, px) { Some(i) if i.w != i.h || imagenes::es_imagen(&o.ruta) => Cosa::Foto(i), i => Cosa::Papel(i) },
        _ => Cosa::Papel(imagen(h, o, 32)),
    }).collect()).unwrap_or_default()
}

// ---------- dibujo ----------
/// Caja de 64 por 64 centrada en `a`, donde se dibujan las carpetas: esquina y escala.
fn caja(a: R) -> (f32, f32, f32) { let d = a.w.min(a.h); (a.x + (a.w - d) / 2.0, a.y + (a.h - d) / 2.0, d / 64.0) }
fn tono(c: u32, al: u32, m: f32) -> u32 { al << 24 | if m >= 0.0 { mezcla(c, 0xFFFFFF, m) } else { mezcla(c, 0x101820, -m) } }

/// La carpeta sin aspecto propio.
pub fn lisa(g: &G, a: R) { estilo::dibujar(g, a, &Estilo { color: tinte(), ..Default::default() }, &[]); }
/// La carpeta `p`, con su aspecto si lo tiene, abierta `v` (0 cerrada, 1 del todo) y asomando lo que guarda.
pub fn carpeta(g: &G, p: &Path, a: R, h: HWND, v: f32) {
    let (propio, t) = (estilo::de(p), tinte());
    let base;
    let e: &Estilo = match &propio {
        Some(e) if e.color.is_some() || t.is_none() => e,
        Some(e) => { base = Estilo { color: t, ..(**e).clone() }; &base }
        None => { base = Estilo { color: t, ..Default::default() }; &base }
    };
    if v <= 0.0 || a.w.min(a.h) <= 30.0 { return estilo::pintar_carpeta(g, a, e, h); }
    let (c, k) = (cosas(g, h, p, false, a.w.min(a.h)), e.color.unwrap_or(estilo::COLORES[0]));
    estilo::pintar_abierta(g, a, e, h, suave(v), &|g| abanico(g, a, v, &c, k));
}
/// Las hojas que suben desde adentro, en abanico. Va entre el lomo y la tapa.
pub fn abanico(g: &G, a: R, v: f32, cosas: &[Cosa], color: u32) {
    let (x, y, k) = caja(a);
    let n = cosas.len().min(3);
    let (cx, ang, orden): (&[f32], &[f32], &[usize]) = match n {
        0 => return,
        1 => (&[32.0], &[-4.0], &[0]),
        2 => (&[23.0, 41.0], &[-8.0, 7.0], &[0, 1]),
        // la del medio se dibuja al final: queda adelante
        _ => (&[18.0, 32.0, 46.0], &[-11.0, 1.0, 10.0], &[0, 2, 1]),
    };
    for (j, &i) in orden.iter().enumerate() {
        // una tras otra
        let s = rebote(v * 1.3 - 0.15 * j as f32);
        if s <= 0.0 { continue; }
        let (w, h) = (23.0, 28.0);
        let arriba = 22.0 - if n == 3 && i != 1 { 15.0 } else { 18.5 } * s;
        let c = r(x + (cx[i] - w / 2.0) * k, y + arriba * k, w * k, h * k);
        g.girar(x + cx[i] * k, y + (arriba + h) * k, ang[i] * s.min(1.0), |g| hoja(g, c, &cosas[i], k, color));
    }
}
fn hoja(g: &G, c: R, q: &Cosa, k: f32, color: u32) {
    g.redondo(r(c.x + 0.5 * k, c.y + 0.9 * k, c.w, c.h), 2.0 * k, 0x38000814, 0x38000814);
    match q {
        Cosa::Foto(i) => {
            g.redondo(c, 1.8 * k, 0xFFFFFFFF, 0xFFF1F5F8);
            let m = c.meter(1.3 * k);
            let (iw, ih) = (i.w as f32, i.h as f32);
            let z = (iw / m.w).min(ih / m.h);
            let (ow, oh) = (m.w * z, m.h * z);
            g.parte(i, r((iw - ow) / 2.0, (ih - oh) * 0.35, ow, oh), m, false);
        }
        Cosa::Papel(i) => {
            g.redondo(c, 1.8 * k, 0xFFFFFFFF, 0xFFE9EFF4);
            // la esquina doblada
            let d = 5.5 * k;
            g.poligono(&[(c.x + c.w - d, c.y), (c.x + c.w, c.y + d), (c.x + c.w - d, c.y + d)], 0xFFC9D5DE);
            match i {
                Some(i) => { let l = 14.0 * k; g.encajar(i, r(c.x + (c.w - l) / 2.0, c.y + 4.5 * k, l, l)); }
                None => for j in 0..3 { g.rect(r(c.x + 4.0 * k, c.y + (7.0 + j as f32 * 3.6) * k, c.w - (if j == 2 { 13.0 } else { 9.0 }) * k, 1.3 * k), 0xFFB9C7D2); },
            }
        }
        Cosa::Carpeta => {
            // una carpeta chica, del color de la grande
            g.redondo(r(c.x + 1.0 * k, c.y + 1.0 * k, 10.0 * k, 6.0 * k), 2.0 * k, tono(color, 0xFF, 0.12), tono(color, 0xFF, -0.10));
            g.redondo(r(c.x, c.y + 4.0 * k, c.w, c.h - 4.0 * k), 2.4 * k, tono(color, 0xFF, 0.50), tono(color, 0xFF, 0.02));
            g.rect(r(c.x + 2.0 * k, c.y + 5.2 * k, c.w - 4.0 * k, 1.1 * k), tono(color, 0xC0, 0.85));
        }
    }
}

/// Un .zip: la carpeta de Longhorn con un cierre. Sin `p` es solo el dibujo, cerrado.
pub fn zip(g: &G, p: Option<&Path>, a: R, h: HWND, v: f32) {
    let v = if p.is_some() && a.w.min(a.h) > 30.0 { v } else { 0.0 };
    let c = match p { Some(p) if v > 0.0 => cosas(g, h, p, true, a.w.min(a.h)), _ => vec![] };
    con_cierre(g, a, tinte(), v, &c);
}
/// El cierre se corre de derecha a izquierda; por donde ya pasó, la tapa baja y asoman las hojas.
pub fn con_cierre(g: &G, a: R, color: Option<u32>, v: f32, cosas: &[Cosa]) {
    let (x, y, k) = caja(a);
    let c = color.unwrap_or(estilo::COLORES[0]);
    let t = |al: u32, m: f32| tono(c, al, m);
    if a.w.min(a.h) <= 30.0 {
        // en chico: la carpeta con unos dientes al medio
        estilo::dibujar(g, a, &Estilo { color, ..Default::default() }, &[]);
        let k = a.w.min(a.h) / 18.0;
        tema::crudo(|| for i in 0..4 { g.rect(r(x + 8.0 * k + (i % 2) as f32 * 1.6 * k, y + (7.0 + i as f32 * 2.0) * k, 1.6 * k, 2.0 * k), t(0xFF, -0.62)); });
        return;
    }
    let q = |px: f32, py: f32, w: f32, h: f32| r(x + px * k, y + py * k, w * k, h * k);
    let s = suave(v);
    // cuánto baja la tapa en lo abierto, y por dónde va el tirador
    let (b, tx) = (8.0 * s, 55.0 - 44.0 * s);
    tema::crudo(|| {
        g.halo(q(-2.0, 46.0, 68.0, 18.0), 0x70000000);
        g.redondo(q(4.0, 8.0, 28.0, 18.0), 5.0 * k, t(0xF0, 0.10), t(0xF0, -0.18));
        g.redondo(q(3.0, 14.0, 58.0, 40.0), 5.0 * k, t(0xF0, 0.0), t(0xF0, -0.34));
        if s > 0.0 {
            // la boca: adentro está oscuro, con la hilera de dientes de atrás
            g.redondo(q(tx, 21.4, 59.0 - tx, 5.0 + b), 1.6 * k, t(0xFF, -0.74), t(0xFF, -0.52));
            dientes(g, q(tx, 21.4, 59.0 - tx, 2.6), k, false);
            g.recortado(q(tx, -12.0, 68.0 - tx, 88.0), |g| abanico(g, a, v, cosas, c));
        }
        // la tapa, de tela: lo cerrado llega hasta arriba y lo abierto baja
        let f = q(2.0, 24.0 + b, 60.0, 32.0 - b);
        g.redondo(f, 6.0 * k, t(0xFF, 0.44), t(0xFF, -0.02));
        if s > 0.0 { let w = tx - 1.0; g.redondo(q(2.0, 24.0, w, b + 7.0), w.min(6.0) * k, t(0xFF, 0.44), t(0xFF, 0.33)); }
        g.redondo(q(5.0, 29.5 + b, 54.0, 9.0), 4.5 * k, 0x50FFFFFF, 0x06FFFFFF);
        g.borde(f, 6.0 * k, t(0x90, 0.80));
        // el cierre: junto donde sigue cerrado, y la hilera de adelante donde se abrió
        dientes(g, q(4.5, 22.4, tx - 4.5, 3.4), k, true);
        if s > 0.0 { dientes(g, q(tx, 23.0 + b, 59.0 - tx, 2.6), k, false); }
        // el tirador, con su lengüeta colgando
        let ty = 24.0 + b * 0.4;
        g.redondo(q(tx - 2.2, ty + 1.0, 4.4, 9.4), 2.2 * k, 0xFFEEF2F5, 0xFF8E9BA7);
        g.elipse(q(tx - 1.0, ty + 6.4, 2.0, 2.4), t(0xFF, -0.25), t(0xFF, -0.45));
        g.redondo(q(tx - 3.4, ty - 3.4, 6.8, 6.8), 2.2 * k, 0xFFFDFEFF, 0xFFA7B3BE);
        g.borde(q(tx - 3.4, ty - 3.4, 6.8, 6.8), 2.2 * k, 0xC05C6873);
    });
}
/// Una hilera de dientes de cierre a lo largo de `a`. `doble`: las dos hileras trabadas.
fn dientes(g: &G, a: R, k: f32, doble: bool) {
    if a.w < 2.0 * k { return; }
    g.redondo(a, a.h / 2.0, 0xFF46525E, 0xFF2B343D);
    let paso = if doble { 1.5 } else { 2.6 } * k;
    let mut x = a.x + 1.0 * k;
    let mut i = 0;
    while x + 1.1 * k < a.x + a.w - 0.6 * k {
        let (y, h) = if !doble { (a.y + 0.5 * k, a.h - 1.0 * k) } else if i % 2 == 0 { (a.y + 0.4 * k, a.h * 0.56) } else { (a.y + a.h * 0.44 - 0.4 * k, a.h * 0.56) };
        g.rect(r(x, y, 1.0 * k, h), if doble && i % 2 == 1 { 0xFFC4CED6 } else { 0xFFEEF2F5 });
        x += paso;
        i += 1;
    }
}

/// Solo para pruebas: una lámina con las carpetas y el .zip en varios momentos de abrirse.
#[cfg(feature = "volcar")]
pub fn volcar(ruta: &str) {
    crate::gfx::iniciar();
    let foto = |w: i32, h: i32, a: (u32, u32, u32), b: (u32, u32, u32)| {
        let mut d = Vec::with_capacity((w * h) as usize);
        for y in 0..h { for x in 0..w {
            let t = (x + y * 2) as f32 / (w + h * 2) as f32;
            let m = |p: u32, q: u32| (p as f32 + (q as f32 - p as f32) * t) as u32;
            let sol = ((x - w * 2 / 3).pow(2) + (y - h / 3).pow(2)) < (h / 6).pow(2);
            d.push(if sol { 0xFFFFF2B0 } else { 0xFF000000 | m(a.0, b.0) << 16 | m(a.1, b.1) << 8 | m(a.2, b.2) });
        } }
        Arc::new(Pix { w, h, d })
    };
    let tres = || vec![Cosa::Foto(foto(96, 60, (40, 110, 200), (240, 150, 90))), Cosa::Papel(None), Cosa::Foto(foto(60, 90, (60, 170, 120), (250, 230, 140)))];
    let filas: Vec<(&str, Box<dyn Fn(&G, R, f32)>)> = vec![
        ("ámbar de siempre", Box::new(|g, a, v| estilo::dibujar_abierta(g, a, &Estilo::default(), &[], suave(v), &|g| abanico(g, a, v, &tres(), estilo::COLORES[0])))),
        ("color del tema", Box::new(|g, a, v| estilo::dibujar_abierta(g, a, &Estilo { color: Some(0x3F8CF0), ..Default::default() }, &[], suave(v), &|g| abanico(g, a, v, &tres(), 0x3F8CF0)))),
        ("tema verde, dos cosas", Box::new(|g, a, v| estilo::dibujar_abierta(g, a, &Estilo { color: Some(0x2FBFA5), ..Default::default() }, &[], suave(v), &|g| abanico(g, a, v, &[Cosa::Carpeta, Cosa::Foto(foto(80, 80, (200, 60, 120), (80, 60, 200)))], 0x2FBFA5)))),
        ("clásica, una cosa", Box::new(|g, a, v| estilo::dibujar_abierta(g, a, &Estilo { color: Some(0xB46BE0), forma: 1, ..Default::default() }, &[], suave(v), &|g| abanico(g, a, v, &tres()[..1], 0xB46BE0)))),
        ("cristal", Box::new(|g, a, v| estilo::dibujar_abierta(g, a, &Estilo { color: Some(0x35B8E0), forma: 2, ..Default::default() }, &[], suave(v), &|g| abanico(g, a, v, &tres(), 0x35B8E0)))),
        ("anime con emblema", Box::new(|g, a, v| estilo::dibujar_abierta(g, a, &Estilo { color: Some(0xF27BB0), forma: 3, ..Default::default() }, &[], suave(v), &|g| abanico(g, a, v, &tres(), 0xF27BB0)))),
        ("zip ámbar", Box::new(|g, a, v| con_cierre(g, a, None, v, &tres()))),
        ("zip del tema", Box::new(|g, a, v| con_cierre(g, a, Some(0x3F8CF0), v, &tres()[..2]))),
    ];
    let pasos = [0.0, 0.3, 0.6, 1.0];
    let (s, cw, ch) = (2.0f32, 92.0f32, 84.0f32);
    let (w, h) = (((cw * 6.0 + 150.0) * s) as i32, ((ch * filas.len() as f32 + 16.0) * s) as i32);
    let mut px = vec![0u32; (w * h) as usize];
    {
        let g = G::en_memoria(px.as_mut_ptr(), w, h, s);
        g.grad(r(0.0, 0.0, w as f32 / s, h as f32 / s), 0xFF1B3A5C, 0xFF0A1826);
        g.grad(r(150.0 + cw * 4.0, 0.0, cw * 2.0, h as f32 / s), 0xFFE9B28A, 0xFF6F86B8);
        for (j, (n, f)) in filas.iter().enumerate() {
            let y = 12.0 + j as f32 * ch;
            g.texto_v(n, r(8.0, y + 20.0, 140.0, 20.0), 12.0, 0xFFFFFFFF, false, Al::Izq);
            for (i, v) in pasos.iter().enumerate() { f(&g, r(150.0 + i as f32 * cw + 14.0, y + 8.0, 64.0, 64.0), *v); }
            // como en el escritorio (48) y en la lista (18), sobre un fondo claro
            f(&g, r(150.0 + 4.0 * cw + 20.0, y + 16.0, 54.0, 48.0), 1.0);
            f(&g, r(150.0 + 5.0 * cw + 8.0, y + 16.0, 54.0, 48.0), 0.0);
            f(&g, r(150.0 + 5.0 * cw + 66.0, y + 30.0, 18.0, 18.0), 0.0);
        }
        let _ = g.lienzo();
    }
    // BMP de 32 bits, con las filas de abajo hacia arriba
    let mut b = Vec::with_capacity(54 + px.len() * 4);
    b.extend_from_slice(b"BM"); b.extend(((54 + px.len() * 4) as u32).to_le_bytes()); b.extend([0; 4]); b.extend(54u32.to_le_bytes());
    b.extend(40u32.to_le_bytes()); b.extend(w.to_le_bytes()); b.extend(h.to_le_bytes()); b.extend(1u16.to_le_bytes()); b.extend(32u16.to_le_bytes()); b.extend([0; 24]);
    for y in (0..h).rev() { for x in 0..w { b.extend(px[(y * w + x) as usize].to_le_bytes()); } }
    match std::fs::write(ruta, b) { Ok(_) => eprintln!("lámina de carpetas: {w}x{h} en {ruta}"), Err(e) => eprintln!("no se pudo escribir {ruta}: {e}") }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn se_abre_y_se_cierra() {
        // sin reloj de por medio: se le da el estado a mano
        let (a, b) = (PathBuf::from("C:\\una"), PathBuf::from("C:\\otra"));
        let mut s = Asomo { cual: Some((a.clone(), Instant::now() - std::time::Duration::from_millis(500))), v: vec![], t: None };
        assert!(s.vivo(), "con el mouse encima y sin abrir todavía, hay que moverse");
        assert_eq!(s.valor(&a), 0.0);
        s.paso();
        s.t = Some(Instant::now() - std::time::Duration::from_millis(60));
        assert!(s.paso());
        let v = s.valor(&a);
        assert!(v > 0.1 && v < 0.5, "{v}");
        // abierta del todo se queda quieta
        s.v[0].1 = 1.0;
        assert!(!s.vivo());
        // el mouse se va a otra: la primera se cierra mientras la otra espera
        s.cual = Some((b.clone(), Instant::now()));
        assert!(s.vivo());
        s.t = Some(Instant::now() - std::time::Duration::from_millis(60));
        assert!(s.paso());
        assert!(s.valor(&a) < 1.0 && s.valor(&b) == 0.0);
        // sin mouse encima termina cerrada y quieta
        s.cual = None;
        for _ in 0..20 { s.t = Some(Instant::now() - std::time::Duration::from_millis(60)); s.paso(); }
        assert!(!s.vivo() && s.rutas().is_empty());
    }
    #[test]
    fn el_resorte_llega_justo() {
        assert_eq!(rebote(0.0), 0.0);
        assert!((rebote(1.0) - 1.0).abs() < 1e-6);
        assert!((0..=100).map(|i| rebote(i as f32 / 100.0)).fold(0.0f32, f32::max) < 1.12);
        assert_eq!(suave(-1.0), 0.0);
        assert_eq!(suave(2.0), 1.0);
    }
    #[test]
    fn lee_solo_lo_que_se_puede_mostrar() {
        let d = std::env::temp_dir().join(format!("lh_asoma_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("adentro")).unwrap();
        assert!(de_carpeta(&d).iter().all(|h| h.clase == Clase::Carpeta), "vacía de archivos solo muestra la carpeta de adentro");
        for n in ["notas.txt", "b.png", "a.jpg", "c.pdf", "d.mp4"] { std::fs::write(d.join(n), b"x").unwrap(); }
        let v = de_carpeta(&d);
        assert_eq!(v.len(), 3);
        assert!(v.iter().all(|h| h.clase == Clase::Vista), "primero lo que tiene miniatura: {v:?}");
        // un .zip que no lo es no rompe nada
        assert!(del_zip(&d.join("notas.txt")).is_empty());
        assert!(del_zip(&d.join("no_existe.zip")).is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }
}
