//! Widgets del escritorio: placas de vidrio que se mueven con el mouse, y Tsuno de pie sobre el fondo.
use crate::{anime, compas, escritorio, gfx::*, lateral, letras::{self, Letra}, medios, ops, panel, sistema::*, tema};
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::SystemInformation::{GetLocalTime, GetTickCount64};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq, Debug)]
enum T { Tsuno, Reloj, Calendario, Musica, Letras, Notas }
const TIPOS: [(T, &str, &str); 6] = [(T::Tsuno, "tsuno", "Mascota"), (T::Reloj, "reloj", "Reloj"), (T::Calendario, "calendario", "Calendario"), (T::Musica, "musica", "Música"), (T::Letras, "letras", "Letras de canciones"), (T::Notas, "notas", "Notas")];
#[derive(Clone, Copy, PartialEq)]
enum Z { Orden(medios::Orden), Nota(usize), BorrarNota(usize), NuevaNota }
struct Ad { t: T, h: HWND, x: f32, y: f32, z: Vec<(R, Z)>, sobre: Option<Z>, clave: String }
thread_local! {
    static V: RefCell<Vec<Ad>> = const { RefCell::new(Vec::new()) };
    static BAJA: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
    static PARPADEA: Cell<bool> = const { Cell::new(false) };
    static VERSION: Cell<u32> = const { Cell::new(0) };
    /// cada cuántos milisegundos se redibuja el de música: seguido mientras suena, y si no una vez por segundo
    static RITMO: Cell<u32> = const { Cell::new(1000) };
}
fn nombre(t: T) -> &'static str { TIPOS.iter().find(|x| x.0 == t).unwrap().1 }
fn con<O>(h: HWND, f: impl FnOnce(&mut Ad) -> O) -> Option<O> { V.with(|v| v.try_borrow_mut().ok().and_then(|mut v| v.iter_mut().find(|a| a.h == h).map(f))) }

fn guardar_todo() {
    let m: serde_json::Map<String, Value> = V.with_borrow(|v| v.iter().map(|a| (nombre(a.t).into(), json!([a.x, a.y]))).collect());
    guardar("adornos.json", &Value::Object(m).to_string());
}
pub fn iniciar() {
    let g = leer("adornos.json").and_then(|t| serde_json::from_str::<Value>(&t).ok());
    match g.as_ref().and_then(|v| v.as_object()) {
        Some(m) => for (t, n, _) in TIPOS { if let Some(p) = m.get(n) { poner(t, Some((p[0].as_f64().unwrap_or(0.0) as f32, p[1].as_f64().unwrap_or(0.0) as f32))); } },
        // la primera vez, solo Tsuno y solo si está el modo anime
        None => if anime::activo() && !crate::efectos::on(crate::efectos::K::Paseo) { poner(T::Tsuno, None); guardar_todo(); },
    }
}
pub fn quitar() { for a in V.take() { unsafe { let _ = DestroyWindow(a.h); } } }

