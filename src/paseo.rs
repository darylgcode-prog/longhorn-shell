//! La mascota suelta por la pantalla: camina sobre la barra, salta al borde de las ventanas, se sienta,
//! y se duerme si no hay nadie. Se la puede tomar con el mouse y soltar donde sea.
use crate::{alma::{self, Gesto, Hacer}, anime, gfx::*, lateral, medios, ops, sistema::*, tema};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum P { Normal, Parpadeo, Feliz, Paso1, Paso2, Sentada1, Sentada2, SentadaOjos, Dormida, Lee, Come, Estornuda, Asombro, Regalo, Carino, Saluda, Piensa, Triste, Bosteza, Poder1, Poder2, Poder3 }
macro_rules! arte {
    ($c:literal, $p:literal) => { include_bytes!(concat!("../arte/", $c, "_", $p, ".png")) as &[u8] };
    ($c:literal) => { [arte!($c, "normal"), arte!($c, "parpadeo"), arte!($c, "feliz"), arte!($c, "paso1"), arte!($c, "paso2"), arte!($c, "sentada1"), arte!($c, "sentada2"), arte!($c, "sentada_ojos"), arte!($c, "dormida"),
        arte!($c, "lee"), arte!($c, "come"), arte!($c, "estornuda"), arte!($c, "asombro"), arte!($c, "regalo"), arte!($c, "carino"), arte!($c, "saluda"), arte!($c, "piensa"), arte!($c, "triste"), arte!($c, "bosteza"),
        arte!($c, "poder1"), arte!($c, "poder2"), arte!($c, "poder3")] };
}
/// En el orden de `anime::vestuario`: Tsuno, Tsuno de Colina y las demás mascotas.
const ARTE: [[&[u8]; 22]; 7] = [arte!("tsuno"), arte!("xp/tsuno"), arte!("kai"), arte!("tora"), arte!("yoru"), arte!("hoshi"), arte!("ren")];
/// Cuánto dura el poder de una mascota.
const PODER_MS: u64 = 3400;
#[derive(Clone, Copy, PartialEq, Debug)]
enum Q { Parada, Camina(f32), Sentada, Duerme, Salta { de: (f32, f32), a: isize, x: f32, t: f32 }, Cae(f32), Tomada }
/// Medidas lógicas: ventana, y la línea donde apoya los pies (o se sienta).
const W: f32 = 210.0;
const H: f32 = 208.0;
const PISO: f32 = 184.0;
const AN: f32 = 92.0;
/// Lo que deja libre a la derecha: ahí están minimizar y cerrar.
const BOTONES: f32 = 200.0;
struct T { h: HWND, x: f32, y: f32, q: Q, /** ventana donde está; 0 es la barra */ base: isize, antes: RECT, hasta: u64, izq: bool, agarre: (f32, f32, bool), clave: String, visible: bool, desde: u64, animo: u64,
    gesto: (Gesto, u64), hacer: (Hacer, u64), /** caricias: x anterior, cuánto se ha frotado, desde cuándo */ frote: (f32, f32, u64), ocupado: bool, seg: u64, /** en este poder, la ninja ya apareció en otro lado */ salto: bool }
/// La pelota, mientras se juega.
struct Bola { h: HWND, x: f32, y: f32, vx: f32, vy: f32, hasta: u64, tomada: Option<(f32, f32, u64)> }
thread_local! {
    static BOLA: RefCell<Option<Bola>> = const { RefCell::new(None) };
    static A: RefCell<Option<T>> = const { RefCell::new(None) };
    static I: RefCell<HashMap<(P, bool, i32), Rc<Pix>>> = RefCell::default();
}
fn ya() -> u64 { unsafe { GetTickCount64() } }
fn azar() -> f32 { anime::azar() }

