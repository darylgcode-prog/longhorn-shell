//! Pantalla de apagado: el escritorio se va quedando gris y aparecen los botones grandes, como en XP.
//! Reemplaza al cuadro «¿Apagar el equipo ahora?» de Windows.
use crate::{diseno, efectos, gfx::*, sistema::*, tema};
use std::cell::{Cell, RefCell};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq)]
/// `Reiniciar` es el mismo cuadro que `Apagar`, con ese botón ya elegido.
pub enum Que { Apagar, Reiniciar, Sesion }
#[derive(Clone, Copy, PartialEq)]
enum B { Suspender, Apagar, Reiniciar, Bloquear, Salir, Cancelar }

/// Una pantalla tapada: su ventana, la foto de lo que había, la misma en gris y la mezcla de este momento.
struct P { h: HWND, w: i32, a: i32, s: f32, color: Vec<u32>, gris: Vec<u32>, ahora: Vec<u32>, principal: bool }
struct E { que: Que, ps: Vec<P>, paso: u32, foco: usize, encima: Option<B>, zonas: Vec<(R, B)> }
const PASOS: u32 = 24;
thread_local! { static ES: RefCell<Option<E>> = const { RefCell::new(None) }; static PRUEBA: Cell<bool> = const { Cell::new(false) }; }

fn botones(q: Que) -> Vec<B> { match q { Que::Sesion => vec![B::Bloquear, B::Salir, B::Cancelar], _ => vec![B::Suspender, B::Apagar, B::Reiniciar, B::Cancelar] } }
fn nombre(b: B) -> &'static str { match b { B::Suspender => "Suspender", B::Apagar => "Apagar", B::Reiniciar => "Reiniciar", B::Bloquear => "Bloquear", B::Salir => "Cerrar sesión", B::Cancelar => "Cancelar" } }
pub fn abierta() -> bool { ES.with_borrow(|e| e.is_some()) }

