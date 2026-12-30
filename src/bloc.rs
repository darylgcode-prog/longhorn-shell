//! Bloc de notas: texto simple con letra de ancho fijo, como el de siempre, con el estilo de Longhorn.
//! Abre y guarda en UTF-8, UTF-16 y ANSI respetando cómo venía el archivo.
use crate::{campo::Campo, diseno, gfx::*, marco::{self, Boton}, portapapeles, sistema::*, tema};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Línea y columna (en letras).
type P = (usize, usize);
#[derive(Clone, Copy, PartialEq, Debug)]
enum Cod { Utf8, Utf8Bom, Utf16, Utf16Be, Ansi }
#[derive(Clone, Copy, PartialEq, Debug)]
enum O { Nuevo, Abrir, Guardar, GuardarComo, Imprimir, Salir, Deshacer, Rehacer, Cortar, Copiar, Pegar, Todo, Buscar, Fecha, Ajuste, Grande, Chica, Normal }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Z { Marco(Boton), Menu(usize), Item(O), Texto, Barra, Busca, Sig, Ant, CierraBusca, Si, No, Cancelar, Tapa }
type Items = &'static [(O, &'static str, &'static str)];
const MENUS: [(&str, Items); 3] = [
    ("Archivo", &[(O::Nuevo, "Nuevo", "Ctrl+N"), (O::Abrir, "Abrir…", "Ctrl+O"), (O::Guardar, "Guardar", "Ctrl+S"), (O::GuardarComo, "Guardar como…", "Ctrl+Mayús+S"), (O::Imprimir, "Imprimir…", "Ctrl+P"), (O::Salir, "Salir", "Alt+F4")]),
    ("Edición", &[(O::Deshacer, "Deshacer", "Ctrl+Z"), (O::Rehacer, "Rehacer", "Ctrl+Y"), (O::Cortar, "Cortar", "Ctrl+X"), (O::Copiar, "Copiar", "Ctrl+C"), (O::Pegar, "Pegar", "Ctrl+V"), (O::Todo, "Seleccionar todo", "Ctrl+A"), (O::Buscar, "Buscar…", "Ctrl+F"), (O::Fecha, "Hora y fecha", "F5")]),
    ("Formato", &[(O::Ajuste, "Ajuste de línea", ""), (O::Grande, "Letra más grande", "Ctrl +"), (O::Chica, "Letra más chica", "Ctrl −"), (O::Normal, "Tamaño normal", "Ctrl+0")]),
];
const MENU_AL: f32 = 26.0;
const ESTADO: f32 = 24.0;
const TAM: f32 = 14.0;
const MAXIMO: u64 = 24 << 20;
enum Luego { Cerrar, Nuevo, Abrir(Option<PathBuf>) }
struct Paso { a: P, quitado: String, puesto: String, antes: (P, P), /** letras escritas de a una: se les puede sumar la siguiente */ junta: bool }
struct E {
    h: HWND, l: Vec<Vec<char>>, cur: P, anc: P, /** columna que se quiere conservar al subir y bajar */ meta: Option<usize>,
    ruta: Option<PathBuf>, cambiado: bool, cod: Cod, crlf: bool, des: Vec<Paso>, re: Vec<Paso>,
    arriba: usize, izq: usize, ajuste: bool, tam: f32,
    /** renglones a la vista: línea, desde, hasta */ filas: Vec<(usize, usize, usize)>, filas_de: Option<usize>,
    area: R, cw: f32, ch: f32, cols: usize, vis: usize,
    z: Vec<(R, Z)>, sobre: Option<Z>, menu: Option<usize>, busca: Option<Campo>, en_busca: bool, nada: bool,
    pregunta: Option<Luego>, /** 1: marcando texto, 2: moviendo la barra */ arrastre: u8, agarre: f32, luz: bool, clic: (u32, P), aviso: String,
}
impl Default for E {
    fn default() -> Self {
        let (ajuste, tam) = leer("bloc.txt").map(|t| { let mut p = t.split_whitespace(); (p.next() != Some("0"), p.next().and_then(|n| n.parse().ok()).unwrap_or(TAM)) }).unwrap_or((true, TAM));
        E { h: HWND::default(), l: vec![vec![]], cur: (0, 0), anc: (0, 0), meta: None, ruta: None, cambiado: false, cod: Cod::Utf8, crlf: true, des: vec![], re: vec![], arriba: 0, izq: 0, ajuste, tam: tam.clamp(8.0, 40.0),
            filas: vec![], filas_de: None, area: R::default(), cw: 8.0, ch: 19.0, cols: 80, vis: 20, z: vec![], sobre: None, menu: None, busca: None, en_busca: false, nada: false, pregunta: None, arrastre: 0, agarre: 0.0, luz: true, clic: (0, (0, 0)), aviso: String::new() }
    }
}
thread_local! { static ES: RefCell<E> = RefCell::default(); }

// ---------- el texto ----------
fn ancha(c: char) -> bool { let u = c as u32; (0x1100..=0x115F).contains(&u) || (0x2E80..=0xA4CF).contains(&u) || (0xAC00..=0xD7A3).contains(&u) || (0xF900..=0xFAFF).contains(&u) || (0xFE30..=0xFE4F).contains(&u) || (0xFF00..=0xFF60).contains(&u) || (0xFFE0..=0xFFE6).contains(&u) || u >= 0x1F000 }
/// Letras que la fuente de ancho fijo trae: las demás se dibujan de a una, cada cual en su casilla.
fn fija(c: char) -> bool { let u = c as u32; (0x21..0x530).contains(&u) || (0x2010..=0x2027).contains(&u) || u == 0x20AC || (0x2500..=0x259F).contains(&u) }
pub(crate) fn ancho_c(c: char, col: usize) -> usize { if c == '\t' { 4 - col % 4 } else if ancha(c) { 2 } else { 1 } }
/// Casilla en la que cae la letra `hasta` de un renglón que parte en `ini`.
fn casilla(l: &[char], ini: usize, hasta: usize) -> usize { let mut v = 0; for c in &l[ini..hasta.min(l.len())] { v += ancho_c(*c, v); } v }
/// La letra más cercana a la casilla `v`.
fn letra_en(l: &[char], ini: usize, fin: usize, v: usize) -> usize {
    let mut x = 0;
    for j in ini..fin { let w = ancho_c(l[j], x); if x + w > v { return if v - x >= w.div_ceil(2) && w > 1 { j + 1 } else { j }; } x += w; }
    fin
}
fn de_palabra(c: char) -> bool { c.is_alphanumeric() || c == '_' }
fn orden(a: P, b: P) -> (P, P) { if a <= b { (a, b) } else { (b, a) } }
fn sel(e: &E) -> (P, P) { orden(e.cur, e.anc) }
fn fin_de(a: P, t: &str) -> P { match t.rfind('\n') { Some(i) => (a.0 + t.matches('\n').count(), t[i + 1..].chars().count()), None => (a.0, a.1 + t.chars().count()) } }
fn tomar(e: &E, a: P, b: P) -> String {
    if a.0 == b.0 { return e.l[a.0][a.1..b.1].iter().collect(); }
    let mut s: String = e.l[a.0][a.1..].iter().collect();
    for i in a.0 + 1..b.0 { s.push('\n'); s.extend(e.l[i].iter()); }
    s.push('\n');
    s.extend(e.l[b.0][..b.1].iter());
    s
}
/// El único lugar donde cambia el texto: quita de `a` a `b` y pone `t`. Devuelve dónde termina lo puesto.
fn cambiar(e: &mut E, a: P, b: P, t: &str, anota: bool) -> P {
    let t = t.replace("\r\n", "\n").replace('\r', "\n");
    let quitado = tomar(e, a, b);
    if quitado.is_empty() && t.is_empty() { return a; }
    if a.0 == b.0 { e.l[a.0].drain(a.1..b.1); } else { let cola = e.l[b.0].split_off(b.1); e.l[a.0].truncate(a.1); e.l[a.0].extend(cola); e.l.drain(a.0 + 1..=b.0); }
    let mut partes = t.split('\n');
    let primera: Vec<char> = partes.next().unwrap_or("").chars().collect();
    let resto: Vec<Vec<char>> = partes.map(|p| p.chars().collect()).collect();
    let fin = if resto.is_empty() { let n = primera.len(); e.l[a.0].splice(a.1..a.1, primera); (a.0, a.1 + n) } else {
        let cola = e.l[a.0].split_off(a.1);
        e.l[a.0].extend(primera);
        let n = resto.len();
        let ultimo = resto[n - 1].len();
        e.l.splice(a.0 + 1..a.0 + 1, resto);
        e.l[a.0 + n].extend(cola);
        (a.0 + n, ultimo)
    };
    if anota {
        // lo que se escribe seguido se deshace de una vez, palabra por palabra
        let una = quitado.is_empty() && t.chars().count() == 1 && t != "\n";
        match e.des.last_mut() { Some(p) if una && p.junta && !t.starts_with(char::is_whitespace) && fin_de(p.a, &p.puesto) == a => p.puesto.push_str(&t), _ => e.des.push(Paso { a, quitado, puesto: t, antes: (e.cur, e.anc), junta: una }) }
        if e.des.len() > 2000 { e.des.remove(0); }
        e.re.clear();
    }
    e.cambiado = true;
    e.filas_de = None;
    fin
}
fn meter(e: &mut E, t: &str) { let (a, b) = sel(e); let f = cambiar(e, a, b, t, true); e.cur = f; e.anc = f; e.meta = None; ver(e); }
fn deshacer(e: &mut E, rehacer: bool) {
    let Some(p) = (if rehacer { e.re.pop() } else { e.des.pop() }) else { return };
    if rehacer { let f = cambiar(e, p.a, fin_de(p.a, &p.quitado), &p.puesto, false); e.cur = f; e.anc = f; e.des.push(p); }
    else { cambiar(e, p.a, fin_de(p.a, &p.puesto), &p.quitado, false); e.cur = p.antes.0; e.anc = p.antes.1; e.re.push(p); }
    e.meta = None;
    ver(e);
}

