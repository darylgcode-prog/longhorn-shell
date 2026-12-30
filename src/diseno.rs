//! Diseños completos: Longhorn (vidrio oscuro) y Colina (un XP moderno: barra azul, Inicio verde, ventanas claras).
//! El dibujo es el mismo; cada ventana dice con qué «piel» se pinta y `tema::color` traduce.
use crate::{anime, gfx::*, sistema::*, tema};
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

pub const NOMBRES: [&str; 2] = ["Longhorn", "Colina (XP moderno)"];
static CUAL: AtomicU8 = AtomicU8::new(9);
pub const FONDO: &[u8] = include_bytes!("../arte/fondo_xp.jpg");
/// Diseño de lo que se está dibujando; fuera de un dibujo, el general.
pub fn cual() -> usize { crate::partes::dibujando().map_or_else(general, |q| q.diseno as usize) }
pub fn general() -> usize {
    let n = CUAL.load(Relaxed);
    if n < 2 { return n as usize; }
    let n = if leer("diseno.txt").as_deref() == Some("1") { 1 } else { 0 };
    CUAL.store(n, Relaxed);
    n as usize
}
pub fn colina() -> bool { cual() == 1 }
/// Cambia el diseño. El color y el fondo se guardan para devolverlos al volver a Longhorn.
pub fn elegir(n: usize) {
    if n == general() { return; }
    CUAL.store(n as u8, Relaxed);
    guardar("diseno.txt", &n.to_string());
    if n == 1 {
        guardar("diseno_tema.txt", &leer("tema.txt").unwrap_or("auto".into()));
        guardar("diseno_fondo.txt", &match fondo_tipo() { Some("archivo") => format!("archivo {}", leer("fondo_ruta.txt").unwrap_or_default()), Some(t) => t.into(), None => "nada".into() });
        // el azul de siempre; se puede cambiar después
        guardar("tema.txt", "0");
        poner_fondo(Some("colina"));
    } else {
        if tema::elegido() == Some(0) { guardar("tema.txt", &leer("diseno_tema.txt").unwrap_or("auto".into())); }
        if fondo_tipo() == Some("colina") {
            let a = leer("diseno_fondo.txt").unwrap_or_default();
            match a.split_once(' ') { Some(("archivo", p)) => poner_fondo_archivo(std::path::Path::new(p)), _ if a == "longhorn" || a == "anime" => poner_fondo(Some(&a)), _ => poner_fondo(None) }
        }
    }
    anime::olvidar_imagenes();
    crate::paseo::olvidar_imagenes();
    tema::releer();
    tema::renovar();
    crate::partes::revestir();
    crate::paseo::gesto(crate::alma::Gesto::Feliz, 3500);
    anime::decir(if n == 1 { "¿Te gusta mi uniforme nuevo?" } else { "¡De vuelta a mis colores!" });
}

/// Con qué piel se dibuja cada ventana nuestra.
pub fn piel_de(h: HWND) -> tema::Piel {
    if !colina() { return tema::Piel::Vidrio; }
    let mut c = [0u16; 48];
    let n = unsafe { GetClassNameW(h, &mut c) } as usize;
    match String::from_utf16_lossy(&c[..n]).as_str() {
        // fotos, videos, efectos y lo que va sobre el fondo de pantalla siguen oscuros
        "LonghornBarra" | "LonghornBarraDos" | "LonghornApagar" | "LonghornVisor" | "LonghornCine" | "LonghornPantalla" | "LonghornControles" | "LonghornCascada" | "LonghornEscritorio" | "LonghornAdorno" | "LonghornArranque" => tema::Piel::Vidrio,
        _ => tema::Piel::Clara,
    }
}

