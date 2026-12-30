//! Barra lateral: reloj analógico, calendario y medidores.
use crate::{anime, clima, entrada, gfx::*, imagenes, medios, ops, panel, repisa, sistema::*, tema};
use std::path::PathBuf;
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::GetSystemTimes;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const ANCHO: f32 = 168.0;
const MESES: [&str; 12] = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];
const DIAS: [&str; 7] = ["Domingo", "Lunes", "Martes", "Miércoles", "Jueves", "Viernes", "Sábado"];

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Modo { /** visible, con su espacio reservado */ #[default] Fija, /** aparece al llevar el mouse al borde */ Auto, Nunca }
#[derive(Clone, Copy, PartialEq)]
enum Z {
    Ocultar, Editar, Unidad(usize), Tema(usize), Auto, Fondos, Mascota, Clima, Sistema, Musica(medios::Orden), Tarea(usize), BorrarTarea(usize), NuevaTarea,
    Nota(usize), BorrarNota(usize), NuevaNota, Cosa(usize), Todas, VaciarRepisa, Ver(usize), Sube(usize), Baja(usize), Listo,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum M { Reloj, Mascota, Clima, Calendario, Musica, Unidades, Sistema, Repisa, Tareas, Notas }
const MODULOS: [(M, &str, &str, bool); 10] = [
    (M::Reloj, "reloj", "Reloj", true), (M::Mascota, "mascota", "Mascota quieta", true), (M::Clima, "clima", "Clima", true), (M::Calendario, "calendario", "Calendario", true), (M::Musica, "musica", "Música", true),
    (M::Unidades, "unidades", "Unidades", true), (M::Sistema, "sistema", "Sistema", true), (M::Repisa, "repisa", "Repisa", true), (M::Tareas, "tareas", "Tareas", true), (M::Notas, "notas", "Notas", false),
];
/// Orden y visibilidad elegidos; los módulos nuevos de futuras versiones se agregan al final.
fn leer_modulos() -> Vec<(M, bool)> {
    let mut v: Vec<(M, bool)> = leer("modulos.txt").unwrap_or_default().split(',').filter_map(|t| { let (n, s) = t.split_once(':')?; MODULOS.iter().find(|m| m.1 == n).map(|m| (m.0, s == "1")) }).collect();
    for m in MODULOS { if !v.iter().any(|x| x.0 == m.0) { v.push((m.0, m.3)); } }
    v
}
fn info(m: M) -> &'static (M, &'static str, &'static str, bool) { MODULOS.iter().find(|x| x.0 == m).unwrap() }
fn con_modulos(f: impl FnOnce(&mut Vec<(M, bool)>)) {
    let t = MODS.with_borrow_mut(|v| { f(v); v.iter().map(|(m, s)| format!("{}:{}", info(*m).1, *s as u8)).collect::<Vec<_>>().join(",") });
    guardar("modulos.txt", &t);
}

thread_local! {
    static H: Cell<HWND> = Cell::default();
    static CPU: Cell<(u64, u64, f32)> = Cell::default();
    static MODO: Cell<Modo> = Cell::default();
    /// Cuánto asoma en modo automático, de 0 a 1, y hacia dónde va.
    static ASOMA: Cell<(f32, bool)> = Cell::default();
    static COMPLETA: Cell<bool> = Cell::default();
    static ZONAS: RefCell<Vec<(R, Z)>> = RefCell::default();
    static SOBRE: Cell<Option<Z>> = Cell::default();
    static MODS: RefCell<Vec<(M, bool)>> = RefCell::new(leer_modulos());
    static EDITANDO: Cell<bool> = Cell::default();
    static DESP: Cell<f32> = Cell::default();
    static TAREAS: RefCell<Vec<(String, bool)>> = RefCell::new(leer("tareas.json").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default());
    static NOTAS: RefCell<Vec<String>> = RefCell::new(leer("notas.json").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default());
    static PARPADEA: Cell<bool> = Cell::default();
    static ANTES: Cell<Option<Modo>> = Cell::default();
    static BAJA: Cell<Option<(f32, f32, Z)>> = Cell::default();
    static ENCIMA: Cell<bool> = Cell::default();
    /// cuántas veces seguidas se vio el mouse pegado al borde
    static ROCE: Cell<u8> = Cell::default();
}
const T_RELOJ: usize = 1;
const T_ANIMAR: usize = 2;
const T_ESPERA: usize = 3;
const T_PARPADEO: usize = 4;
const T_FILO: usize = 5;
const FILO: i32 = 3;

struct Unidad { ruta: String, nombre: String, libre: u64, total: u64 }
static UNIDADES: Mutex<Vec<Unidad>> = Mutex::new(Vec::new());
static RELEER: AtomicBool = AtomicBool::new(false);

/// Consulta los discos en un hilo: uno dormido o de red no debe congelar el reloj.
fn vigilar_discos() {
    loop {
        let m = unsafe { GetLogicalDrives() };
        let leer = |red: bool| -> Vec<Unidad> { (0..26u8).filter(|i| m & (1 << i) != 0).filter_map(|i| unsafe {
            let ruta = format!("{}:\\", (b'A' + i) as char);
            let u = ws(&ruta);
            let clase = GetDriveTypeW(PCWSTR(u.as_ptr()));
            if (clase == 4) != red { return None; }
            let (mut libre, mut total, mut b) = (0, 0, [0u16; 64]);
            let _ = GetDiskFreeSpaceExW(PCWSTR(u.as_ptr()), Some(&mut libre), Some(&mut total), None);
            // lectores de tarjetas y discos sin nada puesto
            if total == 0 && !red { return None; }
            let _ = GetVolumeInformationW(PCWSTR(u.as_ptr()), Some(&mut b), None, None, None, None);
            let n = String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]);
            let n = if n.is_empty() { match clase { 2 => "Extraíble", 4 => "Red", _ => "Disco" }.to_string() } else { n };
            Some(Unidad { nombre: format!("{n} {}", &ruta[..2]), ruta, libre, total })
        }).collect() };
        let locales = leer(false);
        {
            // las de red conservan su último dato mientras contestan
            let mut u = UNIDADES.lock().unwrap();
            let nuevas: Vec<Unidad> = u.drain(..).filter(|x| unsafe { GetDriveTypeW(PCWSTR(ws(&x.ruta).as_ptr())) } == 4).collect();
            *u = locales.into_iter().chain(nuevas).collect();
            u.sort_by(|a, b| a.ruta.cmp(&b.ruta));
        }
        let red = leer(true);
        {
            let mut u = UNIDADES.lock().unwrap();
            u.retain(|x| !red.iter().any(|q| q.ruta == x.ruta));
            u.extend(red);
            u.sort_by(|a, b| a.ruta.cmp(&b.ruta));
        }
        for _ in 0..24 { std::thread::sleep(std::time::Duration::from_millis(500)); if RELEER.swap(false, Relaxed) { break; } }
    }
}

