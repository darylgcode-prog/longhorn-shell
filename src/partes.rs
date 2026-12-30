//! Estilo por partes: la barra, Inicio, el Explorador… pueden llevar su propio diseño, color, transparencia,
//! esquinas y letra. Lo que una parte no define lo toma de «Todo».
//! Al dibujar una ventana se anota de qué parte es, y `tema`, `diseno` y `gfx` preguntan aquí.
use crate::{diseno, sistema::*, tema::{self, Paleta}};
use serde_json::{json, Map, Value};
use std::cell::{Cell, RefCell};
use std::sync::Mutex;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Clave en el archivo, nombre y qué abarca.
pub const PARTES: [(&str, &str, &str); 8] = [
    ("barra", "Barra de tareas", "La barra de abajo y sus botones"), ("inicio", "Menú Inicio", "El menú y su buscador"),
    ("lateral", "Barra lateral", "Reloj, clima, notas y discos"), ("explorador", "Explorador", "Carpetas y fondos de pantalla"),
    ("config", "Configuración", "Esta misma ventana"), ("paneles", "Paneles y avisos", "Centro rápido, avisos y miniaturas"),
    ("charla", "Conversación", "La ventana de la mascota"), ("visor", "Fotos y videos", "El visor y sus controles"),
];
/// Índice de «Todo».
pub const TODO: usize = PARTES.len();
pub const LETRAS: [&str; 5] = ["Segoe UI", "Tahoma", "Trebuchet MS", "Verdana", "Calibri"];

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Parte { pub diseno: Option<u8>, pub color: Option<Paleta>, /** 0 a 100 */ pub vidrio: Option<u8>, /** porcentaje de lo normal */ pub esquinas: Option<u8>, pub letra: Option<u8>, pub tam: Option<u8> }
type Tabla = [Parte; TODO + 1];
impl Parte {
    fn a_json(self) -> Value {
        let mut m = Map::new();
        for (k, v) in [("diseno", self.diseno), ("vidrio", self.vidrio), ("esquinas", self.esquinas), ("letra", self.letra), ("tam", self.tam)] { if let Some(v) = v { m.insert(k.into(), json!(v)); } }
        if let Some(p) = self.color { m.insert("color".into(), json!([p.h1, p.h2, p.s])); }
        Value::Object(m)
    }
    fn de_json(v: &Value) -> Parte {
        let n = |k: &str, a: u64, b: u64| v[k].as_u64().map(|x| x.clamp(a, b) as u8);
        let c: Vec<f32> = v["color"].as_array().into_iter().flatten().filter_map(|x| x.as_f64()).map(|x| x as f32).collect();
        Parte {
            diseno: n("diseno", 0, 1), vidrio: n("vidrio", 0, 100), esquinas: n("esquinas", 0, 200), letra: n("letra", 0, LETRAS.len() as u64 - 1), tam: n("tam", 85, 115),
            color: (c.len() == 3).then(|| Paleta { h1: c[0].rem_euclid(360.0), h2: c[1].rem_euclid(360.0), s: c[2].clamp(0.0, 1.0) }),
        }
    }
}
fn a_json(t: &Tabla) -> Value {
    let mut m = Map::new();
    for (i, p) in t.iter().enumerate() { if *p != Parte::default() { m.insert(PARTES.get(i).map_or("todo", |x| x.0).into(), p.a_json()); } }
    Value::Object(m)
}
fn de_json(v: &Value) -> Tabla {
    let mut t = Tabla::default();
    for (i, p) in t.iter_mut().enumerate() { *p = Parte::de_json(&v[PARTES.get(i).map_or("todo", |x| x.0)]); }
    // el color y el diseño de «Todo» viven en tema.txt y diseno.txt
    t[TODO].color = None;
    t[TODO].diseno = None;
    t
}