pub fn menu(h: HWND) {
    let hay: Vec<bool> = TIPOS.iter().map(|t| V.with_borrow(|v| v.iter().any(|a| a.t == t.0))).collect();
    let t: Vec<String> = TIPOS.iter().zip(&hay).map(|(t, s)| format!("{}{}", if *s { "✓  " } else { "     " }, t.2)).collect();
    let v: Vec<(&str, bool)> = t.iter().map(|t| (t.as_str(), true)).collect();
    // sin esto, el menú se cerraría al instante si se llega desde Inicio o la barra
    unsafe { let _ = SetForegroundWindow(h); }
    let Some(i) = ops::menu_simple(h, &v) else { return };
    let t = TIPOS[i].0;
    if hay[i] { sacar(t); return; }
    if t == T::Letras && leer("letras.txt").is_none() {
        let m = ws("Las letras se buscan en internet, en lrclib.net (gratis y sin cuenta).\n\nPara encontrarlas se envía a ese sitio el título y el artista de lo que estés escuchando, solo mientras este widget esté puesto.\n\n¿Lo activo?");
        if unsafe { MessageBoxW(Some(h), PCWSTR(m.as_ptr()), w!("Letras de canciones"), MB_YESNO | MB_ICONQUESTION) } != IDYES { return; }
        guardar("letras.txt", "1");
    }
    poner(t, None);
    guardar_todo();
}
/// La mascota pasea por la pantalla: no hace falta otra quieta en el escritorio.
pub fn sin_tsuno() {
    if V.with_borrow(|v| v.iter().any(|a| a.t == T::Tsuno)) { sacar(T::Tsuno); return; }
    if let Some(mut v) = leer("adornos.json").and_then(|t| serde_json::from_str::<Value>(&t).ok()) { if v.as_object_mut().is_some_and(|m| m.remove("tsuno").is_some()) { guardar("adornos.json", &v.to_string()); } }
}
fn sacar(t: T) {
    let h = V.with_borrow_mut(|v| v.iter().position(|a| a.t == t).map(|i| v.remove(i).h));
    if let Some(h) = h { unsafe { let _ = DestroyWindow(h); } }
    guardar_todo();
}
/// Tamaño que necesita ahora, en unidades lógicas.
fn medida(t: T) -> (f32, f32) {
    let mut p = [0u32; 4];
    let g = G::en_memoria(p.as_mut_ptr(), 2, 2, escala());
    match t {
        T::Tsuno => (190.0, 232.0),
        T::Reloj => (164.0, 200.0),
        T::Calendario => (178.0, lateral::m_calendario(&g, 0.0, 178.0, &unsafe { GetLocalTime() }) + 2.0),
        T::Musica => (264.0, if compas::puesto() { 104.0 } else { 92.0 }),
        T::Letras => (380.0, 118.0),
        T::Notas => (210.0, lateral::notas().iter().map(|t| g.lineas(t, 172.0, 12.5, 8).len() as f32 * 16.0 + 20.0).sum::<f32>() + 38.0),
    }
}
fn poner(t: T, donde: Option<(f32, f32)>) {
    unsafe {
        clase(w!("LonghornAdorno"), Some(wp));
        let s = escala();
        let a = escritorio::area();
        let (aw, aa) = ((a.right - a.left) as f32 / s, (a.bottom - a.top) as f32 / s);
        let (w, h) = medida(t);
        let (x, y) = donde.unwrap_or_else(|| match t {
            T::Tsuno => (aw - w - 12.0, aa - h),
            // sin taparse entre ellos: cada uno tiene su rincón
            T::Reloj => (aw - w - 24.0, 24.0),
            T::Calendario => (aw - w - 212.0, 24.0),
            T::Musica => (aw - w - 220.0, aa - h - 24.0),
            T::Letras => ((aw - w) / 2.0, aa - h - 140.0),
            T::Notas => (aw - w - 24.0, 248.0),
        });
        let ex = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | if t == T::Tsuno { WS_EX_LAYERED } else { Default::default() };
        let Ok(v) = CreateWindowExW(ex, w!("LonghornAdorno"), w!("Widget Longhorn"), WS_POPUP, 0, 0, 10, 10, None, None, None, None) else { return };
        if t != T::Tsuno { acrilico(v); redondear(v); }
        V.with_borrow_mut(|l| l.push(Ad { t, h: v, x, y, z: vec![], sobre: None, clave: String::new() }));
        colocar(v);
        let _ = ShowWindow(v, SW_SHOWNOACTIVATE);
        SetTimer(Some(v), 1, if t == T::Letras { 250 } else { 1000 }, None);
        escritorio::mantener();
    }
}
fn colocar(h: HWND) {
    let Some((t, x, y)) = con(h, |a| (a.t, a.x, a.y)) else { return };
    let (s, a, (w, al)) = (escala(), escritorio::area(), medida(t));
    let (pw, pa) = ((w * s) as i32, (al * s) as i32);
    // si cambió la resolución, se asoma entero sin perder su lugar guardado
    let px = (a.left + (x * s) as i32).clamp(a.left, (a.right - pw).max(a.left));
    let py = (a.top + (y * s) as i32).clamp(a.top, (a.bottom - pa).max(a.top));
    unsafe {
        let mut q = RECT::default();
        let _ = GetWindowRect(h, &mut q);
        if (q.left, q.top, q.right - q.left, q.bottom - q.top) != (px, py, pw, pa) { let _ = SetWindowPos(h, None, px, py, pw, pa, SWP_NOZORDER | SWP_NOACTIVATE); }
    }
    pintar_ad(h);
}
pub fn recolocar() { let v: Vec<HWND> = V.with_borrow(|v| v.iter().map(|a| a.h).collect()); for h in v { colocar_si(h); } }
/// Solo si el tamaño o el lugar cambiaron (pasada la medianoche, el calendario puede tener otra altura).
fn colocar_si(h: HWND) {
    let Some((t, x, y)) = con(h, |a| (a.t, a.x, a.y)) else { return };
    let a = escritorio::area();
    let k = format!("{:?}{:?}{x}{y}{:?}", medida(t), (a.left, a.top, a.right, a.bottom), t);
    if con(h, |q| if q.clave != k { q.clave = k; true } else { false }) == Some(true) { colocar(h); }
}
pub fn sobre_escritorio(base: HWND) {
    let v: Vec<HWND> = V.with_borrow(|v| v.iter().map(|a| a.h).collect());
    if v.is_empty() { return; }
    unsafe {
        // ¿están todos entre el escritorio y el primer programa?
        let mut faltan = v.clone();
        let mut p = GetWindow(base, GW_HWNDPREV).ok();
        while let Some(w) = p {
            if let Some(i) = faltan.iter().position(|x| *x == w) { faltan.remove(i); if faltan.is_empty() { return; } }
            else if IsWindowVisible(w).as_bool() { break; }
            p = GetWindow(w, GW_HWNDPREV).ok();
        }
    }
    for h in v { escritorio::subir(h, base); }
}
pub fn latido() { if VERSION.replace(tema::version()) != tema::version() { for h in V.with_borrow(|v| v.iter().map(|a| a.h).collect::<Vec<_>>()) { pintar_ad(h); } } }