pub fn modo() -> Modo { MODO.get() }
pub fn crear() -> Result<()> {
    unsafe {
        clase(w!("LonghornLateral"), Some(wp));
        let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, w!("LonghornLateral"), w!("Barra lateral"), WS_POPUP, 0, 0, 10, 10, None, None, None, None)?;
        acrilico(h);
        H.set(h);
        SetTimer(Some(h), T_RELOJ, 1000, None);
        std::thread::spawn(vigilar_discos);
        repisa::registrar(h, |si| { ENCIMA.set(si); if modo() == Modo::Auto { mover(si); } let _ = InvalidateRect(Some(H.get()), None, false); });
        MODO.set(Modo::Nunca);
        cambiar(match leer("lateral.txt").as_deref() { Some("0") => Modo::Nunca, Some("2") => Modo::Auto, _ => Modo::Fija });
        Ok(())
    }
}
/// Ancho que tapa ahora en el borde derecho.
pub fn ocupa() -> i32 { match modo() { Modo::Fija => grosor(), Modo::Auto if ASOMA.get().0 > 0.0 => grosor(), _ => 0 } }
fn grosor() -> i32 { (ANCHO * escala()) as i32 }
fn cambiar(m: Modo) {
    let h = H.get();
    let antes = MODO.replace(m);
    ASOMA.set((0.0, false));
    unsafe {
        for t in [T_ANIMAR, T_ESPERA, T_FILO] { let _ = KillTimer(Some(h), t); }
        if antes == Modo::Fija && m != Modo::Fija { desacoplar(h); }
        COMPLETA.set(false);
        // se pregunta dónde está el mouse en vez de esperar un aviso: así funciona aunque otra ventana tape el filo
        if m == Modo::Auto { ROCE.set(0); SetTimer(Some(h), T_FILO, 90, None); }
        match m { Modo::Fija => acoplar(h, ABE_RIGHT, grosor(), true), Modo::Auto => colocar(), Modo::Nunca => {} }
        let _ = ShowWindow(h, if m == Modo::Nunca { SW_HIDE } else { SW_SHOWNOACTIVATE });
        let _ = InvalidateRect(Some(h), None, false);
    }
}
pub fn poner(m: Modo) { cambiar(m); guardar("lateral.txt", match m { Modo::Nunca => "0", Modo::Fija => "1", Modo::Auto => "2" }); }
/// El modo juego la esconde sin olvidar cómo estaba.
pub fn pausa(si: bool) { if si { ANTES.set(Some(modo())); cambiar(Modo::Nunca); } else if let Some(m) = ANTES.take() { cambiar(m); } }
/// Después de un cambio de resolución.
pub fn acomodar() { match modo() { Modo::Auto => colocar(), Modo::Fija => acoplar(H.get(), ABE_RIGHT, grosor(), false), _ => {} } }
pub fn reacoplar() { if modo() == Modo::Fija { acoplar(H.get(), ABE_RIGHT, grosor(), true); } }
pub fn quitar() { if modo() == Modo::Fija { desacoplar(H.get()); } }
/// Con un juego o video a pantalla completa, el filo tampoco debe estorbar.
pub fn pantalla_completa(si: bool) {
    COMPLETA.set(si);
    // oculta sigue reservando su lugar: así no se mueve ninguna otra ventana
    if modo() == Modo::Fija { unsafe { let _ = SetWindowPos(H.get(), Some(if si { HWND_BOTTOM } else { HWND_TOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | if si { SWP_HIDEWINDOW } else { SWP_SHOWWINDOW }); } }
    if modo() == Modo::Auto { ASOMA.set((0.0, false)); unsafe { let _ = ShowWindow(H.get(), if si { SW_HIDE } else { SW_SHOWNOACTIVATE }); } colocar(); }
}
/// Posición en modo automático: solo un filo, salvo cuando asoma.
fn colocar() {
    unsafe {
        let (w, a) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN) - (crate::barra::ALTO * escala()) as i32);
        let v = ASOMA.get().0;
        // arranca rápido y frena al llegar
        let x = FILO + ((grosor() - FILO) as f32 * (1.0 - (1.0 - v).powi(3))) as i32;
        let _ = SetWindowPos(H.get(), Some(HWND_TOPMOST), w - x, 0, x, a, SWP_NOACTIVATE);
        let _ = InvalidateRect(Some(H.get()), None, false);
    }
}
fn mover(hacia: bool) { let (v, _) = ASOMA.get(); ASOMA.set((v, hacia)); unsafe { SetTimer(Some(H.get()), T_ANIMAR, 15, None); } }

fn cpu() {
    unsafe {
        let (mut i, mut k, mut u) = Default::default();
        if GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u)).is_err() { return; }
        let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
        let (oc, tot) = (n(i), n(k) + n(u));
        let (o0, t0, _) = CPU.with(|c| c.get());
        let p = if tot > t0 { 1.0 - oc.saturating_sub(o0) as f32 / (tot - t0) as f32 } else { 0.0 };
        CPU.with(|c| c.set((oc, tot, p.clamp(0.0, 1.0))));
    }
}

fn titulo_seccion(g: &G, t: &str, y: f32, w: f32) -> f32 {
    g.grad_h(r(0.0, y, w, 22.0), 0x44FFFFFF, 0x04FFFFFF);
    g.texto_v(t, r(10.0, y, w - 16.0, 22.0), 12.5, 0xFFFFFFFF, true, Al::Izq);
    y + 22.0
}