/// La tabla y el texto del archivo del que salió.
static T: Mutex<Option<(Tabla, String)>> = Mutex::new(None);
fn con<R>(f: impl FnOnce(&mut (Tabla, String)) -> R) -> R {
    let mut t = T.lock().unwrap();
    f(t.get_or_insert_with(|| {
        let s = leer("estilo.json").unwrap_or_default();
        let mut t = serde_json::from_str::<Value>(&s).map(|v| de_json(&v)).unwrap_or_default();
        // quien viene de una versión anterior conserva sus tres niveles de vidrio
        if t[TODO].vidrio.is_none() { t[TODO].vidrio = leer("vidrio.txt").and_then(|t| t.trim().parse::<u8>().ok()).filter(|n| *n < 3 && *n != 1).map(|n| n * 50); }
        (t, s)
    }))
}
fn tabla() -> Tabla { con(|t| t.0) }
fn poner_tabla(n: Tabla) {
    con(|t| { t.0 = n; t.1 = a_json(&n).to_string(); guardar("estilo.json", &t.1); });
    // para que una versión anterior lo entienda
    guardar("vidrio.txt", &(n[TODO].vidrio.unwrap_or(50) / 34).min(2).to_string());
    tema::renovar();
}
/// Otra ventana suelta de Longhorn cambió el estilo.
pub fn revisar() {
    let cambio = con(|t| {
        let s = leer("estilo.json").unwrap_or_default();
        if s == t.1 { return false; }
        let Ok(v) = serde_json::from_str::<Value>(&s) else { return false };
        *t = (de_json(&v), s);
        true
    });
    if cambio { tema::renovar(); }
}
pub fn ver(i: usize) -> Parte { tabla()[i.min(TODO)] }
pub fn poner(i: usize, p: Parte) {
    let mut t = tabla();
    let a = t[i.min(TODO)];
    if a == p { return; }
    t[i.min(TODO)] = p;
    poner_tabla(t);
    if a.diseno != p.diseno || a.esquinas != p.esquinas || a.color != p.color { revestir(); }
}

// ---------- lo que rige mientras se dibuja ----------
#[derive(Clone, Copy)]
pub struct Rige { pub parte: u8, pub diseno: u8, pub color: Option<Paleta>, /** 0 a 1 */ pub vidrio: f32, pub esquinas: f32, pub letra: u8, pub tam: f32 }
thread_local! { static AHORA: Cell<Option<Rige>> = const { Cell::new(None) }; }
pub fn de(i: usize) -> Rige {
    let t = tabla();
    let (g, p) = (t[TODO], t[i.min(TODO)]);
    Rige {
        parte: i.min(TODO) as u8, diseno: p.diseno.unwrap_or_else(|| diseno::general() as u8), color: p.color,
        vidrio: p.vidrio.or(g.vidrio).unwrap_or(50) as f32 / 100.0, esquinas: p.esquinas.or(g.esquinas).unwrap_or(100) as f32 / 100.0,
        letra: p.letra.or(g.letra).unwrap_or(0), tam: p.tam.or(g.tam).unwrap_or(100) as f32 / 100.0,
    }
}
pub fn dibujando() -> Option<Rige> { AHORA.get() }
pub fn rige() -> Rige { AHORA.get().unwrap_or_else(|| de(TODO)) }
pub fn con_parte<R>(i: usize, f: impl FnOnce() -> R) -> R { let a = AHORA.replace(Some(de(i))); let r = f(); AHORA.set(a); r }
fn nombre_clase(h: HWND) -> String { let mut c = [0u16; 48]; let n = unsafe { GetClassNameW(h, &mut c) } as usize; String::from_utf16_lossy(&c[..n]) }
pub fn parte_de(h: HWND) -> usize {
    match nombre_clase(h).as_str() {
        "LonghornBarra" | "LonghornBarraDos" => 0, "LonghornInicio" => 1, "LonghornLateral" => 2, "LonghornExplorador" | "LonghornFondos" | "LonghornCalc" | "LonghornBloc" | "LonghornEjecutar" | "LonghornBuscar" | "LonghornCuidado" => 3, "LonghornConfig" => 4,
        "LonghornPanel" | "LonghornAviso" | "LonghornPista" | "LonghornMiniatura" | "LonghornEntrada" | "LonghornOsd" | "LonghornCambio" | "LonghornGlobo" => 5, "LonghornCharla" => 6,
        "LonghornVisor" | "LonghornCine" | "LonghornPantalla" | "LonghornControles" => 7, _ => TODO,
    }
}
/// Dibuja con el estilo de la ventana `h`.
pub fn vestir<R>(h: HWND, f: impl FnOnce() -> R) -> R { con_parte(parte_de(h), || tema::con_piel(diseno::piel_de(h), f)) }