// ---------- renglones ----------
/// Parte las líneas en renglones de `cols` casillas: línea, desde y hasta qué letra.
pub(crate) fn renglones(ls: &[Vec<char>], cols: usize) -> Vec<(usize, usize, usize)> {
    let mut filas = vec![];
    for (i, l) in ls.iter().enumerate() {
        if cols == usize::MAX { filas.push((i, 0, l.len())); continue; }
        let mut ini = 0;
        loop {
            let (mut v, mut j, mut corte) = (0, ini, None);
            while j < l.len() { let w = ancho_c(l[j], v); if v + w > cols && j > ini { break; } v += w; j += 1; if l[j - 1] == ' ' || l[j - 1] == '\t' { corte = Some(j); } }
            if j >= l.len() { filas.push((i, ini, l.len())); break; }
            // se corta después del último espacio; una palabra más larga que el renglón, donde caiga
            let f = corte.filter(|c| *c > ini).unwrap_or(j);
            filas.push((i, ini, f));
            ini = f;
        }
    }
    filas
}
fn armar(e: &mut E) {
    let cols = if e.ajuste { e.cols.max(8) } else { usize::MAX };
    if e.filas_de == Some(cols) { return; }
    e.filas = renglones(&e.l, cols);
    e.filas_de = Some(cols);
}
fn fila_de(e: &mut E, p: P) -> usize { armar(e); e.filas.partition_point(|f| (f.0, f.1) <= p).saturating_sub(1) }
/// La posición del texto que cae en el renglón `f`, casilla `v`.
fn en_fila(e: &mut E, f: usize, v: usize) -> P {
    armar(e);
    let (i, a, b) = e.filas[f.min(e.filas.len() - 1)];
    let j = letra_en(&e.l[i], a, b, v);
    // el final de un renglón partido es el comienzo del que sigue: se queda en este
    (i, if j == b && b < e.l[i].len() && b > a { b - 1 } else { j })
}
fn ver(e: &mut E) {
    let f = fila_de(e, e.cur);
    if f < e.arriba { e.arriba = f; }
    if f >= e.arriba + e.vis.max(1) { e.arriba = f + 1 - e.vis.max(1); }
    if e.ajuste { e.izq = 0; } else {
        let v = casilla(&e.l[e.cur.0], 0, e.cur.1);
        if v < e.izq + 1 { e.izq = v.saturating_sub(6); }
        if v + 2 > e.izq + e.cols { e.izq = v + 6 - e.cols.min(v + 6); }
    }
    e.luz = true;
}
fn tope(e: &mut E) { armar(e); let m = e.filas.len().saturating_sub(e.vis.max(2) - 1); e.arriba = e.arriba.min(m); }
fn ir(e: &mut E, p: P, may: bool) { e.cur = p; if !may { e.anc = p; } e.meta = None; ver(e); }
fn vertical(e: &mut E, d: isize, may: bool) {
    let f = fila_de(e, e.cur);
    let (i, a, _) = e.filas[f];
    let v = e.meta.unwrap_or_else(|| casilla(&e.l[i], a, e.cur.1));
    let n = (f as isize + d).clamp(0, e.filas.len() as isize - 1) as usize;
    let p = en_fila(e, n, v);
    ir(e, p, may);
    e.meta = Some(v);
}
fn palabra_izq(e: &E, p: P) -> P {
    if p.1 == 0 { return if p.0 == 0 { p } else { (p.0 - 1, e.l[p.0 - 1].len()) }; }
    let (l, mut j) = (&e.l[p.0], p.1);
    while j > 0 && !de_palabra(l[j - 1]) { j -= 1; }
    while j > 0 && de_palabra(l[j - 1]) { j -= 1; }
    (p.0, j)
}
fn palabra_der(e: &E, p: P) -> P {
    let l = &e.l[p.0];
    if p.1 >= l.len() { return if p.0 + 1 < e.l.len() { (p.0 + 1, 0) } else { p }; }
    let mut j = p.1;
    while j < l.len() && de_palabra(l[j]) { j += 1; }
    while j < l.len() && !de_palabra(l[j]) { j += 1; }
    (p.0, j)
}
fn anterior(e: &E, p: P) -> P { if p.1 > 0 { (p.0, p.1 - 1) } else if p.0 > 0 { (p.0 - 1, e.l[p.0 - 1].len()) } else { p } }
fn siguiente(e: &E, p: P) -> P { if p.1 < e.l[p.0].len() { (p.0, p.1 + 1) } else if p.0 + 1 < e.l.len() { (p.0 + 1, 0) } else { p } }
fn punto_a(e: &mut E, x: f32, y: f32) -> P {
    armar(e);
    let f = (e.arriba as f32 + ((y - e.area.y) / e.ch).floor()).clamp(0.0, e.filas.len() as f32 - 1.0) as usize;
    let v = (((x - e.area.x - 4.0) / e.cw + 0.5).floor().max(0.0)) as usize + e.izq;
    en_fila(e, f, v)
}
fn copiar(e: &E) -> bool { let (a, b) = sel(e); if a != b { portapapeles::poner_texto(&tomar(e, a, b).replace('\n', "\r\n")); } a != b }
/// Busca desde el cursor, dando la vuelta al llegar al final. No distingue mayúsculas.
fn buscar(e: &mut E, adelante: bool) {
    let Some(t) = e.busca.as_ref().map(|c| c.texto()) else { return };
    let n: Vec<char> = t.chars().flat_map(char::to_lowercase).collect();
    e.nada = false;
    if n.is_empty() { return; }
    let calza = |l: &[char], j: usize| j + n.len() <= l.len() && l[j..j + n.len()].iter().zip(&n).all(|(a, b)| a.to_lowercase().next() == Some(*b));
    let (a, b) = sel(e);
    let total = e.l.len();
    let mut hallado = None;
    for k in 0..=total {
        let i = if adelante { (b.0 + k) % total } else { (a.0 + total * 2 - k) % total };
        let l = &e.l[i];
        let cand: Vec<usize> = (0..l.len()).filter(|j| calza(l, *j)).collect();
        let j = if adelante { cand.iter().find(|j| k > 0 || **j >= b.1).copied() } else { cand.iter().rev().find(|j| k > 0 || **j + n.len() <= a.1 && (**j, n.len()) != (a.1, b.1 - a.1.min(b.1))).copied() };
        if let Some(j) = j { hallado = Some((i, j)); break; }
    }
    match hallado { Some((i, j)) => { e.anc = (i, j); e.cur = (i, j + n.len()); e.meta = None; ver(e); } None => e.nada = true }
}

