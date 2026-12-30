//! Cursores propios para todo Windows. Se dibujan aquí mismo (no son los de Microsoft) y se anotan como un
//! esquema más del mouse. Antes se recuerda lo que había, para devolverlo al apagar esto o al quitar Longhorn.
use crate::{gfx::*, sistema::*, tema};
use std::f32::consts::TAU;
use windows::Win32::UI::WindowsAndMessaging::*;

const CLAVE: &str = "Control Panel\\Cursors";
const ANTES: &str = "cursores_antes.json";
/// El orden en que Windows anota un esquema.
const ORDEN: [&str; 17] = ["Arrow", "Help", "AppStarting", "Wait", "Crosshair", "IBeam", "NWPen", "No", "SizeNS", "SizeWE", "SizeNWSE", "SizeNESW", "SizeAll", "UpArrow", "Hand", "Pin", "Person"];
const TINTA: u32 = 0xFF14294A;
const CLARO: u32 = 0xFFFFFFFF;
const AZUL: u32 = 0xFF2A8BE6;

type Dib = fn(&G, f32);
/// Nombre en Windows, archivo, punta (en una cuadrícula de 32), cuadros si se mueve, y cómo se dibuja.
const LISTA: [(&str, &str, (f32, f32), usize, Dib); 14] = [
    ("Arrow", "flecha.cur", (1.0, 1.0), 0, flecha), ("Help", "ayuda.cur", (1.0, 1.0), 0, ayuda), ("AppStarting", "trabajando.ani", (1.0, 1.0), 18, trabajando), ("Wait", "espera.ani", (16.0, 16.0), 18, espera),
    ("Crosshair", "cruz.cur", (16.0, 16.0), 0, cruz), ("IBeam", "texto.cur", (16.0, 16.0), 0, texto), ("No", "no.cur", (16.0, 16.0), 0, prohibido),
    ("SizeNS", "alto.cur", (16.0, 16.0), 0, alto), ("SizeWE", "ancho.cur", (16.0, 16.0), 0, ancho), ("SizeNWSE", "diagonal1.cur", (16.0, 16.0), 0, diagonal1), ("SizeNESW", "diagonal2.cur", (16.0, 16.0), 0, diagonal2),
    ("SizeAll", "mover.cur", (16.0, 16.0), 0, mover), ("UpArrow", "arriba.cur", (16.0, 3.0), 0, arriba), ("Hand", "mano.cur", (10.0, 3.0), 0, mano),
];