pub fn abrir(que: Que) {
    if abierta() { return; }
    unsafe {
        // el menú Inicio alcanza a irse antes de la foto
        let _ = DwmFlush();
        let _ = DwmFlush();
        let _real = Real::new();
        clase(w!("LonghornApagar"), Some(wp));
        let pan = GetDC(None);
        let mut ps = vec![];
        let mut todas = pantallas();
        // la principal al final: es la que queda delante y con el teclado
        todas.sort_by_key(|p| p.3);
        for (_, q, s, principal) in todas {
            let (w, a) = (q[2] - q[0], q[3] - q[1]);
            let Some((dc, bmp, bits)) = dib(w, a) else { continue };
            let viejo = SelectObject(dc, bmp.into());
            let _ = BitBlt(dc, 0, 0, w, a, Some(pan), q[0], q[1], SRCCOPY);
            let _ = GdiFlush();
            let color: Vec<u32> = std::slice::from_raw_parts(bits, (w * a) as usize).iter().map(|c| c | 0xFF00_0000).collect();
            SelectObject(dc, viejo);
            let _ = DeleteObject(bmp.into());
            let _ = DeleteDC(dc);
            // gris un poco más oscuro, para que el cuadro resalte
            let gris: Vec<u32> = color.iter().map(|c| { let l = ((c >> 16 & 255) * 66 + (c >> 8 & 255) * 129 + (c & 255) * 25) >> 8; 0xFF00_0000 | l << 16 | l << 8 | l }).collect();
            let ex = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | if principal && !PRUEBA.get() { WINDOW_EX_STYLE(0) } else { WS_EX_NOACTIVATE };
            let Ok(h) = CreateWindowExW(ex, w!("LonghornApagar"), w!("Apagar el equipo"), WS_POPUP, q[0], q[1], w, a, None, None, None, None) else { continue };
            ps.push(P { h, w, a, s, ahora: color.clone(), color, gris, principal });
        }
        ReleaseDC(None, pan);
        let Some(pr) = ps.iter().find(|p| p.principal).map(|p| p.h) else { for p in ps { let _ = DestroyWindow(p.h); } return };
        let hs: Vec<HWND> = ps.iter().map(|p| p.h).collect();
        let mut e = E { que, ps, paso: 0, foco: if que == Que::Reiniciar { 2 } else { 1 }, encima: None, zonas: vec![] };
        // sin movimiento, queda gris de una vez
        if !efectos::mueve() { e.paso = PASOS; for p in &mut e.ps { mezclar(p, 256); } }
        let anima = e.paso < PASOS;
        ES.set(Some(e));
        for h in hs { let _ = ShowWindow(h, if h == pr && !PRUEBA.get() { SW_SHOW } else { SW_SHOWNOACTIVATE }); }
        if !PRUEBA.get() {
            if !SetForegroundWindow(pr).as_bool() || GetForegroundWindow() != pr { teclas(&[VIRTUAL_KEY(0xE8)]); let _ = SetForegroundWindow(pr); }
            let _ = SetFocus(Some(pr));
        }
        if anima { SetTimer(Some(pr), 1, 40, None); }
    }
}
/// Solo para pruebas: la muestra sin tomar el teclado, no apaga nada y se cierra sola.
#[cfg(feature = "volcar")]
pub fn probar(que: Que, ms: u32) {
    PRUEBA.set(true);
    abrir(que);
    unsafe { if let Some(h) = ES.with_borrow(|e| e.as_ref().and_then(|e| e.ps.iter().find(|p| p.principal).map(|p| p.h))) { SetTimer(Some(h), 2, ms, None); } else { PostQuitMessage(0); } }
}
/// Solo para pruebas: el cuadro dibujado sobre un fondo liso, sin abrir ninguna ventana.
#[cfg(feature = "volcar")]
pub fn volcar(que: Que, ruta: &str) {
    let (w, a, s) = (900, 520, 1.25);
    let mut b = vec![0xFF6E6E6Eu32; (w * a) as usize];
    { let g = G::en_memoria(b.as_mut_ptr(), w, a, s); dialogo(&g, w as f32 / s, a as f32 / s, que, 1, Some(B::Cancelar)); }
    let d = unsafe { std::slice::from_raw_parts(b.as_ptr() as *const u8, b.len() * 4) };
    let _ = std::fs::write(ruta, d);
}
fn cerrar() {
    if let Some(e) = ES.take() { for p in e.ps { unsafe { let _ = DestroyWindow(p.h); } } }
    if PRUEBA.get() { unsafe { PostQuitMessage(0); } }
}
fn hacer(b: B) {
    cerrar();
    if PRUEBA.get() { return; }
    match b {
        B::Suspender => { std::thread::spawn(|| unsafe { let _ = windows::Win32::System::Power::SetSuspendState(false, false, false); }); }
        B::Apagar => crate::sistema::abrir("shutdown.exe", "/s /t 0"),
        B::Reiniciar => crate::sistema::abrir("shutdown.exe", "/r /t 0"),
        B::Bloquear => unsafe { let _ = windows::Win32::System::Shutdown::LockWorkStation(); },
        B::Salir => crate::sistema::abrir("shutdown.exe", "/l"),
        B::Cancelar => {}
    }
}
/// `k` de 0 (como estaba) a 256 (gris).
fn mezclar(p: &mut P, k: u32) {
    let q = 256 - k;
    for ((o, c), g) in p.ahora.iter_mut().zip(&p.color).zip(&p.gris) {
        *o = 0xFF00_0000 | (((c & 0xFF00FF) * q + (g & 0xFF00FF) * k) >> 8 & 0xFF00FF) | (((c & 0xFF00) * q + (g & 0xFF00) * k) >> 8 & 0xFF00);
    }
}

