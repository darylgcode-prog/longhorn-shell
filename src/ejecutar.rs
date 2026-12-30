//! Ejecutar: el cuadro de Win+R con el estilo de Longhorn. Abre programas, carpetas, documentos y direcciones,
//! recuerda lo que se escribió antes y resuelve una cuenta si eso fue lo que se puso.
use crate::{calculo, campo::Campo, diseno, gfx::*, inicio::llano, marco::{self, Boton}, portapapeles, sistema::*, tema};
use std::cell::RefCell;
use std::path::PathBuf;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const W: f32 = 440.0;
const H: f32 = 212.0;
const FILA: f32 = 26.0;
const GUARDA: usize = 24;
#[derive(Clone, Copy, PartialEq)]
enum Z { Marco(Boton), Campo, Flecha, Vieja(usize), Aceptar, Cancelar, Examinar }
#[derive(Default)]
struct E { h: HWND, c: Campo, viejas: Vec<String>, lista: bool, /** la de la lista que se trajo con las flechas */ en: Option<usize>, aviso: String, mal: bool, z: Vec<(R, Z)>, sobre: Option<Z> }
thread_local! { static ES: RefCell<E> = RefCell::default(); }

fn historial() -> Vec<String> { leer("ejecutar.txt").map(|t| t.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()).unwrap_or_default() }
fn recordar(t: &str) {
    let mut v = historial();
    v.retain(|x| !x.eq_ignore_ascii_case(t));
    v.insert(0, t.to_string());
    v.truncate(GUARDA);
    guardar("ejecutar.txt", &v.join("\n"));
}
/// Cambia %NOMBRE% por su valor.
pub(crate) fn expandir(t: &str) -> String {
    let mut o = String::new();
    let mut r = t;
    while let Some(a) = r.find('%') {
        let Some(b) = r[a + 1..].find('%') else { break };
        o.push_str(&r[..a]);
        let n = &r[a + 1..a + 1 + b];
        match std::env::var(n) { Ok(v) if !n.is_empty() => o.push_str(&v), _ => o.push_str(&r[a..a + b + 2]) }
        r = &r[a + b + 2..];
    }
    o + r
}
/// El programa y lo que se le pasa: «notepad "mi archivo.txt"» o «"C:\a b\x.exe" /s».
fn partir(t: &str) -> (String, String) {
    let t = t.trim();
    if let Some(r) = t.strip_prefix('"') { if let Some(f) = r.find('"') { return (r[..f].to_string(), r[f + 1..].trim().to_string()); } }
    match t.split_once(char::is_whitespace) { Some((a, b)) => (a.to_string(), b.trim().to_string()), None => (t.to_string(), String::new()) }
}
fn lanzar(archivo: &str, args: &str) -> bool {
    let (a, b) = (ws(archivo), ws(args));
    let casa = ws(&std::env::var("USERPROFILE").unwrap_or_default());
    // sin los avisos de Windows: si falla, se dice aquí mismo
    let mut i = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: 0x400 | 0x100, lpFile: PCWSTR(a.as_ptr()), lpParameters: if args.is_empty() { PCWSTR::null() } else { PCWSTR(b.as_ptr()) }, lpDirectory: PCWSTR(casa.as_ptr()), nShow: SW_SHOWNORMAL.0, ..Default::default() };
    unsafe { ShellExecuteExW(&mut i).is_ok() }
}
enum Fin { Cerrar, Queda(String) }
fn correr(t: &str) -> std::result::Result<Fin, String> {
    let t = expandir(t.trim());
    if t.is_empty() { return Ok(Fin::Queda(String::new())); }
    if let Some(v) = calculo::calcular(&t) { let r = calculo::escribir(v); portapapeles::poner_texto(&r.replace('.', "")); return Ok(Fin::Queda(format!("= {r}   (copiado)"))); }
    let bajo = llano(&t);
    // los accesorios de Longhorn responden a sus nombres de siempre; con «.exe» se abre el de Windows
    let propio = match bajo.as_str() { "calc" | "calculadora" => Some("--calculadora".to_string()), "notepad" | "bloc" | "bloc de notas" => Some("--bloc".to_string()), _ => bajo.strip_prefix("notepad ").map(|_| format!("--bloc {}", t[8..].trim())) };
    if let Some(o) = propio { marco::lanzar(&o); return Ok(Fin::Cerrar); }
    let limpio = t.trim_matches('"').to_string();
    let p = PathBuf::from(&limpio);
    if p.is_dir() { abrir(&yo(), &format!("\"{limpio}\"")); return Ok(Fin::Cerrar); }
    let directo = p.exists() || t.contains("://") || bajo.starts_with("www.") || bajo.starts_with("shell:") || bajo.starts_with("ms-settings:") || bajo.starts_with("mailto:");
    if directo { return if lanzar(&if bajo.starts_with("www.") { format!("https://{limpio}") } else { limpio }, "") { Ok(Fin::Cerrar) } else { Err(format!("No pude abrir «{t}».")) }; }
    let (prog, args) = partir(&t);
    if lanzar(&prog, &args) { return Ok(Fin::Cerrar); }
    // «ejemplo.cl» sin más es una dirección
    let dominio = !t.contains(char::is_whitespace) && !t.contains('\\') && ["com", "cl", "org", "net", "io", "es", "gob", "edu", "dev", "app", "ai", "tv", "info"].contains(&bajo.split('/').next().unwrap_or("").rsplit('.').next().unwrap_or("")) && bajo.contains('.');
    if dominio && lanzar(&format!("https://{t}"), "") { return Ok(Fin::Cerrar); }
    Err(format!("No encuentro «{prog}»."))
}
/// Completa con lo último que empezaba igual, dejando marcado lo agregado para seguir escribiendo encima.
fn completar(e: &mut E) {
    let t = e.c.texto();
    let n = t.chars().count();
    if n == 0 { return; }
    let bajo = t.to_lowercase();
    if let Some(v) = e.viejas.iter().find(|v| v.chars().count() > n && v.to_lowercase().starts_with(&bajo)) { let v = v.clone(); e.c.poner(&v); e.c.elegir(v.chars().count(), n); }
}
fn pista(e: &mut E) {
    let t = e.c.texto();
    e.mal = false;
    e.aviso = calculo::calcular(&t).map(|v| format!("= {}   (Enter lo copia)", calculo::escribir(v))).unwrap_or_default();
}
fn alto(e: &E) -> f32 { H + if e.lista { e.viejas.len().min(8) as f32 * FILA + 8.0 } else { 0.0 } }
/// La ventana crece hacia arriba para mostrar lo escrito antes.
unsafe fn ajustar(h: HWND) {
    let a = ES.with_borrow(alto);
    let mut q = RECT::default();
    let _ = GetWindowRect(h, &mut q);
    let (_, by) = crate::explorador::vista::borde_max(h);
    let n = (a * escala()) as i32 + by;
    let _ = SetWindowPos(h, None, q.left, q.bottom - n, q.right - q.left, n, SWP_NOZORDER | SWP_NOACTIVATE);
    let _ = InvalidateRect(Some(h), None, false);
}
fn icono(g: &G, x: f32, y: f32) { diseno::icono_menu(g, 10, x + 1.0, y + 1.0); }
fn dibujar(e: &mut E, g: &G, w: f32, a: f32) {
    let mut zm = vec![];
    marco::dibujar(g, e.h, w, a, "Ejecutar", icono, match e.sobre { Some(Z::Marco(b)) => Some(b), _ => None }, &mut zm);
    let mut z: Vec<(R, Z)> = zm.into_iter().map(|(a, b)| (a, Z::Marco(b))).collect();
    let y = marco::TIT;
    // el dibujo grande: una ventana con la flecha de «partir»
    tema::con_piel(tema::Piel::Vidrio, || {
        g.redondo(r(16.0, y + 14.0, 34.0, 28.0), 4.0, 0xFFFFFFFF, 0xFFDCE8FA);
        g.redondo(r(16.0, y + 14.0, 34.0, 9.0), 3.5, 0xFF4A9BF8, 0xFF1D55CC);
        g.borde(r(16.0, y + 14.0, 34.0, 28.0), 4.0, 0xFF5F7EA8);
        g.poligono(&[(28.0, y + 26.5), (28.0, y + 38.5), (39.0, y + 32.5)], 0xFF3FA535);
    });
    for (i, l) in g.lineas("Escribe el nombre de un programa, una carpeta, un documento o una dirección de internet, y Longhorn lo abre.", w - 82.0, 12.5, 3).iter().enumerate() { g.texto_v(l, r(62.0, y + 9.0 + i as f32 * 17.0, w - 76.0, 18.0), 12.5, 0xFFFFFFFF, false, Al::Izq); }
    g.texto_v("Abrir:", r(16.0, y + 66.0, 48.0, 30.0), 12.5, 0xFFFFFFFF, false, Al::Izq);
    let c = r(64.0, y + 66.0, w - 80.0, 30.0);
    marco::caja(g, c, true);
    e.c.dibujar(g, r(c.x + 8.0, c.y + 1.0, c.w - 40.0, c.h - 2.0), 13.5, true, "");
    let f = r(c.x + c.w - 28.0, c.y, 28.0, c.h);
    if e.sobre == Some(Z::Flecha) || e.lista { g.redondo(r(f.x + 2.0, f.y + 3.0, f.w - 5.0, f.h - 6.0), 5.0, 0x505CC2FF, 0x301B6FAE); }
    let (fx, fy, d) = (f.x + f.w / 2.0, f.y + f.h / 2.0, if e.lista { -2.5 } else { 2.5 });
    z.push((c, Z::Campo));
    if !e.viejas.is_empty() { g.linea(fx - 4.5, fy - d, fx, fy + d, 0xFFFFFFFF, 1.6); g.linea(fx + 4.5, fy - d, fx, fy + d, 0xFFFFFFFF, 1.6); z.push((f, Z::Flecha)); }
    let mut yy = y + 100.0;
    if e.lista {
        let n = e.viejas.len().min(8);
        let caja = r(64.0, yy, w - 80.0, n as f32 * FILA + 4.0);
        marco::caja(g, caja, false);
        for (i, v) in e.viejas.iter().take(n).enumerate() {
            let q = r(caja.x + 2.0, caja.y + 2.0 + i as f32 * FILA, caja.w - 4.0, FILA);
            if e.sobre == Some(Z::Vieja(i)) || e.en == Some(i) { g.redondo(q, 4.0, 0x705CC2FF, 0x501B6FAE); }
            g.texto(v, r(q.x + 8.0, q.y, q.w - 14.0, q.h), 12.5, 0xFFFFFFFF, false, Al::Izq);
            z.push((q, Z::Vieja(i)));
        }
        yy += caja.h + 4.0;
    }
    if !e.aviso.is_empty() { g.texto_v(&e.aviso, r(64.0, yy + 1.0, w - 80.0, 20.0), 12.0, if e.mal { 0xFFFFB0A0 } else { 0xFFBFE6FF }, e.mal, Al::Izq); }
    for (i, (t, q)) in [("Examinar…", Z::Examinar), ("Cancelar", Z::Cancelar), ("Aceptar", Z::Aceptar)].into_iter().enumerate() {
        let b = r(w - 16.0 - 92.0 - i as f32 * 100.0, a - 42.0, 92.0, 28.0);
        marco::boton(g, b, t, e.sobre == Some(q), q == Z::Aceptar);
        z.push((b, q));
    }
    e.z = z;
}
unsafe fn aceptar(h: HWND) {
    let t = ES.with_borrow(|e| e.c.texto());
    match correr(&t) {
        Ok(Fin::Cerrar) => { recordar(t.trim()); let _ = DestroyWindow(h); }
        Ok(Fin::Queda(a)) => { ES.with_borrow_mut(|e| { e.aviso = a; e.mal = false; }); let _ = InvalidateRect(Some(h), None, false); }
        Err(a) => { ES.with_borrow_mut(|e| { e.aviso = a; e.mal = true; e.c.todo(); }); let _ = InvalidateRect(Some(h), None, false); }
    }
}
unsafe fn examinar(h: HWND) {
    use windows::Win32::UI::Controls::Dialogs::*;
    let mut b = [0u16; 2048];
    let f = ws("Programas\0*.exe;*.com;*.bat;*.cmd;*.msc;*.lnk\0Todos los archivos\0*.*\0");
    let mut d = OPENFILENAMEW { lStructSize: size_of::<OPENFILENAMEW>() as u32, hwndOwner: h, lpstrFilter: PCWSTR(f.as_ptr()), lpstrFile: PWSTR(b.as_mut_ptr()), nMaxFile: 2048, lpstrTitle: w!("Examinar"), Flags: OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER | OFN_HIDEREADONLY, ..Default::default() };
    if GetOpenFileNameW(&mut d).as_bool() {
        let p = String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]);
        ES.with_borrow_mut(|e| { e.c.poner(&if p.contains(' ') { format!("\"{p}\"") } else { p }); pista(e); });
        let _ = InvalidateRect(Some(h), None, false);
    }
}
unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let ahora = ES.with_borrow(alto);
    if let Some(r) = marco::atender(h, m, w, l, (W, ahora)) { return r; }
    let zona = || { let (x, y) = raton(l, escala()); ES.with_borrow(|e| e.z.iter().rev().find(|z| z.0.contiene(x, y)).map(|z| z.1)) };
    let rep = || { let _ = InvalidateRect(Some(h), None, false); };
    match m {
        WM_PAINT => pintar(h, escala(), |g, w, a| ES.with_borrow_mut(|e| dibujar(e, g, w, a))),
        WM_MOUSEMOVE => { let z = zona(); if ES.with_borrow_mut(|e| std::mem::replace(&mut e.sobre, z)) != z { seguir_raton(h); rep(); } }
        WM_MOUSELEAVE => { ES.with_borrow_mut(|e| e.sobre = None); rep(); }
        WM_LBUTTONDOWN => match zona() {
            Some(Z::Campo) => {
                let (x, _) = raton(l, escala());
                let mut tmp = [0u32; 1];
                let g = G::en_memoria(tmp.as_mut_ptr(), 1, 1, 1.0);
                let f = |s: &str| if s.is_empty() { 0.0 } else { g.ancho(&format!("{s}|"), 13.5, false) - g.ancho("|", 13.5, false) };
                crate::partes::vestir(h, || ES.with_borrow_mut(|e| e.c.clic(f, x - 74.0, GetKeyState(VK_SHIFT.0 as i32) < 0)));
                rep();
            }
            Some(Z::Flecha) => { ES.with_borrow_mut(|e| { e.lista = !e.lista; e.en = None; }); ajustar(h); }
            Some(Z::Vieja(i)) => { ES.with_borrow_mut(|e| { if let Some(v) = e.viejas.get(i).cloned() { e.c.poner(&v); } e.lista = false; pista(e); }); ajustar(h); }
            _ => {}
        },
        WM_LBUTTONUP => match zona() {
            Some(Z::Marco(b)) => marco::pulsar(h, b),
            Some(Z::Aceptar) => aceptar(h),
            Some(Z::Cancelar) => { let _ = DestroyWindow(h); }
            Some(Z::Examinar) => examinar(h),
            _ => {}
        },
        WM_CHAR => if let Some(c) = char::from_u32(w.0 as u32) { if ES.with_borrow_mut(|e| { let si = e.c.caracter(c); if si { e.en = None; completar(e); pista(e); } si }) { rep(); } },
        WM_KEYDOWN => {
            let (ctrl, may, alt) = (GetKeyState(VK_CONTROL.0 as i32) < 0, GetKeyState(VK_SHIFT.0 as i32) < 0, GetKeyState(VK_MENU.0 as i32) < 0);
            match VIRTUAL_KEY(w.0 as u16) {
                VK_RETURN => aceptar(h),
                VK_ESCAPE => if ES.with_borrow(|e| e.lista) { ES.with_borrow_mut(|e| e.lista = false); ajustar(h); } else { let _ = DestroyWindow(h); },
                k @ (VK_UP | VK_DOWN) => {
                    // recorre lo escrito antes, de lo más nuevo a lo más viejo
                    ES.with_borrow_mut(|e| {
                        if e.viejas.is_empty() { return; }
                        let n = e.viejas.len().min(if e.lista { 8 } else { GUARDA });
                        let i = match (e.en, k == VK_DOWN) { (None, true) => 0, (None, false) => n - 1, (Some(i), true) => (i + 1) % n, (Some(i), false) => (i + n - 1) % n };
                        e.en = Some(i);
                        let v = e.viejas[i].clone();
                        e.c.poner(&v);
                        e.c.todo();
                        pista(e);
                    });
                    rep();
                }
                VK_F4 if !alt => { ES.with_borrow_mut(|e| { e.lista = !e.lista && !e.viejas.is_empty(); e.en = None; }); ajustar(h); }
                k => if !alt || ctrl { ES.with_borrow_mut(|e| { if e.c.tecla(k, ctrl && !alt, may) { e.en = None; pista(e); } }); rep(); },
            }
        }
        WM_CLOSE => { let _ = DestroyWindow(h); }
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
/// `texto`: lo que ya viene escrito.
pub fn abrir_con(texto: &str) {
    unsafe {
        // uno solo: si ya está abierto, pasa al frente
        if let Ok(v) = FindWindowW(w!("LonghornEjecutar"), None) { if !v.is_invalid() { marco::mostrar(v); std::process::exit(0); } }
        let Some(h) = marco::crear(w!("LonghornEjecutar"), Some(wp), "Ejecutar", W, H, true) else { return };
        ES.with_borrow_mut(|e| { e.h = h; e.viejas = historial(); let t = if texto.is_empty() { e.viejas.first().cloned().unwrap_or_default() } else { texto.to_string() }; e.c.poner(&t); e.c.todo(); pista(e); });
        marco::poner_icono(h, |g| icono(g, 0.0, 0.0));
        // como siempre: abajo a la izquierda, sobre el botón de Inicio
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY), &mut i);
        let mut q = RECT::default();
        let _ = GetWindowRect(h, &mut q);
        let m = (10.0 * escala()) as i32;
        let _ = SetWindowPos(h, None, i.rcWork.left + m, i.rcWork.bottom - (q.bottom - q.top) - m, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        marco::mostrar(h);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn partes() {
        assert_eq!(partir("notepad \"mi archivo.txt\""), ("notepad".into(), "\"mi archivo.txt\"".into()));
        assert_eq!(partir("\"C:\\a b\\x.exe\" /s  /q"), ("C:\\a b\\x.exe".into(), "/s  /q".into()));
        assert_eq!(partir("cmd"), ("cmd".into(), String::new()));
        std::env::set_var("LH_PRUEBA", "valor");
        assert_eq!(expandir("%LH_PRUEBA%\\x %no_existe_lh% 50%"), "valor\\x %no_existe_lh% 50%");
    }
}