fn pintar_ad(h: HWND) {
    if con(h, |a| a.t) == Some(T::Tsuno) { return tsuno(h); }
    unsafe { let _ = InvalidateRect(Some(h), None, false); }
}
/// Tsuno no lleva placa: se recorta sobre el fondo, así que se dibuja en una ventana transparente.
fn tsuno(h: HWND) {
    let s = escala();
    let (w, a) = medida(T::Tsuno);
    let (pw, pa) = ((w * s) as i32, (a * s) as i32);
    unsafe {
        let Some((dc, bmp, bits)) = dib(pw, pa) else { return };
        let v = SelectObject(dc, bmp.into());
        #[cfg(feature = "volcar")]
        { let mut q = RECT::default(); let _ = GetWindowRect(h, &mut q); escritorio::de_prueba(bits, (pw, pa), (q.left, q.top), RECT { left: 0, top: 0, right: pw, bottom: pa }); }
        {
            let g = G::en_memoria(bits, pw, pa, s);
            let cpu = lateral::uso_cpu();
            let t = g.lineas(&anime::frase(cpu), w - 50.0, 13.0, 2);
            let an = t.iter().map(|t| g.ancho(t, 13.0, true)).fold(40.0, f32::max) + 22.0;
            let b = r((w - an) / 2.0, 4.0 + (2 - t.len()) as f32 * 16.0, an, 12.0 + t.len() as f32 * 16.0);
            let (tw, ta) = (158.0, 180.0);
            g.halo(r(w / 2.0 - 62.0, a - 20.0, 124.0, 20.0), 0x90000814);
            if let Some(i) = anime::imagen(anime::pose(cpu, PARPADEA.get()), (tw * s) as i32) { g.encajar(&i, r((w - tw) / 2.0, a - ta - 4.0, tw, ta)); }
            tema::crudo(|| {
                g.redondo(r(b.x + 1.0, b.y + 2.0, b.w, b.h), 12.0, 0x50000814, 0x50000814);
                g.redondo(b, 12.0, 0xF6FFFFFF, 0xF6FFEAF2);
                g.poligono(&[(w / 2.0 - 7.0, b.y + b.h - 0.5), (w / 2.0 + 7.0, b.y + b.h - 0.5), (w / 2.0 + 2.0, b.y + b.h + 8.0)], 0xF6FFEAF2);
                for (i, l) in t.iter().enumerate() { g.texto(l, r(b.x, b.y + 6.0 + i as f32 * 16.0, b.w, 16.0), 13.0, 0xFF5A3A70, true, Al::Cen); }
            });
        }
        let _ = GdiFlush();
        let bf = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 1 };
        let _ = UpdateLayeredWindow(h, None, None, Some(&SIZE { cx: pw, cy: pa }), Some(dc), Some(&POINT::default()), COLORREF(0), Some(&bf), ULW_ALPHA);
        SelectObject(dc, v);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(dc);
    }
}
fn dibujar(a: &mut Ad, g: &G, w: f32, h: f32) {
    a.z.clear();
    g.grad(r(0.0, 0.0, w, h), vid(0x90245080), vid(0xB0071628));
    g.halo(r(-60.0, -80.0, w * 0.9, 170.0), 0x602FA6F0);
    g.redondo(r(3.0, 2.0, w - 6.0, 18.0), 7.0, 0x38FFFFFF, 0x04FFFFFF);
    let t = unsafe { GetLocalTime() };
    match a.t {
        T::Reloj => { lateral::m_reloj(g, 0.0, w, &t); }
        T::Calendario => { lateral::m_calendario(g, 0.0, w, &t); }
        T::Musica => match medios::musica() {
            Some(m) => {
                // con la música en movimiento: el disco asoma tras la carátula y abajo va la onda del avance
                let (viva, p) = (compas::puesto(), compas::pulso());
                let q = r(12.0, if viva { 10.0 } else { 12.0 }, 68.0, 68.0);
                let tx = 92.0f32.max(compas::caratula(g, &m, q, &p, true) + 8.0);
                g.texto_v(&m.titulo, r(tx, 10.0, w - tx - 10.0, 20.0), 13.5, 0xFFFFFFFF, true, Al::Izq);
                g.texto_v(&m.artista, r(tx, 29.0, w - tx - 10.0, 17.0), 11.5, 0xFFD3E4F1, false, Al::Izq);
                let (so, z) = (a.sobre, &mut a.z);
                panel::botones_musica(g, tx + (w - tx - 10.0) / 2.0, if viva { 62.0 } else { 66.0 }, m.sonando, |o| so == Some(Z::Orden(o)), |b, o| z.push((b, Z::Orden(o))));
                if viva { compas::onda(g, r(14.0, 83.0, w - 28.0, 12.0), (m.dura > 0.0).then(|| m.ahora() / m.dura), &p); }
            }
            None => { panel::nota(g, r(12.0, 12.0, 68.0, 68.0)); g.texto_v("Nada sonando", r(92.0, 0.0, w - 102.0, h), 13.0, 0xFFC9E6F8, false, Al::Izq); }
        },
        T::Letras => letra(g, w, h),
        T::Notas => {
            let mut y = 12.0;
            for (i, t) in lateral::notas().iter().enumerate() {
                let l = g.lineas(t, w - 38.0, 12.5, 8);
                let b = r(10.0, y, w - 20.0, l.len() as f32 * 16.0 + 14.0);
                g.redondo(r(b.x + 1.0, b.y + 2.0, b.w, b.h), 4.0, 0x50000000, 0x50000000);
                g.redondo(b, 4.0, 0xF4FFF3B8, 0xF4FFDF85);
                for (k, t) in l.iter().enumerate() { g.texto(t, r(b.x + 8.0, b.y + 7.0 + k as f32 * 16.0, b.w - 14.0, 16.0), 12.5, 0xFF4A3510, false, Al::Izq); }
                if matches!(a.sobre, Some(Z::Nota(k) | Z::BorrarNota(k)) if k == i) { crate::explorador::vista::equis(g, b.x + b.w - 9.0, b.y + 9.0, 3.2, 0xFF8A3A10, 1.5); a.z.push((r(b.x + b.w - 18.0, b.y, 18.0, 18.0), Z::BorrarNota(i))); }
                a.z.push((b, Z::Nota(i)));
                y += b.h + 6.0;
            }
            let b = r(10.0, y, w - 20.0, 21.0);
            crate::explorador::vista::pildora(g, b, 10.5, a.sobre == Some(Z::NuevaNota));
            g.texto_v("+ Agregar nota", b, 11.0, 0xFFFFFFFF, false, Al::Cen);
            a.z.push((b, Z::NuevaNota));
        }
        T::Tsuno => {}
    }
    g.borde(r(0.0, 0.0, w, h), 8.0, 0x90CBEBFF);
}
/// Solo para pruebas: el widget de música dibujado en un lienzo cualquiera.
#[cfg(feature = "volcar")]
pub fn probar_musica(g: &G, w: f32, h: f32) { dibujar(&mut Ad { t: T::Musica, h: HWND::default(), x: 0.0, y: 0.0, z: vec![], sobre: None, clave: String::new() }, g, w, h); }
fn letra(g: &G, w: f32, h: f32) {
    let centro = |t: &str| g.texto_v(t, r(16.0, 0.0, w - 32.0, h), 14.0, 0xFFC9E6F8, false, Al::Cen);
    let Some(m) = medios::musica() else { return centro("♪  Pon música y aquí aparece la letra") };
    let l = match letras::para(&m) { Letra::Buscando => return centro("Buscando la letra…"), Letra::Nada => return centro(&format!("Sin letra para «{}»", m.titulo)), Letra::Hay(l) => l };
    let p = m.ahora();
    let i = l.iter().rposition(|x| x.0 <= p + 0.25);
    let linea = |k: Option<usize>| k.and_then(|k| l.get(k)).map_or("", |x| if x.1.is_empty() { "♪" } else { &x.1 });
    g.texto_v(linea(i.and_then(|i| i.checked_sub(1))), r(16.0, 12.0, w - 32.0, 20.0), 12.5, 0x90D3E4F1, false, Al::Cen);
    // la línea actual puede ocupar dos renglones
    let v = g.lineas(linea(i), w - 40.0, 18.0, 2);
    let y = 36.0 + (2 - v.len()) as f32 * 11.0;
    for (k, t) in v.iter().enumerate() { g.texto_v(t, r(12.0, y + k as f32 * 22.0, w - 24.0, 24.0), 18.0, 0xFFFFFFFF, true, Al::Cen); }
    g.texto_v(linea(Some(i.map_or(0, |i| i + 1))), r(16.0, h - 32.0, w - 32.0, 20.0), 12.5, 0xB0D3E4F1, false, Al::Cen);
}
/// Con un programa a pantalla completa o maximizado encima no vale la pena dibujar.
fn tapado() -> bool { unsafe { juego() || IsZoomed(GetForegroundWindow()).as_bool() } }

unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let zona = || { let (x, y) = raton(l, escala()); con(h, |a| a.z.iter().find(|z| z.0.contiene(x, y)).map(|z| z.1)).flatten() };
    match m {
        WM_PAINT => pintar(h, escala(), |g, w, al| { con(h, |a| dibujar(a, g, w, al)); }),
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_WINDOWPOSCHANGING => escritorio::quieta(l),
        WM_TIMER => match w.0 {
            2 => { let _ = KillTimer(Some(h), 2); PARPADEA.set(false); pintar_ad(h); }
            _ => {
                let t = con(h, |a| a.t);
                let tapado = tapado();
                // el de música se redibuja seguido mientras suena y está a la vista
                let rapido = t == Some(T::Musica) && !tapado && compas::sigue();
                if t == Some(T::Musica) { let cada = if rapido { 40 } else { 1000 }; if RITMO.replace(cada) != cada { SetTimer(Some(h), 1, cada, None); } }
                if !tapado {
                    if t == Some(T::Tsuno) && GetTickCount64() / 1000 % 4 == 0 { PARPADEA.set(true); SetTimer(Some(h), 2, 160, None); }
                    if !rapido || GetTickCount64() % 1000 < 40 { colocar_si(h); }
                    pintar_ad(h);
                }
            }
        },
        WM_MOUSEMOVE => {
            seguir_raton(h);
            if let (Some((x, y)), true) = (BAJA.get(), w.0 & 1 != 0) {
                let (a, b) = ((l.0 & 0xFFFF) as i16 as i32, (l.0 >> 16 & 0xFFFF) as i16 as i32);
                if (a - x).abs() + (b - y).abs() > 5 {
                    // Windows lo mueve como si se tomara de la barra de título
                    BAJA.set(None);
                    let _ = ReleaseCapture();
                    SendMessageW(h, WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), Some(LPARAM(0)));
                    let mut q = RECT::default();
                    let _ = GetWindowRect(h, &mut q);
                    let (s, a) = (escala(), escritorio::area());
                    con(h, |d| (d.x, d.y) = ((q.left - a.left) as f32 / s, (q.top - a.top) as f32 / s));
                    colocar_si(h);
                    guardar_todo();
                }
                return LRESULT(0);
            }
            let z = zona();
            if con(h, |a| std::mem::replace(&mut a.sobre, z) != z) == Some(true) { pintar_ad(h); }
        }
        WM_MOUSELEAVE => { con(h, |a| a.sobre = None); pintar_ad(h); }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => { BAJA.set(Some(((l.0 & 0xFFFF) as i16 as i32, (l.0 >> 16 & 0xFFFF) as i16 as i32))); windows::Win32::UI::Input::KeyboardAndMouse::SetCapture(h); }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            if BAJA.take().is_none() { return LRESULT(0); }
            match zona() {
                Some(Z::Orden(o)) => medios::mandar(o),
                Some(Z::Nota(i)) => lateral::editar_nota(i),
                Some(Z::BorrarNota(i)) => lateral::borrar_nota(i),
                Some(Z::NuevaNota) => lateral::nueva_nota(),
                None => match con(h, |a| a.t) { Some(T::Tsuno) => anime::saludar(), Some(T::Reloj) => abrir("explorer.exe", "ms-clock:"), _ => {} },
            }
            colocar_si(h);
            pintar_ad(h);
        }
        WM_RBUTTONUP => {
            let Some(t) = con(h, |a| a.t) else { return LRESULT(0) };
            if t == T::Tsuno { crate::paseo::menu(h, false); return LRESULT(0); }
            let q = format!("Quitar {}", TIPOS.iter().find(|x| x.0 == t).unwrap().2);
            let _ = SetForegroundWindow(h);
            match ops::menu_simple(h, &[(&q, true), ("Widgets…", true)]) { Some(0) => { sacar(t); } Some(1) => menu(h), _ => {} }
        }
        WM_CLOSE => {}
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