// ---------- archivos ----------
const CP1252: [u16; 32] = [0x20AC, 0x81, 0x201A, 0x192, 0x201E, 0x2026, 0x2020, 0x2021, 0x2C6, 0x2030, 0x160, 0x2039, 0x152, 0x8D, 0x17D, 0x8F, 0x90, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x2DC, 0x2122, 0x161, 0x203A, 0x153, 0x9D, 0x17E, 0x178];
fn descifrar(b: &[u8]) -> (String, Cod) {
    let de16 = |b: &[u8], grande: bool| String::from_utf16_lossy(&b.chunks_exact(2).map(|p| if grande { u16::from_be_bytes([p[0], p[1]]) } else { u16::from_le_bytes([p[0], p[1]]) }).collect::<Vec<_>>());
    if let Some(r) = b.strip_prefix(&[0xEF, 0xBB, 0xBF]) { return (String::from_utf8_lossy(r).into_owned(), Cod::Utf8Bom); }
    if let Some(r) = b.strip_prefix(&[0xFF, 0xFE]) { return (de16(r, false), Cod::Utf16); }
    if let Some(r) = b.strip_prefix(&[0xFE, 0xFF]) { return (de16(r, true), Cod::Utf16Be); }
    match std::str::from_utf8(b) {
        Ok(t) => (t.to_string(), Cod::Utf8),
        Err(_) => (b.iter().map(|c| char::from_u32(if (0x80..0xA0).contains(c) { CP1252[(*c - 0x80) as usize] as u32 } else { *c as u32 }).unwrap_or('?')).collect(), Cod::Ansi),
    }
}
fn cifrar(t: &str, cod: Cod) -> Option<Vec<u8>> {
    Some(match cod {
        Cod::Utf8 => t.as_bytes().to_vec(),
        Cod::Utf8Bom => [&[0xEF, 0xBB, 0xBF], t.as_bytes()].concat(),
        Cod::Utf16 => [0xFF, 0xFE].into_iter().chain(t.encode_utf16().flat_map(u16::to_le_bytes)).collect(),
        Cod::Utf16Be => [0xFE, 0xFF].into_iter().chain(t.encode_utf16().flat_map(u16::to_be_bytes)).collect(),
        Cod::Ansi => t.chars().map(|c| { let u = c as u32; if u < 0x80 || (0xA0..0x100).contains(&u) { Some(u as u8) } else { CP1252.iter().position(|x| *x as u32 == u).map(|i| 0x80 + i as u8) } }).collect::<Option<Vec<u8>>>()?,
    })
}
fn nombre(e: &E) -> String { e.ruta.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Sin título".into()) }
fn titular(h: HWND) { let t = ES.with_borrow(|e| format!("{}{} — Bloc de notas", if e.cambiado { "• " } else { "" }, nombre(e))); let u = ws(&t); unsafe { let _ = SetWindowTextW(h, PCWSTR(u.as_ptr())); } }
fn cargar(p: &Path) -> std::result::Result<(), String> {
    let n = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if std::fs::metadata(p).map(|m| m.len()).unwrap_or(0) > MAXIMO { return Err(format!("«{n}» es demasiado grande para el bloc de notas.")); }
    let b = std::fs::read(p).map_err(|_| format!("No pude abrir «{n}»."))?;
    let (t, cod) = descifrar(&b);
    let crlf = t.find('\n').is_none_or(|i| i > 0 && t.as_bytes()[i - 1] == b'\r');
    let l: Vec<Vec<char>> = t.replace("\r\n", "\n").replace('\r', "\n").split('\n').map(|l| l.chars().collect()).collect();
    ES.with_borrow_mut(|e| { let (h, aj, tam) = (e.h, e.ajuste, e.tam); *e = E { h, l, ruta: Some(p.to_path_buf()), cod, crlf, ajuste: aj, tam, ..Default::default() }; });
    Ok(())
}
fn escribir(p: &Path) -> std::result::Result<(), String> {
    let (t, cod) = ES.with_borrow(|e| (e.l.iter().map(|l| l.iter().collect::<String>()).collect::<Vec<_>>().join(if e.crlf { "\r\n" } else { "\n" }), e.cod));
    // lo que no cabe en ANSI se guarda en UTF-8 antes que perder letras
    let (b, cod) = match cifrar(&t, cod) { Some(b) => (b, cod), None => (t.into_bytes(), Cod::Utf8) };
    std::fs::write(p, b).map_err(|_| format!("No pude guardar en «{}».", p.display()))?;
    ES.with_borrow_mut(|e| { e.ruta = Some(p.to_path_buf()); e.cambiado = false; e.cod = cod; });
    Ok(())
}
unsafe fn elegir(h: HWND, guardar: bool) -> Option<PathBuf> {
    use windows::Win32::UI::Controls::Dialogs::*;
    let mut b = [0u16; 2048];
    if guardar { for (i, c) in ES.with_borrow(|e| e.ruta.as_ref().map_or("Sin título.txt".to_string(), |p| p.to_string_lossy().into_owned())).encode_utf16().take(2040).enumerate() { b[i] = c; } }
    let f = ws("Documentos de texto\0*.txt;*.md;*.log;*.ini;*.csv;*.json;*.xml;*.bat;*.cmd;*.ps1\0Todos los archivos\0*.*\0");
    let mut d = OPENFILENAMEW { lStructSize: size_of::<OPENFILENAMEW>() as u32, hwndOwner: h, lpstrFilter: PCWSTR(f.as_ptr()), lpstrFile: PWSTR(b.as_mut_ptr()), nMaxFile: 2048, lpstrDefExt: w!("txt"), Flags: OFN_NOCHANGEDIR | OFN_EXPLORER | OFN_HIDEREADONLY | if guardar { OFN_OVERWRITEPROMPT } else { OFN_FILEMUSTEXIST }, ..Default::default() };
    let si = if guardar { GetSaveFileNameW(&mut d) } else { GetOpenFileNameW(&mut d) };
    si.as_bool().then(|| PathBuf::from(String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)])))
}
/// true si quedó guardado.
unsafe fn guardar_doc(h: HWND, como: bool) -> bool {
    let p = match ES.with_borrow(|e| e.ruta.clone()).filter(|_| !como) { Some(p) => p, None => match elegir(h, true) { Some(p) => p, None => return false } };
    let r = escribir(&p);
    ES.with_borrow_mut(|e| e.aviso = match &r { Ok(()) => "Guardado".into(), Err(t) => t.clone() });
    titular(h);
    r.is_ok()
}
/// Hace lo que quedó pendiente tras la pregunta de guardar.
unsafe fn seguir(h: HWND, l: Luego) {
    match l {
        Luego::Cerrar => { ES.with_borrow_mut(|e| e.cambiado = false); let _ = DestroyWindow(h); return; }
        Luego::Nuevo => ES.with_borrow_mut(|e| { let (h, aj, tam) = (e.h, e.ajuste, e.tam); *e = E { h, ajuste: aj, tam, ..Default::default() }; }),
        Luego::Abrir(p) => if let Some(p) = p.or_else(|| elegir(h, false)) { if let Err(t) = cargar(&p) { ES.with_borrow_mut(|e| e.aviso = t); } },
    }
    titular(h);
}
/// Antes de perder el texto pregunta si se guarda.
unsafe fn con_permiso(h: HWND, l: Luego) { if ES.with_borrow(|e| e.cambiado) { ES.with_borrow_mut(|e| { e.pregunta = Some(l); e.menu = None; }); } else { seguir(h, l); } }
unsafe fn responder(h: HWND, z: Z) {
    let Some(l) = ES.with_borrow_mut(|e| e.pregunta.take()) else { return };
    match z { Z::Si => if guardar_doc(h, false) { seguir(h, l); }, Z::No => seguir(h, l), _ => {} }
}
/// Sale con la letra del tamaño que se ve en la pantalla; si hay algo marcado, se puede imprimir solo eso.
fn imprimir(h: HWND) {
    let (n, todo, elegido, tam) = ES.with_borrow(|e| {
        let (a, b) = sel(e);
        (nombre(e), e.l.clone(), (a != b).then(|| tomar(e, a, b).split('\n').map(|l| l.chars().collect()).collect()), e.tam)
    });
    let t = match crate::imprimir::texto(h, &n, todo, elegido, tam * 0.75) { crate::imprimir::Salio::Va => "Imprimiendo…".into(), crate::imprimir::Salio::Cancelado => String::new(), crate::imprimir::Salio::Fallo(t) => t.to_string() };
    ES.with_borrow_mut(|e| e.aviso = t);
}
unsafe fn hacer(h: HWND, o: O) {
    ES.with_borrow_mut(|e| { e.menu = None; e.aviso.clear(); });
    match o {
        O::Nuevo => con_permiso(h, Luego::Nuevo),
        O::Abrir => con_permiso(h, Luego::Abrir(None)),
        O::Guardar => { guardar_doc(h, false); }
        O::GuardarComo => { guardar_doc(h, true); }
        O::Imprimir => imprimir(h),
        O::Salir => { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); }
        _ => ES.with_borrow_mut(|e| match o {
            O::Deshacer => deshacer(e, false),
            O::Rehacer => deshacer(e, true),
            O::Cortar => if copiar(e) { meter(e, ""); },
            O::Copiar => { copiar(e); }
            O::Pegar => if let Some(t) = portapapeles::leer_texto() { meter(e, &t); },
            O::Todo => { e.anc = (0, 0); e.cur = (e.l.len() - 1, e.l[e.l.len() - 1].len()); }
            O::Buscar => {
                let (a, b) = sel(e);
                let mut c = e.busca.take().unwrap_or_default();
                if a != b && a.0 == b.0 { c.poner(&tomar(e, a, b)); }
                c.todo();
                e.busca = Some(c);
                e.en_busca = true;
            }
            O::Fecha => { let t = hora_fecha(); meter(e, &t); }
            O::Ajuste => { e.ajuste = !e.ajuste; e.filas_de = None; e.izq = 0; ver(e); }
            O::Grande | O::Chica | O::Normal => { e.tam = match o { O::Grande => (e.tam + 1.0).min(40.0), O::Chica => (e.tam - 1.0).max(8.0), _ => TAM }; e.filas_de = None; }
            _ => {}
        }),
    }
    if matches!(o, O::Ajuste | O::Grande | O::Chica | O::Normal) { ES.with_borrow(|e| guardar("bloc.txt", &format!("{} {}", e.ajuste as u8, e.tam))); }
    titular(h);
    let _ = InvalidateRect(Some(h), None, false);
}
fn hora_fecha() -> String {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{:02}:{:02} {:02}-{:02}-{}", t.wHour, t.wMinute, t.wDay, t.wMonth, t.wYear)
}