// ---------- marco de las ventanas ----------
#[derive(Clone, Copy, PartialEq)]
pub enum Marco { Acrilico, Redondo, Vidrio }
static MARCOS: Mutex<Vec<(isize, Marco)>> = Mutex::new(vec![]);
pub fn anotar_marco(h: HWND, m: Marco) { let mut v = MARCOS.lock().unwrap(); let q = (h.0 as isize, m); if !v.contains(&q) { v.push(q); } }
/// Vuelve a pedirle a Windows el tinte y las esquinas de lo que está abierto.
pub fn revestir() {
    let v = { let mut v = MARCOS.lock().unwrap(); v.retain(|x| unsafe { IsWindow(Some(HWND(x.0 as *mut _))).as_bool() }); v.clone() };
    for (h, m) in v { let h = HWND(h as *mut _); match m { Marco::Acrilico => acrilico(h), Marco::Redondo => redondear(h), Marco::Vidrio => vidrio_ventana(h) } }
}

// ---------- deshacer y estilos guardados ----------
#[derive(Clone, PartialEq)]
struct Foto { t: Tabla, tema: String, diseno: usize }
thread_local! { static ANTES: RefCell<Vec<Foto>> = const { RefCell::new(vec![]) }; }
fn foto() -> Foto { Foto { t: tabla(), tema: leer("tema.txt").unwrap_or("auto".into()), diseno: diseno::general() } }
fn volver(f: Foto) {
    if diseno::general() != f.diseno { diseno::elegir(f.diseno); }
    guardar("tema.txt", &f.tema);
    tema::releer();
    poner_tabla(f.t);
    revestir();
}
/// Se llama antes de cada cambio, para poder deshacerlo.
pub fn anotar() { let f = foto(); ANTES.with_borrow_mut(|v| if v.last() != Some(&f) { v.push(f); if v.len() > 40 { v.remove(0); } }); }
pub fn hay_antes() -> bool { ANTES.with_borrow(|v| !v.is_empty()) }
pub fn deshacer() {
    let a = foto();
    // lo anotado que quedó igual a lo actual no cuenta como paso
    while let Some(f) = ANTES.with_borrow_mut(|v| v.pop()) { if f != a { volver(f); return; } }
}
/// Deja una parte igual que «Todo»; con «Todo», vuelve al estilo de fábrica del diseño en uso.
pub fn restablecer(i: usize) {
    anotar();
    if i < TODO { poner(i, Parte::default()); return; }
    let d = diseno::general();
    volver(Foto { t: Tabla::default(), tema: if d == 1 { "0".into() } else { "auto".into() }, diseno: d });
}
/// Estilos de fábrica: nombre, diseño y color, este como va en tema.txt. Los tres de XP y el vidrio de Longhorn.
pub const LISTOS: [(&str, usize, &str); 4] = [("Luna", 1, "0"), ("Oliva", 1, "propio 82 0.4 54"), ("Plateado", 1, "propio 228 0.16 228"), ("Longhorn", 0, "auto")];
/// Cuál de los de fábrica está puesto; ninguno, un número fuera de la lista.
pub fn listo() -> usize { let f = foto(); LISTOS.iter().position(|l| l.1 == f.diseno && l.2 == f.tema.trim()).unwrap_or(usize::MAX) }
/// Pone uno de fábrica entero: las partes vuelven a heredar.
pub fn usar_listo(i: usize) { if let Some(l) = LISTOS.get(i) { anotar(); volver(Foto { t: Tabla::default(), tema: l.2.into(), diseno: l.1 }); } }
fn leer_estilos() -> Vec<Value> { leer("estilos.json").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }
pub fn estilos() -> Vec<String> { leer_estilos().iter().map(|v| v["nombre"].as_str().unwrap_or("Sin nombre").to_string()).collect() }
/// Guarda lo que se ve ahora; con un nombre que ya existe, lo reemplaza.
pub fn guardar_estilo(n: &str) {
    let n: String = n.trim().chars().take(40).collect();
    if n.is_empty() { return; }
    let f = foto();
    let mut v = leer_estilos();
    let x = json!({ "nombre": n, "diseno": f.diseno, "tema": f.tema, "partes": a_json(&f.t) });
    match v.iter_mut().find(|e| e["nombre"].as_str() == Some(&n)) { Some(e) => *e = x, None => v.push(x) }
    guardar("estilos.json", &Value::Array(v).to_string());
}
pub fn usar_estilo(i: usize) {
    let v = leer_estilos();
    let Some(e) = v.get(i) else { return };
    anotar();
    volver(Foto { t: de_json(&e["partes"]), tema: e["tema"].as_str().unwrap_or("auto").into(), diseno: e["diseno"].as_u64().unwrap_or(0).min(1) as usize });
}
pub fn borrar_estilo(i: usize) { let mut v = leer_estilos(); if i < v.len() { v.remove(i); guardar("estilos.json", &Value::Array(v).to_string()); } }