// ---------- piezas propias del diseño Colina ----------
pub fn barra(g: &G, w: f32, h: f32) {
    g.grad(r(0.0, 0.0, w, h), cuerpo(0xFF3F8DF2), cuerpo(0xFF1C4FC0));
    g.grad(r(0.0, 0.0, w, h * 0.5), 0x60FFFFFF, 0x06FFFFFF);
    g.grad(r(0.0, h - 10.0, w, 10.0), 0x000A2A80, 0x500A2A80);
    g.rect(r(0.0, 0.0, w, 1.0), 0xC0BBDCFF);
}
/// El botón Inicio: verde pasto, con la esquina derecha redonda.
pub fn boton_inicio(g: &G, a: R, vivo: bool) {
    tema::crudo(|| {
        let q = r(a.x - 16.0, a.y, a.w + 12.0, a.h);
        g.redondo(r(q.x + 3.0, q.y, q.w, q.h), 14.0, 0x50062A60, 0x50062A60);
        g.redondo(q, 14.0, if vivo { 0xFF8ADB62 } else { 0xFF6CC64C }, if vivo { 0xFF34952B } else { 0xFF257F22 });
        g.redondo(r(q.x, q.y + 1.0, q.w - 4.0, q.h * 0.46), 12.0, 0x80FFFFFF, 0x10FFFFFF);
        g.borde(q, 14.0, 0xA0D8FFC0);
        emblema(g, 20.0, a.h / 2.0, 25.0);
    });
}
/// Emblema propio: un sol sobre dos lomas, dentro de un círculo de cielo.
pub fn emblema(g: &G, cx: f32, cy: f32, d: f32) {
    let k = d / 24.0;
    let a = r(cx - d / 2.0, cy - d / 2.0, d, d);
    g.elipse(a, 0xFF8FD0FF, 0xFF2C7CE8);
    g.elipse(r(cx - 1.0 * k, cy - 7.6 * k, 7.0 * k, 7.0 * k), 0xFFFFF0A0, 0xFFFFC22E);
    // lomas recortadas por el borde del círculo
    let arco = |y: f32, f: &dyn Fn(f32) -> f32, c: u32| {
        let mut p: Vec<(f32, f32)> = vec![];
        for i in 0..=16 { let x = -11.2 + i as f32 * 1.4; let m = (125.0f32 - x * x).max(0.0).sqrt(); p.push((cx + x * k, cy + (y + f(x)).min(m) * k)); }
        for i in (0..=16).rev() { let x = -11.2 + i as f32 * 1.4; let m = (125.0f32 - x * x).max(0.0).sqrt(); p.push((cx + x * k, cy + m * k)); }
        g.poligono(&p, c);
    };
    arco(2.0, &|x| -2.6 * (-((x - 5.0) / 6.0).powi(2)).exp(), 0xFF8FDD55);
    arco(5.0, &|x| -3.4 * (-((x + 5.0) / 6.5).powi(2)).exp(), 0xFF3FA535);
    g.elipse(r(a.x + d * 0.16, a.y + d * 0.04, d * 0.68, d * 0.4), 0x90FFFFFF, 0x08FFFFFF);
    g.aro(a, 0xE0FFFFFF, 1.2);
}
/// Bandeja celeste al final de la barra.
pub fn bandeja(g: &G, a: R) {
    g.grad(a, 0xFF38BDF6, 0xFF0D78D8);
    g.grad(r(a.x, a.y, a.w, a.h * 0.45), 0x58FFFFFF, 0x08FFFFFF);
    g.rect(r(a.x, a.y, 1.0, a.h), 0x90052A78);
    g.rect(r(a.x + 1.0, a.y, 1.0, a.h), 0x80C4ECFF);
}
/// Renglón elegido: azul intenso con texto blanco.
pub fn elegido(g: &G, a: R) { tema::con_piel(tema::Piel::Vidrio, || { g.redondo(a, 6.0, 0xFF4C9BFA, 0xFF1B59D2); g.redondo(r(a.x + 1.0, a.y + 1.0, a.w - 2.0, a.h * 0.45), 5.0, 0x58FFFFFF, 0x08FFFFFF); }); }
/// Botones de la ventana: azules, y el de cerrar rojo.
pub fn boton_ventana(g: &G, a: R, cerrar: bool, sobre: bool) -> R {
    let q = r(a.x + (a.w - 28.0) / 2.0, 6.0, 28.0, 24.0);
    let (c1, c2) = match (cerrar, sobre) { (true, false) => (0xFFF7906E, 0xFFD23A18), (true, true) => (0xFFFFAE90, 0xFFEE4A20), (false, false) => (0xFF6FB2FF, 0xFF2360D6), _ => (0xFFA6D2FF, 0xFF3F86F4) };
    g.redondo(q, 6.0, c1, c2);
    g.redondo(r(q.x + 1.5, q.y + 1.5, q.w - 3.0, 9.0), 4.5, 0x70FFFFFF, 0x10FFFFFF);
    g.borde(q, 6.0, 0xE0FFFFFF);
    q
}
pub fn saludo() -> String {
    let h = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }.wHour;
    let n = crate::alma::ver().nombre;
    let n = if n.is_empty() { std::env::var("USERNAME").unwrap_or_default() } else { n };
    format!("{}, {n}", match h { 5..=11 => "Buenos días", 12..=19 => "Buenas tardes", _ => "Buenas noches" })
}
pub fn tiempo() -> String { match crate::clima::estado() { crate::clima::Estado::Listo(c) => format!("{:.0}°  {}", c.t, c.ciudad), _ => String::new() } }
/// Iconos de la columna derecha de Inicio, en el orden de sus renglones. Dibujo propio, 20 x 20.
pub fn icono_menu(g: &G, i: usize, x: f32, y: f32) {
    let carpeta = || crate::barra::carpeta_icono(g, x, y + 1.0, 20.0);
    match i {
        0 => { carpeta(); g.redondo(r(x + 9.0, y + 7.0, 9.0, 11.0), 1.5, 0xFFFFFFFF, 0xFFDDE9FA); for k in 0..3 { g.rect(r(x + 11.0, y + 9.5 + k as f32 * 2.4, 5.0, 1.1), 0xFF4A83D0); } }
        1 => { carpeta(); g.redondo(r(x + 7.0, y + 8.0, 12.0, 10.0), 1.5, 0xFFFFFFFF, 0xFFFFFFFF); g.rect(r(x + 8.2, y + 9.2, 9.6, 7.6), 0xFF7CC4FF); g.poligono(&[(x + 8.2, y + 16.8), (x + 11.5, y + 12.0), (x + 14.0, y + 14.4), (x + 15.4, y + 13.2), (x + 17.8, y + 16.8)], 0xFF3FA535); }
        2 => { carpeta(); g.elipse(r(x + 8.0, y + 13.5, 5.0, 4.4), 0xFF9A6CF0, 0xFF6A3CC8); g.linea(x + 12.4, y + 15.0, x + 12.4, y + 7.5, 0xFF6A3CC8, 1.6); g.linea(x + 12.4, y + 7.5, x + 16.5, y + 9.0, 0xFF6A3CC8, 1.8); }
        3 => { carpeta(); g.elipse(r(x + 8.0, y + 7.5, 11.0, 11.0), 0xFF7FD45C, 0xFF237F22); g.linea(x + 13.5, y + 9.8, x + 13.5, y + 15.4, 0xFFFFFFFF, 1.7); g.linea(x + 10.9, y + 13.0, x + 13.5, y + 15.6, 0xFFFFFFFF, 1.7); g.linea(x + 16.1, y + 13.0, x + 13.5, y + 15.6, 0xFFFFFFFF, 1.7); }
        4 => { g.redondo(r(x, y + 1.0, 20.0, 14.0), 2.5, 0xFFF2F6FB, 0xFF9DB2CC); g.redondo(r(x + 1.8, y + 2.8, 16.4, 10.2), 1.0, 0xFF7CCBFF, 0xFF1D6FD0); g.redondo(r(x + 5.5, y + 16.0, 9.0, 2.6), 1.2, 0xFFE3EBF5, 0xFF9DB2CC); }
        6 => { for k in 0..8 { let a = k as f32 * 0.785; g.linea(x + 10.0 + a.cos() * 6.0, y + 10.0 + a.sin() * 6.0, x + 10.0 + a.cos() * 8.4, y + 10.0 + a.sin() * 8.4, 0xFF7286A0, 3.4); } g.elipse(r(x + 3.0, y + 3.0, 14.0, 14.0), 0xFFB9C8DA, 0xFF64788F); g.elipse(r(x + 6.5, y + 6.5, 7.0, 7.0), 0xFF7CCBFF, 0xFF1D55CC); }
        7 => { g.redondo(r(x + 1.0, y + 2.0, 18.0, 16.0), 3.0, 0xFFF4F8FE, 0xFFC4D6EE); g.borde(r(x + 1.0, y + 2.0, 18.0, 16.0), 3.0, 0xFF6C94CC); for (k, (d, c)) in [(9.0, 0xFF3FA535), (4.0, 0xFFF0A02A), (7.0, 0xFF2C7CE8u32)].into_iter().enumerate() { let yy = y + 6.0 + k as f32 * 4.0; g.linea(x + 4.0, yy, x + 16.0, yy, 0xFF9DB4D4, 1.3); g.elipse(r(x + 2.5 + d, yy - 1.9, 3.8, 3.8), c, c); } }
        8 => { g.redondo(r(x, y + 2.0, 20.0, 16.0), 2.5, 0xFF2C3A4E, 0xFF0B121C); g.borde(r(x, y + 2.0, 20.0, 16.0), 2.5, 0xFF8FA6C4); g.linea(x + 4.0, y + 7.0, x + 7.0, y + 10.0, 0xFFFFFFFF, 1.5); g.linea(x + 7.0, y + 10.0, x + 4.0, y + 13.0, 0xFFFFFFFF, 1.5); g.linea(x + 9.0, y + 13.5, x + 14.0, y + 13.5, 0xFFFFFFFF, 1.5); }
        9 => crate::buscador::icono(g, x - 1.0, y - 1.0),
        10 => { g.redondo(r(x + 1.0, y + 3.0, 18.0, 14.0), 2.5, 0xFFFFFFFF, 0xFFDCE8FA); g.redondo(r(x + 1.0, y + 3.0, 18.0, 5.0), 2.0, 0xFF4A9BF8, 0xFF1D55CC); g.poligono(&[(x + 7.5, y + 9.5), (x + 7.5, y + 15.5), (x + 13.0, y + 12.5)], 0xFF3FA535); }
        _ => { g.elipse(r(x + 1.0, y + 1.0, 18.0, 18.0), 0xFFF7906E, 0xFFC83414); g.linea(x + 6.0, y + 10.0, x + 14.0, y + 10.0, 0xFFFFFFFF, 2.0); g.linea(x + 11.0, y + 7.0, x + 14.0, y + 10.0, 0xFFFFFFFF, 2.0); g.linea(x + 11.0, y + 13.0, x + 14.0, y + 10.0, 0xFFFFFFFF, 2.0); }
    }
}
/// Franja azul de título, para ventanas y paneles.
pub fn titulo(g: &G, a: R) {
    g.grad(a, 0xFF4A9BF8, 0xFF1D55CC);
    g.grad(r(a.x, a.y, a.w, a.h * 0.42), 0x70FFFFFF, 0x0CFFFFFF);
    g.rect(r(a.x, a.y + a.h - 1.0, a.w, 1.0), 0x80082C80);
}