type Zs = Vec<(R, Z)>;
pub fn m_reloj(g: &G, y: f32, w: f32, t: &SYSTEMTIME) -> f32 {
    // reloj
    let d = 124.0;
    let c = r((w - d) / 2.0, y + 14.0, d, d);
    let (cx, cy) = (c.x + d / 2.0, c.y + d / 2.0);
    g.elipse(r(c.x + 2.0, c.y + 4.0, d, d), 0x40000000, 0x40000000);
    g.elipse(c, 0xB0E9F6FF, 0x602F7FB5);
    g.elipse(c.meter(5.0), 0xC00A2238, 0xD0040E1C);
    g.aro(c, 0xB0D5F0FF, 1.0);
    let pt = |a: f32, l: f32| { let a = a.to_radians(); (cx + a.sin() * l, cy - a.cos() * l) };
    for i in 0..60 {
        let a = i as f32 * 6.0;
        let (l, gr) = if i % 15 == 0 { (43.0, 2.4) } else if i % 5 == 0 { (46.0, 1.5) } else { (50.5, 0.6) };
        let (p, q) = (pt(a, 52.0), pt(a, l));
        g.linea(p.0, p.1, q.0, q.1, 0xFFBFE6FF, gr);
    }
    let mi = t.wMinute as f32 + t.wSecond as f32 / 60.0;
    for (a, l, gr, col) in [((t.wHour % 12) as f32 * 30.0 + mi * 0.5, 29.0, 4.0, 0xFFFFFFFF), (mi * 6.0, 43.0, 2.8, 0xFFFFFFFF), (t.wSecond as f32 * 6.0, 47.0, 1.0, 0xFFFF9A5C)] {
        let (p, q) = (pt(a + 180.0, 8.0), pt(a, l));
        g.linea(p.0, p.1, q.0, q.1, col, gr);
    }
    g.elipse(r(cx - 3.5, cy - 3.5, 7.0, 7.0), 0xFFE07A55, 0xFFA43C1E);
    g.elipse(r(c.x + 18.0, c.y + 7.0, d - 36.0, 46.0), 0x50FFFFFF, 0x04FFFFFF);
    g.texto_v(&format!("{:02}:{:02}", t.wHour, t.wMinute), r(0.0, y + 143.0, w, 28.0), 22.0, 0xFFFFFFFF, false, Al::Cen);
    g.texto_v(&format!("{} {}", DIAS[t.wDayOfWeek as usize % 7], t.wDay), r(0.0, y + 169.0, w, 18.0), 12.5, 0xFFE4EFF8, false, Al::Cen);

    y + 194.0
}
pub fn m_calendario(g: &G, y: f32, w: f32, t: &SYSTEMTIME) -> f32 {
    let mut y = titulo_seccion(g, &format!("{} {}", MESES[(t.wMonth as usize).clamp(1, 12) - 1], t.wYear), y, w);
    let cel = (w - 16.0) / 7.0;
    for (i, d) in ["L", "M", "M", "J", "V", "S", "D"].iter().enumerate() {
        g.texto_v(d, r(8.0 + i as f32 * cel, y + 3.0, cel, 16.0), 10.5, 0xFFC6DAEA, true, Al::Cen);
    }
    let bis = t.wYear % 4 == 0 && (t.wYear % 100 != 0 || t.wYear % 400 == 0);
    let nd = match t.wMonth { 2 => if bis { 29 } else { 28 }, 4 | 6 | 9 | 11 => 30, _ => 31 };
    let hoy = (t.wDayOfWeek as i32 + 6) % 7;
    let pri = (hoy - (t.wDay as i32 - 1)).rem_euclid(7);
    y += 20.0;
    for d in 1..=nd {
        let p = pri + d - 1;
        let a = r(8.0 + (p % 7) as f32 * cel, y + (p / 7) as f32 * 18.0, cel, 17.0);
        if d == t.wDay as i32 { g.redondo(a, 3.0, 0xFFF4B28C, 0xFFC2502E); }
        let p = if d == t.wDay as i32 { tema::Piel::Vidrio } else { tema::piel() };
        tema::con_piel(p, || g.texto_v(&d.to_string(), a, 11.0, 0xFFFFFFFF, d == t.wDay as i32, Al::Cen));
    }

    y + ((pri + nd - 1) / 7 + 1) as f32 * 18.0 + 6.0
}
fn m_sistema(g: &G, y: f32, w: f32, z: &mut Zs) -> f32 {
    // todo el módulo abre el Administrador de tareas
    let a = r(3.0, y, w - 8.0, 98.0);
    if SOBRE.get() == Some(Z::Sistema) { g.redondo(a, 6.0, 0x40FFFFFF, 0x186CC6FF); }
    z.push((a, Z::Sistema));
    let mut y = titulo_seccion(g, "Sistema", y, w) + 8.0;
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe { let _ = GlobalMemoryStatusEx(&mut m); }
    let gb = |b: u64| b as f64 / 1073741824.0;
    let us = CPU.with(|c| c.get().2);
    let filas = [
        ("Procesador", us, format!("{:.0}%", us * 100.0)),
        ("Memoria", m.dwMemoryLoad as f32 / 100.0, format!("{:.1} de {:.0} GB", gb(m.ullTotalPhys - m.ullAvailPhys), gb(m.ullTotalPhys))),
    ];
    for (n, p, v) in filas {
        g.texto_v(n, r(8.0, y, 70.0, 16.0), 11.5, 0xFFFFFFFF, false, Al::Izq);
        g.texto_v(&v, r(70.0, y, w - 78.0, 16.0), 11.0, 0xFFD3E4F1, false, Al::Der);
        medidor(g, r(10.0, y + 18.0, w - 20.0, 9.0), p);
        y += 34.0;
    }

    y
}
fn boton_mini(g: &G, t: &str, a: R, s: bool) { crate::explorador::vista::pildora(g, a, a.h / 2.0, s); g.texto_v(t, a, 11.0, 0xFFFFFFFF, false, Al::Cen); }
fn cruz(g: &G, x: f32, y: f32, s: bool) { crate::explorador::vista::equis(g, x, y, 3.2, if s { 0xFFFFB59A } else { 0xB0FFFFFF }, 1.4); }

