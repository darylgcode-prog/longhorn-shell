//! Pieles de Windows Media Player (archivos .wmz): un zip con la definición de la piel (.wms, en XML), sus imágenes y
//! sus guiones. Aquí se leen y se dibujan con lo que esté sonando. Las pieles las trae el usuario: Longhorn no incluye
//! ninguna. Los guiones no se entregan nunca al motor de Windows: los corre un intérprete propio y encerrado
//! (`guion.rs`) que solo les deja tocar las piezas de la piel y pedir lo que pediría un botón, y eso último solo
//! mientras el usuario hace clic. Donde un guion no alcanza, vale lo que se deduce leyéndolo como texto.
use crate::gfx::*;
use crate::guion::{self, Mundo, Programa, V};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::io::Read;
use std::path::Path;
use std::rc::Rc;

/// Topes para no tragarse un paquete tramposo: por archivo, en total, y de lado de una vista.
const TOPE_ARCHIVO: usize = 24 << 20;
const TOPE_TOTAL: usize = 96 << 20;
const TOPE_LADO: i32 = 2400;

// ───────────────────────────── la definición: XML ─────────────────────────────

#[derive(Default, Debug)]
struct Nodo { tag: String, at: HashMap<String, String>, hijos: Vec<Nodo> }
impl Nodo { fn a(&self, k: &str) -> Option<&str> { self.at.get(k).map(|t| t.trim()).filter(|t| !t.is_empty()) } }

/// El texto de un archivo de la piel, venga en la codificación que venga.
fn texto(b: &[u8]) -> String {
    let de16 = |b: &[u8], grande: bool| String::from_utf16_lossy(&b.chunks_exact(2).map(|c| if grande { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) }).collect::<Vec<_>>());
    match b {
        [0xFF, 0xFE, r @ ..] => de16(r, false),
        [0xFE, 0xFF, r @ ..] => de16(r, true),
        [0xEF, 0xBB, 0xBF, r @ ..] => String::from_utf8_lossy(r).into_owned(),
        [_, 0, _, 0, ..] => de16(b, false),
        _ => match std::str::from_utf8(b) { Ok(t) => t.to_string(), Err(_) => b.iter().map(|c| *c as char).collect() },
    }
}
fn entidades(t: &str) -> String {
    if !t.contains('&') { return t.to_string(); }
    let (mut o, mut r) = (String::new(), t);
    while let Some(i) = r.find('&') {
        o.push_str(&r[..i]);
        r = &r[i..];
        let fin = r.find(';').filter(|f| *f <= 8);
        let c = fin.and_then(|f| match &r[1..f] {
            "amp" => Some('&'), "lt" => Some('<'), "gt" => Some('>'), "quot" => Some('"'), "apos" => Some('\''),
            n if n.starts_with("#x") || n.starts_with("#X") => u32::from_str_radix(&n[2..], 16).ok().and_then(char::from_u32),
            n if n.starts_with('#') => n[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        });
        match (c, fin) { (Some(c), Some(f)) => { o.push(c); r = &r[f + 1..]; } _ => { o.push('&'); r = &r[1..]; } }
    }
    o.push_str(r);
    o
}
/// Un lector de XML tolerante: nombres sin distinguir mayúsculas, comillas simples o dobles, etiquetas mal cerradas.
fn xml(t: &str) -> Option<Nodo> {
    let b = t.as_bytes();
    let blanco = |j: usize| j < b.len() && b[j].is_ascii_whitespace();
    let mut pila: Vec<Nodo> = vec![Nodo::default()];
    let mut i = 0;
    while let Some(d) = t[i..].find('<') {
        i += d;
        if t[i..].starts_with("<!--") { i = t[i..].find("-->").map_or(t.len(), |f| i + f + 3); continue; }
        if t[i..].starts_with("<?") || t[i..].starts_with("<!") { i = t[i..].find('>').map_or(t.len(), |f| i + f + 1); continue; }
        if t[i..].starts_with("</") {
            let f = t[i..].find('>').map_or(t.len(), |f| i + f);
            let n = t[i + 2..f].trim().to_lowercase();
            // se cierra hasta la etiqueta que calza; si ninguna calza, se deja pasar
            if let Some(k) = pila.iter().rposition(|p| p.tag == n).filter(|k| *k > 0) { while pila.len() > k { let h = pila.pop().unwrap(); pila.last_mut().unwrap().hijos.push(h); } }
            i = (f + 1).min(t.len());
            continue;
        }
        let mut j = i + 1;
        while j < b.len() && !(b[j].is_ascii_whitespace() || b[j] == b'>' || b[j] == b'/') { j += 1; }
        let mut n = Nodo { tag: t[i + 1..j].to_lowercase(), ..Default::default() };
        let mut sola = false;
        loop {
            while blanco(j) { j += 1; }
            if j >= b.len() { break; }
            if b[j] == b'>' { j += 1; break; }
            if b[j] == b'/' { sola = true; j += 1; continue; }
            let k0 = j;
            while j < b.len() && !(b[j].is_ascii_whitespace() || b[j] == b'=' || b[j] == b'>' || b[j] == b'/') { j += 1; }
            let k = t[k0..j].to_lowercase();
            while blanco(j) { j += 1; }
            let mut v = String::new();
            if j < b.len() && b[j] == b'=' {
                j += 1;
                while blanco(j) { j += 1; }
                if j < b.len() && (b[j] == b'"' || b[j] == b'\'') {
                    let (q, v0) = (b[j], j + 1);
                    j = v0;
                    while j < b.len() && b[j] != q { j += 1; }
                    v = entidades(&t[v0..j]);
                    j = (j + 1).min(b.len());
                } else {
                    let v0 = j;
                    while j < b.len() && !(b[j].is_ascii_whitespace() || b[j] == b'>') { j += 1; }
                    v = entidades(&t[v0..j]);
                }
            } else if j == k0 { j += 1; }
            if !k.is_empty() { n.at.entry(k).or_insert(v); }
        }
        i = j;
        if sola { pila.last_mut().unwrap().hijos.push(n); } else { pila.push(n); }
        if pila.len() > 64 { return None; }
    }
    while pila.len() > 1 { let h = pila.pop().unwrap(); pila.last_mut().unwrap().hijos.push(h); }
    pila.pop()
}
/// «#RRGGBB» o un nombre de color. Devuelve 0xRRGGBB.
fn color(t: &str) -> Option<u32> {
    let t = t.trim().to_lowercase();
    if let Some(h) = t.strip_prefix('#') { return if h.len() == 6 { u32::from_str_radix(h, 16).ok() } else { None }; }
    Some(match t.as_str() {
        "black" => 0, "white" => 0xFFFFFF, "red" => 0xFF0000, "green" => 0x008000, "lime" => 0x00FF00, "blue" => 0x0000FF, "yellow" => 0xFFFF00,
        "magenta" | "fuchsia" => 0xFF00FF, "cyan" | "aqua" => 0x00FFFF, "gray" | "grey" => 0x808080, "silver" => 0xC0C0C0, "orange" => 0xFFA500,
        "navy" => 0x000080, "maroon" => 0x800000, "purple" => 0x800080, "teal" => 0x008080, "olive" => 0x808000,
        _ => return None,
    })
}
fn si(t: Option<&str>) -> bool { t.is_some_and(|t| matches!(t.to_lowercase().as_str(), "true" | "1" | "-1" | "yes")) }

/// Las cuentas sencillas que traen las pieles en sus medidas («jscript: view.width - 20»).
struct Cuenta<'a> { c: &'a [u8], i: usize, v: (i32, i32) }
impl Cuenta<'_> {
    fn esp(&mut self) { while self.c.get(self.i) == Some(&b' ') { self.i += 1; } }
    fn suma(&mut self) -> Option<f32> {
        let mut x = self.prod()?;
        loop { self.esp(); match self.c.get(self.i) { Some(b'+') => { self.i += 1; x += self.prod()?; } Some(b'-') => { self.i += 1; x -= self.prod()?; } _ => return Some(x) } }
    }
    fn prod(&mut self) -> Option<f32> {
        let mut x = self.atomo()?;
        loop { self.esp(); match self.c.get(self.i) { Some(b'*') => { self.i += 1; x *= self.atomo()?; } Some(b'/') => { self.i += 1; let d = self.atomo()?; if d == 0.0 { return None; } x /= d; } _ => return Some(x) } }
    }
    fn atomo(&mut self) -> Option<f32> {
        self.esp();
        let i0 = self.i;
        match *self.c.get(self.i)? {
            b'(' => { self.i += 1; let x = self.suma()?; self.esp(); if self.c.get(self.i) == Some(&b')') { self.i += 1; Some(x) } else { None } }
            b'-' => { self.i += 1; Some(-self.atomo()?) }
            c if c.is_ascii_digit() || c == b'.' => { while self.c.get(self.i).is_some_and(|c| c.is_ascii_digit() || *c == b'.') { self.i += 1; } std::str::from_utf8(&self.c[i0..self.i]).ok()?.parse().ok() }
            c if c.is_ascii_alphabetic() => {
                while self.c.get(self.i).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_' || *c == b'.') { self.i += 1; }
                match std::str::from_utf8(&self.c[i0..self.i]).ok()? { "view.width" => Some(self.v.0 as f32), "view.height" => Some(self.v.1 as f32), _ => None }
            }
            _ => None,
        }
    }
}
fn numero(t: &str, vista: (i32, i32)) -> Option<f32> {
    let l = t.trim().to_lowercase();
    let e = l.strip_prefix("jscript:").unwrap_or(&l).trim().trim_end_matches(';').trim_end_matches("px").trim_end();
    let mut c = Cuenta { c: e.as_bytes(), i: 0, v: vista };
    let x = c.suma()?;
    c.esp();
    (c.i == c.c.len()).then_some(x)
}

// ───────────────────────────── los guiones, solo como texto ─────────────────────────────

/// `t`: en minúsculas. `sin`: además sin espacios, para buscar frases.
struct Guion { t: String, sin: String }
impl Guion {
    /// Lo que va entre las llaves de `function nombre(…) { … }`.
    fn cuerpo(&self, nombre: &str) -> Option<&str> {
        let mut i = 0;
        while let Some(d) = self.t[i..].find("function") {
            i += d + 8;
            let Some(q) = self.t[i..].trim_start().strip_prefix(nombre) else { continue };
            if !q.trim_start().starts_with('(') { continue; }
            let c = &q[q.find('{')?..];
            let mut n = 0;
            for (p, ch) in c.char_indices() { match ch { '{' => n += 1, '}' => { n -= 1; if n == 0 { return Some(&c[1..p]); } } _ => {} } }
            return None;
        }
        None
    }
    /// Todo lo que los guiones le asignan a `id.prop`, junto.
    fn dicho(&self, id: &str, prop: &str) -> String {
        let (clave, mut o, mut r) = (format!("{id}.{prop}="), String::new(), self.sin.as_str());
        if id.is_empty() { return o; }
        while let Some(i) = r.find(&clave) {
            let antes = r[..i].chars().next_back();
            let resto = &r[i + clave.len()..];
            if !antes.is_some_and(|c| c.is_alphanumeric() || c == '_') && !resto.starts_with('=') {
                let fin = resto.char_indices().find(|(i, c)| *c == ';' || *i >= 240).map_or(resto.len(), |(i, _)| i);
                o.push_str(&resto[..fin]);
                o.push(' ');
            }
            r = resto;
        }
        o
    }
}
/// Los nombres a los que se llama como función (no los métodos de un objeto).
fn llamadas(c: &str) -> Vec<&str> {
    let (b, mut v, mut i) = (c.as_bytes(), vec![], 0);
    while i < b.len() {
        if !(b[i].is_ascii_alphabetic() || b[i] == b'_') { i += 1; continue; }
        let i0 = i;
        while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') { i += 1; }
        let mut j = i;
        while j < b.len() && b[j] == b' ' { j += 1; }
        let n = &c[i0..i];
        if j < b.len() && b[j] == b'(' && (i0 == 0 || b[i0 - 1] != b'.') && !["if", "for", "while", "switch", "function", "return", "else", "typeof"].contains(&n) && !v.contains(&n) { v.push(n); }
    }
    v
}

// ───────────────────────────── qué es cada cosa ─────────────────────────────