// ---------- dibujo ----------
pub fn icono(g: &G, x: f32, y: f32) {
    g.redondo(r(x + 3.0, y + 2.0, 16.0, 19.0), 2.0, 0xFFFFFFFF, 0xFFE6EEF9);
    g.borde(r(x + 3.0, y + 2.0, 16.0, 19.0), 2.0, 0xFF6C8FC2);
    g.rect(r(x + 3.5, y + 2.5, 15.0, 3.6), 0xFF4A9BF8);
    for i in 0..4 { g.elipse(r(x + 5.2 + i as f32 * 3.6, y + 0.8, 2.0, 3.6), 0xFFDDE6F2, 0xFF7C8CA4); }
    for i in 0..4 { g.rect(r(x + 6.0, y + 9.0 + i as f32 * 2.8, if i == 3 { 6.0 } else { 10.0 }, 1.1), 0xFF5F7EA8); }
}
fn dibujar(e: &mut E, g: &G, w: f32, a: f32) {
    let colina = diseno::colina();
    let mut zm = vec![];
    let titulo = format!("{}{} — Bloc de notas", if e.cambiado { "• " } else { "" }, nombre(e));
    marco::dibujar(g, e.h, w, a, &titulo, icono, match e.sobre { Some(Z::Marco(b)) => Some(b), _ => None }, &mut zm);
    let mut z: Vec<(R, Z)> = zm.into_iter().map(|(a, b)| (a, Z::Marco(b))).collect();
    // el papel
    let y0 = marco::TIT + MENU_AL;
    let papel = r(6.0, y0, w - 12.0, a - y0 - ESTADO - 2.0);
    let (hoja, tinta, marca) = if colina { (0xFFFFFFFF, 0xFF0E1826, 0xFFB7D6FF) } else { (0xC0040C18, 0xFFF2F8FF, 0xB02F7FC8) };
    tema::con_piel(tema::Piel::Vidrio, || { g.rect(papel, hoja); if colina { g.borde(papel, 0.0, 0xFF9DBDEA); } else { g.borde(papel, 0.0, 0x50CBEBFF); } });
    let area = r(papel.x + 4.0, papel.y + 4.0, papel.w - 18.0, papel.h - 8.0);
    e.cw = g.paso_fijo(e.tam);
    e.ch = (e.tam * 1.4).round();
    e.area = area;
    e.cols = (((area.w - 8.0) / e.cw).floor() as usize).max(8);
    e.vis = ((area.h / e.ch).floor() as usize).max(1);
    tope(e);
    let (s0, s1) = sel(e);
    let foco = unsafe { GetFocus() == e.h } || marco::quieta();
    g.recorte(Some(area));
    tema::con_piel(tema::Piel::Vidrio, || {
        for k in 0..=e.vis {
            let Some(&(i, ra, rb)) = e.filas.get(e.arriba + k) else { break };
            let l = &e.l[i];
            let y = area.y + k as f32 * e.ch;
            let x_de = |v: usize| area.x + 4.0 + (v as f32 - e.izq as f32) * e.cw;
            // lo marcado
            if s0 != s1 && s0 <= (i, rb) && s1 >= (i, ra) {
                let ini = if s0 < (i, ra) { ra } else { s0.1 };
                let (fin, sigue) = if s1 > (i, rb) { (rb, rb == l.len()) } else { (s1.1, false) };
                let (xa, xb) = (x_de(casilla(l, ra, ini)), x_de(casilla(l, ra, fin)) + if sigue { e.cw * 0.6 } else { 0.0 });
                if xb > xa { g.rect(r(xa, y, xb - xa, e.ch), marca); }
            }
            let (mut v, mut j) = (0usize, ra);
            let yt = y + (e.ch - e.tam * 1.17) / 2.0;
            while j < rb {
                let c = l[j];
                if v > e.izq + e.cols + 2 { break; }
                if c == ' ' || c == '\t' { v += ancho_c(c, v); j += 1; continue; }
                if fija(c) {
                    let (ini, v0) = (j, v);
                    while j < rb && fija(l[j]) && j - ini < 24 { v += 1; j += 1; }
                    if v > e.izq { g.texto_fijo(&l[ini..j].iter().collect::<String>(), x_de(v0), yt, e.tam, tinta); }
                } else {
                    if v + 2 > e.izq { g.texto_fijo(&c.to_string(), x_de(v), yt, e.tam, tinta); }
                    v += ancho_c(c, v);
                    j += 1;
                }
            }
            if foco && e.luz && e.pregunta.is_none() && !e.en_busca && e.cur.0 == i && e.cur.1 >= ra && (e.cur.1 < rb || rb == l.len() || e.filas.get(e.arriba + k + 1).is_none_or(|f| f.0 != i || f.1 != e.cur.1)) && e.cur.1 <= rb {
                g.rect(r(x_de(casilla(l, ra, e.cur.1)) - 0.5, y + 1.0, 1.6, e.ch - 2.0), tinta);
            }
        }
    });
    g.recorte(None);
    z.push((papel, Z::Texto));
    // la barra para subir y bajar
    let total = e.filas.len();
    if total > e.vis {
        let via = r(papel.x + papel.w - 11.0, papel.y + 3.0, 8.0, papel.h - 6.0);
        let alto = (via.h * e.vis as f32 / total as f32).max(28.0);
        let pos = (via.h - alto) * e.arriba as f32 / (total - e.vis).max(1) as f32;
        tema::con_piel(tema::Piel::Vidrio, || {
            g.redondo(via, 4.0, if colina { 0xFFEDF2FA } else { 0x30FFFFFF }, if colina { 0xFFEDF2FA } else { 0x30FFFFFF });
            let viva = e.sobre == Some(Z::Barra) || e.arrastre == 2;
            g.redondo(r(via.x, via.y + pos.min(via.h - alto), via.w, alto), 4.0, if colina { if viva { 0xFF6FA8F0 } else { 0xFFA9C4EA } } else if viva { 0xD0BFE6FF } else { 0x90A6D8FF }, if colina { if viva { 0xFF4A86E0 } else { 0xFF8FB0E0 } } else if viva { 0xD08FC8FF } else { 0x9080B8E8 });
        });
        z.push((r(via.x - 4.0, via.y, via.w + 8.0, via.h), Z::Barra));
    }
    // barra de estado
    let ye = a - ESTADO - 1.0;
    let n_sel = if s0 != s1 { tomar(e, s0, s1).chars().count() } else { 0 };
    let total_letras: usize = e.l.iter().map(Vec::len).sum::<usize>() + e.l.len() - 1;
    let izq = if !e.aviso.is_empty() { e.aviso.clone() } else if n_sel > 0 { format!("Lín {}, col {}   ·   {} marcados", e.cur.0 + 1, e.cur.1 + 1, puntos(n_sel)) } else { format!("Lín {}, col {}   ·   {} letras en {} líneas", e.cur.0 + 1, e.cur.1 + 1, puntos(total_letras), puntos(e.l.len())) };
    g.texto_v(&izq, r(12.0, ye, w * 0.6, ESTADO), 11.5, 0xFFDDF0FF, false, Al::Izq);
    let der = format!("{}%   ·   {}   ·   {}", (e.tam / TAM * 100.0).round(), if e.crlf { "Windows (CRLF)" } else { "Unix (LF)" }, match e.cod { Cod::Utf8 => "UTF-8", Cod::Utf8Bom => "UTF-8 con marca", Cod::Utf16 => "UTF-16", Cod::Utf16Be => "UTF-16 BE", Cod::Ansi => "ANSI" });
    g.texto_v(&der, r(w * 0.4, ye, w * 0.6 - 12.0, ESTADO), 11.5, 0xFFDDF0FF, false, Al::Der);
    // buscador
    if let Some(c) = &e.busca {
        let p = r(w - 356.0, y0 + 8.0, 330.0, 38.0);
        tema::con_piel(tema::Piel::Vidrio, || { if colina { g.redondo(p, 6.0, 0xFFF4F8FE, 0xFFDCE8FA); g.borde(p, 6.0, 0xFF6C94CC); } else { g.redondo(p, 8.0, 0xF0153A60, 0xF0081A30); g.borde(p, 8.0, 0x90CBEBFF); } });
        let q = r(p.x + 6.0, p.y + 5.0, p.w - 104.0, 28.0);
        marco::caja(g, q, e.en_busca);
        c.dibujar(g, r(q.x + 8.0, q.y + 1.0, q.w - 14.0, q.h - 2.0), 12.5, e.en_busca, "Buscar");
        if e.nada { g.texto("no está", r(q.x, q.y, q.w - 8.0, q.h), 11.0, 0xFFFFB0A0, false, Al::Der); }
        z.push((p, Z::Tapa));
        z.push((q, Z::Busca));
        for (i, zz) in [Z::Ant, Z::Sig, Z::CierraBusca].into_iter().enumerate() {
            let b = r(p.x + p.w - 96.0 + i as f32 * 31.0, p.y + 6.0, 28.0, 26.0);
            if e.sobre == Some(zz) { g.redondo(b, 5.0, 0x705CC2FF, 0x501B6FAE); }
            let (cx, cy) = (b.x + 14.0, b.y + 13.0);
            match zz { Z::Ant => { g.linea(cx - 4.5, cy + 2.5, cx, cy - 2.5, 0xFFFFFFFF, 1.6); g.linea(cx + 4.5, cy + 2.5, cx, cy - 2.5, 0xFFFFFFFF, 1.6); } Z::Sig => { g.linea(cx - 4.5, cy - 2.5, cx, cy + 2.5, 0xFFFFFFFF, 1.6); g.linea(cx + 4.5, cy - 2.5, cx, cy + 2.5, 0xFFFFFFFF, 1.6); } _ => crate::explorador::vista::equis(g, cx, cy, 3.8, 0xFFFFFFFF, 1.6) }
            z.push((b, zz));
        }
    }
    // menús
    let mut x = 8.0;
    for (i, (n, items)) in MENUS.iter().enumerate() {
        let an = g.ancho(n, 12.5, false) + 18.0;
        let b = r(x, marco::TIT + 2.0, an, MENU_AL - 4.0);
        if e.menu == Some(i) || e.sobre == Some(Z::Menu(i)) { g.redondo(b, 5.0, 0x705CC2FF, 0x501B6FAE); }
        g.texto_v(n, b, 12.5, 0xFFFFFFFF, false, Al::Cen);
        z.push((b, Z::Menu(i)));
        if e.menu == Some(i) {
            let p = r(x, marco::TIT + MENU_AL, 250.0, items.len() as f32 * 27.0 + 8.0);
            tema::con_piel(tema::Piel::Vidrio, || { if colina { g.redondo(p, 5.0, 0xFFFFFFFF, 0xFFF0F5FC); g.borde(p, 5.0, 0xFF6C94CC); } else { g.redondo(p, 8.0, 0xF4153A60, 0xF4081A30); g.borde(p, 8.0, 0x90CBEBFF); } });
            z.push((p, Z::Tapa));
            for (k, (o, t, atajo)) in items.iter().enumerate() {
                let q = r(p.x + 4.0, p.y + 4.0 + k as f32 * 27.0, p.w - 8.0, 26.0);
                let sobre = e.sobre == Some(Z::Item(*o));
                if sobre { if colina { diseno::elegido(g, q); } else { g.redondo(q, 5.0, 0x805CC2FF, 0x601B6FAE); } }
                let pinta = |t: &str, a: R, al: Al, c: u32| if sobre && colina { tema::con_piel(tema::Piel::Vidrio, || g.texto(t, a, 12.5, c, false, al)) } else { g.texto(t, a, 12.5, c, false, al) };
                if *o == O::Ajuste && e.ajuste { pinta("✓", r(q.x + 6.0, q.y, 18.0, q.h), Al::Izq, 0xFFFFFFFF); }
                pinta(t, r(q.x + 26.0, q.y, q.w - 30.0, q.h), Al::Izq, 0xFFFFFFFF);
                pinta(atajo, r(q.x, q.y, q.w - 10.0, q.h), Al::Der, if sobre && colina { 0xFFFFFFFF } else { 0xFFBFE6FF });
                z.push((q, Z::Item(*o)));
            }
        }
        x += an + 2.0;
    }
    // ¿guardar antes de seguir?
    if e.pregunta.is_some() {
        g.rect(r(0.0, marco::TIT, w, a - marco::TIT), 0x60000814);
        z.push((r(0.0, marco::TIT, w, a - marco::TIT), Z::Tapa));
        let p = r((w - 400.0) / 2.0, (a - 132.0) / 2.0, 400.0, 132.0);
        tema::con_piel(tema::Piel::Vidrio, || { if colina { g.redondo(p, 7.0, 0xFFF7FAFF, 0xFFDCE8FA); g.borde(p, 7.0, 0xFF3F74C8); } else { g.redondo(p, 10.0, 0xF8153A60, 0xF8081A30); g.borde(p, 10.0, 0xB0CBEBFF); } });
        g.texto_v(&format!("¿Guardar los cambios de «{}»?", nombre(e)), r(p.x + 20.0, p.y + 16.0, p.w - 40.0, 24.0), 14.0, 0xFFFFFFFF, true, Al::Izq);
        g.texto_v("Si no los guardas, se pierden.", r(p.x + 20.0, p.y + 42.0, p.w - 40.0, 20.0), 12.5, 0xFFDDF0FF, false, Al::Izq);
        for (i, (t, zz)) in [("Cancelar", Z::Cancelar), ("No guardar", Z::No), ("Guardar", Z::Si)].into_iter().enumerate() {
            let b = r(p.x + p.w - 20.0 - 104.0 - i as f32 * 112.0, p.y + p.h - 46.0, 104.0, 30.0);
            marco::boton(g, b, t, e.sobre == Some(zz), zz == Z::Si);
            z.push((b, zz));
        }
    }
    e.z = z;
}
fn puntos(n: usize) -> String { let s = n.to_string(); let mut o = String::new(); for (i, c) in s.chars().enumerate() { if i > 0 && (s.len() - i) % 3 == 0 { o.push('.'); } o.push(c); } o }