fn m_unidades(g: &G, y: f32, w: f32, z: &mut Zs) -> f32 {
    let sobre = SOBRE.get();
    let mut y = titulo_seccion(g, "Unidades", y, w) + 5.0;
    let us = UNIDADES.lock().unwrap();
    let t = |b: u64| { let g = b as f64 / 1073741824.0; if g >= 1000.0 { format!("{:.1} TB", g / 1024.0).replace('.', ",") } else { format!("{g:.0} GB") } };
    for (i, u) in us.iter().enumerate() {
        let a = r(4.0, y, w - 8.0, 26.0);
        if sobre == Some(Z::Unidad(i)) { g.redondo(a, 6.0, 0x40FFFFFF, 0x186CC6FF); g.borde(a, 6.0, 0x50B5E6FF); }
        let v = if u.total > 0 { format!("{} libres", t(u.libre)) } else { String::new() };
        let vw = g.ancho(&v, 11.0, false) + 4.0;
        g.texto_v(&u.nombre, r(8.0, y, w - 20.0 - vw, 16.0), 11.5, 0xFFFFFFFF, false, Al::Izq);
        g.texto_v(&v, r(w - 10.0 - vw, y, vw, 16.0), 11.0, 0xFFD3E4F1, false, Al::Der);
        if u.total > 0 { medidor(g, r(10.0, y + 17.0, w - 20.0, 6.0), 1.0 - u.libre as f32 / u.total as f32); }
        z.push((a, Z::Unidad(i)));
        y += 27.0;
    }
    y + 3.0
}
fn m_mascota(g: &G, y: f32, w: f32, z: &mut Zs) -> f32 {
    let cpu = CPU.get().2;
    let v = g.lineas(&anime::frase(cpu), w - 40.0, 12.0, 2);
    let a = r(12.0, y + 6.0, w - 24.0, 12.0 + v.len() as f32 * 15.0);
    tema::crudo(|| {
        g.redondo(a, 11.0, 0xF4FFFFFF, 0xF4FFEAF2);
        g.poligono(&[(w / 2.0 - 6.0, a.y + a.h - 0.5), (w / 2.0 + 6.0, a.y + a.h - 0.5), (w / 2.0 + 2.0, a.y + a.h + 8.0)], 0xF4FFEAF2);
        for (i, l) in v.iter().enumerate() { g.texto(l, r(a.x, a.y + 6.0 + i as f32 * 15.0, a.w, 15.0), 12.0, 0xFF5A3A70, true, Al::Cen); }
    });
    let q = r(w / 2.0 - 62.0, a.y + a.h + 6.0, 124.0, 141.0);
    if let Some(i) = anime::imagen(anime::pose(cpu, PARPADEA.get()), (124.0 * g.s) as i32) { g.encajar(&i, q); }
    z.push((q, Z::Mascota));
    q.y + q.h + 6.0
}
fn m_clima(g: &G, y: f32, w: f32, z: &mut Zs) -> f32 {
    use clima::Estado::*;
    let e = clima::estado();
    let t = match &e { Listo(t) => t.ciudad.clone(), _ => "Clima".into() };
    let y0 = titulo_seccion(g, &t, y, w);
    let a = r(4.0, y0 + 2.0, w - 8.0, 48.0);
    if SOBRE.get() == Some(Z::Clima) { g.redondo(a, 6.0, 0x40FFFFFF, 0x186CC6FF); }
    match e {
        Listo(t) => {
            clima::icono(g, t.codigo, t.dia, 12.0, y0 + 6.0, 40.0);
            g.texto_v(&format!("{:.0}°", t.t), r(58.0, y0 + 2.0, 60.0, 30.0), 24.0, 0xFFFFFFFF, false, Al::Izq);
            g.texto_v(&format!("{:.0}° / {:.0}°", t.max, t.min), r(w - 70.0, y0 + 7.0, 60.0, 20.0), 11.0, 0xFFD3E4F1, false, Al::Der);
            g.texto_v(clima::texto(t.codigo), r(58.0, y0 + 30.0, w - 66.0, 16.0), 11.5, 0xFFD3E4F1, false, Al::Izq);
        }
        SinCiudad => g.texto_v("Clic para elegir ciudad", a, 11.5, 0xFFC9E6F8, false, Al::Cen),
        Buscando => g.texto_v("Buscando…", a, 11.5, 0xFFC9E6F8, false, Al::Cen),
        Error(t) => g.texto_v(&t, a, 11.5, 0xFFFFD9C4, false, Al::Cen),
    }
    z.push((a, Z::Clima));
    y0 + 54.0
}
fn m_musica(g: &G, y: f32, w: f32, z: &mut Zs) -> f32 {
    let Some(m) = medios::musica() else { return y };
    let y = titulo_seccion(g, "Música", y, w);
    let q = r(10.0, y + 6.0, 40.0, 40.0);
    match &m.tapa { Some(p) => { g.encajar(p, q); } None => panel::nota(g, q) }
    g.texto_v(&m.titulo, r(56.0, y + 8.0, w - 62.0, 18.0), 12.0, 0xFFFFFFFF, true, Al::Izq);
    g.texto_v(&m.artista, r(56.0, y + 26.0, w - 62.0, 16.0), 11.0, 0xFFD3E4F1, false, Al::Izq);
    panel::botones_musica(g, w / 2.0, y + 64.0, m.sonando, |o| SOBRE.get() == Some(Z::Musica(o)), |a, o| z.push((a, Z::Musica(o))));
    y + 84.0
}
fn m_repisa(g: &G, y: f32, w: f32, z: &mut Zs) -> f32 {
    let v = repisa::cosas();
    let y0 = titulo_seccion(g, "Repisa", y, w);
    let filas = v.len().div_ceil(4).max(1);
    let a = r(8.0, y0 + 5.0, w - 16.0, filas as f32 * 38.0 + 6.0);
    let en = ENCIMA.get();
    g.redondo(a, 9.0, if en { 0x805CC2FF } else { vid(0x70081A30) }, if en { 0x601B6FAE } else { vid(0x70050F1E) });
    g.borde(a, 9.0, if en { 0xFFFFC36B } else { 0x44CBEBFF });
    if v.is_empty() { g.texto_v(if en { "¡Suelta!" } else { "Arrastra archivos aquí" }, a, 11.5, 0xFFC9E6F8, false, Al::Cen); return a.y + a.h + 6.0; }
    let px = (30.0 * g.s) as i32;
    for (i, p) in v.iter().enumerate() {
        let q = r(a.x + 4.0 + (i % 4) as f32 * 36.0, a.y + 4.0 + (i / 4) as f32 * 38.0, 35.0, 36.0);
        if SOBRE.get() == Some(Z::Cosa(i)) { g.redondo(q, 6.0, 0x50FFFFFF, 0x286CC6FF); g.borde(q, 6.0, 0x80B5E6FF); }
        if let Some(m) = imagenes::pedir(H.get(), format!("m:r{px}:{}", p.display()), p.clone(), px, if imagenes::con_miniatura(p) { imagenes::Tipo::Miniatura } else { imagenes::Tipo::Icono }) { g.encajar(&m, r(q.x + 2.5, q.y + 3.0, 30.0, 30.0)); }
        z.push((q, Z::Cosa(i)));
    }
    let mut y = a.y + a.h + 4.0;
    if let Some(Z::Cosa(i)) = SOBRE.get() { if let Some(p) = v.get(i) { g.texto_v(&p.file_name().unwrap_or_default().to_string_lossy(), r(8.0, y, w - 16.0, 22.0), 11.0, 0xFFFFFFFF, false, Al::Cen); return y + 28.0; } }
    for (t, q, x, l) in [("Arrastrar todo", Z::Todas, 8.0, 98.0), ("Vaciar", Z::VaciarRepisa, 110.0, 50.0)] { let b = r(x, y, l, 22.0); boton_mini(g, t, b, SOBRE.get() == Some(q)); z.push((b, q)); }
    y += 28.0;
    y
}
fn m_tareas(g: &G, y: f32, w: f32, z: &mut Zs) -> f32 {
    let mut y = titulo_seccion(g, "Tareas", y, w) + 4.0;
    TAREAS.with_borrow(|v| for (i, (t, ok)) in v.iter().enumerate() {
        let l = g.lineas(t, w - 48.0, 11.5, 3);
        let a = r(4.0, y, w - 8.0, l.len() as f32 * 15.0 + 5.0);
        let s = matches!(SOBRE.get(), Some(Z::Tarea(k) | Z::BorrarTarea(k)) if k == i);
        if s { g.redondo(a, 6.0, 0x30FFFFFF, 0x146CC6FF); z.push((r(a.x + a.w - 18.0, a.y, 18.0, 20.0), Z::BorrarTarea(i))); }
        let c = r(9.0, y + 3.5, 12.0, 12.0);
        g.redondo(c, 3.0, if *ok { 0xE07FC4EE } else { 0x50020812 }, if *ok { 0xE0145A92 } else { 0x50020812 });
        g.borde(c, 3.0, 0xB0D6F3FF);
        if *ok { g.linea(c.x + 3.0, c.y + 6.0, c.x + 5.2, c.y + 8.5, 0xFFFFFFFF, 1.6); g.linea(c.x + 5.2, c.y + 8.5, c.x + 9.2, c.y + 3.5, 0xFFFFFFFF, 1.6); }
        for (k, t) in l.iter().enumerate() {
            let q = r(26.0, y + 2.0 + k as f32 * 15.0, w - 46.0, 15.0);
            g.texto_v(t, q, 11.5, if *ok { 0xFF8DB6D0 } else { 0xFFFFFFFF }, false, Al::Izq);
            if *ok { g.linea(28.0, q.y + 8.0, 26.0 + g.ancho(t, 11.5, false), q.y + 8.0, 0xA08DB6D0, 1.0); }
        }
        if s { cruz(g, a.x + a.w - 9.0, a.y + 10.0, SOBRE.get() == Some(Z::BorrarTarea(i))); }
        z.push((a, Z::Tarea(i)));
        y += a.h;
    });
    let b = r(8.0, y + 2.0, w - 16.0, 21.0);
    boton_mini(g, "+ Agregar tarea", b, SOBRE.get() == Some(Z::NuevaTarea));
    z.push((b, Z::NuevaTarea));
    y + 29.0
}
fn m_notas(g: &G, y: f32, w: f32, z: &mut Zs) -> f32 {
    let mut y = titulo_seccion(g, "Notas", y, w) + 6.0;
    NOTAS.with_borrow(|v| for (i, t) in v.iter().enumerate() {
        let l = g.lineas(t, w - 44.0, 12.0, 6);
        let a = r(10.0, y, w - 20.0, l.len() as f32 * 16.0 + 14.0);
        g.redondo(r(a.x + 1.0, a.y + 2.0, a.w, a.h), 4.0, 0x50000000, 0x50000000);
        g.redondo(a, 4.0, 0xF4FFF3B8, 0xF4FFDF85);
        for (k, t) in l.iter().enumerate() { g.texto(t, r(a.x + 8.0, a.y + 7.0 + k as f32 * 16.0, a.w - 14.0, 16.0), 12.0, 0xFF4A3510, false, Al::Izq); }
        if matches!(SOBRE.get(), Some(Z::Nota(k) | Z::BorrarNota(k)) if k == i) { crate::explorador::vista::equis(g, a.x + a.w - 9.0, a.y + 9.0, 3.2, 0xFF8A3A10, 1.5); z.push((r(a.x + a.w - 18.0, a.y, 18.0, 18.0), Z::BorrarNota(i))); }
        z.push((a, Z::Nota(i)));
        y += a.h + 6.0;
    });
    let b = r(8.0, y, w - 16.0, 21.0);
    boton_mini(g, "+ Agregar nota", b, SOBRE.get() == Some(Z::NuevaNota));
    z.push((b, Z::NuevaNota));
    y + 27.0
}
/// Lista para elegir qué módulos se ven y en qué orden.
fn editor(g: &G, w: f32, z: &mut Zs) {
    let mut y = titulo_seccion(g, "Módulos", 32.0, w) + 6.0;
    let v = MODS.with_borrow(|v| v.clone());
    for (i, (m, ver)) in v.iter().enumerate() {
        let a = r(4.0, y, w - 8.0, 30.0);
        let s = matches!(SOBRE.get(), Some(Z::Ver(k) | Z::Sube(k) | Z::Baja(k)) if k == i);
        if s { g.redondo(a, 6.0, 0x40FFFFFF, 0x186CC6FF); }
        let c = r(10.0, y + 9.0, 12.0, 12.0);
        g.redondo(c, 3.0, if *ver { 0xE07FC4EE } else { 0x50020812 }, if *ver { 0xE0145A92 } else { 0x50020812 });
        g.borde(c, 3.0, 0xB0D6F3FF);
        if *ver { g.linea(c.x + 3.0, c.y + 6.0, c.x + 5.2, c.y + 8.5, 0xFFFFFFFF, 1.6); g.linea(c.x + 5.2, c.y + 8.5, c.x + 9.2, c.y + 3.5, 0xFFFFFFFF, 1.6); }
        g.texto_v(info(*m).2, r(27.0, y, w - 76.0, 30.0), 12.0, if *ver { 0xFFFFFFFF } else { 0xFF8DB6D0 }, false, Al::Izq);
        for (k, (q, vivo)) in [(Z::Sube(i), i > 0), (Z::Baja(i), i + 1 < v.len())].into_iter().enumerate() {
            let b = r(w - 46.0 + k as f32 * 20.0, y + 5.0, 19.0, 20.0);
            if !vivo { continue; }
            if SOBRE.get() == Some(q) { g.redondo(b, 5.0, 0x706CC6FF, 0x48237CB8); }
            let (cx, cy, d) = (b.x + 9.5, b.y + 10.0, if k == 0 { -1.0 } else { 1.0 });
            g.poligono(&[(cx - 4.5, cy - 2.5 * d), (cx + 4.5, cy - 2.5 * d), (cx, cy + 3.5 * d)], 0xFFFFFFFF);
            z.push((b, q));
        }
        z.push((a, Z::Ver(i)));
        y += 31.0;
    }
    let b = r(34.0, y + 8.0, w - 68.0, 26.0);
    boton_mini(g, "Listo", b, SOBRE.get() == Some(Z::Listo));
    z.push((b, Z::Listo));
}