// ---------- ventana para elegir ----------
use std::cell::Cell;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
thread_local! { static V: Cell<HWND> = Cell::default(); static SOBRE: Cell<usize> = const { Cell::new(9) }; }
const VW: f32 = 640.0;
const VH: f32 = 352.0;
pub fn abrir_selector() {
    unsafe {
        if IsWindow(Some(V.get())).as_bool() { let _ = SetForegroundWindow(V.get()); return; }
        clase(w!("LonghornDiseno"), Some(wp));
        let s = escala();
        let (w, a) = ((VW * s) as i32, (VH * s) as i32);
        let Ok(h) = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST, w!("LonghornDiseno"), w!("Diseño"), WS_POPUP, (GetSystemMetrics(SM_CXSCREEN) - w) / 2, (GetSystemMetrics(SM_CYSCREEN) - a) / 2, w, a, None, None, None, None) else { return };
        acrilico(h);
        redondear(h);
        V.set(h);
        let _ = ShowWindow(h, SW_SHOW);
        let _ = SetForegroundWindow(h);
    }
}
fn carta(i: usize) -> R { r(20.0 + i as f32 * 305.0, 58.0, 295.0, 246.0) }
fn cruz() -> R { r(VW - 38.0, 12.0, 26.0, 26.0) }
/// Escritorio en miniatura con el diseño `i`.
fn muestra(g: &G, i: usize, a: R) {
    tema::crudo(|| {
        g.recorte(Some(a));
        if i == 0 {
            g.grad(a, 0xFF1E3F70, 0xFF7FB2D8);
            for k in 0..8 { let y = a.y + 78.0 + k as f32 * 3.0; g.curva([a.x - 5.0, y + 12.0, a.x + 80.0, y - 30.0, a.x + 170.0, y + 30.0, a.x + a.w + 5.0, y - 14.0], 0x30FFFFFF, 6.0); }
            g.elipse(r(a.x - 60.0, a.y + a.h - 48.0, a.w + 40.0, 110.0), 0xFF3E8A70, 0xFF1F5A50);
        } else {
            g.grad(a, 0xFF2A6FDC, 0xFFBFE2FF);
            for (x, y, w) in [(20.0, 22.0, 60.0), (150.0, 12.0, 80.0), (100.0, 46.0, 50.0)] { g.elipse(r(a.x + x, a.y + y, w, 13.0), 0xE0FFFFFF, 0x70FFFFFF); }
            g.elipse(r(a.x + 40.0, a.y + a.h - 66.0, a.w + 60.0, 150.0), 0xFF9BDB4A, 0xFF3C9A30);
            g.elipse(r(a.x - 90.0, a.y + a.h - 42.0, a.w, 110.0), 0xFF77C83A, 0xFF2F8A2C);
        }
        let v = r(a.x + 52.0, a.y + 26.0, 150.0, 84.0);
        if i == 0 {
            g.redondo(v, 7.0, 0xE8163A62, 0xE8071426);
            g.halo(r(v.x + 60.0, v.y - 30.0, 120.0, 80.0), 0x6030D8C0);
            g.redondo(r(v.x + 42.0, v.y + 24.0, 102.0, 54.0), 5.0, 0xA0081A30, 0xA0050F1E);
            g.borde(v, 7.0, 0x90CBEBFF);
        } else {
            g.redondo(v, 7.0, 0xFFF4F8FF, 0xFFDDE9FB);
            g.redondo(r(v.x, v.y, v.w, 15.0), 6.0, 0xFF4A9BF8, 0xFF1D55CC);
            g.rect(r(v.x, v.y + 10.0, v.w, 9.0), 0xFFEAF2FD);
            g.grad(r(v.x, v.y + 19.0, 38.0, v.h - 24.0), 0xFF8FB6F2, 0xFF6A8EE0);
            g.redondo(r(v.x + 4.0, v.y + 24.0, 30.0, 26.0), 3.0, 0xFFF4F8FF, 0xFFE3ECFC);
            g.redondo(r(v.x + 42.0, v.y + 22.0, 102.0, 56.0), 4.0, 0xFFFFFFFF, 0xFFFFFFFF);
            g.borde(v, 7.0, 0xFF1D55CC);
        }
        for k in 0..3 { crate::barra::carpeta_icono(g, v.x + 52.0 + k as f32 * 30.0, v.y + 38.0, 20.0); }
        let b = r(a.x, a.y + a.h - 17.0, a.w, 17.0);
        if i == 0 { g.grad(b, 0xF0335C86, 0xF0071628); g.grad(r(b.x, b.y, b.w, 8.0), 0x50FFFFFF, 0x10FFFFFF); g.elipse(r(b.x + 5.0, b.y + 2.5, 12.0, 12.0), 0xFFB6DDF5, 0xFF2F7FB5); }
        else { g.grad(b, 0xFF3F8DF2, 0xFF1C4FC0); g.redondo(r(b.x - 8.0, b.y, 50.0, 17.0), 6.0, 0xFF6CC64C, 0xFF257F22); g.grad(r(b.x + b.w - 44.0, b.y, 44.0, 17.0), 0xFF38BDF6, 0xFF0D78D8); emblema(g, b.x + 11.0, b.y + 8.5, 12.0); }
        g.recorte(None);
    });
    let p = if i == 0 { crate::anime::original() } else { crate::anime::de_colina() };
    if let Some(p) = p { g.encajar(&p, r(a.x + a.w - 74.0, a.y + a.h - 92.0, 64.0, 76.0)); }
}
unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let zona = || { let (x, y) = raton(l, escala()); if cruz().contiene(x, y) { 8 } else { (0..2).find(|i| carta(*i).contiene(x, y)).unwrap_or(9) } };
    match m {
        WM_PAINT => pintar(h, escala(), |g, w, a| {
            g.grad(r(0.0, 0.0, w, a), vid(0xD0245080), vid(0xE8071628));
            g.halo(r(-100.0, -140.0, 460.0, 340.0), 0x702FA6F0);
            g.borde(r(0.0, 0.0, w, a), 8.0, 0x90CBEBFF);
            g.texto_v("Elige el diseño", r(22.0, 14.0, 400.0, 32.0), 20.0, 0xFFFFFFFF, true, Al::Izq);
            for i in 0..2 {
                let c = carta(i);
                let (m, s) = (cual() == i, SOBRE.get() == i);
                g.redondo(c, 12.0, if m { 0x805CC2FF } else if s { 0x50FFFFFF } else { 0x28FFFFFF }, if m { 0x701B6FAE } else { 0x10FFFFFF });
                g.borde(c, 12.0, if m || s { 0xF0B5E6FF } else { 0x50CBEBFF });
                muestra(g, i, r(c.x + 10.0, c.y + 10.0, c.w - 20.0, 158.0));
                g.texto_v(NOMBRES[i], r(c.x + 12.0, c.y + 174.0, c.w - 24.0, 24.0), 15.0, 0xFFFFFFFF, true, Al::Izq);
                g.texto_v(if i == 0 { "Vidrio oscuro, reflejos y aurora" } else { "Barra azul, Inicio verde y ventanas claras" }, r(c.x + 12.0, c.y + 196.0, c.w - 24.0, 20.0), 12.0, 0xFFC9E6F8, false, Al::Izq);
                if m { g.texto_v("En uso", r(c.x + 12.0, c.y + 216.0, c.w - 24.0, 20.0), 12.0, 0xFF8FD8FF, true, Al::Izq); }
            }
            g.texto_v("Tus ajustes se conservan. El color y el fondo vuelven solos al cambiar de diseño.", r(22.0, a - 38.0, w - 44.0, 24.0), 12.0, 0xFFC9E6F8, false, Al::Izq);
            let c = cruz();
            if SOBRE.get() == 8 { g.redondo(c, 7.0, 0xF0F08A70, 0xF0A8351A); }
            crate::explorador::vista::equis(g, c.x + 13.0, c.y + 13.0, 4.0, 0xFFFFFFFF, 1.7);
        }),
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEMOVE => { let z = zona(); if SOBRE.replace(z) != z { seguir_raton(h); let _ = InvalidateRect(Some(h), None, false); } }
        WM_MOUSELEAVE => { SOBRE.set(9); let _ = InvalidateRect(Some(h), None, false); }
        WM_LBUTTONDOWN => if zona() == 9 { let _ = ReleaseCapture(); SendMessageW(h, WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), Some(LPARAM(0))); },
        WM_LBUTTONUP => match zona() { 8 => { let _ = DestroyWindow(h); } n @ 0..=1 => elegir(n), _ => {} },
        WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) { VK_ESCAPE => { let _ = DestroyWindow(h); } VK_LEFT => elegir(0), VK_RIGHT => elegir(1), _ => {} },
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