pub fn activa() -> bool { A.with_borrow(|a| a.is_some()) }
pub fn iniciar() {
    if activa() { return; }
    unsafe {
        clase(w!("LonghornTsuno"), Some(wp));
        let s = escala();
        let Ok(h) = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, w!("LonghornTsuno"), w!("Tsuno"), WS_POPUP, -900, -900, (W * s) as i32, (H * s) as i32, None, None, None, None) else { return };
        let x = suelo().0 * 0.7;
        // entra cayendo desde arriba
        A.set(Some(T { h, x, y: -40.0 * s, q: Q::Cae(0.0), base: 0, antes: RECT::default(), hasta: 0, izq: false, agarre: (0.0, 0.0, false), clave: String::new(), visible: false, desde: ya(), animo: 0, gesto: (Gesto::Ninguno, 0), hacer: (Hacer::Nada, 0), frote: (0.0, 0.0, 0), ocupado: false, seg: 0, salto: false }));
        SetTimer(Some(h), 1, 33, None);
    }
}
pub fn olvidar_imagenes() { I.with(|i| i.borrow_mut().clear()); editar(|a| a.clave.clear()); }
pub fn quitar() { guardar_bola(); if let Some(a) = A.take() { unsafe { let _ = DestroyWindow(a.h); } } }
/// Dónde está, para abrir la conversación a su lado.
pub fn donde() -> Option<i32> { A.with(|a| a.try_borrow().ok().and_then(|a| a.as_ref().map(|a| a.x as i32))) }
fn editar(f: impl FnOnce(&mut T)) { A.with(|a| if let Ok(mut a) = a.try_borrow_mut() { if let Some(a) = a.as_mut() { f(a) } }) }
fn hacer_gesto(a: &mut T, g: Gesto, ms: u64) {
    a.gesto = (g, ya() + ms);
    // los gestos se hacen de pie
    if matches!(a.q, Q::Sentada | Q::Camina(_)) && g != Gesto::Ninguno { a.q = Q::Parada; }
    if a.q == Q::Parada { a.hasta = a.hasta.max(ya() + ms); }
}
pub fn gesto(g: Gesto, ms: u64) { editar(|a| if a.q != Q::Duerme { hacer_gesto(a, g, ms) }) }
pub fn venir() { let mut p = POINT::default(); unsafe { let _ = GetCursorPos(&mut p); } editar(|a| { if a.base != 0 { caer(a); } else { a.q = Q::Camina(p.x as f32); } a.gesto.0 = Gesto::Ninguno; }) }
pub fn alimentar() { let t = alma::comer(); editar(|a| { if a.q == Q::Duerme { a.q = Q::Parada; } hacer_gesto(a, Gesto::Come, 4200) }); anime::decir(&t); }
/// Muestra su poder: junta fuerza, lo suelta y vuelve a la calma. Si viene cayendo, lo hace al aterrizar.
pub fn poder() {
    let mut va = false;
    editar(|a| if !matches!(a.q, Q::Tomada | Q::Salta { .. }) {
        if a.q == Q::Duerme { a.q = Q::Parada; }
        a.salto = false;
        hacer_gesto(a, Gesto::Poder, PODER_MS + if matches!(a.q, Q::Cae(_)) { 1200 } else { 0 });
        va = true;
    });
    if va { anime::decir(anime::esta().poder); }
}
/// Lo mismo, pedido desde Configuración: si estaba guardada, sale primero.
pub fn pedir_poder() { if !crate::efectos::on(crate::efectos::K::Paseo) { crate::efectos::poner(crate::efectos::K::Paseo, true); } poder(); }
/// (ancho útil, altura del borde de la barra)
fn suelo() -> (f32, f32) {
    unsafe {
        let mut b = RECT::default();
        let _ = GetWindowRect(crate::barra::hwnd(), &mut b);
        let w = GetSystemMetrics(SM_CXSCREEN) - if lateral::modo() == lateral::Modo::Fija { lateral::ocupa() } else { 0 };
        (w as f32, b.top as f32)
    }
}
fn marco(h: HWND) -> RECT {
    use windows::Win32::Graphics::Dwm::*;
    let mut q = RECT::default();
    unsafe { if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut q as *mut _ as *mut _, size_of::<RECT>() as u32).is_err() || q.right <= q.left { let _ = GetWindowRect(h, &mut q); } }
    q
}
/// ¿Se ve ese borde en ese punto, o hay otra ventana encima?
fn asoma(h: HWND, x: f32, y: i32, s: f32) -> bool {
    use windows::Win32::Graphics::Dwm::*;
    // se recorren las ventanas de adelante hacia atrás: preguntar por el punto devolvería a la propia Tsuno
    let ve = |px: i32, py: i32| unsafe {
        let mut w = GetTopWindow(None).ok();
        for _ in 0..600 {
            let Some(v) = w else { break };
            if v == h { return true; }
            let mut q = RECT::default();
            let ex = GetWindowLongW(v, GWL_EXSTYLE) as u32;
            if IsWindowVisible(v).as_bool() && ex & WS_EX_TRANSPARENT.0 == 0 && GetWindowRect(v, &mut q).is_ok() && px >= q.left && px < q.right && py >= q.top && py < q.bottom {
                let mut c = [0u16; 24];
                let n = GetClassNameW(v, &mut c) as usize;
                let mut oculta = 0u32;
                let _ = DwmGetWindowAttribute(v, DWMWA_CLOAKED, &mut oculta as *mut _ as *mut _, 4);
                if oculta == 0 && String::from_utf16_lossy(&c[..n]) != "LonghornTsuno" { return false; }
            }
            w = GetWindow(v, GW_HWNDNEXT).ok();
        }
        false
    };
    [-0.4f32, 0.4].iter().any(|d| ve((x + d * AN * s) as i32, y + 6))
}
fn sirve(h: HWND, s: f32) -> Option<RECT> {
    unsafe {
        if !IsWindow(Some(h)).as_bool() || IsIconic(h).as_bool() || IsZoomed(h).as_bool() || !IsWindowVisible(h).as_bool() { return None; }
        let q = marco(h);
        ((q.right - q.left) as f32 > 320.0 * s && q.top as f32 > 130.0 * s && (q.top as f32) < suelo().1 - 60.0 * s).then_some(q)
    }
}
fn tapada() -> bool {
    unsafe {
        if juego() { return true; }
        let f = GetForegroundWindow();
        if f.is_invalid() { return false; }
        if IsZoomed(f).as_bool() { return true; }
        let mut c = [0u16; 32];
        let n = GetClassNameW(f, &mut c) as usize;
        let c = String::from_utf16_lossy(&c[..n]);
        if c == "Progman" || c == "WorkerW" || c.starts_with("Longhorn") { return c == "LonghornCascada"; }
        let q = marco(f);
        q.left <= 0 && q.top <= 0 && q.right >= GetSystemMetrics(SM_CXSCREEN) && q.bottom >= GetSystemMetrics(SM_CYSCREEN)
    }
}
fn quieto_hace() -> u64 {
    unsafe {
        let mut l = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, ..Default::default() };
        if !GetLastInputInfo(&mut l).as_bool() { return 0; }
        let n = (ya() as u32).wrapping_sub(l.dwTime) as u64;
        #[cfg(feature = "volcar")]
        if std::path::Path::new("Z:\\tmp\\sueno_prueba").exists() { return 999_000; }
        n
    }
}
fn latir() {
    #[cfg(feature = "volcar")]
    let reloj = std::time::Instant::now();
    let tapa = tapada();
    let Some(mut a) = A.take() else { return };
    let s = escala();
    if tapa != !a.visible {
        a.visible = !tapa;
        unsafe { let _ = ShowWindow(a.h, if tapa { SW_HIDE } else { SW_SHOWNOACTIVATE }); }
        if !tapa { subir(a.h); }
    }
    if tapa { A.set(Some(a)); return; }
    let t = ya();
    let (ancho, piso) = suelo();
    let borde = 60.0 * s;
    // la ventana donde está: la sigue, y si desaparece, se cae
    if a.base != 0 && !matches!(a.q, Q::Tomada | Q::Cae(_) | Q::Salta { .. }) {
        let h = HWND(a.base as *mut _);
        match sirve(h, s) {
            Some(q) => {
                let (dx, dy) = (q.left - a.antes.left, q.top - a.antes.top);
                if dx != 0 || dy != 0 { a.x += dx as f32; a.desde = t; }
                a.antes = q;
                a.y = q.top as f32;
                let (i, d) = (q.left as f32 + 40.0 * s, q.right as f32 - BOTONES * s);
                a.x = a.x.clamp(i.min(d), d.max(i));
                if (t / 33) % 15 == 0 && !asoma(h, a.x, q.top, s) { caer(&mut a); }
            }
            None => caer(&mut a),
        }
    }
    let quieto = quieto_hace();
    let jugando = BOLA.with_borrow(|b| b.is_some());
    let energia = alma::ver().energia;
    // con sueño se duerme antes; conversando o jugando, no
    let duerme = quieto > if energia < 0.2 { 45_000 } else { 150_000 } && !medios::sonando() && !jugando && !crate::charla::abierta();
    if t / 1000 != a.seg {
        a.seg = t / 1000;
        a.ocupado = trabajando(quieto);
        #[cfg(feature = "volcar")]
        if let Ok(o) = std::fs::read_to_string("Z:\\tmp\\tsuno_orden") { let _ = std::fs::remove_file("Z:\\tmp\\tsuno_orden"); if o.trim() == "charla" { unsafe { let _ = PostMessageW(Some(a.h), WM_USER + 7, WPARAM(0), LPARAM(0)); } } if o.trim() == "regalo" { a.hacer = (Hacer::Regalo, t + 60_000); hacer_gesto(&mut a, Gesto::Regalo, 60_000); anime::decir("¡Encontré algo para ti! Hazme clic"); } }
        #[cfg(feature = "volcar")]
        let _ = std::fs::write("Z:\\tmp\\tsuno_pos", format!("{} {} {:?} {:?} oc={} base={}", a.x as i32, a.y as i32, a.q, a.gesto.0, a.ocupado, a.base != 0));
        let quieta = !matches!(a.q, Q::Cae(_) | Q::Tomada | Q::Salta { .. });
        if let Some(n) = if quieta { alma::pulso(quieto, a.ocupado, a.q == Q::Duerme) } else { None } {
            let ms = if n.hacer == Hacer::Nada { 4500 } else { 14_000 };
            if n.gesto != Gesto::Ninguno && !matches!(a.q, Q::Cae(_) | Q::Tomada | Q::Salta { .. }) { if a.base != 0 && a.q == Q::Sentada && n.hacer == Hacer::Nada { a.animo = t + 1500; } else { hacer_gesto(&mut a, n.gesto, ms); } }
            if n.gesto == Gesto::Estornuda { a.animo = 0; }
            a.hacer = (n.hacer, t + ms + 12_000);
            anime::decir(&n.texto);
            if ms > 5000 { anime::por(ms + 6000); }
        }
    }
    perseguir(&mut a, s);
    // si le acercas el mouse, te espera
    if !jugando && quieto < 4000 && matches!(a.q, Q::Camina(_) | Q::Parada) {
        let mut p = POINT::default();
        unsafe { let _ = GetCursorPos(&mut p); }
        if (p.x as f32 - a.x).abs() < 60.0 * s && (a.y - p.y as f32) > 0.0 && (a.y - p.y as f32) < 120.0 * s { a.q = Q::Parada; a.hasta = a.hasta.max(t + 1200); }
    }
    match a.q {
        Q::Tomada => {}
        Q::Cae(v) => {
            // al soltarla un poco más abajo del borde de una ventana, igual se agarra de él
            let desde = if v == 0.0 && a.desde == 1 { a.y - 55.0 * s } else { a.y };
            a.desde = 0;
            let v = v + 2.6 * s;
            let n = a.y + v;
            a.q = Q::Cae(v);
            let mut llega = None;
            for h in ventanas() { if let Some(q) = sirve(h, s) { let y = q.top as f32; if desde <= y && n >= y && a.x > q.left as f32 + 20.0 && a.x < q.right as f32 - 20.0 && asoma(h, a.x, q.top, s) { llega = Some((h, q)); break; } } }
            if let Some((h, q)) = llega.filter(|q| (q.1.top as f32) < piso) { a.y = q.top as f32; a.base = h.0 as isize; a.antes = q; a.q = Q::Sentada; a.hasta = t + 9000; a.animo = t + 1200; }
            else if n >= piso { a.y = piso; a.base = 0; a.q = Q::Parada; a.hasta = t + 1600; a.animo = t + 900; } else { a.y = n; }
        }
        Q::Salta { de, a: h, x, t: k } => {
            let k = k + 0.055;
            match sirve(HWND(h as *mut _), s) {
                Some(q) => {
                    let y = q.top as f32;
                    let alto = (de.1 - y).abs() * 0.12 + 46.0 * s;
                    a.x = de.0 + (x - de.0) * k;
                    a.y = de.1 + (y - de.1) * k - alto * 4.0 * k * (1.0 - k);
                    a.q = Q::Salta { de, a: h, x, t: k };
                    if k >= 1.0 { a.x = x; a.y = y; a.base = h; a.antes = q; a.q = Q::Sentada; a.hasta = t + 14_000 + (azar() * 26_000.0) as u64; }
                }
                None => caer(&mut a),
            }
        }
        Q::Camina(_) if duerme => { a.q = Q::Sentada; a.hasta = t + 1500; }
        Q::Camina(m) => {
            let d = m - a.x;
            // corre tras la pelota o si la llaman; cansada va más lento
            let v = if jugando || d.abs() > 700.0 * s { 5.2 } else if energia < 0.25 { 1.0 } else { 1.6 } * s;
            a.izq = d < 0.0;
            if d.abs() <= v { a.x = m; a.q = Q::Parada; a.hasta = t + 1500 + (azar() * 5000.0) as u64; } else { a.x += v * d.signum(); }
            if a.base == 0 { a.y = piso; }
        }
        Q::Duerme => if a.base == 0 { a.y = piso; },
        Q::Parada | Q::Sentada => {
            if a.base == 0 { a.y = piso; a.x = a.x.clamp(borde, (ancho - borde).max(borde)); }
            if duerme { if t > a.hasta { a.q = Q::Duerme; } }
            else if (t > a.hasta && !medios::sonando() || t > a.hasta + 20_000) && !(a.gesto.0 == Gesto::Poder && t < a.gesto.1) { decidir(&mut a, s, ancho, borde, t); }
        }
    }
    if a.q == Q::Duerme && !duerme { a.q = Q::Sentada; a.hasta = t + 2500; a.animo = t + 1500; anime::decir("¡Volviste!"); hacer_gesto(&mut a, Gesto::Saluda, 2500); a.desde = t; }
    // la ninja se vuelve humo y aparece en otro lado
    if a.gesto.0 == Gesto::Poder && t < a.gesto.1 && a.gesto.1 - t < PODER_MS * 2 / 5 && !a.salto && anime::mascota() == 3 && a.base == 0 && a.q == Q::Parada {
        a.salto = true;
        a.x = borde + azar() * (ancho - borde * 2.0).max(1.0);
    }
    #[cfg(feature = "volcar")]
    let t1 = reloj.elapsed().as_micros();
    dibujar(&mut a, s, t);
    #[cfg(feature = "volcar")]
    crate::transicion::traza(&format!("tsuno {} {} {:?}", t1, reloj.elapsed().as_micros(), a.q));
    A.set(Some(a));
}
fn caer(a: &mut T) { a.base = 0; a.q = Q::Cae(0.0); }
/// Está concentrado en un programa: Tsuno se queda más quieta y habla menos.
fn trabajando(quieto: u64) -> bool {
    if quieto > 60_000 { return false; }
    unsafe {
        let f = GetForegroundWindow();
        if f.is_invalid() { return false; }
        let mut c = [0u16; 32];
        let n = GetClassNameW(f, &mut c) as usize;
        let c = String::from_utf16_lossy(&c[..n]);
        !(c == "Progman" || c == "WorkerW" || c.starts_with("Longhorn") && c != "LonghornExplorador")
    }
}
fn decidir(a: &mut T, s: f32, ancho: f32, borde: f32, t: u64) {
    let z = azar();
    if a.ocupado && a.q != Q::Cae(0.0) {
        // compañía tranquila: sentada o leyendo, y rara vez cambia de lugar
        if z < 0.12 && a.base == 0 { a.q = Q::Camina(borde + azar() * (ancho - borde * 2.0).max(1.0)); }
        else if z < 0.45 { hacer_gesto(a, Gesto::Lee, 25_000 + (azar() * 30_000.0) as u64); a.q = Q::Parada; }
        else if a.base != 0 || z < 0.85 { a.q = Q::Sentada; a.hasta = t + 30_000 + (azar() * 60_000.0) as u64; }
        else { saltar(a, s, ancho, borde); a.hasta = t + 20_000; }
        return;
    }
    if z > 0.86 && a.base == 0 {
        // algo propio que hacer
        let e = alma::ver().energia;
        let (g, ms) = if e < 0.35 { (Gesto::Bosteza, 2600) } else if azar() < 0.1 { (Gesto::Poder, PODER_MS) } else { match (azar() * 4.0) as u32 { 0 => (Gesto::Lee, 14_000), 1 => (Gesto::Piensa, 5000), 2 => (Gesto::Saluda, 2600), _ => (Gesto::Estornuda, 1300) } };
        a.q = Q::Parada;
        hacer_gesto(a, g, ms);
        if g == Gesto::Poder { a.salto = false; anime::decir(anime::esta().poder); }
        return;
    }
    if z > 0.72 && a.base == 0 {
        // curiosa: va hacia el mouse
        let mut p = POINT::default();
        unsafe { let _ = GetCursorPos(&mut p); }
        if (p.x as f32) < ancho { a.q = Q::Camina((p.x as f32).clamp(borde, (ancho - borde).max(borde))); return; }
    }
    if a.base != 0 {
        // sobre una ventana: se pasea por el borde, sigue sentada o baja
        if z < 0.35 { a.q = Q::Camina((a.antes.left as f32 + 50.0 * s + azar() * ((a.antes.right - a.antes.left) as f32 - (50.0 + BOTONES) * s)).max(0.0)); }
        else if z < 0.6 { caer(a); a.y += 4.0 * s; } else { a.q = Q::Sentada; a.hasta = t + 12_000; }
        return;
    }
    if z < 0.4 && saltar(a, s, ancho, borde) { return; }
    if z < 0.75 { a.q = Q::Camina(borde + azar() * (ancho - borde * 2.0).max(1.0)); } else { a.q = if a.q == Q::Sentada { Q::Parada } else { Q::Sentada }; a.hasta = t + 5000 + (azar() * 9000.0) as u64; }
}
/// Salta al borde de la ventana que se está usando, si hay dónde.
fn saltar(a: &mut T, s: f32, ancho: f32, borde: f32) -> bool {
    let f = unsafe { GetForegroundWindow() };
    if let Some(q) = ventanas().into_iter().find(|h| *h == f).and_then(|h| sirve(h, s)) {
        let x = (q.left as f32 + 60.0 * s + azar() * ((q.right - q.left) as f32 - (60.0 + BOTONES) * s)).clamp(borde, (ancho - borde).max(borde));
        if x > q.left as f32 && x < q.right as f32 && asoma(f, x, q.top, s) { a.izq = x < a.x; a.gesto.0 = Gesto::Ninguno; a.q = Q::Salta { de: (a.x, a.y), a: f.0 as isize, x, t: 0.0 }; return true; }
    }
    false
}