thread_local! { static FONDO: RefCell<Guardado> = RefCell::default(); }
fn dibujar(g: &G, _: f32, h: f32) {
    // siempre a su ancho completo: al deslizarse se va descubriendo
    let w = ANCHO;
    let mut z: Zs = vec![];
    let sobre = SOBRE.get();
    let t = unsafe { GetLocalTime() };
    FONDO.with(|f| g.guardado(f, clave_fondo(), |g| {
        g.grad(r(0.0, 0.0, w, h), vid(0x90245080), vid(0xA8071628));
        g.halo(r(-60.0, -120.0, w + 120.0, 420.0), 0x702FA6F0);
        g.halo(r(-80.0, h - 260.0, w + 160.0, 380.0), 0x4830D8C0);
        g.grad_h(r(0.0, 0.0, 26.0, h), 0x34FFFFFF, 0x00FFFFFF);
    }));
    g.rect(r(0.0, 0.0, 1.0, h), 0x90D5F0FF);
    let pie = h - 64.0;
    if EDITANDO.get() { editor(g, w, &mut z); } else {
        g.recorte(Some(r(0.0, 0.0, w, pie)));
        let mut dentro: Zs = vec![];
        let ini = -DESP.get();
        let mut y = ini;
        for (m, _) in MODS.with_borrow(|v| v.clone()).into_iter().filter(|m| m.1) {
            y = match m {
                M::Reloj => m_reloj(g, y, w, &t), M::Calendario => m_calendario(g, y, w, &t), M::Sistema => m_sistema(g, y, w, &mut dentro), M::Unidades => m_unidades(g, y, w, &mut dentro),
                M::Mascota => if anime::activo() && !crate::efectos::on(crate::efectos::K::Paseo) { m_mascota(g, y, w, &mut dentro) } else { y }, M::Clima => m_clima(g, y, w, &mut dentro), M::Musica => m_musica(g, y, w, &mut dentro),
                M::Repisa => m_repisa(g, y, w, &mut dentro), M::Tareas => m_tareas(g, y, w, &mut dentro), M::Notas => m_notas(g, y, w, &mut dentro),
            };
        }
        g.recorte(None);
        let (alto, max) = (y - ini, (y - ini - pie + 6.0).max(0.0));
        if DESP.get() > max { DESP.set(max); unsafe { let _ = InvalidateRect(Some(H.get()), None, false); } }
        if DESP.get() > 1.0 { g.grad(r(1.0, 0.0, w - 1.0, 36.0), 0xE0020812, 0x00020812); }
        if max > 0.0 {
            // sombra y barrita: hay más módulos fuera de la vista
            if DESP.get() < max - 1.0 { g.grad(r(1.0, pie - 26.0, w - 1.0, 26.0), 0x00020812, 0xA0020812); }
            let l = (pie * pie / alto).max(30.0);
            g.redondo(r(w - 4.0, 2.0 + (pie - l - 4.0) * DESP.get() / max, 3.0, l), 1.5, 0xA08FD8FF, 0x80519BC8);
        }
        for (a, q) in dentro { let b = (a.y + a.h).min(pie); if b > a.y { z.push((r(a.x, a.y, a.w, b - a.y), q)); } }
    }
    // botón para ocultar o fijar
    let b = r(w - 26.0, 6.0, 20.0, 20.0);
    if sobre == Some(Z::Ocultar) { g.redondo(b, 6.0, 0x706CC6FF, 0x48237CB8); g.borde(b, 6.0, 0x90A6E0FF); }
    let (bx, by) = (b.x + 10.0, b.y + 10.0);
    if modo() == Modo::Fija { for k in [-3.5, 1.5] { g.linea(bx + k, by - 4.0, bx + k + 3.5, by, 0xFFFFFFFF, 1.5); g.linea(bx + k + 3.5, by, bx + k, by + 4.0, 0xFFFFFFFF, 1.5); } }
    else { g.elipse(r(bx - 3.5, by - 6.0, 7.0, 7.0), 0xFFFFFFFF, 0xFFBFE6FF); g.linea(bx, by + 1.0, bx, by + 6.0, 0xFFFFFFFF, 1.6); }
    z.insert(0, (b, Z::Ocultar));

    // engranaje: elegir módulos
    let b = r(6.0, 6.0, 20.0, 20.0);
    if sobre == Some(Z::Editar) || EDITANDO.get() { g.redondo(b, 6.0, 0x706CC6FF, 0x48237CB8); g.borde(b, 6.0, 0x90A6E0FF); }
    for i in 0..8 { let a = i as f32 * 0.785; g.linea(b.x + 10.0 + a.cos() * 4.5, b.y + 10.0 + a.sin() * 4.5, b.x + 10.0 + a.cos() * 6.6, b.y + 10.0 + a.sin() * 6.6, 0xFFFFFFFF, 2.2); }
    g.aro(r(b.x + 6.0, b.y + 6.0, 8.0, 8.0), 0xFFFFFFFF, 2.0);
    z.insert(0, (b, Z::Editar));

    // colores
    let y = h - 58.0;
    g.rect(r(8.0, y - 3.0, w - 16.0, 1.0), 0x30CBEBFF);
    let (el, auto) = (tema::elegido(), tema::es_auto());
    for (i, (_, p)) in tema::TEMAS.iter().enumerate() {
        let c = r(8.0 + i as f32 * 17.2, y + 5.0, 14.0, 14.0);
        let (a, b) = (tema::traducir(0xFF8FD8FF, *p), tema::traducir(0xFF1C6FB0, *p));
        tema::crudo(|| g.elipse(c, a, b));
        if el == Some(i) || sobre == Some(Z::Tema(i)) { g.aro(r(c.x - 1.5, c.y - 1.5, 17.0, 17.0), if el == Some(i) { 0xFFFFFFFF } else { 0x90FFFFFF }, 1.5); }
        z.push((r(c.x - 1.7, c.y - 3.0, 17.2, 22.0), Z::Tema(i)));
    }
    let a = r(8.0, y + 28.0, w - 44.0, 22.0);
    g.redondo(a, 11.0, if auto { 0x806CC6FF } else { 0x28FFFFFF }, if auto { 0x58237CB8 } else { 0x0CFFFFFF });
    g.borde(a, 11.0, if auto || sobre == Some(Z::Auto) { 0xB0B5E6FF } else { 0x34CBEBFF });
    let f = r(w - 32.0, a.y, 24.0, 22.0);
    crate::explorador::vista::pildora(g, f, 7.0, sobre == Some(Z::Fondos));
    g.borde(r(f.x + 5.0, f.y + 5.0, 14.0, 12.0), 2.0, 0xFFFFFFFF);
    g.poligono(&[(f.x + 6.5, f.y + 15.5), (f.x + 10.5, f.y + 10.0), (f.x + 13.0, f.y + 13.0), (f.x + 14.5, f.y + 11.5), (f.x + 17.5, f.y + 15.5)], 0xFFFFFFFF);
    z.push((f, Z::Fondos));
    g.texto_v("Color según fondo", a, 11.5, 0xFFFFFFFF, auto, Al::Cen);
    z.push((a, Z::Auto));
    ZONAS.set(z);
}

