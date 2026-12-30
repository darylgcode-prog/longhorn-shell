//! Reproductor Longhorn: muestra y maneja lo que esté sonando en cualquier programa (Spotify, el navegador…), con pieles
//! propias al estilo de los reproductores de la época de XP, o con las pieles de Windows Media Player (.wmz) que el
//! usuario agregue. No abre archivos: para eso está el visor.
use crate::{gfx::*, marco::{self, Boton}, medios::{self, Orden}, ops, sistema::*, tema, wmz};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::time::Instant;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const W: f32 = 452.0;
const H: f32 = 270.0;
const BARRAS: usize = 26;
/// La línea de los botones grandes.
const CY: f32 = 217.0;

/// Una piel: los colores del cuerpo, de la pantalla, de las luces y de los botones. Todas son diseños propios.
struct Piel { nombre: &'static str, cuerpo: (u32, u32), borde: u32, titulo: u32, pant: (u32, u32), letra: u32, tenue: u32, luz: (u32, u32), boton: (u32, u32), glifo: u32 }
const PIELES: [Piel; 4] = [
    Piel { nombre: "Laguna", cuerpo: (0xFF6FA8EE, 0xFF1C4FA6), borde: 0xFF0E2F6E, titulo: 0xFFFFFFFF, pant: (0xFF061A12, 0xFF0D2E22), letra: 0xFFA8F5B4, tenue: 0xFF5FB07A, luz: (0xFF9CF27A, 0xFF2FA83A), boton: (0xFFF4F9FF, 0xFFA9C6EE), glifo: 0xFF123E8E },
    Piel { nombre: "Plata", cuerpo: (0xFFEDF0F4, 0xFF9AA4B2), borde: 0xFF5A6472, titulo: 0xFF1E2A3A, pant: (0xFF0C1622, 0xFF18283A), letra: 0xFF9FE4FF, tenue: 0xFF5E9CBE, luz: (0xFFFFC24A, 0xFFE8741A), boton: (0xFFFFFFFF, 0xFFC3CAD4), glifo: 0xFF2A3646 },
    Piel { nombre: "Oliva", cuerpo: (0xFFC2CC8E, 0xFF6C7A3A), borde: 0xFF3E4A1C, titulo: 0xFFFFFFFF, pant: (0xFF1A1608, 0xFF2C2610), letra: 0xFFFFD27A, tenue: 0xFFB08A3E, luz: (0xFFFFDC6A, 0xFFE89A1A), boton: (0xFFF8F6E4, 0xFFC9C79A), glifo: 0xFF4A5420 },
    Piel { nombre: "Vidrio", cuerpo: (0xC8245080, 0xE0071628), borde: 0x90A6E0FF, titulo: 0xFFFFFFFF, pant: (0xA0020812, 0x800A2038), letra: 0xFFFFFFFF, tenue: 0xFF9CCDEB, luz: (0xFF8FD8FF, 0xFF2E8FD0), boton: (0x58FFFFFF, 0x24FFFFFF), glifo: 0xFFFFFFFF },
];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Z { Marco(Boton), Ant, Pausa, Sig, Avance, Vol, Mudo, Piel, Fijar, Spotify }

#[derive(Default)]
struct E {
    h: HWND, z: Vec<(R, Z)>, sobre: Option<Z>, pulsa: Option<Z>, piel: usize, fija: bool,
    /// las luces: cuánto mide cada barra, y la rayita que queda arriba un momento
    barras: [f32; BARRAS], topes: [f32; BARRAS], fase: f32,
    vol: Option<(f32, bool)>, vol_leido: Option<Instant>, /** en las pruebas no se toca el volumen de verdad */ falso: (f32, bool),
    /// lo que se arrastra (volumen o avance), y hasta dónde va el avance
    lleva: Option<Z>, hasta: f32,
    aviso: (String, Option<Instant>), nace: Option<Instant>, spotify: bool, ritmo: u32,
    /// la piel de Windows Media Player en uso (y su archivo en la carpeta de pieles), a qué tamaño se muestra, por
    /// dónde se tomó la ventana para arrastrarla, y lo último que se dibujó
    wmz: Option<wmz::Piel>, archivo: String, k: f32, agarre: Option<(i32, i32)>, firma: u64,
}
thread_local! {
    static ES: RefCell<E> = RefCell::default();
    /// Estos se consultan mientras `ES` puede estar prestado: si la ventana es la de una piel de Windows Media Player
    /// (va sin marco y con transparencia), y si se está cambiando una ventana por la otra.
    static EN_WMZ: Cell<bool> = const { Cell::new(false) };
    static CAMBIA: Cell<bool> = const { Cell::new(false) };
}
/// Mensaje propio: hay que cambiar la ventana por una del otro tipo.
const CAMBIAR: u32 = WM_APP + 1;

fn reloj(s: f32) -> String { let s = s.max(0.0) as u32; format!("{}:{:02}", s / 60, s % 60) }
fn vol(e: &E) -> Option<(f32, bool)> { if medios::falsa() { Some(e.falso) } else { e.vol } }
fn poner_vol(e: &mut E, x: f32) {
    let x = x.clamp(0.0, 1.0);
    if medios::falsa() { e.falso = (x, false); } else { medios::poner_volumen(x); e.vol = medios::volumen(); }
}
fn mudo(e: &mut E) { if medios::falsa() { e.falso.1 = !e.falso.1; } else if let Some((_, m)) = e.vol { medios::silenciar(!m); e.vol = medios::volumen(); } }
/// Lo que se recuerda: la piel propia y si queda encima; el archivo de la piel de Windows Media Player; su tamaño.
fn anotar(e: &E) { guardar("musica.txt", &format!("{} {}\n{}\n{}", e.piel, e.fija as u8, e.archivo, (e.k * 100.0).round() as i32)); }
fn elegir_piel(e: &mut E, n: usize) {
    e.piel = n % PIELES.len();
    e.aviso = (format!("Piel: {}", PIELES[e.piel].nombre), Some(Instant::now()));
    anotar(e);
}
fn fijar(e: &mut E) {
    e.fija = !e.fija;
    e.aviso = (if e.fija { "Siempre a la vista" } else { "Ya no queda encima de las demás" }.into(), Some(Instant::now()));
    anotar(e);
    if !marco::quieta() { unsafe { let _ = SetWindowPos(e.h, Some(if e.fija { HWND_TOPMOST } else { HWND_NOTOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } }
}
/// ¿Hay algún programa que atienda «spotify:»?
fn hay_spotify() -> bool {
    use windows::Win32::UI::Shell::{AssocQueryStringW, ASSOCF_NONE, ASSOCSTR_FRIENDLYAPPNAME};
    let mut n = 0u32;
    unsafe { AssocQueryStringW(ASSOCF_NONE, ASSOCSTR_FRIENDLYAPPNAME, w!("spotify"), None, None, &mut n).is_ok() && n > 1 }
}

/// Las luces siguen al volumen de lo que suena: suben de golpe y bajan de a poco. Devuelve si algo se mueve todavía.
fn latir(e: &mut E) -> bool {
    let (l, d) = if !medios::sonando() { (0.0, 0.0) } else if medios::falsa() {
        let t = e.nace.map_or(0.0, |t| t.elapsed().as_secs_f32());
        (0.4 + 0.4 * (t * 5.1).sin().abs(), 0.4 + 0.4 * (t * 4.3).cos().abs())
    } else { medios::pico().unwrap_or((0.0, 0.0)) };
    e.fase += 0.21;
    let mut vivo = false;
    for i in 0..BARRAS {
        let x = i as f32 / (BARRAS - 1) as f32;
        // de un lado al otro pasa del canal izquierdo al derecho; hacia la derecha las barras son más bajas
        let base = (l * (1.0 - x) + d * x).powf(0.7) * (1.0 - 0.45 * x);
        let onda = 0.62 + 0.38 * (e.fase * (0.9 + (i * 7 % 5) as f32 * 0.37) + i as f32 * 1.7).sin();
        let meta = (base * onda * 1.25).min(1.0);
        let b = e.barras[i];
        e.barras[i] = if meta > b { b + (meta - b) * 0.6 } else { (b - 0.045).max(meta) };
        e.topes[i] = if e.barras[i] >= e.topes[i] { e.barras[i] } else { (e.topes[i] - 0.012).max(e.barras[i]) };
        vivo |= e.topes[i] > 0.004;
    }
    vivo
}

pub fn icono(g: &G, x: f32, y: f32) {
    g.redondo(r(x + 1.0, y + 1.0, 20.0, 20.0), 5.0, 0xFF7FC4FF, 0xFF1F5FC8);
    g.borde(r(x + 1.0, y + 1.0, 20.0, 20.0), 5.0, 0xFF0E3A8E);
    g.elipse(r(x + 4.6, y + 12.6, 5.6, 4.6), 0xFFFFFFFF, 0xFFFFFFFF);
    g.elipse(r(x + 11.4, y + 11.0, 5.6, 4.6), 0xFFFFFFFF, 0xFFFFFFFF);
    g.linea(x + 9.5, y + 14.8, x + 9.5, y + 6.6, 0xFFFFFFFF, 1.5);
    g.linea(x + 16.3, y + 13.2, x + 16.3, y + 5.0, 0xFFFFFFFF, 1.5);
    g.linea(x + 9.5, y + 6.6, x + 16.3, y + 5.0, 0xFFFFFFFF, 2.2);
}
fn dibujar(e: &mut E, g: &G, w: f32, a: f32) {
    let p = &PIELES[e.piel];
    let m = medios::musica();
    let sobre = e.sobre;
    let mut z: Vec<(R, Z)> = vec![];
    // cuerpo
    g.grad(r(0.0, 0.0, w, a), p.cuerpo.0, p.cuerpo.1);
    g.grad(r(0.0, 0.0, w, a * 0.42), 0x40FFFFFF, 0x00FFFFFF);
    g.borde(r(1.0, 1.0, w - 2.0, a - 2.0), 8.0, 0x48FFFFFF);
    // título
    icono(g, 9.0, 6.0);
    g.texto_v("Reproductor Longhorn", r(38.0, 0.0, w - 130.0, marco::TIT), 13.0, p.titulo, true, Al::Izq);
    for (i, q) in [Boton::Cerrar, Boton::Minimizar].into_iter().enumerate() {
        let b = r(w - 42.0 - i as f32 * 34.0, 0.0, 34.0, marco::TIT);
        let (cx, cy, s) = (b.x + 17.0, 17.0, sobre == Some(Z::Marco(q)));
        let c = r(cx - 10.0, cy - 10.0, 20.0, 20.0);
        let rojo = s && i == 0;
        g.elipse(c, if rojo { 0xFFFF9A7A } else if s { 0xFFFFFFFF } else { p.boton.0 }, if rojo { 0xFFD03A1A } else { p.boton.1 });
        g.aro(c, p.borde, 1.0);
        let t = if rojo { 0xFFFFFFFF } else if s { 0xFF1E2A3A } else { p.glifo };
        if i == 0 { g.linea(cx - 3.6, cy - 3.6, cx + 3.6, cy + 3.6, t, 1.7); g.linea(cx + 3.6, cy - 3.6, cx - 3.6, cy + 3.6, t, 1.7); } else { g.linea(cx - 4.0, cy + 3.5, cx + 4.0, cy + 3.5, t, 1.8); }
        z.push((b, Z::Marco(q)));
    }
    // pantalla
    let d = r(14.0, 42.0, w - 28.0, 124.0);
    g.redondo(r(d.x - 1.0, d.y - 1.0, d.w + 2.0, d.h + 2.5), 9.0, 0x60000000, 0x30FFFFFF);
    g.redondo(d, 8.0, p.pant.0, p.pant.1);
    g.borde(d, 8.0, 0x70000000);
    let t = r(d.x + 10.0, d.y + 10.0, 84.0, 84.0);
    match m.as_ref().and_then(|m| m.tapa.clone()) {
        Some(i) => { g.redondo(t, 4.0, 0x50000000, 0x50000000); let q = g.encajar(&i, t); g.borde(q, 2.0, 0x60FFFFFF); }
        // sin carátula: un disco
        None => {
            g.elipse(t.meter(3.0), 0xFF34343C, 0xFF09090C);
            for k in [13.0, 20.0, 27.0] { g.aro(t.meter(k), 0x30FFFFFF, 0.8); }
            g.elipse(t.meter(31.0), p.luz.0, p.luz.1);
            g.elipse(t.meter(39.5), 0xFF09090C, 0xFF09090C);
        }
    }
    let x0 = t.x + t.w + 12.0;
    let tw = d.x + d.w - 10.0 - x0;
    let (titulo, artista) = match &m { Some(m) => (m.titulo.clone(), m.artista.clone()), None => ("Nada suena por ahora".to_string(), "Pon música en Spotify, en el navegador o donde quieras".to_string()) };
    // el título largo pasa de derecha a izquierda, como en los letreros
    let ta = r(x0, d.y + 8.0, tw, 22.0);
    let an = g.ancho(&titulo, 15.0, true);
    g.recorte(Some(ta));
    if an > tw {
        let largo = an + 56.0;
        let o = (e.nace.map_or(0.0, |t| t.elapsed().as_secs_f32()) * 26.0) % largo;
        for k in [0.0, largo] { g.texto(&titulo, r(x0 - o + k, ta.y, an + 20.0, ta.h), 15.0, p.letra, true, Al::Izq); }
    } else { g.texto(&titulo, ta, 15.0, p.letra, true, Al::Izq); }
    g.recorte(None);
    g.texto_v(&artista, r(x0, d.y + 31.0, tw, 18.0), 12.5, p.letra, false, Al::Izq);
    let aviso = e.aviso.1.filter(|t| t.elapsed().as_millis() < 1800).map(|_| e.aviso.0.clone());
    let tercera = aviso.or_else(|| m.as_ref().filter(|m| !m.app.is_empty()).map(|m| format!("{} en {}", if m.sonando { "Suena" } else { "En pausa" }, m.app))).unwrap_or_default();
    g.texto_v(&tercera, r(x0, d.y + 50.0, tw, 16.0), 11.5, p.tenue, false, Al::Izq);
    // luces, o el botón para abrir Spotify cuando no hay nada
    let v = r(x0, d.y + 70.0, tw, 24.0);
    if m.is_none() && e.spotify {
        let b = r(x0, v.y, 128.0, 24.0);
        if sobre == Some(Z::Spotify) { g.redondo(b, 12.0, p.luz.0, p.luz.1); }
        g.borde(b, 12.0, p.letra);
        g.texto("Abrir Spotify", b, 12.0, if sobre == Some(Z::Spotify) { 0xFF08120A } else { p.letra }, true, Al::Cen);
        z.push((b, Z::Spotify));
    } else {
        let an = (v.w - (BARRAS - 1) as f32 * 2.0) / BARRAS as f32;
        for i in 0..BARRAS {
            let x = v.x + i as f32 * (an + 2.0);
            let al = (e.barras[i] * v.h).max(1.5);
            g.grad(r(x, v.y + v.h - al, an, al), p.luz.0, p.luz.1);
            let tp = e.topes[i] * v.h;
            if tp > 2.5 { g.rect(r(x, v.y + v.h - tp - 1.5, an, 1.5), p.letra); }
        }
    }
    // avance
    let (va, dura) = m.as_ref().map_or((0.0, 0.0), |m| (m.ahora(), m.dura));
    let frac = if e.lleva == Some(Z::Avance) { e.hasta } else if dura > 0.0 { (va / dura).clamp(0.0, 1.0) } else { 0.0 };
    let py = d.y + 104.0;
    let nada = "–:––".to_string();
    g.texto_v(&if dura > 0.0 { reloj(frac * dura) } else if m.is_some() { reloj(va) } else { nada.clone() }, r(d.x + 10.0, py - 6.0, 40.0, 20.0), 11.5, p.letra, false, Al::Izq);
    g.texto_v(&if dura > 0.0 { reloj(dura) } else { nada }, r(d.x + d.w - 50.0, py - 6.0, 40.0, 20.0), 11.5, p.letra, false, Al::Der);
    let b = r(d.x + 52.0, py, d.w - 104.0, 8.0);
    g.redondo(b, 4.0, 0x90000000, 0x50000000);
    g.borde(b, 4.0, 0x40FFFFFF);
    if frac > 0.0 { g.redondo(r(b.x + 1.0, b.y + 1.0, ((b.w - 2.0) * frac).max(4.0), b.h - 2.0), 3.0, p.luz.0, p.luz.1); }
    if dura > 0.0 {
        let k = r(b.x + b.w * frac - 6.5, b.y - 2.5, 13.0, 13.0);
        g.elipse(k, 0xFFFFFFFF, p.boton.1 | 0xFF000000);
        g.aro(k, 0xC0000000, 1.0);
        z.push((r(b.x - 6.0, b.y - 8.0, b.w + 12.0, 24.0), Z::Avance));
    }
    // anterior, reproducir o pausar, siguiente
    for (cx, dm, q) in [(40.0, 38.0, Z::Ant), (97.0, 56.0, Z::Pausa), (154.0, 38.0, Z::Sig)] {
        let c = r(cx - dm / 2.0, CY - dm / 2.0, dm, dm);
        let (s, ap) = (sobre == Some(q), e.pulsa == Some(q));
        g.elipse(r(c.x - 1.0, c.y + 1.0, dm + 2.0, dm + 2.0), 0x48000000, 0x48000000);
        g.elipse(c, if ap { p.boton.1 } else { p.boton.0 }, p.boton.1);
        g.elipse(r(c.x + dm * 0.15, c.y + dm * 0.06, dm * 0.7, dm * 0.44), if s { 0xC0FFFFFF } else { 0x70FFFFFF }, 0x00FFFFFF);
        g.aro(c, p.borde, 1.3);
        match q {
            Z::Pausa if m.as_ref().is_some_and(|m| m.sonando) => for dx in [-7.0, 2.5] { g.redondo(r(cx + dx, CY - 9.0, 4.5, 18.0), 1.0, p.glifo, p.glifo); },
            Z::Pausa => g.poligono(&[(cx - 6.0, CY - 10.5), (cx - 6.0, CY + 10.5), (cx + 11.0, CY)], p.glifo),
            Z::Ant => { g.rect(r(cx - 8.0, CY - 6.5, 2.4, 13.0), p.glifo); g.poligono(&[(cx + 7.0, CY - 6.5), (cx + 7.0, CY + 6.5), (cx - 4.5, CY)], p.glifo); }
            _ => { g.rect(r(cx + 5.6, CY - 6.5, 2.4, 13.0), p.glifo); g.poligono(&[(cx - 7.0, CY - 6.5), (cx - 7.0, CY + 6.5), (cx + 4.5, CY)], p.glifo); }
        }
        z.push((c, q));
    }
    // volumen
    let vv = vol(e);
    let ic = r(190.0, CY - 13.0, 28.0, 26.0);
    if sobre == Some(Z::Mudo) { g.redondo(ic, 6.0, 0x48FFFFFF, 0x20FFFFFF); }
    let (sx, tinta) = (ic.x + 5.0, p.titulo);
    g.poligono(&[(sx, CY - 3.0), (sx + 4.0, CY - 3.0), (sx + 9.0, CY - 7.5), (sx + 9.0, CY + 7.5), (sx + 4.0, CY + 3.0), (sx, CY + 3.0)], tinta);
    match vv {
        Some((x, false)) => {
            g.curva([sx + 11.5, CY - 4.0, sx + 14.0, CY - 1.5, sx + 14.0, CY + 1.5, sx + 11.5, CY + 4.0], tinta, 1.4);
            if x > 0.5 { g.curva([sx + 14.5, CY - 7.0, sx + 18.5, CY - 2.5, sx + 18.5, CY + 2.5, sx + 14.5, CY + 7.0], tinta, 1.4); }
        }
        _ => { g.linea(sx + 12.0, CY - 4.0, sx + 19.0, CY + 4.0, tinta, 1.6); g.linea(sx + 19.0, CY - 4.0, sx + 12.0, CY + 4.0, tinta, 1.6); }
    }
    z.push((ic, Z::Mudo));
    let b = r(226.0, CY - 3.5, w - 226.0 - 112.0, 7.0);
    g.redondo(b, 3.5, 0x90000000, 0x50000000);
    g.borde(b, 3.5, 0x40FFFFFF);
    if let Some((x, mu)) = vv {
        let x = if mu { 0.0 } else { x };
        if x > 0.0 { g.redondo(r(b.x + 1.0, b.y + 1.0, ((b.w - 2.0) * x).max(4.0), b.h - 2.0), 2.5, p.luz.0, p.luz.1); }
        let k = r(b.x + b.w * x - 7.5, CY - 7.5, 15.0, 15.0);
        g.elipse(k, 0xFFFFFFFF, p.boton.1 | 0xFF000000);
        g.aro(k, p.borde, 1.1);
        z.push((r(b.x - 6.0, CY - 13.0, b.w + 12.0, 26.0), Z::Vol));
    }
    // cambiar la piel y dejarlo siempre a la vista
    let bp = r(w - 100.0, CY - 13.0, 52.0, 26.0);
    g.redondo(bp, 13.0, p.boton.0, p.boton.1);
    if sobre == Some(Z::Piel) { g.redondo(bp, 13.0, 0x50FFFFFF, 0x18FFFFFF); }
    g.borde(bp, 13.0, p.borde);
    g.texto("Piel", bp, 11.5, p.glifo, true, Al::Cen);
    z.push((bp, Z::Piel));
    let bf = r(w - 42.0, CY - 13.0, 28.0, 26.0);
    g.redondo(bf, 13.0, if e.fija { p.luz.0 } else { p.boton.0 }, if e.fija { p.luz.1 } else { p.boton.1 });
    if sobre == Some(Z::Fijar) { g.redondo(bf, 13.0, 0x50FFFFFF, 0x18FFFFFF); }
    g.borde(bf, 13.0, p.borde);
    let (fx, ft) = (bf.x + 14.0, if e.fija { 0xFF14200A } else { p.glifo });
    g.redondo(r(fx - 4.0, CY - 8.0, 8.0, 5.0), 1.5, ft, ft);
    g.rect(r(fx - 2.0, CY - 3.5, 4.0, 4.5), ft);
    g.linea(fx - 5.0, CY + 1.5, fx + 5.0, CY + 1.5, ft, 1.7);
    g.linea(fx, CY + 2.0, fx, CY + 8.0, ft, 1.3);
    z.push((bf, Z::Fijar));
    e.z = z;
}
fn pulsar(h: HWND, q: Z) {
    match q {
        Z::Marco(b) => unsafe { marco::pulsar(h, b) },
        Z::Ant => medios::mandar(Orden::Anterior),
        Z::Pausa => medios::mandar(Orden::Pausa),
        Z::Sig => medios::mandar(Orden::Siguiente),
        Z::Mudo => ES.with_borrow_mut(mudo),
        Z::Piel => unsafe { menu(h) },
        Z::Fijar => ES.with_borrow_mut(fijar),
        Z::Spotify => crate::sistema::abrir("spotify:", ""),
        Z::Avance | Z::Vol => {}
    }
}
unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_DESTROY => { if !CAMBIA.get() { PostQuitMessage(0); } return LRESULT(0); }
        CAMBIAR => { rehacer(h); return LRESULT(0); }
        // una piel soltada encima
        WM_DROPFILES => {
            use windows::Win32::UI::Shell::{DragFinish, DragQueryFileW, HDROP};
            let (d, mut b) = (HDROP(w.0 as _), [0u16; 1024]);
            let n = DragQueryFileW(d, 0, Some(&mut b)) as usize;
            DragFinish(d);
            if n > 0 { recibir(h, Path::new(&String::from_utf16_lossy(&b[..n]))); }
            return LRESULT(0);
        }
        _ => {}
    }
    if EN_WMZ.get() { return wp_z(h, m, w, l); }
    if let Some(r) = marco::atender(h, m, w, l, (W, H)) { return r; }
    let zona = || { let (x, y) = raton(l, escala()); ES.with_borrow(|e| e.z.iter().rev().find(|z| z.0.contiene(x, y)).map(|z| z.1)) };
    let rep = || { let _ = InvalidateRect(Some(h), None, false); };
    // por dónde va el mouse a lo largo de una barra, de 0 a 1
    let parte = |q: Z| { let (x, _) = raton(l, escala()); ES.with_borrow(|e| e.z.iter().find(|z| z.1 == q).map(|z| ((x - z.0.x - 6.0) / (z.0.w - 12.0)).clamp(0.0, 1.0))) };
    match m {
        WM_PAINT => pintar(h, escala(), |g, w, a| ES.with_borrow_mut(|e| tema::crudo(|| tema::con_piel(tema::Piel::Vidrio, || dibujar(e, g, w, a))))),
        WM_MOUSEMOVE => match ES.with_borrow(|e| e.lleva) {
            Some(q) => { if let Some(x) = parte(q) { ES.with_borrow_mut(|e| if q == Z::Vol { poner_vol(e, x) } else { e.hasta = x }); } rep(); }
            None => { let z = zona(); if ES.with_borrow_mut(|e| std::mem::replace(&mut e.sobre, z)) != z { seguir_raton(h); rep(); } }
        },
        WM_MOUSELEAVE => { ES.with_borrow_mut(|e| e.sobre = None); rep(); }
        WM_LBUTTONDOWN => {
            let z = zona();
            if let Some(q @ (Z::Vol | Z::Avance)) = z {
                SetCapture(h);
                let x = parte(q).unwrap_or(0.0);
                ES.with_borrow_mut(|e| { e.lleva = Some(q); if q == Z::Vol { poner_vol(e, x) } else { e.hasta = x } });
            } else { ES.with_borrow_mut(|e| e.pulsa = z); }
            rep();
        }
        WM_LBUTTONUP => {
            let (lleva, pulsa, hasta) = ES.with_borrow_mut(|e| (e.lleva.take(), e.pulsa.take(), e.hasta));
            if lleva.is_some() { let _ = ReleaseCapture(); }
            // el salto dentro de la canción se pide una sola vez, al soltar
            if lleva == Some(Z::Avance) { if let Some(mu) = medios::musica().filter(|m| m.dura > 0.0) { medios::mandar(Orden::Ir(hasta * mu.dura)); } }
            else if lleva.is_none() { if let Some(q) = zona().filter(|q| Some(*q) == pulsa) { pulsar(h, q); } }
            rep();
        }
        WM_CAPTURECHANGED => { ES.with_borrow_mut(|e| e.lleva = None); rep(); }
        WM_RBUTTONUP => { menu(h); rep(); }
        WM_MOUSEWHEEL => { let d = (w.0 >> 16) as i16 as f32 / 120.0; ES.with_borrow_mut(|e| if let Some((x, _)) = vol(e) { poner_vol(e, x + d * 0.04) }); rep(); }
        WM_KEYDOWN => {
            match VIRTUAL_KEY(w.0 as u16) {
                VK_SPACE | VK_RETURN => medios::mandar(Orden::Pausa),
                VK_LEFT => medios::mandar(Orden::Anterior),
                VK_RIGHT => medios::mandar(Orden::Siguiente),
                k @ (VK_UP | VK_DOWN) => ES.with_borrow_mut(|e| if let Some((x, _)) = vol(e) { poner_vol(e, x + if k == VK_UP { 0.05 } else { -0.05 }) }),
                VK_M => ES.with_borrow_mut(mudo),
                VK_P => siguiente(h),
                _ => {}
            }
            rep();
        }
        WM_TIMER => {
            let ritmo = ES.with_borrow_mut(|e| {
                let vivo = latir(e);
                // el volumen pudo cambiar desde otra parte
                if e.lleva.is_none() && e.vol_leido.map_or(true, |t| t.elapsed().as_millis() > 1000) { e.vol = medios::volumen(); e.vol_leido = Some(Instant::now()); }
                let r = if (vivo || medios::sonando()) && !IsIconic(h).as_bool() { 40 } else { 400 };
                (r != std::mem::replace(&mut e.ritmo, r)).then_some(r)
            });
            if let Some(r) = ritmo { SetTimer(Some(h), 1, r, None); }
            if !IsIconic(h).as_bool() { rep(); }
        }
        WM_CLOSE => { let _ = DestroyWindow(h); }
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}

// ───────────────────────────── pieles de Windows Media Player ─────────────────────────────

fn carpeta_pieles() -> PathBuf { let p = carpeta().join("pieles"); let _ = std::fs::create_dir_all(&p); p }
/// Las pieles .wmz que el usuario ha agregado, por nombre de archivo.
fn guardadas() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(carpeta_pieles()).into_iter().flatten().flatten().filter_map(|f| f.file_name().into_string().ok()).filter(|n| n.to_lowercase().ends_with(".wmz")).collect();
    v.sort_by_key(|n| n.to_lowercase());
    v
}
/// Lo que suena, como lo necesita una piel.
fn con_estado<T>(e: &E, f: impl FnOnce(&wmz::Estado) -> T) -> T {
    let m = medios::musica();
    let (v, mu) = vol(e).unwrap_or((0.0, false));
    let estado = m.as_ref().filter(|m| !m.app.is_empty()).map(|m| format!("{} en {}", if m.sonando { "Suena" } else { "En pausa" }, m.app)).unwrap_or_default();
    f(&wmz::Estado {
        titulo: m.as_ref().map_or("", |m| m.titulo.as_str()), artista: m.as_ref().map_or("", |m| m.artista.as_str()), estado: &estado, hay: m.is_some(),
        sonando: m.as_ref().is_some_and(|m| m.sonando), va: m.as_ref().map_or(0.0, |m| m.ahora()), dura: m.as_ref().map_or(0.0, |m| m.dura), vol: v, mudo: mu,
        barras: &e.barras, tapa: m.as_ref().and_then(|m| m.tapa.as_deref()), t: e.nace.map_or(0.0, |t| t.elapsed().as_secs_f32()),
    })
}
/// Presta a la vez la piel y lo que suena.
fn prestar<T>(f: impl FnOnce(&mut wmz::Piel, &wmz::Estado) -> T) -> Option<T> {
    ES.with_borrow_mut(|e| { let mut p = e.wmz.take()?; let r = con_estado(e, |st| f(&mut p, st)); e.wmz = Some(p); Some(r) })
}
/// Cambia cuando cambia lo que se muestra: la canción, el segundo, el volumen.
fn firma(e: &E) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut s = std::collections::hash_map::DefaultHasher::new();
    if let Some(m) = medios::musica() { (&m.titulo, &m.artista, &m.app, m.sonando, m.ahora() as u32, m.dura as u32, m.tapa.is_some()).hash(&mut s); }
    vol(e).map(|v| ((v.0 * 200.0) as u32, v.1)).hash(&mut s);
    s.finish()
}
/// Dibuja la piel en su ventana, que es transparente donde la piel lo es.
unsafe fn pintar_z(h: HWND) {
    if !EN_WMZ.get() || IsIconic(h).as_bool() { return; }
    let Some(p) = ES.with_borrow(|e| e.wmz.as_ref().map(|p| con_estado(e, |st| p.cuadro(st, e.k)))) else { return };
    let Some((dc, bmp, bits)) = dib(p.w, p.h) else { return };
    std::ptr::copy_nonoverlapping(p.d.as_ptr(), bits, p.d.len());
    let v = SelectObject(dc, bmp.into());
    let bf = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 1 };
    let _ = UpdateLayeredWindow(h, None, None, Some(&SIZE { cx: p.w, cy: p.h }), Some(dc), Some(&POINT::default()), COLORREF(0), Some(&bf), ULW_ALPHA);
    SelectObject(dc, v);
    let _ = DeleteObject(bmp.into());
    let _ = DeleteDC(dc);
}
/// Lo que pide un botón de la piel.
unsafe fn hacer(h: HWND, a: wmz::Acc) {
    use wmz::Acc::*;
    let suena = medios::sonando();
    match a {
        Tocar => if !suena { medios::mandar(Orden::Pausa) },
        Pausar | Parar => if suena { medios::mandar(Orden::Pausa) },
        Alternar => medios::mandar(Orden::Pausa),
        Sig => medios::mandar(Orden::Siguiente),
        Ant => medios::mandar(Orden::Anterior),
        Mudo => ES.with_borrow_mut(mudo),
        VolMas | VolMenos => ES.with_borrow_mut(|e| if let Some((x, _)) = vol(e) { poner_vol(e, x + if a == VolMas { 0.05 } else { -0.05 }) }),
        Adelante | Atras => if let Some(m) = medios::musica().filter(|m| m.dura > 0.0) { medios::mandar(Orden::Ir((m.ahora() + if a == Adelante { 10.0 } else { -10.0 }).clamp(0.0, m.dura))) },
        Cerrar => { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); }
        Minimizar => { let _ = ShowWindow(h, SW_MINIMIZE); }
        // «volver al reproductor completo»: aquí, a las pieles propias
        Volver => { let n = ES.with_borrow(|e| e.piel); poner_propia(h, n); }
        Vol(v) => ES.with_borrow_mut(|e| poner_vol(e, v)),
        Ir(s) => if let Some(m) = medios::musica().filter(|m| m.dura > 0.0) { medios::mandar(Orden::Ir(s.clamp(0.0, m.dura))) },
        Nada | Vista(_) | Ver(_) => {}
    }
}
/// Atiende lo que los programitas de la piel pidieron mientras el usuario hacía clic.
unsafe fn tras(h: HWND) {
    let v = ES.with_borrow_mut(|e| e.wmz.as_mut().map(|p| p.pedidos()).unwrap_or_default());
    for a in v { hacer(h, a); }
}
/// El paso del tiempo en una piel de Windows Media Player: sus programitas se enteran de lo que cambió, lo que se
/// mueve avanza, y se dibuja de nuevo solo si hace falta.
unsafe fn latir_z(h: HWND) {
    let (toca, ritmo) = ES.with_borrow_mut(|e| {
        let vivo = latir(e);
        if e.vol_leido.map_or(true, |t| t.elapsed().as_millis() > 1000) { e.vol = medios::volumen(); e.vol_leido = Some(Instant::now()); }
        let cambio = match e.wmz.take() { Some(mut p) => { let c = con_estado(e, |st| p.latido(st)); e.wmz = Some(p); c } None => false };
        let f = firma(e);
        // algo se mueve solo: un texto que corre, un cajón que se desliza, o las luces mientras suena
        let mueve = e.wmz.as_ref().is_some_and(|p| p.se_mueve() || vivo && con_estado(e, |st| p.con_luces(st)));
        let toca = cambio || mueve || f != std::mem::replace(&mut e.firma, f);
        let r = if mueve && !IsIconic(h).as_bool() { 50 } else { 250 };
        (toca, (r != std::mem::replace(&mut e.ritmo, r)).then_some(r))
    });
    if let Some(r) = ritmo { SetTimer(Some(h), 1, r, None); }
    tras(h);
    if toca { pintar_z(h); }
}
/// La ventana de una piel de Windows Media Player.
unsafe fn wp_z(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // el punto del mouse: en la ventana, y en los píxeles propios de la piel
    let en_ventana = ((l.0 as i16) as i32, ((l.0 >> 16) as i16) as i32);
    let punto = || { let k = ES.with_borrow(|e| e.k).max(0.1); ((en_ventana.0 as f32 / k) as i32, (en_ventana.1 as f32 / k) as i32) };
    match m {
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEMOVE => {
            if let Some((ax, ay)) = ES.with_borrow(|e| e.agarre) {
                // se lleva la ventana tomada del fondo de la piel
                let mut rc = RECT::default();
                let _ = GetWindowRect(h, &mut rc);
                let _ = SetWindowPos(h, None, rc.left + en_ventana.0 - ax, rc.top + en_ventana.1 - ay, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                return LRESULT(0);
            }
            let (x, y) = punto();
            match prestar(|p, st| if p.llevando() { (true, p.arrastrar(x, y)) } else { (p.mover(x, y, st), None) }) {
                Some((_, Some((wmz::Val::Vol, f)))) => { ES.with_borrow_mut(|e| poner_vol(e, f)); tras(h); pintar_z(h); }
                Some((true, _)) => { seguir_raton(h); tras(h); pintar_z(h); }
                _ => {}
            }
        }
        WM_MOUSELEAVE => { if prestar(|p, _| p.fuera()) == Some(true) { pintar_z(h); } }
        WM_LBUTTONDOWN => {
            let (x, y) = punto();
            SetCapture(h);
            match prestar(|p, st| p.bajar(x, y, st)).flatten() {
                None => ES.with_borrow_mut(|e| e.agarre = Some(en_ventana)),
                Some(Some((wmz::Val::Vol, f))) => ES.with_borrow_mut(|e| poner_vol(e, f)),
                Some(_) => {}
            }
            tras(h);
            pintar_z(h);
        }
        WM_LBUTTONUP => {
            let (x, y) = punto();
            let hecho = if ES.with_borrow_mut(|e| e.agarre.take()).is_some() { None } else { prestar(|p, st| p.soltar(x, y, st)) };
            let _ = ReleaseCapture();
            match hecho {
                Some(wmz::Hecho::Hacer(a)) => hacer(h, a),
                // el salto dentro de la canción se pide una sola vez, al soltar
                Some(wmz::Hecho::Poner(wmz::Val::Va, f)) => if let Some(mu) = medios::musica().filter(|m| m.dura > 0.0) { medios::mandar(Orden::Ir(f * mu.dura)); },
                Some(wmz::Hecho::Poner(wmz::Val::Vol, f)) => ES.with_borrow_mut(|e| poner_vol(e, f)),
                _ => {}
            }
            // lo que el clic echó a andar (un cajón que se desliza) parte de inmediato
            latir_z(h);
            pintar_z(h);
        }
        WM_CAPTURECHANGED => { ES.with_borrow_mut(|e| { e.agarre = None; if let Some(p) = e.wmz.as_mut() { p.soltar_todo(); } }); pintar_z(h); }
        WM_RBUTTONUP => { menu(h); pintar_z(h); }
        WM_MOUSEWHEEL => { let d = (w.0 >> 16) as i16 as f32 / 120.0; ES.with_borrow_mut(|e| if let Some((x, _)) = vol(e) { poner_vol(e, x + d * 0.04) }); pintar_z(h); }
        WM_KEYDOWN => {
            match VIRTUAL_KEY(w.0 as u16) {
                VK_SPACE | VK_RETURN => medios::mandar(Orden::Pausa),
                VK_LEFT => medios::mandar(Orden::Anterior),
                VK_RIGHT => medios::mandar(Orden::Siguiente),
                k @ (VK_UP | VK_DOWN) => ES.with_borrow_mut(|e| if let Some((x, _)) = vol(e) { poner_vol(e, x + if k == VK_UP { 0.05 } else { -0.05 }) }),
                VK_M => ES.with_borrow_mut(mudo),
                VK_P => siguiente(h),
                _ => {}
            }
            pintar_z(h);
        }
        WM_TIMER => latir_z(h),
        WM_CLOSE => { let _ = DestroyWindow(h); }
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
/// Deja puesta una de las pieles de Windows Media Player guardadas. Devuelve si se pudo leer.
unsafe fn poner_wmz(h: HWND, nombre: &str) -> bool {
    let Some(p) = wmz::Piel::abrir(&carpeta_pieles().join(nombre)) else { return false };
    let era = ES.with_borrow_mut(|e| { let era = e.wmz.is_some(); e.wmz = Some(p); e.archivo = nombre.to_string(); e.firma = 0; anotar(e); era });
    // de una de estas pieles a otra basta con dibujar de nuevo; desde una propia hay que cambiar la ventana
    if era { latir_z(h); pintar_z(h); } else { let _ = PostMessageW(Some(h), CAMBIAR, WPARAM(0), LPARAM(0)); }
    true
}
unsafe fn poner_propia(h: HWND, n: usize) {
    let era = ES.with_borrow_mut(|e| { let era = e.wmz.take().is_some(); e.archivo.clear(); elegir_piel(e, n); era });
    if era { let _ = PostMessageW(Some(h), CAMBIAR, WPARAM(0), LPARAM(0)); } else { let _ = InvalidateRect(Some(h), None, false); }
}
/// La piel que sigue: primero las propias, después las de Windows Media Player guardadas, y vuelta a empezar.
unsafe fn siguiente(h: HWND) {
    let g = guardadas();
    let (piel, archivo) = ES.with_borrow(|e| (e.piel, e.archivo.clone()));
    let (ahora, todas) = (if archivo.is_empty() { piel } else { PIELES.len() + g.iter().position(|n| *n == archivo).unwrap_or(0) }, PIELES.len() + g.len());
    for paso in 1..=todas {
        let n = (ahora + paso) % todas;
        if n < PIELES.len() { return poner_propia(h, n); }
        if poner_wmz(h, &g[n - PIELES.len()]) { return; }
    }
}
/// Guarda en la carpeta de pieles una que trae el usuario, y la deja puesta.
unsafe fn recibir(h: HWND, p: &Path) {
    let nombre = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let destino = carpeta_pieles().join(&nombre);
    // antes de guardarla se comprueba que sea una piel que se pueda leer
    if nombre.is_empty() || !nombre.to_lowercase().ends_with(".wmz") || wmz::Piel::abrir(p).is_none() || (destino != p && std::fs::copy(p, &destino).is_err()) {
        MessageBoxW(Some(h), w!("Ese archivo no es una piel de Windows Media Player que se pueda leer.\n\nLas pieles son archivos terminados en .wmz."), w!("Reproductor Longhorn"), MB_OK | MB_ICONINFORMATION);
        return;
    }
    poner_wmz(h, &nombre);
}
unsafe fn agregar(h: HWND) {
    use windows::Win32::UI::Controls::Dialogs::*;
    let mut b = [0u16; 2048];
    let f = ws("Pieles de Windows Media Player (*.wmz)\0*.wmz\0");
    let dir = crate::explorador::conocida(&windows::Win32::UI::Shell::FOLDERID_Downloads).map(|p| ws(&p.to_string_lossy()));
    let mut d = OPENFILENAMEW { lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32, hwndOwner: h, lpstrFilter: PCWSTR(f.as_ptr()), lpstrFile: PWSTR(b.as_mut_ptr()), nMaxFile: 2048, lpstrInitialDir: dir.as_ref().map_or(PCWSTR::null(), |d| PCWSTR(d.as_ptr())), lpstrTitle: w!("Agregar una piel de Windows Media Player"), Flags: OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER | OFN_HIDEREADONLY, ..Default::default() };
    if GetOpenFileNameW(&mut d).as_bool() { recibir(h, Path::new(&String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]))); }
}
enum Op { Propia(usize), Wmz(String), Agregar, Carpeta, Tam(i32), Fijar, Minimizar, Cerrar }
/// El menú de pieles: las propias, las de Windows Media Player guardadas y cómo agregar más.
unsafe fn menu(h: HWND) {
    let (piel, fija, archivo, k, z) = ES.with_borrow(|e| (e.piel, e.fija, e.archivo.clone(), e.k, e.wmz.is_some()));
    let marca = |si: bool| if si { "  ✓" } else { "" };
    let mut v: Vec<(String, Option<Op>)> = PIELES.iter().enumerate().map(|(i, p)| (format!("Piel {}{}", p.nombre, marca(!z && i == piel)), Some(Op::Propia(i)))).collect();
    v.push((String::new(), None));
    let g = guardadas();
    for n in g.iter().take(40) { v.push((format!("{}{}", &n[..n.len() - 4], marca(z && *n == archivo)), Some(Op::Wmz(n.clone())))); }
    if g.len() > 40 { v.push((format!("(y {} más: se recorren con la tecla P)", g.len() - 40), None)); }
    v.push(("Agregar una piel de Windows Media Player (.wmz)…".into(), Some(Op::Agregar)));
    v.push(("Abrir la carpeta de pieles".into(), Some(Op::Carpeta)));
    if z {
        v.push((String::new(), None));
        for t in [100, 125, 150, 200, 300] { v.push((format!("Tamaño {t} %{}", marca((k * 100.0).round() as i32 == t)), Some(Op::Tam(t)))); }
    }
    v.push((String::new(), None));
    v.push((format!("Siempre a la vista{}", marca(fija)), Some(Op::Fijar)));
    if z { v.push(("Minimizar".into(), Some(Op::Minimizar))); v.push(("Cerrar".into(), Some(Op::Cerrar))); }
    let items: Vec<(&str, bool)> = v.iter().map(|i| (i.0.as_str(), i.1.is_some())).collect();
    let Some(n) = ops::menu_simple(h, &items) else { return };
    match v.swap_remove(n).1 {
        Some(Op::Propia(i)) => poner_propia(h, i),
        Some(Op::Wmz(n)) => { if !poner_wmz(h, &n) { MessageBoxW(Some(h), w!("No pude leer esa piel."), w!("Reproductor Longhorn"), MB_OK | MB_ICONINFORMATION); } }
        Some(Op::Agregar) => agregar(h),
        Some(Op::Carpeta) => crate::sistema::abrir(&carpeta_pieles().to_string_lossy(), ""),
        Some(Op::Tam(t)) => { ES.with_borrow_mut(|e| { e.k = t as f32 / 100.0; anotar(e); }); pintar_z(h); }
        Some(Op::Fijar) => ES.with_borrow_mut(fijar),
        Some(Op::Minimizar) => { let _ = ShowWindow(h, SW_MINIMIZE); }
        Some(Op::Cerrar) => { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); }
        None => {}
    }
}
/// Crea la ventana que corresponde a la piel en uso: con marco para las propias; sin marco, con la forma de la piel,
/// para las de Windows Media Player. `pos`: dónde dejarla; si no, al centro de la pantalla donde está el mouse.
unsafe fn crear(pos: Option<(i32, i32)>) {
    let z = ES.with_borrow(|e| e.wmz.as_ref().map(|p| (p.tam(), e.k)));
    EN_WMZ.set(z.is_some());
    let h = match z {
        Some(((pw, pa), k)) => {
            clase(w!("LonghornMusica"), Some(wp));
            let (an, al) = ((pw as f32 * k).round() as i32, (pa as f32 * k).round() as i32);
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY), &mut mi);
            let t = mi.rcWork;
            let (x, y) = pos.unwrap_or((t.left + (t.right - t.left - an) / 2, t.top + (t.bottom - t.top - al) / 2));
            let tw = ws("Reproductor Longhorn");
            CreateWindowExW(WS_EX_LAYERED | WS_EX_APPWINDOW, w!("LonghornMusica"), PCWSTR(tw.as_ptr()), WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU, x, y, an, al, None, None, None, None).ok()
        }
        None => {
            let h = marco::crear(w!("LonghornMusica"), Some(wp), "Reproductor Longhorn", W, H, true);
            if let (Some(h), Some((x, y))) = (h, pos) { let _ = SetWindowPos(h, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); }
            h
        }
    };
    let Some(h) = h else { PostQuitMessage(0); return };
    let fija = ES.with_borrow_mut(|e| { e.h = h; e.ritmo = 40; e.firma = 0; e.agarre = None; e.fija });
    marco::poner_icono(h, |g| icono(g, 0.0, 0.0));
    windows::Win32::UI::Shell::DragAcceptFiles(h, true);
    if fija && !marco::quieta() { let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
    prestar(|p, st| p.latido(st));
    pintar_z(h);
    marco::mostrar(h);
    SetTimer(Some(h), 1, 40, None);
}
/// Cambia la ventana por una del otro tipo, en el mismo lugar.
unsafe fn rehacer(vieja: HWND) {
    let mut rc = RECT::default();
    let pos = (GetWindowRect(vieja, &mut rc).is_ok() && !IsIconic(vieja).as_bool()).then_some((rc.left, rc.top));
    CAMBIA.set(true);
    let _ = DestroyWindow(vieja);
    CAMBIA.set(false);
    crear(pos);
}
/// `nueva`: un archivo .wmz para agregar a las pieles y dejar puesto.
pub fn abrir(nueva: Option<&str>) {
    unsafe {
        // uno solo: si ya está abierto, pasa al frente (en las pruebas calladas no, para no tocar el del usuario)
        if !marco::quieta() { if let Ok(v) = FindWindowW(w!("LonghornMusica"), None) { if !v.is_invalid() {
            let mut pid = 0;
            GetWindowThreadProcessId(v, Some(&mut pid));
            let suyo = programa_de(pid);
            if suyo.is_empty() || suyo.eq_ignore_ascii_case(&yo()) { marco::mostrar(v); std::process::exit(0); }
            // el que quedó abierto es de una versión anterior (se instaló otra mientras tanto): cede su lugar
            let _ = PostMessageW(Some(v), WM_CLOSE, WPARAM(0), LPARAM(0));
            for _ in 0..30 { if !IsWindow(Some(v)).as_bool() { break; } std::thread::sleep(std::time::Duration::from_millis(50)); }
        } } }
        medios::iniciar();
        let t = leer("musica.txt").unwrap_or_default();
        let mut l = t.lines();
        let mut p = l.next().unwrap_or("").split_whitespace();
        let (piel, fija) = (p.next().and_then(|n| n.parse::<usize>().ok()).unwrap_or(0).min(PIELES.len() - 1), p.next() == Some("1"));
        let archivo = l.next().unwrap_or("").trim().to_string();
        let k = l.next().and_then(|n| n.trim().parse::<f32>().ok()).map_or(escala(), |n| (n / 100.0).clamp(0.5, 4.0));
        // la piel de Windows Media Player que quedó puesta, si sigue ahí y se puede leer
        let z = if archivo.is_empty() || archivo.contains(['/', '\\']) { None } else { wmz::Piel::abrir(&carpeta_pieles().join(&archivo)) };
        ES.with_borrow_mut(|e| {
            (e.piel, e.fija, e.k) = (piel, fija, k);
            e.archivo = if z.is_some() { archivo } else { String::new() };
            e.wmz = z;
            (e.nace, e.vol, e.falso, e.spotify) = (Some(Instant::now()), medios::volumen(), (0.6, false), hay_spotify());
        });
        crear(None);
        if let Some(p) = nueva.map(|p| p.trim().trim_matches('"')).filter(|p| !p.is_empty()) { let h = ES.with_borrow(|e| e.h); recibir(h, Path::new(p)); }
    }
}
/// Solo para pruebas: qué se sabe de lo que suena de verdad, sin su título ni de quién es, y sin mandar ninguna orden.
#[cfg(feature = "volcar")]
pub fn volcar() {
    medios::iniciar();
    std::thread::sleep(std::time::Duration::from_millis(2500));
    let m = medios::musica();
    eprintln!("hay música: {}; sonando: {}; con carátula: {:?}; con duración: {:?}; se sabe el programa: {:?}", m.is_some(), medios::sonando(), m.as_ref().map(|m| m.tapa.is_some()), m.as_ref().map(|m| m.dura > 0.0), m.as_ref().map(|m| !m.app.is_empty()));
    eprintln!("medidor de volumen: {}; volumen legible: {}; Spotify registrado: {}", medios::pico().is_some(), medios::volumen().is_some(), hay_spotify());
}