fn mez(a: u32, b: u32, t: f32) -> u32 { (0..4).fold(0, |o, k| { let (x, y) = ((a >> (k * 8) & 255) as f32, (b >> (k * 8) & 255) as f32); o | ((x + (y - x) * t.clamp(0.0, 1.0)) as u32) << (k * 8) }) }
fn contorno(g: &G, p: &[(f32, f32)]) { for i in 0..p.len() { let (a, b) = (p[i], p[(i + 1) % p.len()]); g.linea(a.0, a.1, b.0, b.1, TINTA, 2.6); } }
/// Figura cerrada con su borde oscuro; el relleno baja de blanco a celeste muy claro.
fn figura(g: &G, p: &[(f32, f32)]) {
    contorno(g, p);
    let (y0, y1) = p.iter().fold((f32::MAX, f32::MIN), |m, q| (m.0.min(q.1), m.1.max(q.1)));
    for k in 0..12 {
        let (a, b) = (y0 + (y1 - y0) * k as f32 / 12.0, y0 + (y1 - y0) * (k + 1) as f32 / 12.0);
        g.recorte(Some(r(-4.0, a - 0.06, 72.0, b - a + 0.12)));
        g.poligono(p, mez(CLARO, 0xFFC9E0F8, k as f32 / 11.0));
    }
    g.recorte(None);
}
const FLECHA: [(f32, f32); 7] = [(2.0, 2.0), (2.0, 23.0), (7.0, 18.2), (10.6, 26.4), (14.2, 24.8), (10.7, 16.9), (17.6, 16.9)];
fn flecha(g: &G, _: f32) { figura(g, &FLECHA); }
fn ayuda(g: &G, _: f32) {
    flecha(g, 0.0);
    let a = r(14.0, 9.0, 17.0, 22.0);
    for k in 0..8 { let q = k as f32 / 8.0 * TAU; g.texto("?", r(a.x + q.cos() * 1.2, a.y + q.sin() * 1.2, a.w, a.h), 16.0, TINTA, true, Al::Cen); }
    g.texto("?", a, 16.0, CLARO, true, Al::Cen);
}
/// El aro de espera: una estela azul que da la vuelta.
fn aro(g: &G, cx: f32, cy: f32, rad: f32, gr: f32, fase: f32) {
    let a = r(cx - rad, cy - rad, rad * 2.0, rad * 2.0);
    g.aro(a, TINTA, gr + 2.4);
    g.aro(a, 0xFFE8F3FF, gr);
    let p = |q: f32| (cx + rad * (q * TAU).cos(), cy + rad * (q * TAU).sin());
    for i in (0..24).rev() {
        let u = i as f32 / 24.0;
        let (p1, p2) = (p(fase - u * 0.66), p(fase - (u + 1.0 / 24.0) * 0.66));
        g.linea(p1.0, p1.1, p2.0, p2.1, mez(AZUL, 0xFFE8F3FF, u.powf(0.85)), gr);
    }
}
fn espera(g: &G, f: f32) { aro(g, 16.0, 16.0, 9.2, 3.6, f); }
fn trabajando(g: &G, f: f32) { flecha(g, 0.0); aro(g, 23.0, 22.5, 5.4, 2.6, f); }
fn trazos(g: &G, v: &[(f32, f32, f32, f32)], gr: f32, c: u32) { for l in v { g.linea(l.0, l.1, l.2, l.3, TINTA, gr + 2.3); } for l in v { g.linea(l.0, l.1, l.2, l.3, c, gr); } }
fn cruz(g: &G, _: f32) {
    trazos(g, &[(16.0, 4.0, 16.0, 12.6), (16.0, 19.4, 16.0, 28.0), (4.0, 16.0, 12.6, 16.0), (19.4, 16.0, 28.0, 16.0)], 1.5, CLARO);
    g.elipse(r(14.5, 14.5, 3.0, 3.0), TINTA, TINTA);
    g.elipse(r(15.2, 15.2, 1.6, 1.6), CLARO, CLARO);
}
fn texto(g: &G, _: f32) { trazos(g, &[(16.0, 7.2, 16.0, 24.8), (12.6, 5.8, 15.0, 6.6), (17.0, 6.6, 19.4, 5.8), (12.6, 26.2, 15.0, 25.4), (17.0, 25.4, 19.4, 26.2)], 1.5, CLARO); }
fn prohibido(g: &G, _: f32) {
    let a = r(6.6, 6.6, 18.8, 18.8);
    g.aro(a, TINTA, 5.6);
    g.linea(9.6, 9.6, 22.4, 22.4, TINTA, 5.6);
    g.elipse(a, 0x50FFFFFF, 0x50FFFFFF);
    g.aro(a, 0xFFE2483A, 3.3);
    g.linea(9.6, 9.6, 22.4, 22.4, 0xFFE2483A, 3.3);
}
const DOBLE: [(f32, f32); 10] = [(3.6, 16.0), (10.0, 9.6), (10.0, 13.9), (22.0, 13.9), (22.0, 9.6), (28.4, 16.0), (22.0, 22.4), (22.0, 18.1), (10.0, 18.1), (10.0, 22.4)];
fn doble(g: &G, giros: &[f32]) {
    for q in giros { g.girar(16.0, 16.0, *q, |g| { contorno(g, &DOBLE); g.poligono(&DOBLE, TINTA); }); }
    for q in giros { g.girar(16.0, 16.0, *q, |g| g.poligono(&DOBLE, CLARO)); }
}
fn ancho(g: &G, _: f32) { doble(g, &[0.0]) }
fn alto(g: &G, _: f32) { doble(g, &[90.0]) }
fn diagonal1(g: &G, _: f32) { doble(g, &[45.0]) }
fn diagonal2(g: &G, _: f32) { doble(g, &[-45.0]) }
fn mover(g: &G, _: f32) {
    // cuatro puntas más finas, para que no se junten en un rombo
    const P: [(f32, f32); 10] = [(3.6, 16.0), (8.8, 10.9), (8.8, 14.2), (23.2, 14.2), (23.2, 10.9), (28.4, 16.0), (23.2, 21.1), (23.2, 17.8), (8.8, 17.8), (8.8, 21.1)];
    for q in [0.0, 90.0] { g.girar(16.0, 16.0, q, |g| { contorno(g, &P); g.poligono(&P, TINTA); }); }
    for q in [0.0, 90.0] { g.girar(16.0, 16.0, q, |g| g.poligono(&P, CLARO)); }
}
fn arriba(g: &G, _: f32) { figura(g, &[(16.0, 3.6), (22.6, 10.6), (18.2, 10.6), (18.2, 27.6), (13.8, 27.6), (13.8, 10.6), (9.4, 10.6)]); }
fn mano(g: &G, _: f32) {
    // el índice, los otros tres dedos y el pulgar
    let dedos = [(10.6, 4.8, 10.6, 16.0, 4.2), (15.1, 11.4, 15.1, 17.0, 4.0), (19.3, 12.4, 19.3, 18.0, 4.0), (23.3, 13.8, 23.3, 19.0, 3.8), (5.6, 16.6, 9.6, 21.6, 4.2)];
    const PALMA: [(f32, f32); 6] = [(8.5, 15.2), (25.2, 15.6), (25.2, 22.8), (22.4, 27.6), (11.6, 27.6), (8.5, 23.2)];
    for d in dedos { g.linea(d.0, d.1, d.2, d.3, TINTA, d.4 + 2.5); }
    contorno(g, &PALMA);
    g.poligono(&PALMA, TINTA);
    for d in dedos { g.linea(d.0, d.1, d.2, d.3, CLARO, d.4); }
    g.poligono(&PALMA, CLARO);
    for l in [(12.85, 12.8, 16.8), (17.2, 13.6, 17.4), (21.3, 14.6, 18.0)] { g.linea(l.0, l.1, l.0, l.2, TINTA, 0.9); }
}