// ---------- teclas y mouse ----------
/// Devuelve la orden que haya que cumplir fuera (las que abren cuadros de Windows).
fn tecla(e: &mut E, k: VIRTUAL_KEY, ctrl: bool, may: bool) -> Option<O> {
    if e.pregunta.is_some() { return None; }
    if ctrl {
        let o = match k { VK_N => O::Nuevo, VK_O => O::Abrir, VK_S => if may { O::GuardarComo } else { O::Guardar }, VK_Z => if may { O::Rehacer } else { O::Deshacer }, VK_Y => O::Rehacer, VK_F => O::Buscar, VK_P => O::Imprimir, VK_OEM_PLUS | VK_ADD => O::Grande, VK_OEM_MINUS | VK_SUBTRACT => O::Chica, VK_0 | VK_NUMPAD0 => O::Normal,
            VK_X | VK_C | VK_V | VK_A if !e.en_busca => match k { VK_X => O::Cortar, VK_C => O::Copiar, VK_V => O::Pegar, _ => O::Todo }, _ => O::Salir };
        if o != O::Salir { return Some(o); }
    }
    if k == VK_F5 { return Some(O::Fecha); }
    if k == VK_F3 { buscar(e, !may); return None; }
    if e.en_busca {
        match k { VK_ESCAPE => { e.busca = None; e.en_busca = false; e.nada = false; } VK_RETURN => buscar(e, !may), _ => if let Some(c) = &mut e.busca { if c.tecla(k, ctrl, may) { e.nada = false; } } }
        return None;
    }
    if k == VK_ESCAPE { if e.menu.take().is_none() && e.busca.take().is_some() { e.nada = false; } return None; }
    let (a, b) = sel(e);
    match k {
        VK_LEFT => { let p = if a != b && !may && !ctrl { a } else if ctrl { palabra_izq(e, e.cur) } else { anterior(e, e.cur) }; ir(e, p, may); }
        VK_RIGHT => { let p = if a != b && !may && !ctrl { b } else if ctrl { palabra_der(e, e.cur) } else { siguiente(e, e.cur) }; ir(e, p, may); }
        VK_UP if ctrl => { e.arriba = e.arriba.saturating_sub(1); }
        VK_DOWN if ctrl => { e.arriba += 1; tope(e); }
        VK_UP => vertical(e, -1, may),
        VK_DOWN => vertical(e, 1, may),
        VK_PRIOR => { let n = e.vis.max(2) as isize - 1; e.arriba = e.arriba.saturating_sub(n as usize); vertical(e, -n, may); }
        VK_NEXT => { let n = e.vis.max(2) as isize - 1; e.arriba += n as usize; tope(e); vertical(e, n, may); }
        VK_HOME => { let p = if ctrl { (0, 0) } else { let f = fila_de(e, e.cur); (e.filas[f].0, e.filas[f].1) }; ir(e, p, may); }
        VK_END => { let p = if ctrl { (e.l.len() - 1, e.l[e.l.len() - 1].len()) } else { let f = fila_de(e, e.cur); let (i, ra, rb) = e.filas[f]; (i, if rb < e.l[i].len() && rb > ra { rb - 1 } else { rb }) }; ir(e, p, may); }
        VK_BACK | VK_DELETE => {
            let (a, b) = if a != b { (a, b) } else if k == VK_BACK { (if ctrl { palabra_izq(e, e.cur) } else { anterior(e, e.cur) }, e.cur) } else { (e.cur, if ctrl { palabra_der(e, e.cur) } else { siguiente(e, e.cur) }) };
            let antes = (e.cur, e.anc);
            let f = cambiar(e, a, b, "", true);
            if let Some(p) = e.des.last_mut() { if p.puesto.is_empty() && p.a == a { p.antes = antes; } }
            e.cur = f; e.anc = f; e.meta = None;
            ver(e);
        }
        VK_RETURN => meter(e, "\n"),
        VK_TAB => meter(e, "\t"),
        _ => {}
    }
    None
}
unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if let Some(r) = marco::atender(h, m, w, l, (420.0, 300.0)) { return r; }
    let s = escala();
    let zona = || { let (x, y) = raton(l, s); ES.with_borrow(|e| e.z.iter().rev().find(|z| z.0.contiene(x, y)).map(|z| z.1)) };
    let rep = || { let _ = InvalidateRect(Some(h), None, false); };
    match m {
        WM_PAINT => pintar(h, s, |g, w, a| ES.with_borrow_mut(|e| dibujar(e, g, w, a))),
        WM_SIZE | WM_SETFOCUS | WM_KILLFOCUS => { ES.with_borrow_mut(|e| e.luz = true); rep(); }
        WM_TIMER => {
            if w.0 == 1 { if GetFocus() == h { ES.with_borrow_mut(|e| e.luz = !e.luz); rep(); } }
            // al marcar con el mouse fuera del papel, el texto sigue corriendo
            else if ES.with_borrow(|e| e.arrastre == 1) {
                let mut p = POINT::default();
                let _ = GetCursorPos(&mut p);
                let _ = windows::Win32::Graphics::Gdi::ScreenToClient(h, &mut p);
                ES.with_borrow_mut(|e| {
                    let (x, y) = (p.x as f32 / s, p.y as f32 / s);
                    if y < e.area.y { e.arriba = e.arriba.saturating_sub(1); } else if y > e.area.y + e.area.h { e.arriba += 1; tope(e); } else { return; }
                    let q = punto_a(e, x, y.clamp(e.area.y, e.area.y + e.area.h - 1.0));
                    e.cur = q;
                });
                rep();
            }
        }
        WM_SETCURSOR => {
            if (l.0 & 0xFFFF) as u32 == HTCLIENT {
                let mut p = POINT::default();
                let _ = GetCursorPos(&mut p);
                let _ = windows::Win32::Graphics::Gdi::ScreenToClient(h, &mut p);
                let (x, y) = (p.x as f32 / s, p.y as f32 / s);
                let en = ES.with_borrow(|e| e.z.iter().rev().find(|z| z.0.contiene(x, y)).map(|z| z.1));
                if matches!(en, Some(Z::Texto | Z::Busca)) { SetCursor(LoadCursorW(None, IDC_IBEAM).ok()); return LRESULT(1); }
            }
            return DefWindowProcW(h, m, w, l);
        }
        WM_MOUSEMOVE => {
            let z = zona();
            let (x, y) = raton(l, s);
            let cambio = ES.with_borrow_mut(|e| {
                match e.arrastre {
                    1 => { let q = punto_a(e, x, y); e.cur = q; e.meta = None; ver(e); return true; }
                    2 => { armar(e); let total = e.filas.len(); let via = e.area.h + 2.0; let alto = (via * e.vis as f32 / total.max(1) as f32).max(28.0); let f = ((y - e.area.y - e.agarre) / (via - alto).max(1.0)).clamp(0.0, 1.0); e.arriba = (f * total.saturating_sub(e.vis) as f32).round() as usize; return true; }
                    _ => {}
                }
                // con un menú abierto, pasar por otro lo abre
                if let (Some(_), Some(Z::Menu(i))) = (e.menu, z) { e.menu = Some(i); }
                std::mem::replace(&mut e.sobre, z) != z
            });
            if cambio { seguir_raton(h); rep(); }
        }
        WM_MOUSELEAVE => { ES.with_borrow_mut(|e| e.sobre = None); rep(); }
        WM_MOUSEWHEEL => {
            let d = (w.0 >> 16) as i16 as i32 / 120;
            if GetKeyState(VK_CONTROL.0 as i32) < 0 { hacer(h, if d > 0 { O::Grande } else { O::Chica }); }
            else { ES.with_borrow_mut(|e| { if GetKeyState(VK_SHIFT.0 as i32) < 0 && !e.ajuste { e.izq = (e.izq as i32 - d * 6).max(0) as usize; } else { e.arriba = (e.arriba as i32 - d * 3).max(0) as usize; tope(e); } }); rep(); }
        }
        WM_LBUTTONDOWN => {
            let z = zona();
            let (x, y) = raton(l, s);
            let may = GetKeyState(VK_SHIFT.0 as i32) < 0;
            let t = GetMessageTime() as u32;
            let mut capturar = false;
            let orden = ES.with_borrow_mut(|e| {
                e.aviso.clear();
                if e.pregunta.is_some() { return None; }
                if e.menu.is_some() && !matches!(z, Some(Z::Menu(_) | Z::Item(_))) { e.menu = None; if z != Some(Z::Texto) { return None; } }
                match z {
                    Some(Z::Menu(i)) => e.menu = if e.menu == Some(i) { None } else { Some(i) },
                    Some(Z::Item(o)) => return Some(o),
                    Some(Z::Texto) => {
                        e.en_busca = false;
                        let p = punto_a(e, x, y);
                        if !may && e.clic.1 == p && t.wrapping_sub(e.clic.0) < 450 {
                            // doble clic: la palabra entera
                            let ln = &e.l[p.0];
                            let (mut a, mut b) = (p.1.min(ln.len()), p.1.min(ln.len()));
                            while a > 0 && de_palabra(ln[a - 1]) { a -= 1; }
                            while b < ln.len() && de_palabra(ln[b]) { b += 1; }
                            e.anc = (p.0, a); e.cur = (p.0, b); e.clic = (0, p);
                        } else { e.cur = p; if !may { e.anc = p; } e.clic = (t, p); e.arrastre = 1; capturar = true; }
                        e.meta = None;
                        e.luz = true;
                    }
                    Some(Z::Barra) => {
                        armar(e);
                        let total = e.filas.len();
                        let via = e.area.h + 2.0;
                        let alto = (via * e.vis as f32 / total.max(1) as f32).max(28.0);
                        let pos = (via - alto) * e.arriba as f32 / total.saturating_sub(e.vis).max(1) as f32;
                        let dentro = y - e.area.y - pos;
                        // fuera del tirador salta a ese lugar
                        e.agarre = if (0.0..alto).contains(&dentro) { dentro } else { alto / 2.0 };
                        if !(0.0..alto).contains(&dentro) { let f = ((y - e.area.y - e.agarre) / (via - alto).max(1.0)).clamp(0.0, 1.0); e.arriba = (f * total.saturating_sub(e.vis) as f32).round() as usize; }
                        e.arrastre = 2;
                        capturar = true;
                    }
                    Some(Z::Busca) => { e.en_busca = true; let mut tmp = [0u32; 1]; let g = G::en_memoria(tmp.as_mut_ptr(), 1, 1, 1.0); let x0 = e.z.iter().rev().find(|q| q.1 == Z::Busca).map_or(0.0, |q| q.0.x + 10.0); if let Some(c) = &mut e.busca { c.clic(|t: &str| if t.is_empty() { 0.0 } else { g.ancho(&format!("{t}|"), 12.5, false) - g.ancho("|", 12.5, false) }, x - x0, may); } }
                    Some(Z::Sig) => buscar(e, true),
                    Some(Z::Ant) => buscar(e, false),
                    Some(Z::CierraBusca) => { e.busca = None; e.en_busca = false; e.nada = false; }
                    _ => {}
                }
                None
            });
            if capturar { SetCapture(h); SetTimer(Some(h), 2, 60, None); }
            if let Some(o) = orden { hacer(h, o); }
            rep();
        }
        WM_LBUTTONUP => {
            let z = zona();
            if ES.with_borrow_mut(|e| std::mem::replace(&mut e.arrastre, 0)) != 0 { let _ = ReleaseCapture(); let _ = KillTimer(Some(h), 2); rep(); }
            else { match z { Some(Z::Marco(b)) => marco::pulsar(h, b), Some(q @ (Z::Si | Z::No | Z::Cancelar)) => { responder(h, q); rep(); } _ => {} } }
        }
        WM_CHAR => if let Some(c) = char::from_u32(w.0 as u32) {
            if !c.is_control() {
                ES.with_borrow_mut(|e| {
                    if e.pregunta.is_some() { return; }
                    e.menu = None;
                    e.aviso.clear();
                    if e.en_busca { if let Some(b) = &mut e.busca { b.caracter(c); } e.anc = sel(e).0; e.cur = e.anc; buscar(e, true); } else { meter(e, &c.to_string()); }
                });
                titular(h);
                rep();
            }
        },
        WM_KEYDOWN => {
            let (ctrl, may, alt) = (GetKeyState(VK_CONTROL.0 as i32) < 0, GetKeyState(VK_SHIFT.0 as i32) < 0, GetKeyState(VK_MENU.0 as i32) < 0);
            let k = VIRTUAL_KEY(w.0 as u16);
            if ES.with_borrow(|e| e.pregunta.is_some()) {
                match k { VK_RETURN | VK_S | VK_G => responder(h, Z::Si), VK_N => responder(h, Z::No), VK_ESCAPE => responder(h, Z::Cancelar), _ => {} }
            } else if let Some(o) = ES.with_borrow_mut(|e| { e.aviso.clear(); tecla(e, k, ctrl && !alt, may) }) { hacer(h, o); }
            titular(h);
            rep();
        }
        WM_CLOSE => if ES.with_borrow(|e| e.cambiado) { con_permiso(h, Luego::Cerrar); rep(); } else { let _ = DestroyWindow(h); },
        crate::imprimir::WM_IMPRESO => { ES.with_borrow_mut(|e| e.aviso = match w.0 { 0 => "La impresora no terminó el trabajo.".into(), 1 => "Enviado a la impresora: 1 página".into(), n => format!("Enviado a la impresora: {n} páginas") }); rep(); }
        WM_DESTROY => { crate::imprimir::esperar(); PostQuitMessage(0); }
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
pub fn abrir(ruta: Option<&str>) {
    unsafe {
        let Some(h) = marco::crear(w!("LonghornBloc"), Some(wp), "Bloc de notas", 760.0, 560.0, false) else { return };
        ES.with_borrow_mut(|e| e.h = h);
        if let Some(p) = ruta.map(|p| p.trim().trim_matches('"')).filter(|p| !p.is_empty()) {
            let p = PathBuf::from(p);
            // como el de siempre: un nombre que no existe empieza un archivo nuevo con ese nombre
            if p.exists() { if let Err(t) = cargar(&p) { ES.with_borrow_mut(|e| e.aviso = t); } } else { ES.with_borrow_mut(|e| e.ruta = Some(p)); }
        }
        marco::poner_icono(h, |g| icono(g, 0.0, 0.0));
        titular(h);
        SetTimer(Some(h), 1, 530, None);
        marco::mostrar(h);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn texto(e: &E) -> String { e.l.iter().map(|l| l.iter().collect::<String>()).collect::<Vec<_>>().join("\n") }
    #[test]
    fn editar() {
        let mut e = E { ajuste: true, cols: 10, vis: 5, ..Default::default() };
        meter(&mut e, "hola mundo\nsegunda línea larga\n\nfin");
        assert_eq!(texto(&e), "hola mundo\nsegunda línea larga\n\nfin");
        assert_eq!(e.cur, (3, 3));
        // quitar a través de varias líneas y deshacerlo
        let f = cambiar(&mut e, (0, 4), (1, 7), " y", true);
        assert_eq!((texto(&e).as_str(), f), ("hola y línea larga\n\nfin", (0, 6)));
        deshacer(&mut e, false);
        assert_eq!(texto(&e), "hola mundo\nsegunda línea larga\n\nfin");
        deshacer(&mut e, true);
        assert_eq!(texto(&e), "hola y línea larga\n\nfin");
        deshacer(&mut e, false);
        // lo escrito seguido se deshace junto
        e.cur = (3, 3); e.anc = (3, 3);
        for c in "al".chars() { meter(&mut e, &c.to_string()); }
        assert_eq!(texto(&e).lines().last(), Some("final"));
        deshacer(&mut e, false);
        assert_eq!(texto(&e).lines().last(), Some("fin"));
        // renglones: se corta después del espacio y nunca se pierde una letra
        armar(&mut e);
        assert_eq!(e.filas, vec![(0, 0, 10), (1, 0, 8), (1, 8, 14), (1, 14, 19), (2, 0, 0), (3, 0, 3)]);
        assert_eq!(fila_de(&mut e, (1, 9)), 2);
        assert_eq!(en_fila(&mut e, 2, 2), (1, 10));
        assert_eq!(en_fila(&mut e, 1, 99), (1, 7));
        // subir y bajar conservan la columna
        e.cur = (1, 12); e.anc = e.cur;
        vertical(&mut e, 1, false);
        assert_eq!(e.cur, (1, 18));
        vertical(&mut e, 1, false);
        assert_eq!(e.cur, (2, 0));
        vertical(&mut e, 1, false);
        assert_eq!(e.cur, (3, 3));
        // buscar da la vuelta
        let mut c = Campo::default(); c.poner("LÍNEA"); e.busca = Some(c);
        buscar(&mut e, true);
        assert_eq!((e.anc, e.cur), ((1, 8), (1, 13)));
        buscar(&mut e, true);
        assert_eq!((e.anc, e.cur), ((1, 8), (1, 13)));
        assert_eq!(tomar(&e, (0, 5), (1, 7)), "mundo\nsegunda");
    }
    #[test]
    fn codificaciones() {
        assert_eq!(descifrar(b"hola\r\n"), ("hola\r\n".into(), Cod::Utf8));
        assert_eq!(descifrar(&[0xEF, 0xBB, 0xBF, b'a']), ("a".into(), Cod::Utf8Bom));
        assert_eq!(descifrar(&[0xFF, 0xFE, 0xF1, 0, b'a', 0]), ("ña".into(), Cod::Utf16));
        assert_eq!(descifrar(&[b'a', 0xF1, 0x80, 0x93]), ("añ€“".into(), Cod::Ansi));
        for c in [Cod::Utf8, Cod::Utf8Bom, Cod::Utf16, Cod::Utf16Be, Cod::Ansi] { let b = cifrar("año €5 “x”", c).unwrap(); assert_eq!(descifrar(&b).0, "año €5 “x”", "{c:?}"); }
        assert_eq!(cifrar("日本", Cod::Ansi), None);
        assert_eq!(casilla(&"a\tb".chars().collect::<Vec<_>>(), 0, 3), 5);
        assert_eq!(letra_en(&"a\tb".chars().collect::<Vec<_>>(), 0, 3, 4), 2);
    }
}