/// Lo que hace un botón.
#[derive(Clone, PartialEq, Debug, Default)]
pub enum Acc { #[default] Nada, Tocar, Pausar, Alternar, Parar, Sig, Ant, Mudo, VolMas, VolMenos, Adelante, Atras, Cerrar, Minimizar, Volver, /** el volumen, de 0 a 1 */ Vol(f32), /** ir a ese segundo */ Ir(f32), Vista(String), /** subvistas que se esconden (0), se muestran (1) o cambian (2) */ Ver(Vec<(String, u8)>) }
/// De dónde saca su número una barra.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Val { Num(f32), Vol, Va, Dura }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Cosa { Toca, Pausa, Para, Hay, Mudo }
/// Un sí o no: fijo, o según lo que suena.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Liga { Fija(bool), Si(Cosa), No(Cosa) }
#[derive(Clone, PartialEq, Debug)]
enum Txt { Fijo(String), Titulo, Artista, Ambos, Estado, Va, Dura }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Tipo { Sub, Grupo, Boton, Barra, Medida, Texto, Luces, Video, /** la lista de canciones: aquí, solo la que suena */ Lista, /** algo que no se dibuja, pero los guiones lo nombran */ Otro }

fn accion(codigo: &str, g: &Guion, fondo: u8) -> Acc {
    let baja = codigo.to_lowercase();
    let c: String = baja.chars().filter(|c| !c.is_whitespace()).collect();
    let hay = |t: &str| c.contains(t);
    if hay("controls.play(") && hay("controls.pause(") { return Acc::Alternar; }
    for (t, a) in [("controls.play(", Acc::Tocar), ("controls.pause(", Acc::Pausar), ("controls.stop(", Acc::Parar), ("controls.next(", Acc::Sig), ("controls.previous(", Acc::Ant),
        ("fastforward(", Acc::Adelante), ("fastreverse(", Acc::Atras), ("settings.mute", Acc::Mudo), ("settings.volume+=", Acc::VolMas), ("settings.volume=player.settings.volume+", Acc::VolMas),
        ("settings.volume-=", Acc::VolMenos), ("settings.volume=player.settings.volume-", Acc::VolMenos), ("view.close(", Acc::Cerrar), ("view.minimize(", Acc::Minimizar), ("returntomediacenter", Acc::Volver)] {
        if hay(t) { return a; }
    }
    if let Some(i) = c.find("theme.currentviewid=") {
        let r = &c[i + 20..];
        if let Some(q) = r.chars().next().filter(|q| *q == '"' || *q == '\'') { if let Some(f) = r[1..].find(q) { return Acc::Vista(r[1..1 + f].to_string()); } }
    }
    // lo que se muestra o se esconde
    let (mut ver, mut r): (Vec<(String, u8)>, &str) = (vec![], c.as_str());
    while let Some(i) = r.find(".visible=") {
        let id: String = r[..i].chars().rev().take_while(|c| c.is_alphanumeric() || *c == '_').collect::<Vec<_>>().into_iter().rev().collect();
        let v = &r[i + 9..];
        let m = if v.starts_with("true") { 1 } else if v.starts_with("false") { 0 } else if v.starts_with('!') { 2 } else { 9 };
        if !id.is_empty() && m != 9 { match ver.iter_mut().find(|q| q.0 == id) { Some(q) => if q.1 != m { q.1 = 2; }, None => ver.push((id, m)) } }
        r = v;
    }
    if !ver.is_empty() { return Acc::Ver(ver); }
    // una función de la propia piel: se mira adentro
    if fondo < 3 { for n in llamadas(&baja) { if let Some(cu) = g.cuerpo(n) { let a = accion(cu, g, fondo + 1); if a != Acc::Nada { return a; } } } }
    Acc::Nada
}
fn liga(t: Option<&str>, de: Liga) -> Liga {
    let Some(t) = t else { return de };
    let l = t.to_lowercase().replace(' ', "");
    match l.as_str() { "true" | "1" | "-1" => return Liga::Fija(true), "false" | "0" => return Liga::Fija(false), _ => {} }
    let cosa = if l.contains("controls.play") { Cosa::Toca } else if l.contains("controls.pause") { Cosa::Pausa } else if l.contains("controls.stop") { Cosa::Para }
        else if l.contains("controls.next") || l.contains("controls.prev") { Cosa::Hay } else if l.contains("settings.mute") { Cosa::Mudo } else { return de };
    if l.starts_with("wmpdisabled:") { Liga::No(cosa) } else { Liga::Si(cosa) }
}
fn val(t: Option<&str>, de: f32) -> Val {
    let Some(t) = t else { return Val::Num(de) };
    let l = t.to_lowercase();
    if l.contains("settings.volume") { Val::Vol } else if l.contains("currentposition") { Val::Va } else if l.contains("duration") { Val::Dura } else { Val::Num(l.trim().parse().unwrap_or(de)) }
}
/// Qué muestra un texto: lo dice su valor, o lo que los guiones le escriben, o su nombre.
fn txt(v: Option<&str>, id: &str, g: &Guion) -> Txt {
    let de = |l: &str| -> Option<Txt> {
        let hay = |t: &str| l.contains(t);
        Some(if hay("positionstring") || hay("currentposition") { Txt::Va } else if hay("durationstring") || hay(".duration") { Txt::Dura }
        else if (hay("author") || hay("artist")) && (hay(".name") || hay("title")) { Txt::Ambos } else if hay("author") || hay("artist") { Txt::Artista }
        else if hay("currentmedia.name") || hay("title") || hay(".name") { Txt::Titulo } else if hay("status") { Txt::Estado } else { return None })
    };
    let l = v.unwrap_or("").to_lowercase();
    // el nombre del efecto de luces no es el título de la canción: eso lo resuelve el guion
    if (l.starts_with("wmpprop:") || l.starts_with("jscript:")) && (l.contains("preset") || l.contains("effect")) { return Txt::Fijo(String::new()); }
    if l.starts_with("wmpprop:") || l.starts_with("jscript:") { return de(&l).unwrap_or(Txt::Fijo(String::new())); }
    if let Some(t) = de(&g.dicho(id, "value")) { return t; }
    if l.starts_with("res://") { return Txt::Fijo(String::new()); }
    if let Some(v) = v { return Txt::Fijo(v.to_string()); }
    let hay = |v: &[&str]| v.iter().any(|k| id.contains(k));
    if hay(&["time", "pos", "elapsed", "counter", "clock"]) { Txt::Va } else if hay(&["dur", "length", "total"]) { Txt::Dura } else if hay(&["artist", "author"]) { Txt::Artista }
    else if hay(&["status", "state"]) { Txt::Estado } else if hay(&["title", "track", "song", "name", "meta", "info", "media", "display", "marquee", "scroll"]) { Txt::Ambos } else { Txt::Fijo(String::new()) }
}

#[derive(Clone)]
struct Parte { color: u32, acc: Acc, activa: Liga, abajo: Liga, pegado: bool, id: String, at: Rc<HashMap<String, String>> }
#[derive(Clone)]
struct El {
    tipo: Tipo, id: String, hijos: Vec<usize>, x: i32, y: i32, w: i32, h: i32, z: i32, visible: Liga, activa: Liga, abajo: Liga, pegado: bool,
    /// normal, con el mouse encima, pulsada, apagada, y el mapa (de colores en un grupo, de grises en una medida)
    img: [Option<Rc<Pix>>; 5], clave: Option<u32>, recorte: Option<u32>, fondo: Option<u32>, mosaico: bool, acc: Acc, partes: Vec<Parte>,
    // barras
    vertical: bool, min: Val, max: Val, val: Val, margen: i32, frente: Option<Rc<Pix>>, c_frente: Option<u32>, pulgar: [Option<Rc<Pix>>; 3], desliza: bool,
    // textos
    txt: Txt, letra: String, tam: f32, estilo: i32, color: u32, al: Al, corre: bool,
    /// para los guiones: lo que traía escrito, cuánto se trasluce (255: nada) y lo que ellos le han anotado
    at: Rc<HashMap<String, String>>, alfa: u8, extra: HashMap<String, V>,
}
impl El {
    fn nuevo(tipo: Tipo) -> El {
        El { tipo, id: String::new(), hijos: vec![], x: 0, y: 0, w: 0, h: 0, z: 0, visible: Liga::Fija(true), activa: Liga::Fija(true), abajo: Liga::Fija(false), pegado: false,
            img: Default::default(), clave: None, recorte: None, fondo: None, mosaico: false, acc: Acc::Nada, partes: vec![],
            vertical: false, min: Val::Num(0.0), max: Val::Num(100.0), val: Val::Num(0.0), margen: 0, frente: None, c_frente: None, pulgar: Default::default(), desliza: false,
            txt: Txt::Fijo(String::new()), letra: String::new(), tam: 0.0, estilo: 0, color: 0, al: Al::Izq, corre: false, at: Default::default(), alfa: 255, extra: HashMap::new() }
    }
}

/// Lo que se va juntando al leer una piel.
struct Carga { arch: HashMap<String, Vec<u8>>, imgs: RefCell<HashMap<String, Option<Rc<Pix>>>>, guion: Guion, vista: Cell<(i32, i32)> }
impl Carga {
    fn img(&self, nombre: Option<&str>) -> Option<Rc<Pix>> {
        let n = nombre?.replace('\\', "/").to_lowercase();
        let n = n.rsplit('/').next()?.trim().to_string();
        if let Some(i) = self.imgs.borrow().get(&n) { return i.clone(); }
        let i = self.arch.get(&n).and_then(|b| Pix::cruda(b)).map(Rc::new);
        self.imgs.borrow_mut().insert(n, i.clone());
        i
    }
}
/// La imagen sin lo que tiene del color de recorte: ahí no se dibuja ni se toca.
fn sin_color(im: Option<Rc<Pix>>, c: Option<u32>) -> Option<Rc<Pix>> {
    let im = im?;
    let Some(c) = c else { return Some(im) };
    if !im.d.iter().any(|p| p >> 24 != 0 && p & 0xFFFFFF == c) { return Some(im); }
    Some(Rc::new(Pix { w: im.w, h: im.h, d: im.d.iter().map(|p| if p & 0xFFFFFF == c { 0 } else { *p }).collect() }))
}
/// `hereda`: el color transparente del que la contiene, que vale también para sus piezas si no traen el suyo.
fn elemento(n: &Nodo, c: &Carga, els: &mut Vec<El>, hereda: Option<u32>) -> Option<usize> {
    use Tipo::*;
    let t = n.tag.as_str();
    let tipo = match t {
        "view" | "subview" => Sub, "buttongroup" => Grupo, "button" | "playbutton" | "pausebutton" | "stopbutton" | "nextbutton" | "prevbutton" => Boton,
        "slider" | "progressbar" | "seekslider" | "volumeslider" | "balanceslider" => Barra, "customslider" => Medida, "text" => Texto, "effects" => Luces, "video" => Video, "playlist" => Lista,
        "player" => return None,
        _ => if n.a("id").is_some() { Otro } else { return None },
    };
    let num = |k: &str| n.a(k).and_then(|v| numero(v, c.vista.get()));
    let ent = |k: &str| num(k).map(|v| v.round() as i32);
    let img = |k: &str| c.img(n.a(k));
    let de = |i: &Option<Rc<Pix>>| i.as_ref().map(|i| (i.w, i.h));
    let fija = |b: bool| Liga::Fija(b);
    // los botones que ya vienen hechos: qué hacen y cuándo se pueden usar
    let hecho = |t: &str| Some(match t.trim_end_matches("element").trim_end_matches("button") {
        "play" => (Acc::Tocar, Liga::Si(Cosa::Toca)), "pause" => (Acc::Pausar, Liga::Si(Cosa::Pausa)), "stop" => (Acc::Parar, Liga::Si(Cosa::Para)),
        "next" => (Acc::Sig, fija(true)), "prev" => (Acc::Ant, fija(true)), _ => return None,
    });
    let yo = els.len();
    els.push(El::nuevo(tipo));
    let mut e = El::nuevo(tipo);
    e.id = n.a("id").unwrap_or("").to_lowercase();
    (e.x, e.y, e.z) = (ent("left").unwrap_or(0), ent("top").unwrap_or(0), ent("zindex").unwrap_or(0));
    e.at = Rc::new(n.at.clone());
    e.visible = liga(n.a("visible"), fija(true));
    e.alfa = num("alphablend").map_or(255, |a| a.clamp(0.0, 255.0) as u8);
    e.activa = liga(n.a("enabled"), fija(true));
    e.clave = n.a("transparencycolor").and_then(color).or(hereda);
    e.acc = n.a("onclick").map_or(Acc::Nada, |o| accion(o, &c.guion, 0));
    let mut tam = None;
    match tipo {
        Sub => {
            e.recorte = n.a("clippingcolor").and_then(color);
            e.img[0] = sin_color(img("backgroundimage"), e.recorte);
            e.fondo = n.a("backgroundcolor").and_then(color);
            e.mosaico = si(n.a("backgroundtiled"));
            for h in &n.hijos { if let Some(i) = elemento(h, c, els, e.clave) { e.hijos.push(i); } }
            e.hijos.sort_by_key(|i| els[*i].z);
            tam = de(&e.img[0]).or_else(|| Some((e.hijos.iter().map(|i| els[*i].x + els[*i].w).max().unwrap_or(0), e.hijos.iter().map(|i| els[*i].y + els[*i].h).max().unwrap_or(0))));
        }
        Grupo => {
            e.img = [img("image"), img("hoverimage"), img("downimage"), img("disabledimage"), img("mappingimage")];
            for p in &n.hijos {
                let (acc, activa) = match hecho(&p.tag) { Some(h) => h, None if p.tag == "buttonelement" => (p.a("onclick").map_or(Acc::Nada, |o| accion(o, &c.guion, 0)), fija(true)), None => continue };
                let Some(col) = p.a("mappingcolor").and_then(color) else { continue };
                e.partes.push(Parte { color: col, acc, activa: liga(p.a("enabled"), activa), abajo: liga(p.a("down"), fija(false)), pegado: si(p.a("sticky")), id: p.a("id").unwrap_or("").to_lowercase(), at: Rc::new(p.at.clone()) });
            }
            tam = de(&e.img[4]).or(de(&e.img[0]));
        }
        Boton => {
            e.img = [img("image"), img("hoverimage"), img("downimage"), img("disabledimage"), None];
            if let Some((acc, activa)) = hecho(t).filter(|_| t != "button") { e.acc = acc; e.activa = liga(n.a("enabled"), activa); }
            (e.abajo, e.pegado) = (liga(n.a("down"), fija(false)), si(n.a("sticky")));
            tam = de(&e.img[0]).or(de(&e.img[1])).or(de(&e.img[2]));
        }
        Barra | Medida => {
            if tipo == Barra { e.img[0] = img("backgroundimage"); e.frente = img("foregroundimage"); e.pulgar = [img("thumbimage"), img("thumbhoverimage"), img("thumbdownimage")]; }
            else { e.img[0] = img("image"); e.img[4] = img("positionimage"); }
            e.vertical = n.a("direction").is_some_and(|d| d.to_lowercase().starts_with('v'));
            e.margen = ent("bordersize").unwrap_or(0);
            e.mosaico = si(n.a("tiled"));
            e.c_frente = n.a("foregroundcolor").and_then(color);
            (e.min, e.max, e.val) = match t {
                "seekslider" => (Val::Num(0.0), Val::Dura, Val::Va), "volumeslider" => (Val::Num(0.0), Val::Num(100.0), Val::Vol), "balanceslider" => (Val::Num(-100.0), Val::Num(100.0), Val::Num(0.0)),
                _ => (val(n.a("min"), 0.0), val(n.a("max"), 100.0), val(n.a("value"), 0.0)),
            };
            // sin enlace escrito: lo dice lo que hace al moverla, lo que los guiones le ponen, o su nombre
            if let (Val::Num(_), true) = (e.val, t != "balanceslider") {
                let dicho = format!("{} {} {} {}", n.a("onpositionchange").unwrap_or(""), n.a("ondragend").unwrap_or(""), n.a("onchange").unwrap_or(""), c.guion.dicho(&e.id, "value")).to_lowercase();
                let nombre = |v: &[&str]| v.iter().any(|k| e.id.contains(k));
                if dicho.contains("volume") { e.val = Val::Vol; } else if dicho.contains("currentposition") { e.val = Val::Va; }
                else if nombre(&["vol"]) { e.val = Val::Vol; } else if nombre(&["seek", "pos", "progress", "track", "time"]) { e.val = Val::Va; }
            }
            if e.val == Val::Va { (e.min, e.max) = (Val::Num(0.0), Val::Dura); }
            if e.val == Val::Vol { (e.min, e.max) = (Val::Num(0.0), Val::Num(100.0)); }
            e.desliza = t != "progressbar" && n.a("slide").map_or(true, |v| si(Some(v)));
            tam = if tipo == Barra { de(&e.img[0]).or(de(&e.frente)).or(de(&e.pulgar[0])) } else { de(&e.img[4]) };
        }
        Texto => {
            e.txt = txt(n.a("value"), &e.id, &c.guion);
            e.letra = n.a("fontface").unwrap_or("Arial").to_string();
            e.tam = num("fontsize").unwrap_or(8.0).clamp(4.0, 96.0) * 96.0 / 72.0;
            let st = n.a("fontstyle").unwrap_or("").to_lowercase();
            e.estilo = st.contains("bold") as i32 | (st.contains("italic") as i32) << 1 | (st.contains("underline") as i32) << 2;
            e.color = n.a("foregroundcolor").and_then(color).unwrap_or(0);
            e.al = match n.a("justification").unwrap_or("").to_lowercase().as_str() { "right" => Al::Der, "center" => Al::Cen, _ => Al::Izq };
            e.corre = si(n.a("scrolling"));
            tam = Some((0, (e.tam * 1.35).ceil() as i32));
        }
        Luces | Video | Lista => { e.fondo = n.a("backgroundcolor").and_then(color); e.color = n.a("foregroundcolor").and_then(color).unwrap_or(0xFFFFFF); }
        Otro => {}
    }
    (e.w, e.h) = (ent("width").or(tam.map(|t| t.0)).unwrap_or(0).clamp(0, 9000), ent("height").or(tam.map(|t| t.1)).unwrap_or(0).clamp(0, 9000));
    els[yo] = e;
    Some(yo)
}

// ───────────────────────────── el lienzo donde se arma la piel ─────────────────────────────

/// (x0, y0, x1, y1)
type Caja = (i32, i32, i32, i32);
fn corta(a: Caja, b: Caja) -> Caja { (a.0.max(b.0), a.1.max(b.1), a.2.min(b.2), a.3.min(b.3)) }
fn vacia(a: Caja) -> bool { a.2 <= a.0 || a.3 <= a.1 }
/// Píxeles ya multiplicados por su transparencia, que es como los quiere la ventana.
struct Lienzo { w: i32, h: i32, d: Vec<u32>, /** en el lienzo de la vista: en qué turno se pintó cada punto, y el turno en que quedó cada pieza que se dibuja después (luces) */ dueno: Vec<u16>, marca: u16, marcas: Vec<(usize, u16)> }
/// Lo que quedó tapando a las piezas que se dibujan después, sobre la piel ya armada.
struct Tapas { w: i32, h: i32, dueno: Vec<u16>, marcas: Vec<(usize, u16)> }
impl Lienzo {
    fn nuevo(w: i32, h: i32) -> Lienzo { Lienzo { w, h, d: vec![0; (w.max(0) * h.max(0)) as usize], dueno: vec![], marca: 0, marcas: vec![] } }
    fn con_duenos(w: i32, h: i32) -> Lienzo { let mut l = Lienzo::nuevo(w, h); l.dueno = vec![0; l.d.len()]; l }
    #[inline]
    fn pon(&mut self, i: usize, c: u32) { Self::sobre(&mut self.d[i], c); if let Some(m) = self.dueno.get_mut(i) { *m = self.marca; } }
    /// Un color (AARRGGBB, sin multiplicar) encima de lo que hay.
    #[inline]
    fn sobre(d: &mut u32, c: u32) {
        let a = c >> 24;
        if a == 255 { *d = c; return; }
        if a == 0 { return; }
        let (v, k) = (*d, 255 - a);
        let mezcla = |s: u32| ((c >> s & 255) * a + (v >> s & 255) * k + 127) / 255 << s;
        *d = (a + (v >> 24) * k / 255).min(255) << 24 | mezcla(16) | mezcla(8) | mezcla(0);
    }
    /// Copia de `i` el trozo `o` (x, y, ancho, alto) con su esquina en (dx, dy), solo dentro de `rec`. Se salta el color
    /// `clave`; con `solo`, pinta nada más donde el mapa tiene ese color.
    fn poner(&mut self, i: &Pix, o: Caja, dx: i32, dy: i32, rec: Caja, clave: Option<u32>, solo: Option<(&Pix, u32)>) {
        if o.0 < 0 || o.1 < 0 { return; }
        let a = corta(corta((dx, dy, dx + o.2.min(i.w - o.0), dy + o.3.min(i.h - o.1)), rec), (0, 0, self.w, self.h));
        for y in a.1..a.3 {
            for x in a.0..a.2 {
                let c = i.d[((y - dy + o.1) * i.w + x - dx + o.0) as usize];
                if c >> 24 == 0 || clave == Some(c & 0xFFFFFF) { continue; }
                if let Some((m, col)) = solo { let (mx, my) = (x - dx, y - dy); if mx >= m.w || my >= m.h || m.d[(my * m.w + mx) as usize] & 0xFFFFFF != col { continue; } }
                self.pon((y * self.w + x) as usize, c);
            }
        }
    }
    fn toda(&mut self, i: &Pix, dx: i32, dy: i32, rec: Caja, clave: Option<u32>) { self.poner(i, (0, 0, i.w, i.h), dx, dy, rec, clave, None); }
    fn llenar(&mut self, a: Caja, c: u32) {
        let a = corta(a, (0, 0, self.w, self.h));
        for y in a.1..a.3 { for x in a.0..a.2 { self.pon((y * self.w + x) as usize, 0xFF000000 | c); } }
    }
    /// La imagen cubriendo `a`: tal cual si mide lo mismo; si no, repetida o estirada.
    fn tender(&mut self, i: &Pix, a: Caja, rec: Caja, clave: Option<u32>, mosaico: bool) {
        let (w, h) = (a.2 - a.0, a.3 - a.1);
        if w <= 0 || h <= 0 || i.w <= 0 || i.h <= 0 { return; }
        if i.w == w && i.h == h { return self.toda(i, a.0, a.1, rec, clave); }
        let z = corta(corta(a, rec), (0, 0, self.w, self.h));
        for y in z.1..z.3 {
            for x in z.0..z.2 {
                let (u, v) = if mosaico { ((x - a.0) % i.w, (y - a.1) % i.h) } else { ((x - a.0) * i.w / w, (y - a.1) * i.h / h) };
                let c = i.d[(v * i.w + u) as usize];
                if c >> 24 != 0 && clave != Some(c & 0xFFFFFF) { self.pon((y * self.w + x) as usize, c); }
            }
        }
    }
    /// Otra capa, ya multiplicada, encima.
    fn fundir(&mut self, capa: &Lienzo, dx: i32, dy: i32, rec: Caja) {
        let a = corta(corta((dx, dy, dx + capa.w, dy + capa.h), rec), (0, 0, self.w, self.h));
        for y in a.1..a.3 {
            for x in a.0..a.2 {
                let s = capa.d[((y - dy) * capa.w + x - dx) as usize];
                let sa = s >> 24;
                if sa == 0 { continue; }
                let i = (y * self.w + x) as usize;
                if let Some(m) = self.dueno.get_mut(i) { *m = self.marca; }
                let d = &mut self.d[i];
                if sa == 255 { *d = s; continue; }
                let (v, k) = (*d, 255 - sa);
                let m = |c: u32| ((s >> c & 255) + (v >> c & 255) * k / 255).min(255) << c;
                *d = m(24) | m(16) | m(8) | m(0);
            }
        }
    }
    /// Deja toda la capa más traslúcida.
    fn aclarar(&mut self, alfa: u8) { let a = alfa as u32; for d in &mut self.d { let c = *d; let m = |s: u32| (c >> s & 255) * a / 255 << s; *d = m(24) | m(16) | m(8) | m(0); } }
}

// ───────────────────────────── la piel ─────────────────────────────

/// Lo que suena, para mostrarlo en la piel.
pub struct Estado<'a> { pub titulo: &'a str, pub artista: &'a str, pub estado: &'a str, pub hay: bool, pub sonando: bool, pub va: f32, pub dura: f32, pub vol: f32, pub mudo: bool, pub barras: &'a [f32], pub tapa: Option<&'a Pix>, /** segundos, para los textos que corren */ pub t: f32 }
/// Lo que resultó de soltar el mouse.
#[derive(Debug, PartialEq)]
pub enum Hecho { Nada, Hacer(Acc), /** una barra quedó en esa fracción */ Poner(Val, f32), /** cambió la piel misma: otra vista o algo que se mostró */ Cambio }
/// Un elemento y, en un grupo, cuál de sus partes (desde 1).
type Quien = (usize, usize);
#[derive(Clone, Copy)]
struct Toque { q: Quien, x: i32, y: i32 }