/// Un tamaño del cursor, con su sombra suave: píxeles premultiplicados.
fn imagen(n: i32, d: &dyn Fn(&G)) -> Vec<u32> {
    let mut px = vec![0u32; (n * n) as usize];
    { let g = G::en_memoria(px.as_mut_ptr(), n, n, n as f32 / 32.0); d(&g); let _ = g.lienzo(); }
    let k = n as f32 / 32.0;
    let (dx, dy, rad) = ((0.8 * k).round() as i32, (1.4 * k).round() as i32, ((1.0 * k).round() as i32).max(1));
    let mut a: Vec<f32> = px.iter().map(|p| (p >> 24) as f32 / 255.0).collect();
    // dos pasadas de promedio en cada sentido dan un borde blando
    for paso in 0..4 {
        let o = a.clone();
        for y in 0..n { for x in 0..n {
            let (mut s, mut c) = (0.0, 0.0);
            for j in -rad..=rad { let (u, v) = if paso % 2 == 0 { (x + j, y) } else { (x, y + j) }; if u >= 0 && v >= 0 && u < n && v < n { s += o[(v * n + u) as usize]; } c += 1.0; }
            a[(y * n + x) as usize] = s / c;
        } }
    }
    for y in 0..n { for x in 0..n {
        let (u, v) = (x - dx, y - dy);
        let s = if u >= 0 && v >= 0 { a[(v * n + u) as usize] * 0.40 } else { 0.0 };
        let p = &mut px[(y * n + x) as usize];
        let propio = (*p >> 24) as f32 / 255.0;
        *p = (*p & 0x00FF_FFFF) | (((propio + s * (1.0 - propio)) * 255.0).round() as u32) << 24;
    } }
    px
}
/// Archivo .cur con varios tamaños: Windows elige el que calza con la escala de la pantalla.
fn archivo(punta: (f32, f32), tams: &[i32], d: &dyn Fn(&G)) -> Vec<u8> {
    let mut cab = vec![0u8, 0, 2, 0, tams.len() as u8, 0];
    let mut cuerpo = vec![];
    let mut desde = 6 + 16 * tams.len();
    for &t in tams {
        let px = imagen(t, d);
        let fila = ((t + 31) / 32 * 4) as usize;
        let mut b = Vec::with_capacity(40 + (t * t * 4) as usize + fila * t as usize);
        b.extend(40u32.to_le_bytes()); b.extend(t.to_le_bytes()); b.extend((t * 2).to_le_bytes()); b.extend(1u16.to_le_bytes()); b.extend(32u16.to_le_bytes()); b.extend([0u8; 24]);
        let mut mascara = vec![0u8; fila * t as usize];
        // de abajo hacia arriba, y con el color sin premultiplicar
        for y in (0..t).rev() { for x in 0..t {
            let p = px[(y * t + x) as usize];
            let a = p >> 24;
            let f = |c: u32| if a == 0 { 0 } else { (c * 255 / a).min(255) };
            b.extend((a << 24 | f(p >> 16 & 255) << 16 | f(p >> 8 & 255) << 8 | f(p & 255)).to_le_bytes());
            if a == 0 { mascara[(t - 1 - y) as usize * fila + (x / 8) as usize] |= 0x80 >> (x % 8); }
        } }
        b.extend(mascara);
        let k = t as f32 / 32.0;
        cab.extend([t as u8, t as u8, 0, 0]);
        cab.extend(((punta.0 * k) as u16).to_le_bytes()); cab.extend(((punta.1 * k) as u16).to_le_bytes());
        cab.extend((b.len() as u32).to_le_bytes()); cab.extend((desde as u32).to_le_bytes());
        desde += b.len();
        cuerpo.extend(b);
    }
    cab.extend(cuerpo);
    cab
}
/// Archivo .ani: los cuadros de la vuelta, uno cada veinteavo de segundo.
fn animado(punta: (f32, f32), cuadros: usize, d: Dib) -> Vec<u8> {
    let mut fram = b"fram".to_vec();
    for i in 0..cuadros {
        let c = archivo(punta, &[32, 48, 64], &|g| d(g, i as f32 / cuadros as f32));
        fram.extend(b"icon"); fram.extend((c.len() as u32).to_le_bytes()); fram.extend(&c);
        if c.len() % 2 == 1 { fram.push(0); }
    }
    let mut o = b"ACONanih".to_vec();
    o.extend(36u32.to_le_bytes());
    for v in [36u32, cuadros as u32, cuadros as u32, 0, 0, 0, 0, 3, 1] { o.extend(v.to_le_bytes()); }
    o.extend(b"LIST"); o.extend((fram.len() as u32).to_le_bytes()); o.extend(fram);
    let mut r = b"RIFF".to_vec();
    r.extend((o.len() as u32).to_le_bytes()); r.extend(o);
    r
}
fn dir() -> std::path::PathBuf { carpeta().join("cursores") }
fn generar() -> bool {
    if std::fs::create_dir_all(dir()).is_err() { return false; }
    let ok = tema::crudo(|| LISTA.iter().all(|c| std::fs::write(dir().join(c.1), if c.3 > 0 { animado(c.2, c.3, c.4) } else { archivo(c.2, &[32, 48, 64, 96], &|g| (c.4)(g, 0.0)) }).is_ok()));
    if ok { guardar("cursores_version.txt", env!("CARGO_PKG_VERSION")); }
    ok
}
fn avisar() { unsafe { let _ = SystemParametersInfoW(SPI_SETCURSORS, 0, None, SPIF_SENDCHANGE); } }