// ---------- pelota ----------
const LADO: f32 = 34.0;
pub fn pelota() {
    if BOLA.with_borrow(|b| b.is_some()) { guardar_bola(); return; }
    unsafe {
        clase(w!("LonghornPelota"), Some(wp_bola));
        let s = escala();
        let l = (LADO * s) as i32;
        let Ok(h) = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, w!("LonghornPelota"), w!("Pelota"), WS_POPUP, -200, -200, l, l, None, None, None, None) else { return };
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        BOLA.set(Some(Bola { h, x: p.x as f32, y: (p.y as f32 - 60.0 * s).max(60.0), vx: (azar() - 0.5) * 14.0 * s, vy: -8.0 * s, hasta: ya() + 90_000, tomada: None }));
        pintar_bola(h, 0.0, s);
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
    }
    editar(|a| { if a.q == Q::Duerme { a.q = Q::Parada; } if a.base != 0 { caer(a); } hacer_gesto(a, Gesto::Feliz, 900); });
}
fn guardar_bola() { if let Some(b) = BOLA.take() { unsafe { let _ = DestroyWindow(b.h); } } }
unsafe fn pintar_bola(h: HWND, giro: f32, s: f32) {
    let l = (LADO * s) as i32;
    let Some((dc, bmp, bits)) = dib(l, l) else { return };
    let v = SelectObject(dc, bmp.into());
    {
        let g = G::en_memoria(bits, l, l, s);
        let c = LADO / 2.0;
        tema::crudo(|| {
            g.elipse(r(1.5, 1.5, LADO - 3.0, LADO - 3.0), 0xFFFF9CC4, 0xFFE05A92);
            g.girar(c, c, giro, |g| { for k in 0..3 { g.girar(c, c, k as f32 * 120.0, |g| g.curva([c, c, c + 3.0, c - 6.0, c + 5.0, c - 10.0, c + 1.0, 2.5], 0xE0FFFFFF, 3.0)); } });
            g.elipse(r(7.0, 4.0, 14.0, 8.0), 0xC0FFFFFF, 0x10FFFFFF);
            g.aro(r(1.5, 1.5, LADO - 3.0, LADO - 3.0), 0xFF3A2A55, 1.8);
        });
    }
    let _ = GdiFlush();
    let bf = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 1 };
    let _ = UpdateLayeredWindow(h, None, None, Some(&SIZE { cx: l, cy: l }), Some(dc), Some(&POINT::default()), COLORREF(0), Some(&bf), ULW_ALPHA);
    SelectObject(dc, v);
    let _ = DeleteObject(bmp.into());
    let _ = DeleteDC(dc);
}
/// Mueve la pelota y manda a Tsuno tras ella.
fn perseguir(a: &mut T, s: f32) {
    let Some(mut b) = BOLA.take() else { return };
    let t = ya();
    let (ancho, piso) = suelo();
    let m = LADO * s / 2.0;
    if t > b.hasta && b.tomada.is_none() { unsafe { let _ = DestroyWindow(b.h); } anime::decir("¡Uf! Qué buen partido"); hacer_gesto(a, Gesto::Feliz, 2500); return; }
    if b.tomada.is_none() {
        // se simula en dos pasos por cuadro para que no atraviese el piso
        for _ in 0..2 {
            b.vy += 0.75 * s;
            b.x += b.vx;
            b.y += b.vy;
            if b.x < m { b.x = m; b.vx = b.vx.abs() * 0.8; }
            if b.x > ancho - m { b.x = ancho - m; b.vx = -b.vx.abs() * 0.8; }
            if b.y > piso - m { b.y = piso - m; b.vy = if b.vy > 2.2 * s { -b.vy * 0.68 } else { 0.0 }; b.vx *= 0.96; }
            if b.y < m { b.y = m; b.vy = b.vy.abs() * 0.5; }
        }
        if a.base == 0 && matches!(a.q, Q::Parada | Q::Sentada | Q::Camina(_)) {
            let d = b.x - a.x;
            if d.abs() < 46.0 * s && b.y > piso - 95.0 * s {
                // la patea, normalmente hacia donde hay más espacio
                let lado = if azar() < 0.75 { if a.x < ancho / 2.0 { 1.0 } else { -1.0 } } else { d.signum() };
                (b.vx, b.vy) = (lado * (5.0 + azar() * 6.0) * s, -(7.0 + azar() * 7.0) * s);
                crate::sonidos::tocar(crate::sonidos::S::Ancla);
                alma::jugar();
                a.q = Q::Parada;
                hacer_gesto(a, Gesto::Feliz, 380);
                a.hasta = t + 380;
                b.hasta = b.hasta.min(t + 90_000);
                if azar() < 0.22 { anime::decir(["¡Golazo!", "¡Toma!", "¡Ahí te va!", "¡La tengo!"][(azar() * 4.0) as usize % 4]); }
            } else if t > a.hasta || matches!(a.q, Q::Camina(_)) { a.gesto.0 = Gesto::Ninguno; a.q = Q::Camina((b.x + b.vx * 6.0).clamp(m, ancho - m)); }
        }
    }
    unsafe {
        let _ = SetWindowPos(b.h, None, (b.x - m) as i32, (b.y - m) as i32, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        if b.vx.abs() > 0.3 * s || b.tomada.is_some() { pintar_bola(b.h, b.x / m * 57.3, s); }
    }
    BOLA.set(Some(b));
}
unsafe extern "system" fn wp_bola(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let con = |f: &mut dyn FnMut(&mut Bola)| BOLA.with(|b| if let Ok(mut b) = b.try_borrow_mut() { if let Some(b) = b.as_mut() { f(b); } });
    let mut p = POINT::default();
    let _ = GetCursorPos(&mut p);
    match m {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_LBUTTONDOWN => { SetCapture(h); con(&mut |b| b.tomada = Some((p.x as f32, p.y as f32, ya()))); }
        WM_MOUSEMOVE => con(&mut |b| if let Some((x, y, t)) = b.tomada {
            let dt = (ya() - t).max(8) as f32 / 16.0;
            // la velocidad al soltarla es la que traía la mano
            b.vx = b.vx * 0.5 + (p.x as f32 - x) / dt * 0.5;
            b.vy = b.vy * 0.5 + (p.y as f32 - y) / dt * 0.5;
            (b.x, b.y) = (p.x as f32, p.y as f32);
            b.tomada = Some((p.x as f32, p.y as f32, ya()));
        }),
        WM_LBUTTONUP | WM_CAPTURECHANGED => {
            con(&mut |b| if let Some((_, _, t)) = b.tomada.take() { if ya() - t > 90 { (b.vx, b.vy) = (0.0, 0.0); } let k = 26.0 * escala(); b.vx = b.vx.clamp(-k, k); b.vy = b.vy.clamp(-k, k); });
            if m == WM_LBUTTONUP { let _ = ReleaseCapture(); }
        }
        WM_RBUTTONUP => { let _ = PostMessageW(Some(h), WM_USER, WPARAM(0), LPARAM(0)); }
        WM_USER => guardar_bola(),
        WM_CLOSE => {}
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
fn sprite(p: P, izq: bool, px: i32) -> Option<Rc<Pix>> {
    I.with_borrow_mut(|m| {
        if let Some(i) = m.get(&(p, izq, px)) { return Some(i.clone()); }
        let i = Pix::de_bytes(ARTE[anime::vestuario()][p as usize])?;
        let mut i = i.reducir(px, px * i.h / i.w);
        if izq { for f in i.d.chunks_mut(i.w as usize) { f.reverse(); } }
        let i = Rc::new(i);
        m.insert((p, izq, px), i.clone());
        Some(i)
    })
}
/// Qué cuadro del poder toca cuando le falta tanto: junta fuerza, lo suelta (dos cuadros que se alternan) y vuelve a la calma.
fn cuadro_poder(falta: u64, t: u64) -> P {
    if PODER_MS.saturating_sub(falta) < 600 || falta < 280 { P::Poder1 } else if t / 140 % 2 == 0 { P::Poder2 } else { P::Poder3 }
}
fn dibujar(a: &mut T, s: f32, t: u64) {
    let musica = medios::sonando();
    let pestanea = t % 4200 < 150;
    let feliz = t < a.animo;
    let (p, giro, salto) = match a.q {
        Q::Camina(_) => { let k = t / 170 % 2; (if k == 0 { P::Paso1 } else { P::Paso2 }, if k == 0 { -3.0 } else { 3.0 }, ((t % 170) as f32 / 170.0 * std::f32::consts::PI).sin() * 3.0) }
        Q::Salta { .. } => (P::Feliz, if a.izq { -8.0 } else { 8.0 }, 0.0),
        Q::Cae(_) => (P::Feliz, ((t as f32) / 90.0).sin() * 5.0, 0.0),
        Q::Tomada => (P::Feliz, ((t as f32) / 140.0).sin() * 9.0, 0.0),
        Q::Duerme => (P::Dormida, 5.0, ((t as f32) / 900.0).sin() * 1.2),
        Q::Sentada => (if pestanea { P::SentadaOjos } else if t / 650 % 2 == 0 { P::Sentada1 } else { P::Sentada2 }, if musica { ((t as f32) / 260.0).sin() * 4.0 } else { 0.0 }, 0.0),
        Q::Parada if t < a.gesto.1 && a.gesto.0 != Gesto::Ninguno => {
            let o = ((t as f32) / 300.0).sin();
            match a.gesto.0 {
                Gesto::Feliz | Gesto::Ninguno => (P::Feliz, o * 3.0, o.abs() * 5.0),
                Gesto::Asombro => (P::Asombro, 0.0, if a.gesto.1 - t > 3800 { o.abs() * 7.0 } else { 0.0 }),
                Gesto::Triste => (P::Triste, o, 0.0),
                Gesto::Saluda => (P::Saluda, ((t as f32) / 130.0).sin() * 3.0, 0.0),
                Gesto::Piensa => (P::Piensa, o * 1.5, 0.0),
                Gesto::Come => (P::Come, 0.0, ((t as f32) / 110.0).sin().abs() * 2.5),
                Gesto::Lee => (P::Lee, 0.0, 0.0),
                Gesto::Estornuda => (P::Estornuda, ((t as f32) / 45.0).sin() * 3.0, 0.0),
                Gesto::Regalo => (P::Regalo, o * 2.0, o.abs() * 3.0),
                Gesto::Carino => (P::Carino, o * 4.0, 0.0),
                Gesto::Bosteza => (P::Bosteza, -2.0, 0.0),
                Gesto::Poder => match cuadro_poder(a.gesto.1 - t, t) {
                    P::Poder1 => (P::Poder1, 0.0, 0.0),
                    // con el aura, el peleador se despega un poco del suelo
                    p => (p, ((t as f32) / 45.0).sin(), if anime::mascota() == 2 { 4.0 + o * 2.0 } else { 0.0 }),
                },
            }
        }
        // con música baila
        Q::Parada if musica => (if t / 520 % 2 == 0 { P::Feliz } else { P::Normal }, ((t as f32) / 260.0).sin() * 6.0, ((t as f32) / 260.0).sin().abs() * 6.0),
        Q::Parada => (if feliz { P::Feliz } else if pestanea { P::Parpadeo } else { P::Normal }, 0.0, 0.0),
    };
    let globo = if matches!(a.q, Q::Duerme | Q::Salta { .. }) { String::new() } else { anime::dicho().unwrap_or_default() };
    let giro = (giro * 2.0f32).round() / 2.0;
    let k = format!("{p:?}{}{giro}{globo}{s}{}", a.izq, tema::version());
    let (px, py) = ((a.x - W * s / 2.0).round() as i32, (a.y - (PISO + salto) * s).round() as i32);
    unsafe {
        if k == a.clave { let _ = SetWindowPos(a.h, None, px, py, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); return; }
        a.clave = k;
        let (w, al) = ((W * s) as i32, (H * s) as i32);
        let Some((dc, bmp, bits)) = dib(w, al) else { return };
        let v = SelectObject(dc, bmp.into());
        {
            let g = G::en_memoria(bits, w, al, s);
            // dormida no se voltea: las zetas quedarían al revés
            // los cuadros de poder son más anchos, para que quepan sus efectos
            let poder = matches!(p, P::Poder1 | P::Poder2 | P::Poder3);
            let an = if poder { AN * 460.0 / 300.0 } else { AN };
            if let Some(i) = sprite(p, a.izq && (poder || matches!(p, P::Paso1 | P::Paso2 | P::Normal | P::Parpadeo | P::Sentada1 | P::Sentada2 | P::SentadaOjos)), (an * s) as i32) {
                let alto = an * i.h as f32 / i.w as f32;
                let sentada = matches!(p, P::Sentada1 | P::Sentada2 | P::SentadaOjos | P::Dormida);
                // de pie, los pies tocan la línea; sentada, la toca la falda y cuelgan las piernas
                let y = PISO - alto * if sentada { 0.857 } else { 0.982 };
                if !cfg!(feature = "volcar") && !sentada && matches!(a.q, Q::Parada | Q::Camina(_)) { g.halo(r(W / 2.0 - 34.0, PISO - 7.0, 68.0, 12.0), 0x80000814); }
                g.girar(W / 2.0, PISO, giro, |g| g.imagen_libre(&i, r((W - an) / 2.0, y, an, alto)));
            }
            if !globo.is_empty() {
                let t = g.lineas(&globo, W - 30.0, 12.5, 4);
                let an = t.iter().map(|t| g.ancho(t, 12.5, true)).fold(36.0, f32::max) + 20.0;
                let b = r((W - an) / 2.0, 3.0 + (4 - t.len().min(4)) as f32 * 15.0, an, 10.0 + t.len() as f32 * 15.0);
                tema::crudo(|| {
                    g.redondo(r(b.x + 1.0, b.y + 2.0, b.w, b.h), 11.0, 0x50000814, 0x50000814);
                    g.redondo(b, 11.0, 0xF6FFFFFF, 0xF6FFEAF2);
                    g.poligono(&[(W / 2.0 - 6.0, b.y + b.h - 0.5), (W / 2.0 + 6.0, b.y + b.h - 0.5), (W / 2.0 + 1.0, b.y + b.h + 7.0)], 0xF6FFEAF2);
                    for (i, l) in t.iter().enumerate() { g.texto(l, r(b.x, b.y + 5.0 + i as f32 * 15.0, b.w, 15.0), 12.5, 0xFF5A3A70, true, Al::Cen); }
                });
            }
        }
        let _ = GdiFlush();
        let bf = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 1 };
        let _ = UpdateLayeredWindow(a.h, None, Some(&POINT { x: px, y: py }), Some(&SIZE { cx: w, cy: al }), Some(dc), Some(&POINT::default()), COLORREF(0), Some(&bf), ULW_ALPHA);
        SelectObject(dc, v);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(dc);
    }
}
/// Delante de la barra, para que las piernas cuelguen sobre ella.
fn subir(h: HWND) { unsafe { let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } }

/// La que camina está puesta y a la vista (una ventana maximizada o el modo juego la esconden).
pub fn a_la_vista() -> bool { A.with(|a| a.try_borrow().map_or(true, |a| a.as_ref().is_some_and(|a| a.visible))) }
/// El menú de Tsuno. Lo comparten la que camina (`propia`) y las quietas de la barra lateral y del escritorio.
pub fn menu(h: HWND, propia: bool) {
    use crate::efectos::{on, poner, K};
    unsafe { let _ = SetForegroundWindow(h); }
    let paseando = on(K::Paseo);
    let bola = if BOLA.with_borrow(|b| b.is_some()) { "Guardar la pelota" } else { "Jugar a la pelota" };
    let guardar_a = format!("Guardar a {}", anime::nombre());
    let mut v = vec![("Conversar…", true), ("Buscar un archivo…", true), ("Darle una empanada", true), (bola, true), ("Mostrar su poder", true), ("Cómo está y qué recuerda", true), ("Cambiar de mascota…", true), ("", false)];
    if propia { v.extend([("Siéntate un rato", true), ("Anda a pasear", true), ("", false), (guardar_a.as_str(), true)]); }
    else { v.push((if paseando { "Que deje de pasear" } else { "Que salga a pasear" }, true)); }
    // si se le pide algo que se hace caminando, sale primero
    let sale = || {
        if !paseando { poner(K::Paseo, true); }
        if tapada() { anime::decir("¡Voy! Minimiza la ventana y me ves"); if !anime::activo() { crate::aviso::mostrar("¡Voy! Minimiza la ventana y me ves", Hacer::Nada); } false } else { true }
    };
    match ops::menu_simple(h, &v) {
        Some(0) => crate::charla::abrir_charla(0),
        Some(1) => crate::marco::lanzar("--buscar"),
        Some(2) => { if !paseando { poner(K::Paseo, true); } alimentar() }
        Some(3) => if bola.starts_with("Guardar") || sale() { pelota() },
        Some(4) => if sale() { poder() },
        Some(5) => crate::charla::abrir_charla(1),
        Some(6) => {
            // quién acompaña: la que está lleva su marca
            let t: Vec<String> = anime::MASCOTAS.iter().enumerate().map(|(i, m)| format!("{}, {}{}", m.nombre, m.titulo, if i == anime::mascota() { "   ✓" } else { "" })).collect();
            let v: Vec<(&str, bool)> = t.iter().map(|t| (t.as_str(), true)).collect();
            if let Some(n) = ops::menu_simple(h, &v) { anime::elegir_mascota(n); }
        }
        Some(8) if propia => editar(|a| { a.gesto.0 = Gesto::Ninguno; a.q = Q::Sentada; a.hasta = ya() + 180_000; }),
        Some(8) if paseando => poner(K::Paseo, false),
        Some(8) => { sale(); }
        Some(9) => editar(|a| { a.q = if a.base != 0 { Q::Cae(0.0) } else { Q::Parada }; a.base = 0; a.hasta = 0; }),
        Some(11) => poner(K::Paseo, false),
        _ => {}
    }
}
unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let con = |f: &mut dyn FnMut(&mut T)| A.with(|a| if let Ok(mut a) = a.try_borrow_mut() { if let Some(a) = a.as_mut() { f(a); } });
    match m {
        WM_TIMER => latir(),
        #[cfg(feature = "volcar")]
        0x407 => crate::charla::abrir_charla(0),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_LBUTTONDOWN => {
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            subir(h);
            SetCapture(h);
            con(&mut |a| a.agarre = (a.x - p.x as f32, a.y - p.y as f32, false));
        }
        WM_MOUSEMOVE if w.0 & 1 != 0 => {
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            con(&mut |a| {
                let (x, y) = (p.x as f32 + a.agarre.0, p.y as f32 + a.agarre.1);
                if !a.agarre.2 && (x - a.x).abs() + (y - a.y).abs() < 6.0 { return; }
                a.agarre.2 = true;
                a.q = Q::Tomada;
                a.base = 0;
                (a.x, a.y) = (x, y);
            });
        }
        // pasarle el mouse por la cabeza de lado a lado, sin apretar, es hacerle cariño
        WM_MOUSEMOVE => {
            let (x, y) = raton(l, escala());
            let mut mimo = false;
            con(&mut |a| {
                let t = ya();
                if y > PISO - 45.0 { return; }
                if t - a.frote.2 > 700 { a.frote.1 = 0.0; }
                a.frote = (x, a.frote.1 + (x - a.frote.0).abs().min(40.0), t);
                if a.frote.1 > 420.0 && !(a.gesto.0 == Gesto::Carino && t < a.gesto.1 + 2500) && !matches!(a.q, Q::Cae(_) | Q::Tomada | Q::Salta { .. }) {
                    a.frote.1 = 0.0;
                    mimo = true;
                    if a.q == Q::Duerme { return; }
                    hacer_gesto(a, Gesto::Carino, 3000);
                }
            });
            if mimo { anime::decir(&alma::acariciada()); }
        }
        WM_LBUTTONUP | WM_CAPTURECHANGED => {
            let mut toque = false;
            let mut que = Hacer::Nada;
            con(&mut |a| if a.q == Q::Tomada { a.q = Q::Cae(0.0); a.desde = 1; } else if m == WM_LBUTTONUP && !a.agarre.2 { toque = true; a.animo = ya() + 2500; if a.q == Q::Duerme { a.q = Q::Sentada; a.hasta = ya() + 4000; } });
            if m == WM_LBUTTONUP { let _ = ReleaseCapture(); }
            if toque {
                con(&mut |a| if ya() < a.hacer.1 { que = std::mem::replace(&mut a.hacer.0, Hacer::Nada); if que != Hacer::Nada { a.gesto.0 = Gesto::Ninguno; } });
                match que {
                    Hacer::Carpeta(d) => crate::explorador::abrir_ventana(d.to_str()),
                    Hacer::Regalo => { let t = alma::abrir_regalo(); gesto(Gesto::Carino, 3500); anime::decir(&t); }
                    Hacer::Actualizar => crate::renueva::actualizar(),
                    Hacer::Avisado => anime::decir("¡Listo!"),
                    Hacer::Nada => anime::saludar(),
                }
            }
        }
        WM_RBUTTONUP => menu(h, true),
        WM_CLOSE => {}
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}

/// Para las pruebas: una lámina con cada mascota en varias poses, dibujadas igual que al pasear.
#[cfg(feature = "volcar")]
pub fn volcar(ruta: &str) {
    let s = 1.25f32;
    let poses = [P::Normal, P::Feliz, P::Paso1, P::Sentada1, P::Dormida, P::Saluda, P::Poder1, P::Poder2, P::Poder3];
    let (cw, ch) = ((W * s) as i32, (H * s) as i32);
    let (w, h) = (cw * poses.len() as i32, ch * anime::MASCOTAS.len() as i32);
    let mut hoja = vec![0xFF6FA8DCu32; (w * h) as usize];
    for m in 0..anime::MASCOTAS.len() {
        anime::probar_mascota(m);
        for (k, p) in poses.iter().enumerate() {
            let mut px = vec![0u32; (cw * ch) as usize];
            {
                let g = G::en_memoria(px.as_mut_ptr(), cw, ch, s);
                tema::crudo(|| g.rect(r(0.0, PISO, W, 1.0), 0xFFFFFFFF));
                let poder = matches!(p, P::Poder1 | P::Poder2 | P::Poder3);
                let an = if poder { AN * 460.0 / 300.0 } else { AN };
                match sprite(*p, false, (an * s) as i32) {
                    Some(i) => { let alto = an * i.h as f32 / i.w as f32; g.imagen_libre(&i, r((W - an) / 2.0, PISO - alto * if matches!(p, P::Sentada1 | P::Dormida) { 0.857 } else { 0.982 }, an, alto)); }
                    None => eprintln!("no se pudo abrir {p:?} de {}", anime::nombre()),
                }
            }
            for y in 0..ch { for x in 0..cw {
                let (o, d) = (px[(y * cw + x) as usize], &mut hoja[((m as i32 * ch + y) * w + k as i32 * cw + x) as usize]);
                let a = 255 - (o >> 24);
                let c = |n: u32| ((o >> n & 255) + (*d >> n & 255) * a / 255).min(255) << n;
                *d = 0xFF00_0000 | c(16) | c(8) | c(0);
            } }
        }
        eprintln!("{}, {}: {}", anime::nombre(), anime::esta().titulo, anime::esta().poder);
    }
    // BMP de 32 bits, con las filas de abajo hacia arriba
    let mut b = Vec::with_capacity(54 + hoja.len() * 4);
    b.extend_from_slice(b"BM"); b.extend(((54 + hoja.len() * 4) as u32).to_le_bytes()); b.extend([0; 4]); b.extend(54u32.to_le_bytes());
    b.extend(40u32.to_le_bytes()); b.extend(w.to_le_bytes()); b.extend(h.to_le_bytes()); b.extend(1u16.to_le_bytes()); b.extend(32u16.to_le_bytes()); b.extend([0; 24]);
    for f in hoja.chunks(w as usize).rev() { for p in f { b.extend(p.to_le_bytes()); } }
    let _ = std::fs::write(ruta, b);
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn el_poder_junta_fuerza_lo_suelta_y_se_calma() {
        assert_eq!(cuadro_poder(PODER_MS, 0), P::Poder1);
        // si venía cayendo, espera a estar en el suelo
        assert_eq!(cuadro_poder(PODER_MS + 1200, 0), P::Poder1);
        assert_eq!(cuadro_poder(PODER_MS - 599, 0), P::Poder1);
        let medio: Vec<P> = (0..8).map(|k| cuadro_poder(1500, k * 140)).collect();
        assert!(medio.chunks(2).all(|c| c == [P::Poder2, P::Poder3]));
        assert_eq!(cuadro_poder(279, 140), P::Poder1);
    }
    #[test]
    fn cada_mascota_trae_todas_sus_imagenes() {
        assert_eq!(ARTE.len(), anime::MASCOTAS.len() + 1);
        for v in ARTE { for b in v { assert!(b.starts_with(b"\x89PNG") && b.len() > 500); } }
    }
}