fn medidor(g: &G, a: R, p: f32) {
    g.redondo(a, 4.0, 0xA0020812, 0x60305878);
    let l = (a.w - 2.0) * p.clamp(0.0, 1.0);
    if l > 3.0 {
        let (c1, c2) = if p > 0.9 { (0xFFF0A080, 0xFFB8431F) } else { (0xFFB5F0FF, 0xFF2C9AE0) };
        g.redondo(r(a.x + 1.0, a.y + 1.0, l, a.h - 2.0), 3.0, c1, c2);
    }
}

// las mismas notas se ven aquí y en el widget del escritorio
pub fn notas() -> Vec<String> { NOTAS.with_borrow(|v| v.clone()) }
pub fn nueva_nota() { entrada::pedir("Nueva nota", "Escribe aquí", "", |t| if !t.trim().is_empty() { NOTAS.with_borrow_mut(|v| v.push(t.trim().into())); guardar_listas(); }) }
pub fn editar_nota(i: usize) { entrada::pedir("Editar nota", "Escribe aquí", &notas().get(i).cloned().unwrap_or_default(), move |t| if !t.trim().is_empty() { NOTAS.with_borrow_mut(|v| if let Some(n) = v.get_mut(i) { *n = t.trim().into() }); guardar_listas(); }) }
pub fn borrar_nota(i: usize) { NOTAS.with_borrow_mut(|v| if i < v.len() { v.remove(i); }); guardar_listas(); }
pub fn uso_cpu() -> f32 { CPU.get().2 }
pub fn anotar(t: &str) { NOTAS.with_borrow_mut(|v| v.push(t.trim().into())); guardar_listas(); }
fn guardar_listas() {
    guardar("tareas.json", &TAREAS.with_borrow(|v| serde_json::to_string(v).unwrap_or_default()));
    guardar("notas.json", &NOTAS.with_borrow(|v| serde_json::to_string(v).unwrap_or_default()));
    unsafe { let _ = InvalidateRect(Some(H.get()), None, false); }
}
unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let rep = || { let _ = InvalidateRect(Some(h), None, false); };
    let encima = || { let (mut p, mut q) = (POINT::default(), RECT::default()); let _ = GetCursorPos(&mut p); let _ = GetWindowRect(h, &mut q); p.x >= q.left && p.x < q.right && p.y >= q.top && p.y < q.bottom };
    let zona = || { let (x, y) = raton(l, escala()); ZONAS.with(|z| z.borrow().iter().find(|z| z.0.contiene(x, y)).map(|z| z.1)) };
    let (auto, (v, hacia)) = (modo() == Modo::Auto, ASOMA.get());
    match m {
        WM_PAINT => pintar(h, escala(), dibujar),
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_TIMER => match w.0 {
            T_ANIMAR => {
                let n = (v + if hacia { 0.09 } else { -0.09 }).clamp(0.0, 1.0);
                ASOMA.set((n, hacia));
                colocar();
                if n == 0.0 || n == 1.0 { let _ = KillTimer(Some(h), T_ANIMAR); }
            }
            T_ESPERA => {
                let _ = KillTimer(Some(h), T_ESPERA);
                // con un botón apretado se está usando la barra de desplazamiento de otra ventana
                let libre = GetAsyncKeyState(VK_LBUTTON.0 as i32) >= 0;
                if auto && encima() != hacia && (hacia || libre) { mover(!hacia); }
            }
            T_FILO => {
                if !auto { let _ = KillTimer(Some(h), T_FILO); return LRESULT(0); }
                if juego_solo() { return LRESULT(0); }
                if hacia { return LRESULT(0); }
                let mut p = POINT::default();
                let _ = GetCursorPos(&mut p);
                let w = GetSystemMetrics(SM_CXSCREEN);
                // con otro monitor a la derecha, el mouse no se detiene en el borde: se da más margen
                let ancho = if GetSystemMetrics(SM_XVIRTUALSCREEN) + GetSystemMetrics(SM_CXVIRTUALSCREEN) > w { 12 } else { 5 };
                let fondo = GetSystemMetrics(SM_CYSCREEN) - (crate::barra::ALTO * escala()) as i32;
                let toca = p.x >= w - ancho && p.x < w + 1 && p.y >= 0 && p.y < fondo && GetAsyncKeyState(VK_LBUTTON.0 as i32) >= 0;
                ROCE.set(if toca { ROCE.get() + 1 } else { 0 });
                // un par de lecturas seguidas: rozar el borde no la abre
                if ROCE.get() >= 3 { ROCE.set(0); let _ = ShowWindow(h, SW_SHOWNOACTIVATE); let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); mover(true); }
            }
            T_PARPADEO => { let _ = KillTimer(Some(h), T_PARPADEO); PARPADEA.set(false); rep(); }
            _ => { if COMPLETA.get() { return LRESULT(0); } if modo() != Modo::Nunca || crate::escritorio::activo() { cpu(); } if modo() != Modo::Nunca {
                if anime::activo() && GetTickCount64() / 1000 % 4 == 0 { PARPADEA.set(true); SetTimer(Some(h), T_PARPADEO, 160, None); }
                if auto && v == 0.0 && !COMPLETA.get() { colocar(); }
                // por si el mouse se fue sin que Windows avisara
                if auto && v == 1.0 && !encima() { mover(false); }
                rep();
            } },
        },
        WM_MOUSEMOVE => {
            seguir_raton(h);
            if let (Some((x0, y0, q)), true) = (BAJA.get(), w.0 & 1 != 0) {
                let (x, y) = raton(l, escala());
                if (x - x0).abs() + (y - y0).abs() > 7.0 {
                    BAJA.set(None);
                    let _ = ReleaseCapture();
                    let v: Vec<PathBuf> = match q { Z::Cosa(i) => repisa::cosas().into_iter().skip(i).take(1).collect(), _ => repisa::cosas() };
                    if !v.is_empty() { ops::arrastrar(h, &v); repisa::limpiar(); rep(); }
                    return LRESULT(0);
                }
            }
            let z = if auto && v < 1.0 { None } else { zona() };
            if SOBRE.replace(z) != z { rep(); }
        }
        WM_MOUSELEAVE => { SOBRE.set(None); if auto && hacia { SetTimer(Some(h), T_ESPERA, 450, None); } rep(); }
        WM_LBUTTONDOWN => if let Some(z @ (Z::Cosa(_) | Z::Todas)) = zona() { let (x, y) = raton(l, escala()); BAJA.set(Some((x, y, z))); SetCapture(h); },
        WM_RBUTTONDOWN => {}
        WM_MOUSEWHEEL => { DESP.set((DESP.get() - (w.0 >> 16) as i16 as f32 / 120.0 * 60.0).max(0.0)); rep(); }
        imagenes::WM_IMAGEN => rep(),
        WM_LBUTTONUP => { if BAJA.take().is_some() { let _ = ReleaseCapture(); } match if auto && v < 1.0 { None } else { zona() } {
            Some(Z::Editar | Z::Listo) => { EDITANDO.set(!EDITANDO.get()); DESP.set(0.0); rep(); }
            Some(Z::Mascota) => { anime::saludar(); rep(); }
            Some(Z::Clima) => entrada::pedir("¿De qué ciudad quieres el clima?", "Por ejemplo: Valparaíso", "", |t| if !t.trim().is_empty() { clima::ciudad(&t) }),
            Some(Z::Musica(o)) => medios::mandar(o),
            Some(Z::Tarea(i)) => { TAREAS.with_borrow_mut(|v| if let Some(t) = v.get_mut(i) { t.1 ^= true }); guardar_listas(); }
            Some(Z::BorrarTarea(i)) => { TAREAS.with_borrow_mut(|v| if i < v.len() { v.remove(i); }); guardar_listas(); }
            Some(Z::NuevaTarea) => entrada::pedir("Nueva tarea", "¿Qué hay que hacer?", "", |t| if !t.trim().is_empty() { TAREAS.with_borrow_mut(|v| v.push((t.trim().into(), false))); guardar_listas(); }),
            Some(Z::NuevaNota) => nueva_nota(),
            Some(Z::Nota(i)) => editar_nota(i),
            Some(Z::BorrarNota(i)) => borrar_nota(i),
            Some(Z::Cosa(i)) => { if let Some(p) = repisa::cosas().get(i) { if p.is_dir() { crate::explorador::abrir_ventana(p.to_str()) } else { ops::abrir_archivo(h, p) } } }
            Some(Z::Todas) => {}
            Some(Z::VaciarRepisa) => { repisa::vaciar(); rep(); }
            Some(Z::Ver(i)) => { con_modulos(|v| if let Some(m) = v.get_mut(i) { m.1 ^= true }); rep(); }
            Some(Z::Sube(i)) => { con_modulos(|v| if i > 0 { v.swap(i, i - 1) }); rep(); }
            Some(Z::Baja(i)) => { con_modulos(|v| if i + 1 < v.len() { v.swap(i, i + 1) }); rep(); }
            Some(Z::Ocultar) => poner(if modo() == Modo::Fija { Modo::Auto } else { Modo::Fija }),
            Some(Z::Unidad(i)) => { let r = UNIDADES.lock().unwrap().get(i).map(|u| u.ruta.clone()); if let Some(r) = r { crate::explorador::abrir_ventana(Some(&r)); } }
            Some(Z::Tema(i)) => tema::elegir(Some(i)),
            Some(Z::Auto) => tema::elegir(None),
            Some(Z::Sistema) => abrir("taskmgr.exe", ""),
            Some(Z::Fondos) => crate::fondos::abrir_ventana(),
            None => {}
        } }
        WM_RBUTTONUP => match zona() { Some(Z::Cosa(i)) => { repisa::quitar(i); rep(); } Some(Z::Mascota) => crate::paseo::menu(h, false), _ => crate::barra::menu_colores() },
        WM_DEVICECHANGE => RELEER.store(true, Relaxed),
        x if x == WM_USER + 1 => match w.0 as u32 {
            ABN_POSCHANGED => if modo() == Modo::Fija && !juego_solo() { acoplar(h, ABE_RIGHT, grosor(), false); },
            _ => {}
        },
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