/// Arco de círculo entre dos ángulos, en grados: 0 es arriba y crece en el sentido del reloj.
fn arco(g: &G, cx: f32, cy: f32, rad: f32, de: f32, a: f32, c: u32, grosor: f32) {
    let n = ((a - de).abs() / 90.0).ceil().max(1.0) as usize;
    let paso = (a - de) / n as f32;
    for i in 0..n {
        let (t0, t1) = ((de + paso * i as f32 - 90.0).to_radians(), (de + paso * (i + 1) as f32 - 90.0).to_radians());
        let k = 4.0 / 3.0 * ((t1 - t0) / 4.0).tan();
        let (p0, p3) = ((t0.cos(), t0.sin()), (t1.cos(), t1.sin()));
        g.curva([cx + rad * p0.0, cy + rad * p0.1, cx + rad * (p0.0 - k * p0.1), cy + rad * (p0.1 + k * p0.0), cx + rad * (p3.0 + k * p3.1), cy + rad * (p3.1 - k * p3.0), cx + rad * p3.0, cy + rad * p3.1], c, grosor);
    }
}
/// Luna creciente: un disco al que otro, corrido hacia arriba a la derecha, le saca un pedazo.
fn luna(g: &G, cx: f32, cy: f32, c: u32) {
    let (r1, ox, oy, r2) = (9.0f32, 4.6f32, -3.4f32, 7.4f32);
    let n = 72;
    let ang = |i: usize| i as f32 / n as f32 * std::f32::consts::TAU;
    // del disco grande, lo que el chico no tapa: un solo tramo seguido
    let fuera = |i: usize| { let t = ang(i % n); (r1 * t.cos() - ox).hypot(r1 * t.sin() - oy) >= r2 };
    let Some(ini) = (0..n).find(|i| fuera(*i) && !fuera(i + n - 1)) else { return };
    let mut p: Vec<(f32, f32)> = (ini..ini + n).take_while(|i| fuera(*i)).map(|i| { let t = ang(i % n); (cx + r1 * t.cos(), cy + r1 * t.sin()) }).collect();
    // y del chico, lo que cae dentro del grande, de vuelta hacia el comienzo
    let dentro = |i: usize| { let t = ang(i % n); (ox + r2 * t.cos()).hypot(oy + r2 * t.sin()) <= r1 };
    let Some(ini) = (0..n).find(|i| dentro(*i) && !dentro(i + n - 1)) else { return };
    let mut q: Vec<(f32, f32)> = (ini..ini + n).take_while(|i| dentro(*i)).map(|i| { let t = ang(i % n); (cx + ox + r2 * t.cos(), cy + oy + r2 * t.sin()) }).collect();
    let (Some(u), Some(a), Some(b)) = (p.last().copied(), q.first().copied(), q.last().copied()) else { return };
    if (a.0 - u.0).hypot(a.1 - u.1) > (b.0 - u.0).hypot(b.1 - u.1) { q.reverse(); }
    p.extend(q);
    g.poligono(&p, c);
}
fn glifo(g: &G, b: B, cx: f32, cy: f32) {
    let c = 0xFFFFFFFF;
    match b {
        B::Suspender => luna(g, cx - 1.0, cy + 0.5, c),
        B::Apagar => { arco(g, cx, cy + 1.0, 8.0, 34.0, 326.0, c, 2.4); g.linea(cx, cy - 9.5, cx, cy, c, 2.4); }
        B::Reiniciar => {
            arco(g, cx, cy, 8.0, 50.0, 318.0, c, 2.4);
            // la punta de la flecha, al final del arco
            let f = 318.0f32.to_radians();
            let (px, py, tx, ty) = (cx + 8.0 * f.sin(), cy - 8.0 * f.cos(), f.cos(), f.sin());
            g.poligono(&[(px + tx * 6.0, py + ty * 6.0), (px + ty * 4.6 - tx, py - tx * 4.6 - ty), (px - ty * 4.6 - tx, py + tx * 4.6 - ty)], c);
        }
        B::Bloquear => { arco(g, cx, cy - 3.0, 4.6, -90.0, 90.0, c, 2.2); g.linea(cx - 4.6, cy - 3.0, cx - 4.6, cy, c, 2.2); g.linea(cx + 4.6, cy - 3.0, cx + 4.6, cy, c, 2.2); g.redondo(r(cx - 7.5, cy - 0.5, 15.0, 10.0), 2.0, c, c); }
        B::Salir => {
            for (x1, y1, x2, y2) in [(-8.0, -8.0, -1.0, -8.0), (-8.0, -8.0, -8.0, 8.0), (-8.0, 8.0, -1.0, 8.0), (-3.0, 0.0, 8.5, 0.0), (4.5, -4.0, 8.5, 0.0), (4.5, 4.0, 8.5, 0.0)] { g.linea(cx + x1, cy + y1, cx + x2, cy + y2, c, 2.2); }
        }
        B::Cancelar => {}
    }
}
/// Dibuja el cuadro centrado y devuelve dónde quedó cada botón.
fn dialogo(g: &G, w: f32, a: f32, que: Que, foco: usize, encima: Option<B>) -> Vec<(R, B)> {
    let mut z = vec![];
    let bs = botones(que);
    let (dw, dh, banda) = (if que == Que::Sesion { 380.0 } else { 440.0 }, 236.0, 50.0);
    let c = r(((w - dw) / 2.0).round(), ((a - dh) / 2.0 - 24.0).round(), dw, dh);
    let medio = r(c.x, c.y + banda, c.w, c.h - 2.0 * banda);
    let colina = diseno::colina();
    for i in 0..5 { let d = i as f32 * 2.0; g.redondo(r(c.x - d, c.y - d + 5.0, c.w + 2.0 * d, c.h + 2.0 * d), 8.0 + d, 0x12000000, 0x12000000); }
    if colina {
        g.redondo(c, 7.0, 0xFF0C47C4, 0xFF08318E);
        g.grad(medio, 0xFF5C8AEA, 0xFF87AAF4);
        g.rect(r(c.x, medio.y, c.w, 1.5), 0xFFB9D2FF);
        g.rect(r(c.x, medio.y + medio.h - 1.5, c.w, 1.5), 0xFFE8973A);
        g.borde(c, 7.0, 0xFF052A7C);
    } else {
        g.redondo(c, 9.0, 0xF0245080, 0xF8071628);
        g.recorte(Some(c));
        g.halo(r(c.x - 80.0, c.y - 90.0, 340.0, 220.0), 0x702FA6F0);
        g.recorte(None);
        g.grad(medio, 0x26FFFFFF, 0x0CFFFFFF);
        g.rect(r(c.x, medio.y, c.w, 1.0), 0x60CBEBFF);
        g.rect(r(c.x, medio.y + medio.h - 1.0, c.w, 1.0), 0x40CBEBFF);
        g.borde(c, 9.0, 0xA0CBEBFF);
    }
    g.texto_v(if que == Que::Sesion { "Cerrar sesión de Windows" } else { "Apagar el equipo" }, r(c.x + 18.0, c.y, c.w - 80.0, banda), 19.0, 0xFFFFFFFF, false, Al::Izq);
    if colina { diseno::emblema(g, c.x + c.w - 30.0, c.y + banda / 2.0, 28.0); } else { g.emblema(c.x + c.w - 30.0, c.y + banda / 2.0, 28.0, true); }

    let n = bs.len() - 1;
    for (i, b) in bs.iter().take(n).enumerate() {
        let cx = (c.x + c.w * (i as f32 + 1.0) / (n as f32 + 1.0)).round();
        let cy = (medio.y + medio.h / 2.0 - 12.0).round();
        let zona = r(cx - 56.0, medio.y + 10.0, 112.0, medio.h - 20.0);
        let vivo = encima == Some(*b) || (encima.is_none() && foco == i);
        if vivo { g.redondo(zona, 8.0, 0x38FFFFFF, 0x14FFFFFF); g.borde(zona, 8.0, 0x80FFFFFF); }
        let q = r(cx - 19.0, cy - 19.0, 38.0, 38.0);
        // los colores de los botones no cambian con el tema
        tema::crudo(|| {
            let (c1, c2) = match b { B::Suspender | B::Salir => (0xFFFAD25A, 0xFFE0920C), B::Apagar => (0xFFF4755A, 0xFFC0260F), B::Reiniciar => (0xFF6FD25F, 0xFF2A8A28), _ => (0xFF6DB2F8, 0xFF1F62D8) };
            g.redondo(q, 8.0, c1, c2);
            g.redondo(r(q.x + 3.0, q.y + 2.0, q.w - 6.0, 14.0), 6.0, 0x60FFFFFF, 0x08FFFFFF);
            g.borde(q, 8.0, if vivo { 0xFFFFFFFF } else { 0xC0FFFFFF });
            glifo(g, *b, cx, cy);
        });
        g.texto_v(nombre(*b), r(zona.x, cy + 24.0, zona.w, 20.0), 13.0, 0xFFFFFFFF, true, Al::Cen);
        z.push((zona, *b));
    }
    let can = r(c.x + c.w - 100.0, c.y + c.h - banda / 2.0 - 13.0, 84.0, 26.0);
    let vivo = encima == Some(B::Cancelar) || (encima.is_none() && foco == n);
    if colina {
        tema::crudo(|| { g.redondo(can, 4.0, if vivo { 0xFFFFFFFF } else { 0xFFF6F5EE }, if vivo { 0xFFFFE9B8 } else { 0xFFD9D6C6 }); g.borde(can, 4.0, if vivo { 0xFFE8973A } else { 0xFF052A7C }); g.texto("Cancelar", can, 12.5, 0xFF10203C, false, Al::Cen); });
    } else {
        g.redondo(can, 8.0, if vivo { 0xA0FFFFFF } else { 0x34FFFFFF }, if vivo { 0x50A9D6F2 } else { 0x10FFFFFF });
        g.borde(can, 8.0, if vivo { 0xE0FFFFFF } else { 0x70CBEBFF });
        g.texto_v("Cancelar", can, 12.5, 0xFFFFFFFF, false, Al::Cen);
    }
    z.push((can, B::Cancelar));
    z
}
fn repintar() { let hs: Vec<HWND> = ES.with_borrow(|e| e.as_ref().map(|e| e.ps.iter().map(|p| p.h).collect()).unwrap_or_default()); for h in hs { unsafe { let _ = InvalidateRect(Some(h), None, false); } } }
fn zona(h: HWND, l: LPARAM) -> Option<B> {
    ES.with_borrow(|e| { let e = e.as_ref()?; let p = e.ps.iter().find(|p| p.h == h && p.principal)?; let (x, y) = raton(l, p.s); e.zonas.iter().find(|z| z.0.contiene(x, y)).map(|z| z.1) })
}
unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_PAINT => {
            let s = ES.with_borrow(|e| e.as_ref().and_then(|e| e.ps.iter().find(|p| p.h == h)).map(|p| p.s)).unwrap_or(1.0);
            pintar(h, s, |g, w, a| ES.with_borrow_mut(|e| {
                let Some(e) = e.as_mut() else { return };
                let Some(p) = e.ps.iter().find(|p| p.h == h) else { return };
                let (bits, bw, ba) = g.lienzo();
                if bw == p.w && ba == p.a { std::ptr::copy_nonoverlapping(p.ahora.as_ptr(), bits, p.ahora.len()); }
                if p.principal { e.zonas = dialogo(g, w, a, e.que, e.foco, e.encima); }
            }));
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_TIMER if w.0 == 1 => {
            let fin = ES.with_borrow_mut(|e| { let Some(e) = e.as_mut() else { return true }; e.paso += 1; let k = (e.paso * 256 / PASOS).min(256); for p in &mut e.ps { mezclar(p, k); } e.paso >= PASOS });
            if fin { let _ = KillTimer(Some(h), 1); }
            repintar();
        }
        WM_TIMER => cerrar(),
        WM_MOUSEMOVE => { let z = zona(h, l); let cambio = ES.with_borrow_mut(|e| e.as_mut().is_some_and(|e| std::mem::replace(&mut e.encima, z) != z)); if cambio { let _ = InvalidateRect(Some(h), None, false); } }
        WM_LBUTTONUP => if let Some(b) = zona(h, l) { hacer(b); },
        WM_KEYDOWN => {
            let v = VIRTUAL_KEY(w.0 as u16);
            let (bs, foco) = ES.with_borrow(|e| e.as_ref().map(|e| (botones(e.que), e.foco)).unwrap_or_default());
            if bs.is_empty() { return LRESULT(0); }
            match v {
                VK_ESCAPE => cerrar(),
                VK_RETURN | VK_SPACE => hacer(bs[foco.min(bs.len() - 1)]),
                VK_LEFT | VK_RIGHT | VK_TAB | VK_UP | VK_DOWN => {
                    let atras = matches!(v, VK_LEFT | VK_UP) || (v == VK_TAB && GetKeyState(VK_SHIFT.0 as i32) < 0);
                    ES.with_borrow_mut(|e| if let Some(e) = e.as_mut() { e.foco = (foco + if atras { bs.len() - 1 } else { 1 }) % bs.len(); e.encima = None; });
                    let _ = InvalidateRect(Some(h), None, false);
                }
                _ => {}
            }
        }
        // otra ventana se puso delante: mejor irse que quedar tapando la pantalla
        WM_ACTIVATE => if w.0 & 0xFFFF == 0 && !PRUEBA.get() { cerrar(); },
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