pub fn activo() -> bool { leer("cursores.txt").as_deref() == Some("1") }
pub fn poner(si: bool) {
    if si {
        if !generar() { return; }
        let mut claves: Vec<(String, String)> = ORDEN.iter().map(|n| (CLAVE.to_string(), n.to_string())).collect();
        claves.extend([(CLAVE.to_string(), String::new()), (CLAVE.to_string(), "Scheme Source".to_string())]);
        reg_recordar(ANTES, &claves);
        let ruta = |n: &str| LISTA.iter().find(|c| c.0 == n).map(|c| dir().join(c.1).to_string_lossy().into_owned());
        // un esquema con nombre: así figura en el panel del mouse; lo que no dibujamos queda como estaba
        let esquema: Vec<String> = ORDEN.iter().map(|n| ruta(n).or_else(|| reg_leer(CLAVE, n)).unwrap_or_default()).collect();
        reg_poner(&format!("{CLAVE}\\Schemes"), "Longhorn", &esquema.join(","), true);
        for c in LISTA { if let Some(p) = ruta(c.0) { reg_poner(CLAVE, c.0, &p, true); } }
        reg_poner(CLAVE, "", "Longhorn", false);
        reg_poner_num(CLAVE, "Scheme Source", 1);
        guardar("cursores.txt", "1");
        avisar();
    } else {
        devolver();
    }
}
/// Vuelven los cursores que había. No hace nada si nunca se cambiaron.
pub fn devolver() {
    borrar("cursores.txt");
    if !reg_devolver(ANTES) { return; }
    reg_quitar(&format!("{CLAVE}\\Schemes"), "Longhorn");
    avisar();
}
/// Una versión nueva puede traer otros dibujos: se rehacen sin tocar nada más.
pub fn al_dia() {
    if !activo() || leer("cursores_version.txt").as_deref() == Some(env!("CARGO_PKG_VERSION")) { return; }
    std::thread::spawn(|| { if generar() { avisar(); } });
}