pub struct Piel {
    pub nombre: String, els: Vec<El>, vistas: Vec<(String, usize)>, vista: usize,
    sobre: Option<Quien>, pulsa: Option<Quien>, lleva: Option<usize>, hasta: f32,
    /// la piel armada y a escala, sin los textos: se rehace solo cuando algo cambia
    cache: RefCell<Option<(u64, Pix, Tapas)>>, corre: Cell<bool>,
    // ── para los guiones de la piel ──
    /// los archivos de la piel, las piezas como venían (cada vista parte de ahí) y los avisos que cada vista pide del reproductor
    c: Carga, molde: Vec<El>, jug: Vec<HashMap<String, String>>,
    /// el programa de la vista en uso, si ya partió, y lo último que se supo de lo que suena
    prog: Option<Programa>, despierta: bool, foto: Foto,
    /// avisos por dar, lo que los guiones pidieron al reproductor, y si hay un clic del usuario en curso (solo entonces pueden pedir)
    cola: VecDeque<(Option<u32>, String)>, pedidos: Vec<Acc>, gesto: bool,
    /// la pieza cuyo código está corriendo (sus propiedades se nombran sin más), y lo que los guiones anotan en cosas que aquí no hacen nada
    yo: Option<u32>, sueltos: HashMap<u32, HashMap<String, V>>,
    /// cuántas veces los guiones han tocado algo de la piel o del reproductor, y hasta cuándo vale el último clic del usuario
    toques: u64, gesto_hasta: f32,
    #[cfg(feature = "volcar")]
    faltas: std::collections::BTreeSet<String>,
    /// cuenta los cambios hechos por los guiones; lo que se está moviendo; el reloj de la vista (cada cuánto, próxima vez); la hora
    rev: u64, anim: Vec<Anim>, reloj_vista: (f32, f32), ahora: f32,
    pide_vista: Option<(usize, bool)>, saltos: u32, prefs: HashMap<String, String>, /** valores que se recalculan: pieza, propiedad, cuenta */ ligas: Vec<(u32, String, String)>, raton: (i32, i32), callado: bool,
    // ── pieles de varias ventanas: una vista sin tamaño hace de control y abre y cierra las demás ──
    /// las vistas que no se muestran (nombre y pieza), y la que está en marcha: su pieza, su programa y su reloj (cada cuánto, próxima vez)
    controles: Vec<(String, usize)>, control: Option<(usize, Option<Programa>, (f32, f32))>,
    /// si corre el programa de la vista de control; la vista desde la que partió (era solo la presentación); las que quedaron debajo de la que se ve
    en_control: bool, lanzadora: Option<usize>, pila: Vec<usize>,
    /// lo que un guion pidió sobre las vistas, y si una vista se está despidiendo
    pide_control: Option<usize>, pide_cierre: bool, despide: bool,
}
/// Lo que suena, guardado para cuando los guiones preguntan.
#[derive(Default, Clone, PartialEq)]
struct Foto { titulo: String, artista: String, estado: String, hay: bool, sonando: bool, va: f32, dura: f32, vol: f32, mudo: bool }
impl Foto {
    fn de(st: &Estado) -> Foto { Foto { titulo: st.titulo.into(), artista: st.artista.into(), estado: st.estado.into(), hay: st.hay, sonando: st.sonando, va: st.va, dura: st.dura, vol: st.vol, mudo: st.mudo } }
    fn estado(&self) -> Estado<'_> { Estado { titulo: &self.titulo, artista: &self.artista, estado: &self.estado, hay: self.hay, sonando: self.sonando, va: self.va, dura: self.dura, vol: self.vol, mudo: self.mudo, barras: &[], tapa: None, t: 0.0 } }
}
/// Una pieza que se está moviendo (o traslucienco) hacia un valor.
struct Anim { el: usize, alfa: bool, de: (f32, f32), a: (f32, f32), t0: f32, dur: f32 }
// las cosas del mundo que ven los guiones: las piezas van por su número; estas, aparte
const H_PARTE: u32 = 1 << 24;
const H_VISTA: u32 = 1 << 28;
const H_TEMA: u32 = H_VISTA + 1;
const H_PLAYER: u32 = H_VISTA + 2;
const H_CONTROLS: u32 = H_VISTA + 3;
const H_SETTINGS: u32 = H_VISTA + 4;
const H_MEDIO: u32 = H_VISTA + 5;
const H_LISTA: u32 = H_VISTA + 6;
const H_RED: u32 = H_VISTA + 7;
const H_EVENTO: u32 = H_VISTA + 8;
const H_INERTE: u32 = H_VISTA + 9;
/// Los nombres que Windows Media Player les da hechos a las pieles para los estados del reproductor (son los números
/// públicos de su manual). Las pieles piden un archivo de Windows que aquí no existe; esto lo reemplaza.
const NOMBRES: &str = "var psUndefined = 0, psStopped = 1, psPaused = 2, psPlaying = 3, psScanForward = 4, psScanReverse = 5, psBuffering = 6, psWaiting = 7, psMediaEnded = 8, psTransitioning = 9, psReady = 10, psReconnecting = 11;
var osUndefined = 0, osPlaylistChanging = 1, osPlaylistLocating = 2, osPlaylistConnecting = 3, osPlaylistLoading = 4, osPlaylistOpening = 5, osPlaylistOpenNoMedia = 6, osPlaylistChanged = 7, osMediaChanging = 8, osMediaLocating = 9, osMediaConnecting = 10, osMediaLoading = 11, osMediaOpening = 12, osMediaOpen = 13, osBeginCodecAcquisition = 14, osEndCodecAcquisition = 15, osBeginLicenseAcquisition = 16, osEndLicenseAcquisition = 17, osBeginIndividualization = 18, osEndIndividualization = 19, osMediaWaiting = 20, osOpeningUnknownURL = 21;";
fn vs(t: &str) -> V { V::S(t.into()) }
fn vn(x: impl Into<f64>) -> V { V::N(x.into()) }
fn reloj2(s: f32) -> String { let s = s.max(0.0) as u32; format!("{:02}:{:02}", s / 60, s % 60) }
/// El código de un atributo, sin su anuncio de «jscript:».
fn limpio(c: &str) -> &str {
    let t = c.trim_start();
    for p in ["jscript:", "javascript:"] { if t.len() >= p.len() && t.is_char_boundary(p.len()) && t[..p.len()].eq_ignore_ascii_case(p) { return &t[p.len()..]; } }
    t
}

fn vale(l: Liga, st: &Estado) -> bool {
    let c = |c: Cosa| match c { Cosa::Toca => !st.sonando, Cosa::Pausa | Cosa::Para => st.sonando, Cosa::Hay => st.hay, Cosa::Mudo => st.mudo };
    match l { Liga::Fija(b) => b, Liga::Si(x) => c(x), Liga::No(x) => !c(x) }
}
fn reloj(s: f32) -> String { let s = s.max(0.0) as u32; format!("{}:{:02}", s / 60, s % 60) }
fn dice(t: &Txt, st: &Estado) -> String {
    let nada = || "Nada suena por ahora".to_string();
    match t {
        Txt::Fijo(t) => t.clone(),
        Txt::Titulo => if st.hay { st.titulo.into() } else { nada() },
        Txt::Artista => st.artista.into(),
        Txt::Ambos => if !st.hay { nada() } else if st.artista.is_empty() { st.titulo.into() } else { format!("{} – {}", st.artista, st.titulo) },
        Txt::Estado => st.estado.into(),
        Txt::Va => if st.hay { reloj(st.va) } else { String::new() },
        Txt::Dura => if st.dura > 0.0 { reloj(st.dura) } else { String::new() },
    }
}
/// Dónde quedó una barra según el punto del mouse: de 0 a 1.
fn frac_en(e: &El, x0: i32, y0: i32, px: i32, py: i32) -> Option<f32> {
    if e.tipo == Tipo::Medida {
        // el mapa de grises: de negro (lo mínimo) a blanco (lo máximo)
        let m = e.img[4].as_ref()?;
        let (u, v) = (px - x0, py - y0);
        if u < 0 || v < 0 || u >= m.w || v >= m.h { return None; }
        let c = m.d[(v * m.w + u) as usize];
        return (c >> 24 != 0 && e.clave != Some(c & 0xFFFFFF)).then_some((c >> 16 & 255) as f32 / 255.0);
    }
    let t = e.pulgar[0].as_ref().map_or(0, |i| if e.vertical { i.h } else { i.w });
    let (pos, largo) = if e.vertical { (y0 + e.h - e.margen - t / 2 - py, e.h - 2 * e.margen - t) } else { (px - x0 - e.margen - t / 2, e.w - 2 * e.margen - t) };
    Some((pos as f32 / largo.max(1) as f32).clamp(0.0, 1.0))
}

impl Piel {
    /// Lee una piel. `None` si el archivo no es una piel que se pueda mostrar.
    pub fn abrir(ruta: &Path) -> Option<Piel> {
        let mut z = rf_archive::ZipArchive::new(std::io::BufReader::new(std::fs::File::open(ruta).ok()?)).ok()?;
        let (mut arch, mut total) = (HashMap::new(), 0usize);
        for i in 0..z.len().min(4000) {
            let Ok(f) = z.by_index(i) else { continue };
            if f.is_dir() { continue; }
            let Ok(n) = f.name().map(|n| n.replace('\\', "/").to_lowercase()) else { continue };
            let n = n.rsplit('/').next().unwrap_or("").to_string();
            // solo lo que una piel necesita, y nada se escribe en el disco
            if !["wms", "bmp", "png", "jpg", "jpeg", "gif", "js"].contains(&n.rsplit('.').next().unwrap_or("")) { continue; }
            let mut b = vec![];
            if f.take(TOPE_ARCHIVO as u64 + 1).read_to_end(&mut b).is_err() || b.len() > TOPE_ARCHIVO { continue; }
            total += b.len();
            if total > TOPE_TOTAL { return None; }
            arch.entry(n).or_insert(b);
        }
        Piel::de_archivos(ruta.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), arch)
    }
    fn de_archivos(nombre: String, arch: HashMap<String, Vec<u8>>) -> Option<Piel> {
        let mut defs: Vec<&String> = arch.keys().filter(|n| n.ends_with(".wms")).collect();
        defs.sort();
        let raiz = xml(&texto(&arch[*defs.first()?]))?;
        let mut guion = String::new();
        let mut js: Vec<&String> = arch.keys().filter(|n| n.ends_with(".js")).collect();
        js.sort();
        for n in js { guion.push_str(&texto(&arch[n]).to_lowercase()); guion.push('\n'); }
        let sin = guion.chars().filter(|c| !c.is_whitespace()).collect();
        let c = Carga { arch, imgs: Default::default(), guion: Guion { t: guion, sin }, vista: Cell::new((0, 0)) };
        fn vistas_de<'a>(n: &'a Nodo, v: &mut Vec<&'a Nodo>) { for h in &n.hijos { if h.tag == "view" { v.push(h); } else { vistas_de(h, v); } } }
        let mut nodos = vec![];
        vistas_de(&raiz, &mut nodos);
        let (mut els, mut vistas, mut jug, mut controles) = (vec![], vec![], vec![], vec![]);
        for n in nodos {
            // el tamaño de la vista se necesita antes que lo demás: hay medidas que dependen de él
            let fondo = c.img(n.a("backgroundimage"));
            let lado = |k: &str, de: Option<i32>| n.a(k).and_then(|v| v.parse::<f32>().ok()).map(|v| v as i32).or(de).unwrap_or(0);
            c.vista.set((lado("width", fondo.as_ref().map(|i| i.w)), lado("height", fondo.as_ref().map(|i| i.h))));
            // el color transparente más usado en la vista vale también para las piezas que no anotan el suyo:
            // en Windows Media Player ese color nunca llega a verse, y hay pieles que lo omiten en algún grupo de botones
            fn claves(n: &Nodo, m: &mut HashMap<u32, u32>) { if let Some(c) = n.a("transparencycolor").and_then(color) { *m.entry(c).or_default() += 1; } for h in &n.hijos { claves(h, m); } }
            let mut cuenta = HashMap::new();
            claves(n, &mut cuenta);
            let comun = cuenta.into_iter().max_by_key(|(c, k)| (*k, *c)).map(|(c, _)| c);
            let Some(i) = elemento(n, &c, &mut els, comun) else { continue };
            let e = &mut els[i];
            (e.x, e.y) = (0, 0);
            if e.w >= 16 && e.h >= 16 && e.w <= TOPE_LADO && e.h <= TOPE_LADO {
                vistas.push((e.id.clone(), i));
                jug.push(n.hijos.iter().filter(|h| h.tag == "player").flat_map(|h| h.at.clone()).collect());
            } else if (e.w < 16 || e.h < 16) && !e.id.is_empty() && controles.len() < 8 {
                // sin tamaño no se muestra, pero su programa puede mandar sobre las demás
                controles.push((e.id.clone(), i));
            }
        }
        if vistas.is_empty() { return None; }
        Some(Piel { nombre, molde: els.clone(), els, vistas, vista: 0, sobre: None, pulsa: None, lleva: None, hasta: 0.0, cache: RefCell::new(None), corre: Cell::new(false),
            c, jug, prog: None, despierta: false, foto: Foto::default(), cola: VecDeque::new(), pedidos: vec![], gesto: false, rev: 0, anim: vec![], reloj_vista: (0.0, 0.0), ahora: 0.0,
            pide_vista: None, saltos: 0, prefs: HashMap::new(), ligas: vec![], raton: (0, 0), callado: false, yo: None, sueltos: HashMap::new(), toques: 0, gesto_hasta: -1.0,
            controles, control: None, en_control: false, lanzadora: None, pila: vec![], pide_control: None, pide_cierre: false, despide: false,
            #[cfg(feature = "volcar")]
            faltas: Default::default() })
    }
    fn raiz(&self) -> usize { self.vistas[self.vista].1 }
    /// El tamaño de la piel, en sus propios píxeles.
    pub fn tam(&self) -> (i32, i32) { let v = &self.els[self.raiz()]; (v.w, v.h) }
    /// ¿Hay algo que se mueve solo (un texto que corre, las luces)?
    pub fn se_mueve(&self) -> bool { self.corre.get() || !self.anim.is_empty() || (self.reloj_vista.0 > 0.0 && self.reloj_vista.0 < 0.3) }
    pub fn con_luces(&self, st: &Estado) -> bool {
        fn en(p: &Piel, i: usize, st: &Estado) -> bool { let e = &p.els[i]; vale(e.visible, st) && (e.tipo == Tipo::Luces && e.w > 0 || e.hijos.iter().any(|h| en(p, *h, st))) }
        en(self, self.raiz(), st)
    }
    pub fn llevando(&self) -> bool { self.lleva.is_some() }

    fn frac(&self, i: usize, st: &Estado) -> f32 {
        if self.lleva == Some(i) { return self.hasta; }
        let e = &self.els[i];
        let n = |v: Val| match v { Val::Num(n) => n, Val::Vol => if st.mudo { 0.0 } else { st.vol * 100.0 }, Val::Va => st.va, Val::Dura => st.dura };
        let (a, b) = (n(e.min), n(e.max));
        if b > a { ((n(e.val) - a) / (b - a)).clamp(0.0, 1.0) } else { 0.0 }
    }
    /// 0 normal, 1 con el mouse encima, 2 pulsado o hundido.
    fn como(&self, q: Quien, abajo: Liga, st: &Estado) -> u8 {
        if self.pulsa == Some(q) && self.sobre == Some(q) || self.lleva == Some(q.0) || vale(abajo, st) { 2 } else if self.sobre == Some(q) { 1 } else { 0 }
    }
    fn cuerpo(&self, i: usize, x: i32, y: i32, rec: Caja, l: &mut Lienzo, st: &Estado) {
        let e = &self.els[i];
        if let Some(c) = e.fondo { l.llenar(corta((x, y, x + e.w, y + e.h), rec), c); }
        if let Some(im) = &e.img[0] { if e.mosaico { l.tender(im, (x, y, x + e.w, y + e.h), rec, e.clave, true); } else { l.toda(im, x, y, rec, e.clave); } }
        for h in &e.hijos { self.pinta(*h, x, y, rec, l, st); }
    }
    fn pinta(&self, i: usize, ox: i32, oy: i32, rec: Caja, l: &mut Lienzo, st: &Estado) {
        let e = &self.els[i];
        if e.alfa == 0 || !vale(e.visible, st) { return; }
        if e.alfa == 255 || e.w <= 0 || e.h <= 0 || e.w > TOPE_LADO || e.h > TOPE_LADO { return self.pinta2(i, ox, oy, rec, l, st); }
        // lo que se trasluce se arma aparte y se pone encima más clarito
        let mut capa = Lienzo::nuevo(e.w, e.h);
        self.pinta2(i, -e.x, -e.y, (0, 0, e.w, e.h), &mut capa, st);
        capa.aclarar(e.alfa);
        let (x, y) = (ox + e.x, oy + e.y);
        l.fundir(&capa, x, y, corta((x, y, x + e.w, y + e.h), rec));
    }
    fn pinta2(&self, i: usize, ox: i32, oy: i32, rec: Caja, l: &mut Lienzo, st: &Estado) {
        let e = &self.els[i];
        let (x, y) = (ox + e.x, oy + e.y);
        let caja = (x, y, x + e.w, y + e.h);
        match e.tipo {
            Tipo::Sub => {
                let mio = corta(caja, rec);
                if vacia(mio) { return; }
                match e.img[0].as_ref().filter(|_| e.recorte.is_some() && i != self.raiz()) {
                    // con recorte: la forma de su imagen de fondo recorta también lo que lleva adentro. Se guarda lo que había,
                    // se pinta, y se devuelve lo que cae fuera de la forma
                    Some(im) => {
                        let z = corta(corta((x, y, x + im.w, y + im.h), mio), (0, 0, l.w, l.h));
                        let fuera = |xx: i32, yy: i32| im.d[((yy - y) * im.w + xx - x) as usize] >> 24 == 0;
                        let mut antes = vec![];
                        for yy in z.1..z.3 { for xx in z.0..z.2 { if fuera(xx, yy) { let k = (yy * l.w + xx) as usize; antes.push((k, l.d[k], l.dueno.get(k).copied().unwrap_or(0))); } } }
                        self.cuerpo(i, x, y, mio, l, st);
                        for (k, c, m) in antes { l.d[k] = c; if let Some(d) = l.dueno.get_mut(k) { *d = m; } }
                    }
                    None => self.cuerpo(i, x, y, mio, l, st),
                }
            }
            Tipo::Luces | Tipo::Video | Tipo::Lista => {
                // su fondo va aquí, en su turno entre las capas; lo suyo se dibuja al final, pero solo donde nada posterior lo tapó
                match e.fondo { Some(c) => l.llenar(corta(caja, rec), c), None if e.tipo == Tipo::Luces => l.llenar(corta(caja, rec), 0), None => {} }
                l.marcas.push((i, l.marca));
                l.marca = l.marca.saturating_add(1);
            }
            Tipo::Grupo => {
                if let Some(im) = &e.img[0] { l.toda(im, x, y, rec, e.clave); }
                let Some(m) = &e.img[4] else { return };
                for (k, p) in e.partes.iter().enumerate() {
                    let im = if !vale(p.activa, st) { e.img[3].as_ref() } else { match self.como((i, k + 1), p.abajo, st) { 2 => e.img[2].as_ref().or(e.img[1].as_ref()), 1 => e.img[1].as_ref(), _ => None } };
                    if let Some(im) = im { l.poner(im, (0, 0, im.w, im.h), x, y, rec, e.clave, Some((m.as_ref(), p.color))); }
                }
            }
            Tipo::Boton => {
                let im = if !vale(e.activa, st) { e.img[3].as_ref().or(e.img[0].as_ref()) } else {
                    match self.como((i, 0), e.abajo, st) { 2 => e.img[2].as_ref().or(e.img[1].as_ref()).or(e.img[0].as_ref()), 1 => e.img[1].as_ref().or(e.img[0].as_ref()), _ => e.img[0].as_ref() }
                };
                if let Some(im) = im { l.toda(im, x, y, rec, e.clave); }
            }
            Tipo::Barra => {
                let f = self.frac(i, st);
                if let Some(im) = &e.img[0] { l.tender(im, caja, rec, e.clave, e.mosaico); }
                // lo avanzado: desde la izquierda, o desde abajo
                let lleno = if e.vertical { (x, y + e.h - (e.h as f32 * f).round() as i32, x + e.w, y + e.h) } else { (x, y, x + (e.w as f32 * f).round() as i32, y + e.h) };
                if let Some(im) = &e.frente { l.tender(im, caja, corta(lleno, rec), e.clave, e.mosaico); } else if let Some(c) = e.c_frente { l.llenar(corta(lleno, rec), c); }
                let im = match self.como((i, 0), Liga::Fija(false), st) { 2 => e.pulgar[2].as_ref().or(e.pulgar[1].as_ref()), 1 => e.pulgar[1].as_ref(), _ => None }.or(e.pulgar[0].as_ref());
                if let Some(im) = im {
                    let (tx, ty) = if e.vertical { (x + (e.w - im.w) / 2, y + e.h - e.margen - im.h - ((e.h - 2 * e.margen - im.h) as f32 * f).round() as i32) }
                        else { (x + e.margen + ((e.w - 2 * e.margen - im.w) as f32 * f).round() as i32, y + (e.h - im.h) / 2) };
                    l.toda(im, tx, ty, rec, e.clave);
                }
            }
            Tipo::Medida => {
                // una tira de cuadros: se muestra el que corresponde a lo que marca
                let Some(im) = e.img[0].as_ref().filter(|_| e.w > 0 && e.h > 0) else { return };
                let (nh, nv) = (im.w / e.w, im.h / e.h);
                let k = ((nh.max(nv).max(1) - 1) as f32 * self.frac(i, st)).round() as i32;
                l.poner(im, if nh >= nv { (k * e.w, 0, e.w, e.h) } else { (0, k * e.h, e.w, e.h) }, x, y, rec, e.clave, None);
            }
            _ => {}
        }
    }
    /// Las imágenes de la piel a su tamaño, sin los textos.
    fn componer(&self, st: &Estado) -> Lienzo {
        let (i, v) = (self.raiz(), &self.els[self.raiz()]);
        let mut l = Lienzo::con_duenos(v.w, v.h);
        self.cuerpo(i, 0, 0, (0, 0, v.w, v.h), &mut l, st);
        // en la vista, todo lo que al final queda del color de recorte es hueco (hay pieles cuyo fondo entero es de ese color)
        if let Some(rc) = v.recorte { for (d, m) in l.d.iter_mut().zip(l.dueno.iter_mut()) { if *d == 0xFF000000 | rc { (*d, *m) = (0, u16::MAX); } } }
        l
    }
    /// Las luces, punto por punto y a la escala de la pantalla, solo donde nada de más arriba las tapa.
    fn luces(&self, i: usize, ox: i32, oy: i32, rec: Caja, o: &mut Pix, k: f32, st: &Estado, tinta: u32, t: &Tapas, formas: &mut Vec<(Rc<Pix>, i32, i32)>) {
        let e = &self.els[i];
        if e.alfa == 0 || !vale(e.visible, st) { return; }
        let (x, y) = (ox + e.x, oy + e.y);
        let a = corta((x, y, x + e.w, y + e.h), rec);
        if vacia(a) { return; }
        match e.tipo {
            Tipo::Sub => {
                let forma = e.img[0].as_ref().filter(|_| e.recorte.is_some() && i != self.raiz());
                if let Some(im) = forma { formas.push((im.clone(), x, y)); }
                for h in &e.hijos { self.luces(*h, x, y, a, o, k, st, tinta, t, formas); }
                if forma.is_some() { formas.pop(); }
            }
            Tipo::Luces if !st.barras.is_empty() => {
                let m = t.marcas.iter().find(|m| m.0 == i).map_or(u16::MAX, |m| m.1);
                let n = st.barras.len().min((e.w / 5).max(4) as usize);
                let (an, esc) = (e.w as f32 / n as f32, |v: f32| (v * k).round() as i32);
                let (rx0, ry0, rx1, ry1) = (esc(a.0 as f32).max(0), esc(a.1 as f32).max(0), esc(a.2 as f32).min(o.w), esc(a.3 as f32).min(o.h));
                for b in 0..n {
                    let al = (st.barras[b * st.barras.len() / n] * e.h as f32).max(1.0);
                    let bx = x as f32 + b as f32 * an;
                    let (px0, px1, py0) = (esc(bx).max(rx0), esc(bx + (an - 1.0).max(1.0)).min(rx1), esc((y + e.h) as f32 - al).max(ry0));
                    for py in py0..ry1 {
                        let sy = ((py as f32 / k) as i32).min(t.h - 1);
                        for px in px0..px1 {
                            let sx = ((px as f32 / k) as i32).min(t.w - 1);
                            let dentro = formas.iter().all(|(im, fx, fy)| { let (u, v) = (sx - fx, sy - fy); u < 0 || v < 0 || u >= im.w || v >= im.h || im.d[(v * im.w + u) as usize] >> 24 != 0 });
                            if dentro && t.dueno[(sy * t.w + sx) as usize] <= m { o.d[(py * o.w + px) as usize] = 0xFF000000 | tinta; }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    /// Lo que va encima a la escala de la pantalla: los textos y la carátula.
    fn escribe(&self, i: usize, ox: i32, oy: i32, rec: Caja, g: &G, st: &Estado) {
        let e = &self.els[i];
        if e.alfa == 0 || !vale(e.visible, st) { return; }
        let (x, y) = (ox + e.x, oy + e.y);
        let caja_r = |a: Caja| r(a.0 as f32, a.1 as f32, (a.2 - a.0) as f32, (a.3 - a.1) as f32);
        match e.tipo {
            Tipo::Sub => { let mio = corta((x, y, x + e.w, y + e.h), rec); if !vacia(mio) { for h in &e.hijos { self.escribe(*h, x, y, mio, g, st); } } }
            Tipo::Texto => {
                let t = dice(&e.txt, st);
                if t.is_empty() { return; }
                let an = g.ancho_de(&t, &e.letra, e.tam, e.estilo);
                let caja = corta(if e.w > 0 { (x, y, x + e.w, y + e.h) } else { (x, y, rec.2, y + e.h) }, rec);
                if vacia(caja) { return; }
                let (w, c) = (if e.w > 0 { e.w as f32 } else { an }, (e.alfa as u32) << 24 | e.color);
                g.recorte(Some(caja_r(caja)));
                if e.w > 0 && an > w && (e.corre || !matches!(e.txt, Txt::Fijo(_))) {
                    // no cabe: pasa de derecha a izquierda, como en los letreros
                    let largo = an + 40.0;
                    let o = (st.t * 28.0) % largo;
                    for k in [0.0, largo] { g.texto_de(&t, x as f32 - o + k, y as f32, &e.letra, e.tam, e.estilo, c); }
                    self.corre.set(true);
                } else {
                    let dx = match e.al { Al::Izq => 0.0, Al::Cen => (w - an) / 2.0, Al::Der => w - an };
                    g.texto_de(&t, x as f32 + dx.max(0.0), y as f32, &e.letra, e.tam, e.estilo, c);
                }
                g.recorte(None);
            }
            // de la lista de canciones aquí solo se sabe la que suena
            Tipo::Lista => {
                let a = corta((x, y, x + e.w, y + e.h), rec);
                if vacia(a) || !st.hay { return; }
                g.recorte(Some(caja_r(a)));
                g.texto_de(st.titulo, x as f32 + 5.0, y as f32 + 4.0, "Arial", 11.0, 1, 0xFF000000 | e.color);
                if !st.artista.is_empty() { g.texto_de(st.artista, x as f32 + 5.0, y as f32 + 19.0, "Arial", 11.0, 0, 0xFF000000 | e.color); }
                g.recorte(None);
            }
            Tipo::Video => if let Some(t) = st.tapa.filter(|t| e.w > 0 && e.h > 0 && t.w > 0 && t.h > 0) {
                let k = (e.w as f32 / t.w as f32).min(e.h as f32 / t.h as f32);
                let (w, h) = (t.w as f32 * k, t.h as f32 * k);
                g.recorte(Some(caja_r(corta((x, y, x + e.w, y + e.h), rec))));
                g.imagen_libre(t, r(x as f32 + (e.w as f32 - w) / 2.0, y as f32 + (e.h as f32 - h) / 2.0, w, h));
                g.recorte(None);
            },
            _ => {}
        }
    }
    /// El color de las luces: el del primer texto de la vista.
    fn tinta(&self) -> u32 {
        fn en(p: &Piel, i: usize) -> Option<u32> { let e = &p.els[i]; if e.tipo == Tipo::Texto { Some(e.color) } else { e.hijos.iter().find_map(|h| en(p, *h)) } }
        // sobre el fondo oscuro de las luces, un color muy oscuro no se vería
        en(self, self.raiz()).filter(|c| (c >> 16 & 255) * 3 + (c >> 8 & 255) * 6 + (c & 255) > 900).unwrap_or(0x9CF27A)
    }
    fn firma(&self, st: &Estado, k: f32) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut s = std::collections::hash_map::DefaultHasher::new();
        (self.vista, self.sobre, self.pulsa, self.lleva, self.hasta.to_bits(), k.to_bits(), self.rev).hash(&mut s);
        // el avance de la canción solo cuenta cuando alcanza a mover en un punto la barra que lo muestra
        let largo = self.els.iter().filter(|e| e.val == Val::Va && matches!(e.tipo, Tipo::Barra | Tipo::Medida)).map(|e| if e.tipo == Tipo::Medida { 240 } else { e.w.max(e.h) }).max().unwrap_or(0);
        (st.hay, st.sonando, st.mudo, (st.vol * 400.0) as u32, if st.dura > 0.0 { (st.va / st.dura * largo as f32) as u32 } else { 0 }).hash(&mut s);
        for e in &self.els { if let Liga::Fija(b) = e.visible { b.hash(&mut s); } if let Liga::Fija(b) = e.abajo { b.hash(&mut s); } for p in &e.partes { if let Liga::Fija(b) = p.abajo { b.hash(&mut s); } } }
        s.finish()
    }
    /// La piel entera a la escala `k`, lista para una ventana con transparencia.
    pub fn cuadro(&self, st: &Estado, k: f32) -> Pix {
        let f = self.firma(st, k);
        let mut c = self.cache.borrow_mut();
        if c.as_ref().map(|c| c.0) != Some(f) {
            let Lienzo { w: bw, h: bh, d, dueno, marcas, .. } = self.componer(st);
            let base = Pix { w: bw, h: bh, d };
            let (w, a) = (((bw as f32 * k).round() as i32).max(1), ((bh as f32 * k).round() as i32).max(1));
            let mut o = Pix { w, h: a, d: vec![0; (w * a) as usize] };
            { let g = G::en_memoria(o.d.as_mut_ptr(), w, a, k); g.imagen(&base, r(0.0, 0.0, bw as f32, bh as f32)); }
            *c = Some((f, o, Tapas { w: bw, h: bh, dueno, marcas }));
        }
        let (b, tapas) = { let c = c.as_ref().unwrap(); (&c.1, &c.2) };
        let (mut o, v) = (Pix { w: b.w, h: b.h, d: b.d.clone() }, &self.els[self.raiz()]);
        self.corre.set(false);
        if tapas.w > 0 && tapas.h > 0 { self.luces(self.raiz(), 0, 0, (0, 0, v.w, v.h), &mut o, k, st, self.tinta(), tapas, &mut vec![]); }
        {
            let g = G::en_memoria(o.d.as_mut_ptr(), o.w, o.h, k);
            crate::tema::crudo(|| crate::tema::con_piel(crate::tema::Piel::Vidrio, || self.escribe(self.raiz(), 0, 0, (0, 0, v.w, v.h), &g, st)));
        }
        o
    }

    /// Qué hay en ese punto. `None`: nada. `Some(None)`: algo de la piel que no es un control.
    fn toca(&self, i: usize, ox: i32, oy: i32, px: i32, py: i32, st: &Estado) -> Option<Option<Toque>> {
        let e = &self.els[i];
        if e.alfa == 0 || !vale(e.visible, st) { return None; }
        let (x, y) = (ox + e.x, oy + e.y);
        let (u, v) = (px - x, py - y);
        let dentro = u >= 0 && v >= 0 && u < e.w && v < e.h;
        // el color de una imagen en ese punto, si lo tiene y no es transparente
        let punto = |im: &Option<Rc<Pix>>| im.as_ref().filter(|im| u >= 0 && v >= 0 && u < im.w && v < im.h).map(|im| im.d[(v * im.w + u) as usize]).filter(|c| c >> 24 != 0);
        let aqui = |parte: usize| Some(Some(Toque { q: (i, parte), x, y }));
        match e.tipo {
            Tipo::Sub => {
                if !dentro { return None; }
                if let Some(im) = e.img[0].as_ref().filter(|im| e.recorte.is_some() && i != self.raiz() && u < im.w && v < im.h) { if im.d[(v * im.w + u) as usize] >> 24 == 0 { return None; } }
                for h in e.hijos.iter().rev() { if let Some(t) = self.toca(*h, x, y, px, py, st) { return Some(t); } }
                // el fondo de una subvista tapa lo de abajo donde tiene algo dibujado
                let fondo = || e.img[0].as_ref().filter(|im| im.w > 0 && im.h > 0).and_then(|im| { let (a, b) = if e.mosaico { (u % im.w, v % im.h) } else { (u, v) }; (a < im.w && b < im.h).then(|| im.d[(b * im.w + a) as usize]) }).filter(|c| c >> 24 != 0);
                (e.fondo.is_some() || fondo().is_some_and(|c| e.clave != Some(c & 0xFFFFFF))).then_some(None)
            }
            Tipo::Grupo => { let c = punto(&e.img[4])? & 0xFFFFFF; aqui(e.partes.iter().position(|p| p.color == c)? + 1) }
            Tipo::Boton => { let c = punto(&e.img[0]).or_else(|| punto(&e.img[1]))?; if e.clave == Some(c & 0xFFFFFF) { None } else { aqui(0) } }
            Tipo::Barra => if dentro && e.desliza { aqui(0) } else { None },
            Tipo::Medida => { let c = punto(&e.img[4])?; if e.clave == Some(c & 0xFFFFFF) || !e.desliza { None } else { aqui(0) } }
            Tipo::Texto => if dentro && e.acc != Acc::Nada { aqui(0) } else { None },
            _ => None,
        }
    }
    fn en(&self, x: i32, y: i32, st: &Estado) -> Option<Toque> { self.toca(self.raiz(), 0, 0, x, y, st).flatten() }
    /// Dónde está un elemento dentro de la vista.
    fn lugar(&self, n: usize) -> Option<(i32, i32)> {
        fn en(p: &Piel, i: usize, ox: i32, oy: i32, n: usize) -> Option<(i32, i32)> { let e = &p.els[i]; let (x, y) = (ox + e.x, oy + e.y); if i == n { Some((x, y)) } else { e.hijos.iter().find_map(|h| en(p, *h, x, y, n)) } }
        en(self, self.raiz(), 0, 0, n)
    }
    fn por_id(&self, id: &str) -> Option<usize> {
        fn en(p: &Piel, i: usize, id: &str) -> Option<usize> { if p.els[i].id == id { Some(i) } else { p.els[i].hijos.iter().find_map(|h| en(p, *h, id)) } }
        en(self, self.raiz(), id)
    }

    /// El mouse pasa por ahí. Devuelve si cambió lo que hay que mostrar.
    pub fn mover(&mut self, x: i32, y: i32, st: &Estado) -> bool {
        let q = self.en(x, y, st).map(|t| t.q);
        (self.raton, self.saltos) = ((x, y), 0);
        let antes = std::mem::replace(&mut self.sobre, q);
        if q == antes { return false; }
        if let Some(a) = antes { self.evento(a, "onmouseout"); }
        if let Some(n) = q { self.evento(n, "onmouseover"); }
        true
    }
    pub fn fuera(&mut self) -> bool { match self.sobre.take() { Some(a) => { self.evento(a, "onmouseout"); true } None => false } }
    /// Se pulsó ahí. `None`: fue en el fondo (por ahí se arrastra la ventana). `Some(None)`: un botón.
    /// `Some(Some(…))`: una barra, con lo que marca desde ya.
    pub fn bajar(&mut self, x: i32, y: i32, st: &Estado) -> Option<Option<(Val, f32)>> {
        let t = self.en(x, y, st)?;
        self.sobre = Some(t.q);
        (self.raton, self.saltos) = ((x, y), 0);
        let e = &self.els[t.q.0];
        if matches!(e.tipo, Tipo::Barra | Tipo::Medida) {
            let (f, v, ahora) = (frac_en(e, t.x, t.y, x, y), e.val, self.frac(t.q.0, st));
            self.lleva = Some(t.q.0);
            self.hasta = f.unwrap_or(ahora);
            return Some(Some((v, self.hasta)));
        }
        self.pulsa = Some(t.q);
        self.evento(t.q, "onmousedown");
        Some(None)
    }
    /// Se arrastra una barra: lo que marca ahora.
    pub fn arrastrar(&mut self, x: i32, y: i32) -> Option<(Val, f32)> {
        let n = self.lleva?;
        let (x0, y0) = self.lugar(n)?;
        if let Some(f) = frac_en(&self.els[n], x0, y0, x, y) { self.hasta = f; }
        let v = self.els[n].val;
        // una barra sin enlace propio: su guion decide qué hacer con lo que marca
        if let Val::Num(_) = v { self.gesto = true; for ev in ["onpositionchange", "onchange"] { self.evento((n, 0), ev); } self.gesto = false; }
        Some((v, self.hasta))
    }
    /// Se soltó el mouse ahí.
    pub fn soltar(&mut self, x: i32, y: i32, st: &Estado) -> Hecho {
        (self.raton, self.saltos) = ((x, y), 0);
        if let Some(n) = self.lleva.take() {
            let v = self.els[n].val;
            let Val::Num(_) = v else { return Hecho::Poner(v, self.hasta) };
            let (a, b) = (self.n_de(self.els[n].min), self.n_de(self.els[n].max));
            self.els[n].val = Val::Num(a + (b - a) * self.hasta);
            self.rev += 1;
            self.gesto = true;
            for ev in ["onpositionchange", "onchange", "value_onchange", "ondragend"] { self.evento((n, 0), ev); }
            self.gesto = false;
            return Hecho::Cambio;
        }
        let Some(q) = self.pulsa.take() else { return Hecho::Nada };
        self.evento(q, "onmouseup");
        if self.en(x, y, st).map(|t| t.q) != Some(q) { return Hecho::Nada; }
        self.pulsar_en(q, st)
    }
    /// El clic en un botón.
    fn pulsar_en(&mut self, q: Quien, st: &Estado) -> Hecho {
        let e = &self.els[q.0];
        let (acc, viva, pegado, abajo) = match q.1.checked_sub(1).and_then(|k| e.partes.get(k)) { Some(p) => (p.acc.clone(), vale(p.activa, st), p.pegado, p.abajo), None => (e.acc.clone(), vale(e.activa, st), e.pegado, e.abajo) };
        if !viva { return Hecho::Nada; }
        // los botones que se quedan hundidos
        if let (true, Liga::Fija(b)) = (pegado, abajo) { let e = &mut self.els[q.0]; match q.1.checked_sub(1).and_then(|k| e.partes.get_mut(k)) { Some(p) => p.abajo = Liga::Fija(!b), None => e.abajo = Liga::Fija(!b) } }
        // primero el guion del botón; si no hizo nada (o no tiene), vale lo que se dedujo al leer la piel
        let antes = self.toques;
        (self.gesto, self.ahora, self.gesto_hasta) = (true, st.t, st.t + 1.5);
        let corrio = self.evento(q, "onclick");
        // la vista de control atiende al tiro los recados que dejó el clic (en Windows Media Player lo hace su reloj)
        let vista = self.vista;
        if corrio && self.control.is_some() { self.turnos_control(2); }
        self.gesto = false;
        if self.vista != vista || corrio && antes != self.toques { return Hecho::Cambio; }
        match acc {
            Acc::Vista(id) => match self.vistas.iter().position(|v| v.0 == id) { Some(i) => { self.pila.clear(); self.cambiar_vista(i); Hecho::Cambio } None => Hecho::Nada },
            Acc::Ver(v) => {
                let nuevos: Vec<(usize, bool)> = v.iter().filter_map(|(id, m)| { let i = self.por_id(id)?; Some((i, match m { 0 => false, 1 => true, _ => !vale(self.els[i].visible, st) })) }).collect();
                for (i, b) in &nuevos { self.els[*i].visible = Liga::Fija(*b); }
                if nuevos.is_empty() { Hecho::Nada } else { Hecho::Cambio }
            }
            Acc::Nada => if pegado { Hecho::Cambio } else { Hecho::Nada },
            a => Hecho::Hacer(a),
        }
    }
    /// Se perdió el mouse a medio camino: nada queda pulsado.
    pub fn soltar_todo(&mut self) { self.pulsa = None; self.lleva = None; }

    // ── los guiones de la piel ──

    /// Lo que los guiones pidieron al reproductor desde la última vez.
    pub fn pedidos(&mut self) -> Vec<Acc> { std::mem::take(&mut self.pedidos) }
    /// Cuántas cosas de los guiones no se entendieron o no existían.
    #[cfg(feature = "volcar")]
    fn fallas(&self) -> u32 { self.prog.as_ref().map_or(0, |p| p.fallas) }
    /// Los guiones solo consiguen algo del reproductor mientras el usuario hace clic, o un momento después (lo que ese
    /// clic echó a andar): solos, al cargar o con su reloj, no mandan nada.
    fn pedir(&mut self, a: Acc) {
        // cerrar o minimizar dos veces seguidas es lo mismo que una (la vista de control insiste mientras el recado siga puesto)
        let repetido = matches!(a, Acc::Cerrar | Acc::Minimizar) && self.pedidos.last() == Some(&a);
        if (self.gesto || self.ahora <= self.gesto_hasta) && self.pedidos.len() < 16 && !repetido { self.pedidos.push(a); }
    }
    fn n_de(&self, v: Val) -> f32 { match v { Val::Num(n) => n, Val::Vol => if self.foto.mudo { 0.0 } else { self.foto.vol * 100.0 }, Val::Va => self.foto.va, Val::Dura => self.foto.dura } }
    fn arbol(&self, i: usize, v: &mut Vec<usize>) { v.push(i); for h in &self.els[i].hijos { self.arbol(*h, v); } }
    /// La pieza (o la parte de un grupo de botones) que lleva ese nombre en la vista en uso.
    fn manija(&self, id: &str) -> Option<u32> {
        fn en(p: &Piel, i: usize, id: &str) -> Option<u32> {
            let e = &p.els[i];
            if e.id == id { return Some(i as u32); }
            if let Some(k) = e.partes.iter().take(256).position(|q| q.id == id) { return Some(H_PARTE | (i as u32 & 0xFFFF) << 8 | k as u32); }
            e.hijos.iter().find_map(|h| en(p, *h, id))
        }
        if id.is_empty() { None } else { en(self, self.raiz(), id) }
    }
    /// Corre un trozo de guion y, después, los avisos que haya dejado pendientes.
    fn correr(&mut self, codigo: &str) -> Option<V> { self.correr_de(None, codigo) }
    /// `yo`: la pieza a la que pertenece el código, cuyas propiedades puede nombrar sin más («value», «down»).
    fn correr_de(&mut self, yo: Option<u32>, codigo: &str) -> Option<V> {
        let mut prog = self.prog.take()?;
        let antes = std::mem::replace(&mut self.yo, yo);
        let r = prog.correr(limpio(codigo), self);
        let mut k = 0;
        while let Some((h, c)) = self.cola.pop_front() { k += 1; if k > 60 { self.cola.clear(); break; } self.yo = h; prog.correr(limpio(&c), self); }
        self.yo = antes;
        self.prog = Some(prog);
        self.atender();
        r
    }
    /// Atiende lo que un guion pidió sobre las vistas: partir la de control, cerrar la de encima, pasar a otra o abrirla encima.
    fn atender(&mut self) {
        // lo que pide la vista de control lo atiende quien la echó a andar, cuando ella termina
        if self.en_control { return; }
        if let Some(k) = self.pide_control.take() { self.partir_control(k); }
        if std::mem::take(&mut self.pide_cierre) { self.cerrar_vista(); }
        if let Some((i, encima)) = self.pide_vista.take() {
            if self.saltos < 4 && i != self.vista {
                self.saltos += 1;
                self.pila.retain(|v| *v != i);
                // la vista desde la que partió la de control era solo la presentación: esa no queda debajo
                if !encima { self.pila.clear(); } else if self.lanzadora != Some(self.vista) && self.pila.len() < 8 { self.pila.push(self.vista); }
                self.cambiar_vista(i);
            }
        }
    }
    /// Un guion pide pasar a otra vista, o abrirla encima de la que se ve. Si esa vista no tiene tamaño, es la de control.
    fn ir_a(&mut self, id: &str, encima: bool) {
        if let Some(i) = self.vistas.iter().position(|q| q.0 == id) { self.pide_vista = Some((i, encima)); }
        else if let Some(k) = self.controles.iter().position(|q| q.0 == id) { if self.control.as_ref().map(|c| c.0) != Some(self.controles[k].1) { self.pide_control = Some(k); } }
    }
    /// Echa a andar una vista de control. Su programa corre aparte del de la vista que se ve, como en Windows Media
    /// Player, donde cada vista tiene el suyo y se hablan con recados («savePreference»).
    fn partir_control(&mut self, k: usize) {
        let Some(&(_, el)) = self.controles.get(k) else { return };
        let at = self.els[el].at.clone();
        let cada = at.get("timerinterval").and_then(|v| v.trim().parse::<f32>().ok()).filter(|ms| *ms > 0.0).map_or(0.0, |ms| (ms / 1000.0).max(0.04));
        (self.control, self.lanzadora) = (Some((el, None, (cada, self.ahora + cada))), Some(self.vista));
        // lo que sus archivos hacen al cargarse ya corre como vista de control
        let antes = (std::mem::replace(&mut self.en_control, true), self.yo.take());
        let prog = self.programa_de(&at);
        (self.en_control, self.yo) = antes;
        if let Some(c) = self.control.as_mut() { c.1 = Some(prog); }
        if let Some(c) = at.get("onload") { self.correr_control(c); }
    }
    /// Un programa nuevo con los nombres de Windows Media Player y los archivos de guion que la vista pide.
    fn programa_de(&mut self, at: &HashMap<String, String>) -> Programa {
        let mut prog = Programa::nuevo();
        prog.cargar(NOMBRES, self);
        for nombre in at.get("scriptfile").map_or("", |s| s.as_str()).split(';') {
            let m = nombre.trim().replace('\\', "/").to_lowercase();
            // los que apuntan adentro de Windows («res://…») no existen aquí
            if m.is_empty() || m.starts_with("res:") { continue; }
            let m = m.rsplit('/').next().unwrap_or("").to_string();
            if let Some(t) = self.c.arch.get(&m).map(|b| texto(b)) { prog.cargar(&t, self); }
        }
        prog
    }
    /// Corre un trozo del programa de la vista de control. Mientras corre no ve las piezas de la vista que está en pantalla.
    fn correr_control(&mut self, codigo: &str) {
        let Some(mut prog) = self.control.as_mut().and_then(|c| c.1.take()) else { return };
        let antes = (std::mem::replace(&mut self.en_control, true), self.yo.take());
        prog.correr(limpio(codigo), self);
        // los avisos que hayan quedado eran para piezas que esta vista no tiene
        self.cola.clear();
        (self.en_control, self.yo) = antes;
        if let Some(c) = self.control.as_mut() { c.1 = Some(prog); }
    }
    /// El reloj de la vista de control marca `n` veces seguidas.
    fn turnos_control(&mut self, n: u32) {
        let Some(el) = self.control.as_ref().map(|c| c.0) else { return };
        let Some(c) = self.els[el].at.get("ontimer").cloned() else { return };
        for _ in 0..n { self.correr_control(&c); self.atender(); }
    }
    /// Cierra la vista que se ve y vuelve a la que quedó debajo.
    fn cerrar_vista(&mut self) {
        let Some(i) = self.pila.pop() else { return };
        // la vista se despide: muchas anotan ahí que ya no están abiertas
        if let Some(c) = self.els[self.raiz()].at.get("onclose").cloned() { self.despide = true; self.correr(&c); self.despide = false; }
        if self.saltos < 4 && i != self.vista { self.saltos += 1; self.cambiar_vista(i); }
    }
    /// Avisa a una pieza de algo que le pasó, si pidió saberlo. Devuelve si tenía qué correr.
    fn evento(&mut self, q: Quien, nombre: &str) -> bool {
        let Some(e) = self.els.get(q.0) else { return false };
        let at = match q.1.checked_sub(1).and_then(|k| e.partes.get(k)) { Some(p) => &p.at, None => &e.at };
        let Some(c) = at.get(nombre).cloned() else { return false };
        self.correr_de(Some(if q.1 > 0 { H_PARTE | (q.0 as u32 & 0xFFFF) << 8 | (q.1 as u32 - 1) & 255 } else { q.0 as u32 }), &c);
        true
    }
    /// ¿Es `p` una propiedad de esa pieza, de las que su código nombra sin decir de quién?
    fn propia(&self, h: u32, p: &str) -> bool {
        if h >= H_VISTA { return false; }
        if h & H_PARTE != 0 { return matches!(p, "down" | "enabled" | "sticky") || self.els.get((h >> 8 & 0xFFFF) as usize).and_then(|e| e.partes.get((h & 255) as usize)).is_some_and(|q| q.at.contains_key(p)); }
        let Some(e) = self.els.get(h as usize) else { return false };
        let barra = matches!(e.tipo, Tipo::Barra | Tipo::Medida);
        match p {
            "visible" | "enabled" | "down" | "left" | "top" | "width" | "height" | "zindex" | "alphablend" => true,
            "value" => barra || e.tipo == Tipo::Texto, "min" | "max" => barra, "scrolling" | "textwidth" => e.tipo == Tipo::Texto,
            _ => e.at.contains_key(p) || e.extra.contains_key(p),
        }
    }
    /// Guarda lo que un guion anota en algo que aquí no hace nada (el ecualizador, el balance), para que al leerlo lo encuentre.
    fn suelta(&mut self, h: u32, p: &str, v: &V) {
        if self.sueltos.len() >= 16 && !self.sueltos.contains_key(&h) { return; }
        let m = self.sueltos.entry(h).or_default();
        if m.len() < 100 || m.contains_key(p) { m.insert(p.to_string(), v.clone()); }
    }
    #[cfg(feature = "volcar")]
    fn falta(&mut self, n: &str) { if self.faltas.len() < 60 { self.faltas.insert(n.to_string()); } }
    /// Pasa a otra vista: todo vuelve a como venía y parte su propio programa.
    fn cambiar_vista(&mut self, i: usize) {
        if i == self.vista || i >= self.vistas.len() { return; }
        (self.vista, self.sobre, self.pulsa, self.lleva) = (i, None, None, None);
        self.els = self.molde.clone();
        self.rev += 1;
        self.despertar();
    }
    /// Parte el programa de la vista en uso: carga sus archivos, calcula los valores escritos como cuenta y corre su «onload».
    fn despertar(&mut self) {
        // lo que un programa hace al partir no cuenta como pedido del usuario, aunque la vista se haya abierto con un clic
        let gesto = (std::mem::replace(&mut self.gesto, false), std::mem::replace(&mut self.gesto_hasta, -1.0));
        self.despertar2();
        (self.gesto, self.gesto_hasta) = gesto;
    }
    fn despertar2(&mut self) {
        self.despierta = true;
        (self.prog, self.reloj_vista, self.ligas) = (None, (0.0, 0.0), vec![]);
        self.cola.clear();
        self.anim.clear();
        let raiz = self.raiz();
        let at = self.els[raiz].at.clone();
        let prog = self.programa_de(&at);
        self.prog = Some(prog);
        if let Some(ms) = at.get("timerinterval").and_then(|v| v.trim().parse::<f32>().ok()).filter(|ms| *ms > 0.0) { self.reloj_vista = ((ms / 1000.0).max(0.04), self.ahora + ms / 1000.0); }
        // los valores escritos como cuenta: los «jscript:» se calculan una vez; los «wmpprop:», cada vez que algo cambia
        let mut todos = vec![];
        self.arbol(raiz, &mut todos);
        // en el orden en que vienen escritas: unas cuentas se apoyan en las de antes
        todos.sort();
        let mut fuentes: Vec<(u32, Rc<HashMap<String, String>>, Tipo)> = vec![];
        for i in todos {
            let e = &self.els[i];
            fuentes.push((i as u32, e.at.clone(), e.tipo));
            for (k, q) in e.partes.iter().enumerate().take(256) { fuentes.push((H_PARTE | (i as u32 & 0xFFFF) << 8 | k as u32, q.at.clone(), Tipo::Otro)); }
        }
        let (mut una_vez, vacio) = (vec![], Guion { t: String::new(), sin: String::new() });
        for (h, at, tipo) in fuentes {
            for (k, v) in at.iter() {
                let l = v.trim_start().to_lowercase();
                let vivo = l.starts_with("wmpprop:");
                if !(vivo || l.starts_with("jscript:")) || k.starts_with("on") || k.ends_with("_onchange") || k == "scriptfile" { continue; }
                let codigo = v.split_once(':').map_or("", |x| x.1).to_string();
                // un enlace sencillo que ya se entendió al leer la piel sigue por ese camino; una cuenta la hace el guion
                let sabido = codigo.trim().chars().all(|c| c.is_alphanumeric() || c == '.' || c == '_') && match k.as_str() {
                    "visible" | "enabled" | "down" => liga(Some(v), Liga::Fija(true)) == liga(Some(v), Liga::Fija(false)),
                    "value" if tipo == Tipo::Texto => txt(Some(v), "", &vacio) != Txt::Fijo(String::new()),
                    "value" | "min" | "max" => !matches!(val(Some(v), 0.0), Val::Num(_)),
                    _ => false,
                };
                if sabido { continue; }
                if vivo { self.ligas.push((h, k.clone(), codigo)); } else { una_vez.push((h, k.clone(), codigo)); }
            }
        }
        self.callado = true;
        for (h, k, c) in una_vez { if let Some(v) = self.correr_de(Some(h), &c) { if !matches!(v, V::Nada) { Mundo::poner(self, h, &k, &v); } } }
        self.religar();
        self.callado = false;
        if let Some(c) = at.get("onload") { self.correr(c); }
    }
    /// Recalcula los valores que dependen de lo que suena.
    fn religar(&mut self) {
        if self.ligas.is_empty() { return; }
        let (ligas, vista) = (std::mem::take(&mut self.ligas), self.vista);
        for (h, k, c) in &ligas {
            // un texto cuya cuenta ya no da nada (dejó de sonar) queda vacío, no con lo de antes
            let texto = k == "value" && self.els.get(*h as usize).is_some_and(|e| e.tipo == Tipo::Texto);
            match self.correr_de(Some(*h), c) { Some(V::Nada) | None if texto => Mundo::poner(self, *h, k, &vs("")), Some(V::Nada) | None => {} Some(v) => Mundo::poner(self, *h, k, &v) }
        }
        if self.vista == vista { self.ligas = ligas; }
    }
    fn mover_a(&mut self, i: usize, alfa: bool, a: (f32, f32), ms: f32) {
        let e = &self.els[i];
        let de = if alfa { (e.alfa as f32, 0.0) } else { (e.x as f32, e.y as f32) };
        let a = (if a.0.is_finite() { a.0 } else { de.0 }, if a.1.is_finite() { a.1 } else { de.1 });
        self.anim.retain(|n| !(n.el == i && n.alfa == alfa));
        if self.anim.len() < 64 { self.anim.push(Anim { el: i, alfa, de, a, t0: self.ahora, dur: if ms.is_finite() { (ms / 1000.0).clamp(0.0, 20.0) } else { 0.0 } }); }
    }
    /// Avanza lo que se está moviendo y avisa de lo que llegó.
    fn animar(&mut self) {
        if self.anim.is_empty() { return; }
        let (t, mut fin) = (self.ahora, vec![]);
        for an in &self.anim {
            let k = if an.dur <= 0.0 { 1.0 } else { ((t - an.t0) / an.dur).clamp(0.0, 1.0) };
            let Some(e) = self.els.get_mut(an.el) else { continue };
            let v = (an.de.0 + (an.a.0 - an.de.0) * k, an.de.1 + (an.a.1 - an.de.1) * k);
            if an.alfa { e.alfa = v.0.round().clamp(0.0, 255.0) as u8; } else { (e.x, e.y) = (v.0.round() as i32, v.1.round() as i32); }
            if k >= 1.0 { fin.push(((an.el, 0), if an.alfa { "onendalphablend" } else { "onendmove" })); }
        }
        self.rev += 1;
        self.anim.retain(|an| an.dur > 0.0 && t - an.t0 < an.dur);
        for (q, ev) in fin { self.evento(q, ev); }
    }
    /// Se llama seguido con lo que suena: parte el programa si no ha partido, avisa a los guiones de lo que cambió,
    /// avanza lo que se mueve y marca el paso del reloj de la vista. Devuelve si hay que dibujar de nuevo.
    pub fn latido(&mut self, st: &Estado) -> bool {
        let rev = (self.rev, self.vista);
        let antes = std::mem::replace(&mut self.foto, Foto::de(st));
        (self.ahora, self.saltos) = (st.t, 0);
        if !self.despierta { self.despertar(); }
        let f = &self.foto;
        let medio = antes.titulo != f.titulo || antes.artista != f.artista || antes.hay != f.hay || (antes.dura - f.dura).abs() > 0.5;
        let mut avisos: Vec<&str> = vec![];
        if medio { avisos.extend(["openstate_onchange", "openstatechange", "url_onchange", "currentmedia_onchange", "currentitem_onchange", "currentitemchange", "currentplaylist_onchange", "mediachange"]); }
        if medio || antes.sonando != f.sonando { avisos.extend(["playstate_onchange", "playstatechange", "status_onchange", "statuschange"]); }
        if (antes.vol - f.vol).abs() > 0.004 { avisos.extend(["volume_onchange", "settings_volume_onchange"]); }
        if antes.mudo != f.mudo { avisos.extend(["mute_onchange", "settings_mute_onchange"]); }
        if antes.va as u32 != f.va as u32 { avisos.extend(["positionchange", "currentposition_onchange"]); }
        let cambio = !avisos.is_empty();
        for a in avisos { if let Some(c) = self.jug.get(self.vista).and_then(|j| j.get(a)).cloned() { self.correr(&c); } }
        if cambio { self.religar(); }
        self.animar();
        if self.reloj_vista.0 > 0.0 && st.t >= self.reloj_vista.1 {
            self.reloj_vista.1 = (self.reloj_vista.1 + self.reloj_vista.0).max(st.t - self.reloj_vista.0);
            if let Some(c) = self.els[self.raiz()].at.get("ontimer").cloned() { self.correr(&c); }
        }
        if self.control.as_ref().is_some_and(|c| c.2.0 > 0.0 && st.t >= c.2.1) {
            if let Some(c) = self.control.as_mut() { c.2.1 = (c.2.1 + c.2.0).max(st.t - c.2.0); }
            self.turnos_control(1);
        }
        (self.rev, self.vista) != rev
    }
    /// Lo que un guion lee de una pieza.
    fn el_leer(&self, i: usize, p: &str) -> V {
        let (e, st) = (&self.els[i], self.foto.estado());
        let barra = matches!(e.tipo, Tipo::Barra | Tipo::Medida);
        match p {
            "left" => vn(e.x), "top" => vn(e.y), "width" => vn(e.w), "height" => vn(e.h), "zindex" => vn(e.z), "alphablend" => vn(e.alfa),
            "visible" => V::B(vale(e.visible, &st)), "enabled" => V::B(vale(e.activa, &st)), "down" => V::B(vale(e.abajo, &st)), "sticky" => V::B(e.pegado), "id" => vs(&e.id),
            "value" if e.tipo == Tipo::Texto => vs(&dice(&e.txt, &st)),
            "value" if barra => { let (a, b) = (self.n_de(e.min), self.n_de(e.max)); vn(a + (b - a) * self.frac(i, &st)) }
            "min" if barra => vn(self.n_de(e.min)),
            "max" if barra => vn(self.n_de(e.max)),
            "textwidth" => vn((dice(&e.txt, &st).chars().count() as f32 * e.tam * 0.52).ceil()),
            "fontsize" if e.tipo == Tipo::Texto => vn((e.tam * 72.0 / 96.0).round()),
            "fontface" if e.tipo == Tipo::Texto => vs(&e.letra),
            "foregroundcolor" if e.tipo == Tipo::Texto => vs(&format!("#{:06X}", e.color)),
            "scrolling" => V::B(e.corre),
            // las luces de aquí son de una sola clase
            "currentpresettitle" | "currenteffecttitle" if e.tipo == Tipo::Luces => e.extra.get(p).cloned().unwrap_or_else(|| vs("Barras")),
            _ => e.extra.get(p).cloned().or_else(|| e.at.get(p).map(|t| vs(t))).unwrap_or(V::Nada),
        }
    }
    /// Lo que un guion le cambia a una pieza.
    fn el_poner(&mut self, i: usize, p: &str, v: &V) {
        let (x, t, b) = (guion::num(v), guion::txt(v), guion::cierto(v));
        let ent = if x.is_finite() { x.round().clamp(-20000.0, 20000.0) as i32 } else { 0 };
        let img = |c: &Carga| c.img(Some(t.as_str()));
        let e = &mut self.els[i];
        let (barra, antes) = (matches!(e.tipo, Tipo::Barra | Tipo::Medida), (e.x, e.y, e.w, e.h, e.z, e.visible, e.activa, e.abajo, e.alfa));
        let mut cambio = true;
        match p {
            "left" => e.x = ent, "top" => e.y = ent, "width" => e.w = ent.clamp(0, 9000), "height" => e.h = ent.clamp(0, 9000), "zindex" => e.z = ent,
            "visible" => e.visible = Liga::Fija(b), "enabled" => e.activa = Liga::Fija(b), "down" => e.abajo = Liga::Fija(b), "sticky" => e.pegado = b,
            "alphablend" => e.alfa = ent.clamp(0, 255) as u8,
            // un reloj que el guion escribe a mano (solo cuando algo cambia) se deja andando solo, para que no se quede pegado
            "value" if e.tipo == Tipo::Texto && matches!(e.txt, Txt::Va | Txt::Dura) && t.len() <= 8 && t.contains(':') && t.chars().all(|c| c.is_ascii_digit() || c == ':') => cambio = false,
            "value" if e.tipo == Tipo::Texto => { let n = Txt::Fijo(if matches!(v, V::Nada | V::Nulo) { String::new() } else { t.clone() }); cambio = e.txt != n; e.txt = n; }
            "value" if barra => if x.is_finite() { let n = Val::Num(x as f32); cambio = e.val != n; e.val = n; } else { cambio = false; },
            "min" if barra => e.min = Val::Num(x as f32),
            "max" if barra => e.max = Val::Num(x as f32),
            "backgroundimage" | "image" => { let im = img(&self.c); e.img[0] = if e.tipo == Tipo::Sub { sin_color(im, e.recorte) } else { im }; }
            "hoverimage" => e.img[1] = img(&self.c), "downimage" => e.img[2] = img(&self.c), "disabledimage" => e.img[3] = img(&self.c),
            "mappingimage" | "positionimage" => e.img[4] = img(&self.c), "foregroundimage" => e.frente = img(&self.c),
            "thumbimage" => e.pulgar[0] = img(&self.c), "thumbhoverimage" => e.pulgar[1] = img(&self.c), "thumbdownimage" => e.pulgar[2] = img(&self.c),
            "backgroundcolor" => e.fondo = color(&t), "transparencycolor" => e.clave = color(&t), "clippingcolor" => { e.recorte = color(&t); e.img[0] = sin_color(e.img[0].take(), e.recorte); }
            "foregroundcolor" => match color(&t) { Some(c) if matches!(e.tipo, Tipo::Texto | Tipo::Lista) => e.color = c, c => e.c_frente = c },
            "fontsize" if x.is_finite() => e.tam = (x as f32).clamp(4.0, 96.0) * 96.0 / 72.0,
            "fontface" => e.letra = t.clone(),
            "fontstyle" => { let st = t.to_lowercase(); e.estilo = st.contains("bold") as i32 | (st.contains("italic") as i32) << 1 | (st.contains("underline") as i32) << 2; }
            "justification" => e.al = match t.to_lowercase().as_str() { "right" => Al::Der, "center" => Al::Cen, _ => Al::Izq },
            "scrolling" => e.corre = b,
            _ => { cambio = false; if e.extra.len() < 200 { e.extra.insert(p.to_string(), v.clone()); } }
        }
        if matches!(p, "left" | "top" | "width" | "height" | "zindex" | "visible" | "enabled" | "down" | "alphablend") { cambio = antes != (e.x, e.y, e.w, e.h, e.z, e.visible, e.activa, e.abajo, e.alfa); }
        if !cambio { return; }
        let aviso = if self.callado { None } else { e.at.get(&format!("{p}_onchange")).cloned() };
        self.rev += 1;
        // el orden entre hermanos sigue a su «zIndex»
        if p == "zindex" { if let Some(pa) = (0..self.els.len()).find(|k| self.els[*k].hijos.contains(&i)) { let mut h = std::mem::take(&mut self.els[pa].hijos); h.sort_by_key(|k| self.els[*k].z); self.els[pa].hijos = h; } }
        if let Some(c) = aviso { if self.cola.len() < 100 { self.cola.push_back((Some(i as u32), c)); } }
    }
}

/// Lo que los guiones de una piel pueden ver y tocar: sus propias piezas, lo que suena, y pedir lo mismo que un botón.
impl Mundo for Piel {
    fn global(&mut self, nombre: &str) -> Option<V> {
        let m = nombre.to_lowercase();
        Some(V::H(match m.as_str() {
            "view" => H_VISTA, "theme" => H_TEMA, "player" => H_PLAYER, "event" => H_EVENTO, "mediacenter" | "window" | "external" => H_INERTE,
            id => {
                // la vista de control solo se conoce a sí misma: las piezas de la que está en pantalla no son suyas
                if self.en_control { return if self.control.as_ref().is_some_and(|c| self.els[c.0].id == id) { Some(V::H(H_VISTA)) } else { None }; }
                // dentro del código de una pieza, lo suyo va primero
                if let Some(yo) = self.yo.filter(|yo| self.propia(*yo, id)) { return Some(Mundo::leer(self, yo, id)); }
                // la vista también responde por su nombre
                if id == self.vistas[self.vista].0 { H_VISTA } else {
                    match self.manija(id) { Some(h) => h, None => { #[cfg(feature = "volcar")] self.falta(nombre); return None } }
                }
            }
        }))
    }
    fn poner_global(&mut self, nombre: &str, v: &V) -> bool {
        let m = nombre.to_lowercase();
        match self.yo.filter(|yo| self.propia(*yo, &m)) { Some(yo) => { Mundo::poner(self, yo, &m, v); true } None => false }
    }
    fn leer(&mut self, h: u32, p: &str) -> V {
        if h >= H_TEMA { if let Some(v) = self.sueltos.get(&h).and_then(|m| m.get(p)) { return v.clone(); } }
        let f = &self.foto;
        match h {
            H_VISTA if self.en_control => match (p, self.control.as_ref()) {
                ("timerinterval", Some(c)) => vn(c.2.0 * 1000.0), ("id", Some(c)) => vs(&self.els[c.0].id), ("title", _) => vs(&self.nombre),
                ("width" | "height" | "left" | "top", _) => vn(0), ("screenwidth", _) => vn(1920), ("screenheight", _) => vn(1080),
                _ => V::Nada,
            },
            H_VISTA => match p {
                "timerinterval" => vn(self.reloj_vista.0 * 1000.0), "screenwidth" => vn(1920), "screenheight" => vn(1080), "title" => vs(&self.nombre), "id" => vs(&self.vistas[self.vista].0),
                _ => self.el_leer(self.raiz(), p),
            },
            H_TEMA => match p { "currentviewid" => vs(&self.vistas[self.vista].0), "title" => vs(&self.nombre), _ => V::Nada },
            H_PLAYER => match p {
                "playstate" => vn(if !f.hay { 1 } else if f.sonando { 3 } else { 2 }), "openstate" => vn(if f.hay { 13 } else { 0 }),
                "controls" => V::H(H_CONTROLS), "settings" => V::H(H_SETTINGS), "currentmedia" => if f.hay { V::H(H_MEDIO) } else { V::Nulo }, "currentplaylist" => V::H(H_LISTA), "network" => V::H(H_RED),
                "status" => vs(&f.estado), "url" => vs(if f.hay { "medio" } else { "" }), "versioninfo" => vs("9.0.0.0"), "isonline" | "enablecontextmenu" | "enabled" => V::B(true), "fullscreen" | "stretchtofit" => V::B(false),
                _ => V::H(H_INERTE),
            },
            H_CONTROLS => match p { "currentposition" => vn(f.va), "currentpositionstring" => vs(&reloj2(f.va)), "currentitem" => if f.hay { V::H(H_MEDIO) } else { V::Nulo }, _ => V::Nada },
            H_SETTINGS => match p { "volume" => vn((f.vol * 100.0).round()), "mute" => V::B(f.mudo), "balance" => vn(0), "rate" | "playcount" => vn(1), "autostart" | "enableerrordialogs" => V::B(true), _ => V::Nada },
            H_MEDIO => match p { "name" => vs(&f.titulo), "duration" => vn(f.dura), "durationstring" => vs(&reloj2(f.dura)), "sourceurl" => vs(""), "imagesourcewidth" | "imagesourceheight" | "attributecount" | "markercount" => vn(0), _ => V::Nada },
            H_LISTA => match p { "count" => vn(f.hay as u8), "name" => vs(""), _ => V::Nada },
            H_RED => match p { "bufferingprogress" | "downloadprogress" => vn(100), _ => vn(0) },
            H_EVENTO => match p { "x" | "clientx" | "offsetx" | "screenx" => vn(self.raton.0), "y" | "clienty" | "offsety" | "screeny" => vn(self.raton.1), "button" => vn(1), "keycode" => vn(0), _ => V::B(false) },
            h if h & H_PARTE != 0 && h < H_VISTA => {
                let Some(q) = self.els.get((h >> 8 & 0xFFFF) as usize).and_then(|e| e.partes.get((h & 255) as usize)) else { return V::Nada };
                let st = f.estado();
                match p { "enabled" => V::B(vale(q.activa, &st)), "down" => V::B(vale(q.abajo, &st)), "sticky" => V::B(q.pegado), "id" => vs(&q.id), _ => q.at.get(p).map_or(V::Nada, |t| vs(t)) }
            }
            h if (h as usize) < self.els.len() => self.el_leer(h as usize, p),
            _ => V::Nada,
        }
    }
    fn poner(&mut self, h: u32, p: &str, v: &V) {
        self.toques += 1;
        let x = guion::num(v) as f32;
        match h {
            // de la vista de control solo importa su reloj: no tiene nada que mostrar
            H_VISTA if self.en_control => if p == "timerinterval" { let ahora = self.ahora; if let Some(c) = self.control.as_mut() { c.2 = (if x > 0.0 { (x / 1000.0).max(0.04) } else { 0.0 }, ahora + x.max(0.0) / 1000.0); } },
            H_VISTA => match p {
                "timerinterval" => self.reloj_vista = (if x > 0.0 { (x / 1000.0).max(0.04) } else { 0.0 }, self.ahora + x.max(0.0) / 1000.0),
                "title" | "id" => {}
                "width" | "height" => { let r = self.raiz(); self.el_poner(r, p, &V::N(if x.is_finite() { x.clamp(16.0, TOPE_LADO as f32) as f64 } else { 16.0 })); }
                _ => { let r = self.raiz(); self.el_poner(r, p, v); }
            },
            H_TEMA => if p == "currentviewid" { let id = guion::txt(v).to_lowercase(); self.ir_a(&id, false); } else { self.suelta(h, p, v); },
            H_SETTINGS => match p {
                "volume" => if x.is_finite() { self.pedir(Acc::Vol((x / 100.0).clamp(0.0, 1.0))); },
                "mute" => if guion::cierto(v) != self.foto.mudo { self.pedir(Acc::Mudo); },
                _ => self.suelta(h, p, v),
            },
            // mientras se arrastra una barra no se salta dentro de la canción: solo al soltarla
            H_CONTROLS => if p == "currentposition" { if x.is_finite() && self.lleva.is_none() { self.pedir(Acc::Ir(x.max(0.0))); } } else { self.suelta(h, p, v); },
            h if h & H_PARTE != 0 && h < H_VISTA => {
                let b = guion::cierto(v);
                if let Some(q) = self.els.get_mut((h >> 8 & 0xFFFF) as usize).and_then(|e| e.partes.get_mut((h & 255) as usize)) {
                    match p { "enabled" => q.activa = Liga::Fija(b), "down" => q.abajo = Liga::Fija(b), "sticky" => q.pegado = b, _ => return }
                    self.rev += 1;
                }
            }
            h if (h as usize) < self.els.len() => self.el_poner(h as usize, p, v),
            // nunca se abre una dirección ni un archivo: lo que apunte a eso se anota y nada más
            h if h > H_TEMA => self.suelta(h, p, v),
            _ => {}
        }
    }
    fn llamar(&mut self, h: u32, m: &str, a: &[V]) -> V {
        self.toques += 1;
        let t0 = a.first().map_or(String::new(), guion::txt).to_lowercase();
        let x = |k: usize| a.get(k).map_or(f64::NAN, guion::num) as f32;
        match h {
            H_CONTROLS => {
                let f = &self.foto;
                let acc = match m {
                    "play" | "playitem" => Acc::Tocar, "pause" => Acc::Pausar, "stop" => Acc::Parar, "next" => Acc::Sig, "previous" => Acc::Ant, "fastforward" => Acc::Adelante, "fastreverse" => Acc::Atras,
                    "isavailable" => return V::B(match t0.as_str() { "play" => !f.sonando, "pause" | "stop" => f.sonando, "next" | "previous" => f.hay, "currentposition" | "fastforward" | "fastreverse" => f.dura > 0.0, _ => false }),
                    _ => return V::Nada,
                };
                self.pedir(acc);
                V::Nada
            }
            H_SETTINGS => match m { "isavailable" => V::B(matches!(t0.as_str(), "volume" | "mute")), "getmode" => V::B(false), _ => V::Nada },
            H_MEDIO => match m {
                "getiteminfo" | "getiteminfobyatom" => vs(match t0.as_str() { "title" | "name" => self.foto.titulo.as_str(), "author" | "artist" | "wm/albumartist" | "displayartist" => self.foto.artista.as_str(), _ => "" }),
                "isidentical" => V::B(true),
                _ => V::Nada,
            },
            H_LISTA => if m == "item" && self.foto.hay { V::H(H_MEDIO) } else { V::Nada },
            H_VISTA => {
                match m {
                    // cerrar una vista abierta encima de otra vuelve a la de abajo; cerrar la de control o la única es salir
                    "close" => if self.despide {} else if self.en_control || self.pila.is_empty() { self.pedir(Acc::Cerrar) } else { self.pide_cierre = true },
                    "minimize" => self.pedir(Acc::Minimizar), "returntomediacenter" => self.pedir(Acc::Volver), _ => {}
                }
                V::Nada
            }
            H_TEMA => match m {
                // lo que la piel quiere recordar queda solo en memoria, mientras está puesta
                "savepreference" => { if self.prefs.len() < 200 { self.prefs.insert(t0, a.get(1).map_or(String::new(), guion::txt).chars().take(2000).collect()); } V::Nada }
                "loadpreference" => vs(self.prefs.get(&t0).map_or("--", |v| v.as_str())),
                "loadstring" => vs(""),
                // las demás ventanas de una piel: aquí hay una sola, y la que se abre queda encima de la anterior
                "openview" => { self.ir_a(&t0, true); V::Nada }
                "closeview" => {
                    if !self.despide {
                        if self.vistas[self.vista].0 == t0 { self.pide_cierre = !self.pila.is_empty(); }
                        else if let Some(k) = self.vistas.iter().position(|v| v.0 == t0) { self.pila.retain(|v| *v != k); }
                    }
                    V::Nada
                }
                _ => V::Nada,
            },
            h if (h as usize) < self.els.len() => {
                match m { "moveto" => self.mover_a(h as usize, false, (x(0), x(1)), x(2)), "alphablendto" => self.mover_a(h as usize, true, (x(0), 0.0), x(1)), _ => {} }
                V::Nada
            }
            _ => V::Nada,
        }
    }
    fn reloj(&mut self) -> [f64; 8] {
        let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_millis() as f64);
        [ms, t.wYear as f64, t.wMonth as f64 - 1.0, t.wDay as f64, t.wHour as f64, t.wMinute as f64, t.wSecond as f64, t.wDayOfWeek as f64]
    }
}
impl Piel {

    /// Solo para pruebas: qué se entendió de la piel.
    #[cfg(feature = "volcar")]
    fn resumen(&self, largo: bool) -> String {
        let mut o = format!("{}: {} vista(s)", self.nombre, self.vistas.len());
        let (mut botones, mut con_accion, mut textos, mut barras) = (0, 0, 0, 0);
        for e in &self.els {
            match e.tipo { Tipo::Boton => { botones += 1; con_accion += (e.acc != Acc::Nada) as i32; } Tipo::Grupo => { botones += e.partes.len() as i32; con_accion += e.partes.iter().filter(|p| p.acc != Acc::Nada).count() as i32; } Tipo::Texto => textos += 1, Tipo::Barra | Tipo::Medida => barras += 1, _ => {} }
        }
        for (id, i) in &self.vistas { o += &format!(" [{} {}x{}]", id, self.els[*i].w, self.els[*i].h); }
        if !self.controles.is_empty() { o += &format!("; de control: {:?}, en marcha: {}", self.controles.iter().map(|c| c.0.as_str()).collect::<Vec<_>>(), self.control.is_some()); }
        o += &format!("; se ve «{}», debajo: {}", self.vistas[self.vista].0, self.pila.len());
        o += &format!("; botones {botones} (con función {con_accion}); textos {textos}; barras {barras}");
        if !largo { return o; }
        fn en(p: &Piel, i: usize, nivel: usize, o: &mut String) {
            let e = &p.els[i];
            *o += &format!("\n{}{:?} «{}» {},{} {}x{} z{}", "  ".repeat(nivel + 1), e.tipo, e.id, e.x, e.y, e.w, e.h, e.z);
            if e.visible != Liga::Fija(true) { *o += &format!(" visible={:?}", e.visible); }
            if e.activa != Liga::Fija(true) { *o += &format!(" activa={:?}", e.activa); }
            match e.tipo {
                Tipo::Sub => *o += &format!(" fondo={} recorte={:06X?} clave={:06X?}", e.img[0].is_some(), e.recorte, e.clave),
                Tipo::Boton => *o += &format!(" img={:?} → {:?}", e.img.iter().map(|i| i.is_some() as u8).collect::<Vec<_>>(), e.acc),
                Tipo::Grupo => { *o += &format!(" img={:?}", e.img.iter().map(|i| i.is_some() as u8).collect::<Vec<_>>()); for q in &e.partes { *o += &format!("\n{}- #{:06X} → {:?} {:?}", "  ".repeat(nivel + 2), q.color, q.acc, q.activa); } }
                Tipo::Barra | Tipo::Medida => *o += &format!(" {:?}..{:?} = {:?} vertical={} desliza={} fondo={} frente={} pulgar={}", e.min, e.max, e.val, e.vertical, e.desliza, e.img[0].is_some(), e.frente.is_some(), e.pulgar[0].is_some()),
                Tipo::Texto => *o += &format!(" {:?} letra={} {:.1}px #{:06X}", e.txt, e.letra, e.tam, e.color),
                _ => {}
            }
            for h in &e.hijos { en(p, *h, nivel + 1, o); }
        }
        for (_, i) in &self.vistas { en(self, *i, 0, &mut o); }
        o
    }
}

/// Solo para pruebas: lee una piel (o todas las de una carpeta), cuenta qué se entendió y la dibuja en un archivo BMP
/// con una canción inventada. No abre ninguna ventana.
#[cfg(feature = "volcar")]
pub fn volcar(ruta: &str, salida: Option<&str>) {
    let p = Path::new(ruta);
    let lista: Vec<std::path::PathBuf> = if p.is_dir() {
        let mut v: Vec<_> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("wmz"))).collect();
        v.sort();
        v
    } else { vec![p.to_path_buf()] };
    let (uno, num) = (!p.is_dir(), |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<f32>().ok()));
    let barras: Vec<f32> = (0..26).map(|i| 0.25 + 0.6 * (i as f32 * 0.7).sin().abs()).collect();
    for f in lista {
        let Some(mut piel) = Piel::abrir(&f) else { eprintln!("{}: NO SE PUDO LEER", f.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()); continue };
        if let Some(v) = num("LH_WMZ_VISTA") { piel.vista = (v as usize).min(piel.vistas.len() - 1); }
        let mut st = Estado { titulo: "Canción de prueba con un nombre bien largo", artista: "Artista de ejemplo", estado: "Suena en Spotify", hay: true, sonando: std::env::var_os("LH_WMZ_PAUSA").is_none(), va: 82.0, dura: 215.0, vol: 0.6, mudo: false, barras: &barras, tapa: None, t: 1.0 };
        piel.latido(&st);
        if let (Some(x), Some(y)) = (num("LH_WMZ_X"), num("LH_WMZ_Y")) {
            piel.mover(x as i32, y as i32, &st);
            if std::env::var_os("LH_WMZ_PULSA").is_some() { eprintln!("al pulsar: {:?}", piel.bajar(x as i32, y as i32, &st)); }
            if std::env::var_os("LH_WMZ_SUELTA").is_some() { eprintln!("al soltar: {:?}; los guiones pidieron: {:?}", piel.soltar(x as i32, y as i32, &st), piel.pedidos()); }
        }
        // varios clics seguidos («x,y x,y»), dejando pasar un rato antes del primero y después de cada uno
        if std::env::var_os("LH_WMZ_CLICS").is_some() { for _ in 0..40 { st.t += 0.05; st.va += 0.05; piel.latido(&st); } }
        for c in std::env::var("LH_WMZ_CLICS").unwrap_or_default().split_whitespace() {
            let Some((x, y)) = c.split_once(',').and_then(|(x, y)| Some((x.parse::<i32>().ok()?, y.parse::<i32>().ok()?))) else { continue };
            piel.mover(x, y, &st);
            if std::env::var_os("LH_WMZ_QUIEN").is_some() {
                for i in 0..piel.els.len() {
                    let (Some((ex, ey)), e) = (piel.lugar(i), &piel.els[i]) else { continue };
                    if x >= ex && y >= ey && x < ex + e.w && y < ey + e.h { eprintln!("  en el punto: {:?} «{}» en {ex},{ey} {}x{} z{} visible={:?} → {:?}", e.tipo, e.id, e.w, e.h, e.z, vale(e.visible, &st), piel.toca(i, ex - e.x, ey - e.y, x, y, &st).map(|t| t.map(|t| t.q))); }
                }
            }
            let (b, s) = (piel.bajar(x, y, &st), piel.soltar(x, y, &st));
            eprintln!("al hacer clic en {x},{y}: {b:?} → {s:?}; los guiones pidieron: {:?}", piel.pedidos());
            piel.fuera();
            for _ in 0..25 { st.t += 0.05; st.va += 0.05; piel.latido(&st); }
        }
        // el tiempo pasa: los movimientos avanzan y el reloj de la vista marca
        for _ in 0..num("LH_WMZ_PASOS").unwrap_or(0.0) as usize { st.t += 0.1; st.va += 0.1; piel.latido(&st); }
        eprintln!("{}\nguiones: {} cosa(s) sin entender o que aquí no existen; nombres que no encontraron: {:?}", piel.resumen(uno), piel.fallas(), piel.faltas);
        if std::env::var_os("LH_WMZ_TIEMPO").is_some() {
            let (k, t0) = (num("LH_WMZ_K").unwrap_or(1.25), std::time::Instant::now());
            for n in 0..20 { piel.rev += 1; st.t += 0.05; let _ = (n, piel.cuadro(&st, k)); }
            let t1 = std::time::Instant::now();
            for _ in 0..20 { st.t += 0.05; let _ = piel.cuadro(&st, k); }
            let t2 = std::time::Instant::now();
            for _ in 0..200 { st.t += 0.05; st.va += 0.05; piel.latido(&st); }
            eprintln!("tiempos a escala {k}: armar todo {:.1} ms; solo luces y textos {:.1} ms; un latido {:.3} ms", (t1 - t0).as_secs_f32() * 50.0, (t2 - t1).as_secs_f32() * 50.0, t2.elapsed().as_secs_f32() * 5.0);
        }
        let Some(s) = salida else { continue };
        let c = piel.cuadro(&st, num("LH_WMZ_K").unwrap_or(1.0));
        // sobre un damero gris, para que se note lo transparente
        let fila = ((c.w * 3 + 3) / 4 * 4) as usize;
        let mut b = vec![0u8; 54 + fila * c.h as usize];
        b[0..2].copy_from_slice(b"BM");
        let largo = b.len() as u32;
        b[2..6].copy_from_slice(&largo.to_le_bytes());
        b[10..14].copy_from_slice(&54u32.to_le_bytes());
        b[14..18].copy_from_slice(&40u32.to_le_bytes());
        b[18..22].copy_from_slice(&c.w.to_le_bytes());
        b[22..26].copy_from_slice(&(-c.h).to_le_bytes());
        b[26..28].copy_from_slice(&1u16.to_le_bytes());
        b[28..30].copy_from_slice(&24u16.to_le_bytes());
        for y in 0..c.h { for x in 0..c.w {
            let (q, gris) = (c.d[(y * c.w + x) as usize], if (x / 8 + y / 8) % 2 == 0 { 0x58u32 } else { 0x70 });
            let k = 255 - (q >> 24);
            let i = 54 + y as usize * fila + x as usize * 3;
            for s in 0..3 { b[i + s] = ((q >> (s * 8) & 255) + gris * k / 255).min(255) as u8; }
        } }
        let destino = if uno { std::path::PathBuf::from(s) } else { Path::new(s).join(format!("{}.bmp", piel.nombre)) };
        let _ = std::fs::write(destino, b);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn lee_la_definicion() {
        let n = xml("<?xml version='1.0'?><!-- nota --><THEME><View id=\"Uno\" onLoad='a(\"x > y\")' Width = 20><BUTTON Image=\"b.bmp\"/><text value=\"A &amp; B\"></View></theme>").unwrap();
        let v = &n.hijos[0].hijos[0];
        assert_eq!((v.tag.as_str(), v.a("id"), v.a("width"), v.a("onload")), ("view", Some("Uno"), Some("20"), Some("a(\"x > y\")")));
        assert_eq!((v.hijos.len(), v.hijos[0].a("image"), v.hijos[1].a("value")), (2, Some("b.bmp"), Some("A & B")));
    }
    #[test]
    fn cuentas_y_colores() {
        assert_eq!(numero("jscript: view.width - 2 * (3 + 1)", (100, 50)), Some(92.0));
        assert_eq!(numero("12", (0, 0)), Some(12.0));
        assert_eq!(numero("jscript:algo.left", (0, 0)), None);
        assert_eq!((color("#FF00ff"), color("Black"), color("none")), (Some(0xFF00FF), Some(0), None));
    }
    #[test]
    fn los_guiones_mueven_la_piel() {
        let wms = r#"<theme><view id="v" width="200" height="100" scriptFile="p.js; res://wmploc.dll/RT_TEXT/#132" onload="JScript: alCargar();" timerInterval="500" ontimer="tics++; reloj.value = 'tic ' + tics;">
            <player PlayState_onchange="JScript: estado.value = player.playState == 3 ? 'suena' : 'quieto';" volume_onchange="vol.value = 'v' + player.settings.volume;"/>
            <subview id="cajon" left="10" top="50" width="50" height="20" visible="false" onendmove="llego = true;"/>
            <text id="estado" width="80"/><text id="reloj" width="80"/><text id="vol" width="80"/>
            <text id="grande" width="80" value="wmpprop:player.currentMedia.name.toUpperCase()"/>
            <text id="ancho" value="jscript:'mide ' + (view.width - 2 * cajon.left)"/>
            <button id="b" onclick="JScript: abrir(); player.controls.next(); player.settings.volume = 30;"/>
            <button id="c" onclick="theme.currentViewID = 'Chica';"/>
            <button id="d" onclick="funcionQueNoExiste(1); player.controls.play();"/>
            <slider id="tono" min="0" max="10" value="4" value_onchange="eq.nivel = value; visible = value &lt; 9;" onclick="eval('ca' + 'jon').top = max + 1;"/>
            <equalizersettings id="eq"/>
        </view><view id="chica" width="60" height="40" onload="JScript: theme.savePreference('x', 'vino'); player.controls.stop();"/></theme>"#;
        let js = "var tics = 0, llego = false;\nfunction alCargar() { cajon.top = 60; player.controls.pause(); }\nfunction abrir() { cajon.visible = !cajon.visible; cajon.moveTo(100, 60, 200); }";
        let arch = HashMap::from([("piel.wms".to_string(), wms.as_bytes().to_vec()), ("p.js".to_string(), js.as_bytes().to_vec())]);
        let mut p = Piel::de_archivos("prueba".into(), arch).unwrap();
        let mut st = Estado { titulo: "Hola", artista: "Alguien", estado: "", hay: true, sonando: true, va: 10.0, dura: 100.0, vol: 0.5, mudo: false, barras: &[], tapa: None, t: 1.0 };
        let el = |p: &Piel, id: &str| p.por_id(id).unwrap();
        let dice_ = |p: &Piel, id: &str| dice(&p.els[p.por_id(id).unwrap()].txt, &p.foto.estado());
        // al partir: corre «onload», se enteran de que algo suena y se calculan los valores escritos como cuenta
        assert!(p.latido(&st));
        assert_eq!((p.els[el(&p, "cajon")].y, dice_(&p, "estado"), dice_(&p, "grande"), dice_(&p, "ancho")), (60, "suena".into(), "HOLA".into(), "mide 180".into()));
        // sin un clic del usuario, los guiones no mandan nada al reproductor
        assert!(p.pedidos().is_empty());
        // el clic: el cajón aparece y empieza a moverse; ahora sí se atiende lo que piden
        let b = el(&p, "b");
        assert_eq!(p.pulsar_en((b, 0), &st), Hecho::Cambio);
        assert_eq!(p.pedidos(), [Acc::Sig, Acc::Vol(0.3)]);
        let cajon = el(&p, "cajon");
        assert!(p.els[cajon].visible == Liga::Fija(true) && p.se_mueve());
        st.t += 0.1;
        p.latido(&st);
        assert!(p.els[cajon].x > 10 && p.els[cajon].x < 100);
        st.t += 0.2;
        p.latido(&st);
        assert!(p.els[cajon].x == 100 && !p.se_mueve());
        // el reloj de la vista, y un cambio de volumen hecho desde afuera
        (st.t, st.vol) = (st.t + 0.3, 0.7);
        p.latido(&st);
        assert_eq!((dice_(&p, "reloj"), dice_(&p, "vol")), ("tic 1".into(), "v70".into()));
        assert_eq!(guion::txt(&p.correr("llego + ' ' + tics + ' ' + b.left + ' ' + typeof noHay").unwrap()), "true 1 0 undefined");
        // el código de una pieza nombra lo suyo sin más, y lo que anota en algo que aquí no hace nada queda guardado
        let tono = el(&p, "tono");
        assert_eq!(guion::num(&p.correr("tono.value = 9; v.timerInterval + (psPlaying == player.playState ? 0.5 : 0)").unwrap()), 500.5);
        assert_eq!(guion::txt(&p.correr("eq.nivel + ' ' + tono.visible").unwrap()), "9 false");
        p.pulsar_en((tono, 0), &st);
        assert_eq!(p.els[cajon].y, 11);
        // lo que no existe no impide el resto del clic
        let d = el(&p, "d");
        p.pulsar_en((d, 0), &st);
        assert_eq!(p.pedidos(), [Acc::Tocar]);
        // otra vista: parte de cero con su propio programa
        let c = el(&p, "c");
        assert_eq!(p.pulsar_en((c, 0), &st), Hecho::Cambio);
        assert_eq!((p.vista, p.tam(), p.prefs.get("x").map(|v| v.as_str())), (1, (60, 40), Some("vino")));
        assert!(p.pedidos().is_empty() && p.manija("cajon").is_none());
    }
    #[test]
    fn una_vista_de_control_abre_y_cierra_las_demas() {
        // como las pieles de varias ventanas: la primera vista es solo la presentación y pasa a una sin tamaño,
        // que abre la principal y después atiende, con su reloj, los recados que le dejan los botones
        let wms = r#"<theme>
            <view id="previa" width="40" height="30" scriptFile="previa.js" onload="alCargar();"/>
            <view id="control" scriptFile="c.js" onload="partir()" timerInterval="100" ontimer="reloj()"/>
            <view id="principal" width="200" height="100" scriptFile="c.js" onload="theme.savePreference('salir', 'false');">
                <button id="cerrar" onclick="theme.savePreference('salir', 'true');"/><button id="min" onclick="theme.savePreference('min', 'true');"/>
                <button id="eq" onclick="theme.savePreference('pideEq', 'true');"/><text id="letrero" width="80"/>
            </view>
            <view id="ecualizador" width="120" height="80" scriptFile="c.js" onload="theme.savePreference('eqAbierto', 'true');" onclose="theme.savePreference('eqAbierto', 'false'); view.close();">
                <button id="x" onclick="view.close();"/>
            </view></theme>"#;
        let previa = "function alCargar() { view.width = 0; view.height = 0; theme.currentViewID = 'control'; }";
        let c = "var turno = true;\nfunction partir() { theme.openView('principal'); }\nfunction reloj() {\n if (turno) { turno = false; return; }\n turno = true;\n letrero.value = 'no es mio';\n if ('true' == theme.loadPreference('min')) { view.minimize(); theme.savePreference('min', 'false'); }\n if ('true' == theme.loadPreference('salir')) { view.close(); }\n if ('true' == theme.loadPreference('pideEq')) { theme.savePreference('pideEq', 'false'); if ('true' == theme.loadPreference('eqAbierto')) theme.closeView('ecualizador'); else theme.openView('ecualizador'); }\n}";
        let arch = HashMap::from([("piel.wms".to_string(), wms.as_bytes().to_vec()), ("previa.js".to_string(), previa.as_bytes().to_vec()), ("c.js".to_string(), c.as_bytes().to_vec())]);
        let mut p = Piel::de_archivos("prueba".into(), arch).unwrap();
        let mut st = Estado { titulo: "Hola", artista: "Alguien", estado: "", hay: true, sonando: true, va: 10.0, dura: 100.0, vol: 0.5, mudo: false, barras: &[], tapa: None, t: 1.0 };
        let el = |p: &Piel, id: &str| p.por_id(id).unwrap();
        let ve = |p: &Piel| p.vistas[p.vista].0.clone();
        assert_eq!((p.vistas.len(), p.controles.len()), (3, 1));
        // al partir: presentación → control → principal, y la presentación no queda debajo
        p.latido(&st);
        assert_eq!((ve(&p), p.tam(), p.pila.len(), p.control.is_some()), ("principal".into(), (200, 100), 0, true));
        // el reloj de la vista de control corre solo, sin pedir nada ni tocar las piezas de la principal
        for _ in 0..6 { st.t += 0.25; p.latido(&st); }
        assert!(p.pedidos().is_empty() && dice(&p.els[el(&p, "letrero")].txt, &p.foto.estado()).is_empty());
        // minimizar: el botón deja el recado y la de control lo cumple dentro del mismo clic
        let min = el(&p, "min");
        p.pulsar_en((min, 0), &st);
        assert_eq!(p.pedidos(), [Acc::Minimizar]);
        // abrir otra vista: queda encima; su botón de cerrar vuelve a la principal, no cierra el reproductor
        let eq = el(&p, "eq");
        assert_eq!(p.pulsar_en((eq, 0), &st), Hecho::Cambio);
        assert_eq!((ve(&p), p.tam(), p.pila.len()), ("ecualizador".into(), (120, 80), 1));
        let x = el(&p, "x");
        assert_eq!(p.pulsar_en((x, 0), &st), Hecho::Cambio);
        assert_eq!((ve(&p), p.pila.len(), p.prefs.get("eqabierto").map(|v| v.as_str())), ("principal".into(), 0, Some("false")));
        assert!(p.pedidos().is_empty());
        // y se puede abrir y cerrar de nuevo desde la principal
        let eq = el(&p, "eq");
        p.pulsar_en((eq, 0), &st);
        assert_eq!(ve(&p), "ecualizador");
        st.t += 0.3;
        p.latido(&st);
        // cerrar: la de control es la que sale
        let x = el(&p, "x");
        p.pulsar_en((x, 0), &st);
        let cerrar = el(&p, "cerrar");
        p.pulsar_en((cerrar, 0), &st);
        assert_eq!(p.pedidos(), [Acc::Cerrar]);
    }
    #[test]
    fn deduce_los_botones() {
        let t = "function tocar() { if (player.playState == 3) player.controls.pause(); else player.controls.play(); }\nfunction cajon(){ lista.visible = !lista.visible; }\nfunction salir() { guardar(); view.close(); }\nfunction al_cambiar() { reloj.value = player.controls.currentPositionString; }".to_lowercase();
        let g = Guion { sin: t.chars().filter(|c| !c.is_whitespace()).collect(), t };
        assert_eq!(accion("JScript: player.controls.next();", &g, 0), Acc::Sig);
        assert_eq!(accion("tocar()", &g, 0), Acc::Alternar);
        assert_eq!(accion("JScript:cajon();", &g, 0), Acc::Ver(vec![("lista".into(), 2)]));
        assert_eq!(accion("salir()", &g, 0), Acc::Cerrar);
        assert_eq!(accion("theme.currentViewID = 'chica';", &g, 0), Acc::Vista("chica".into()));
        assert_eq!(accion("otra()", &g, 0), Acc::Nada);
        assert_eq!(txt(None, "reloj", &g), Txt::Va);
        assert_eq!(txt(Some("wmpprop:player.currentMedia.name"), "", &g), Txt::Titulo);
        assert_eq!(liga(Some("wmpenabled:player.controls.pause"), Liga::Fija(true)), Liga::Si(Cosa::Pausa));
    }
}