/// Solo para pruebas: todos los cursores en una lámina (BGRA sin cabecera) y los archivos en la misma carpeta.
#[cfg(feature = "volcar")]
pub fn volcar(ruta: &str) {
    const N: i32 = 96;
    let (cols, w, h) = (7i32, 7 * 140 + 10, 6 * 110 + 10);
    let mut hoja = vec![0u32; (w * h) as usize];
    for y in 0..h { for x in 0..w { hoja[(y * w + x) as usize] = match y * 3 / h { 0 => 0xFFFFFFFF, 1 => 0xFF4A7FBF, _ => 0xFF10141C }; } }
    let poner = |hoja: &mut Vec<u32>, px: &[u32], n: i32, x0: i32, y0: i32| for y in 0..n { for x in 0..n {
        let (s, d) = (px[(y * n + x) as usize], &mut hoja[((y0 + y) * w + x0 + x) as usize]);
        let a = 255 - (s >> 24);
        let c = |k: u32| ((s >> k & 255) + (*d >> k & 255) * a / 255).min(255) << k;
        *d = 0xFF00_0000 | c(16) | c(8) | c(0);
    } };
    tema::crudo(|| for fila in 0..3 { for (i, c) in LISTA.iter().enumerate() {
        let (x0, y0) = (10 + (i as i32 % cols) * 140, 10 + fila * (h / 3) + (i as i32 / cols) * 110);
        let px = imagen(N, &|g| (c.4)(g, 0.3));
        poner(&mut hoja, &px, N, x0, y0);
        // al lado, el tamaño normal
        let ch = imagen(32, &|g| (c.4)(g, 0.3));
        poner(&mut hoja, &ch, 32, x0 + 100, y0 + 4);
    } });
    let b: Vec<u8> = hoja.iter().flat_map(|p| p.to_le_bytes()).collect();
    let _ = std::fs::write(ruta, b);
    let d = std::path::Path::new(ruta).with_extension("");
    let _ = std::fs::create_dir_all(&d);
    tema::crudo(|| for c in LISTA { let _ = std::fs::write(d.join(c.1), if c.3 > 0 { animado(c.2, c.3, c.4) } else { archivo(c.2, &[32, 48, 64, 96], &|g| (c.4)(g, 0.0)) }); });
    eprintln!("{w}x{h}");
}
