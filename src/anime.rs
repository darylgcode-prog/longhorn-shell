//! Longhorn Anime: Tsuno (mascota original), fondo ilustrado y pétalos que caen sobre el escritorio.
use crate::{gfx::*, medios, sistema::*, tema};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pose { Normal, Parpadeo, Feliz, Sueno, Apuro }
const ARTE: [&[u8]; 5] = [include_bytes!("../arte/tsuno_normal.png"), include_bytes!("../arte/tsuno_parpadeo.png"), include_bytes!("../arte/tsuno_feliz.png"), include_bytes!("../arte/tsuno_sueno.png"), include_bytes!("../arte/tsuno_apuro.png")];
const ARTE_XP: [&[u8]; 5] = [include_bytes!("../arte/xp/tsuno_normal.png"), include_bytes!("../arte/xp/tsuno_parpadeo.png"), include_bytes!("../arte/xp/tsuno_feliz.png"), include_bytes!("../arte/xp/tsuno_sueno.png"), include_bytes!("../arte/xp/tsuno_apuro.png")];
pub const FONDO: &[u8] = include_bytes!("../arte/fondo.jpg");

thread_local! {
    static ACTIVO: Cell<Option<bool>> = const { Cell::new(None) };
    static IMAGENES: RefCell<std::collections::HashMap<(u8, i32), Option<Rc<Pix>>>> = RefCell::default();
    static CONTENTA: Cell<u64> = const { Cell::new(0) };
    static FRASE: RefCell<(String, u64)> = RefCell::default();
    static AZAR: Cell<u32> = const { Cell::new(0) };
    static PETALOS: RefCell<Vec<Petalo>> = const { RefCell::new(vec![]) };
}
fn tick() -> u64 { unsafe { GetTickCount64() } }
pub fn azar() -> f32 {
    let mut a = AZAR.get();
    if a == 0 { a = tick() as u32 | 1; }
    a ^= a << 13; a ^= a >> 17; a ^= a << 5;
    AZAR.set(a);
    a as f32 / u32::MAX as f32
}

pub fn activo() -> bool { ACTIVO.get().unwrap_or_else(|| { let a = leer("anime.txt").as_deref() == Some("1"); ACTIVO.set(Some(a)); a }) }
pub fn activar(si: bool) {
    if si == activo() { return; }
    ACTIVO.set(Some(si));
    guardar("anime.txt", if si { "1" } else { "0" });
    if si {
        guardar("tema_previo.txt", &leer("tema.txt").unwrap_or("auto".into()));
        guardar("fondo_previo.txt", fondo_tipo().unwrap_or("nada"));
        tema::elegir(Some(tema::SAKURA));
        poner_fondo(Some("anime"));
        decir("¡Hola! Soy Tsuno");
        CONTENTA.set(tick() + 4000);
    } else {
        // si entretanto se eligió otro color o fondo, esos se respetan
        if tema::elegido() == Some(tema::SAKURA) { guardar("tema.txt", &leer("tema_previo.txt").unwrap_or("auto".into())); tema::releer(); }
        if fondo_tipo() == Some("anime") { match leer("fondo_previo.txt").as_deref() { Some("longhorn") => poner_fondo(Some("longhorn")), Some("archivo") => if let Some(p) = leer("fondo_ruta.txt") { poner_fondo_archivo(std::path::Path::new(&p)) }, _ => poner_fondo(None) } }
    }
    petalos(si && !juego());
}

fn suelta(b: &[u8]) -> Option<Rc<Pix>> { let i = Pix::de_bytes(b)?; Some(Rc::new(i.reducir(160, 160 * i.h / i.w))) }
thread_local! { static AMBAS: [Option<Rc<Pix>>; 2] = [suelta(ARTE[2]), suelta(ARTE_XP[2])]; }
/// Tsuno de cada diseño, para el selector.
pub fn original() -> Option<Rc<Pix>> { AMBAS.with(|a| a[0].clone()) }
pub fn de_colina() -> Option<Rc<Pix>> { AMBAS.with(|a| a[1].clone()) }
pub fn olvidar_imagenes() { IMAGENES.with(|m| m.borrow_mut().clear()); }
pub fn imagen(p: Pose, px: i32) -> Option<Rc<Pix>> {
    IMAGENES.with(|m| m.borrow_mut().entry((p as u8, px)).or_insert_with(|| {
        let i = Pix::de_bytes(if crate::diseno::general() == 1 { ARTE_XP } else { ARTE }[p as usize])?;
        Some(Rc::new(i.reducir(px, px * i.h / i.w)))
    }).clone())
}

/// Cómo se siente ahora: según la hora, el procesador, la música y si la acaban de saludar.
pub fn pose(cpu: f32, parpadea: bool) -> Pose {
    let h = unsafe { GetLocalTime().wHour };
    if tick() < CONTENTA.get() { return Pose::Feliz; }
    if cpu > 0.85 { return Pose::Apuro; }
    if medios::sonando() { return if tick() / 2000 % 2 == 0 { Pose::Feliz } else { Pose::Normal }; }
    if h < 6 { return Pose::Sueno; }
    if parpadea { Pose::Parpadeo } else { Pose::Normal }
}
/// Lo dice con su vocecita; las frases largas quedan más rato.
pub fn decir(t: &str) { crate::sonidos::voz(t); FRASE.set((t.into(), tick() + 3500 + t.chars().count() as u64 * 75)); }
/// Alarga lo que está diciendo, para que haya tiempo de hacerle clic.
pub fn por(ms: u64) { FRASE.with_borrow_mut(|f| f.1 = f.1.max(tick() + ms)); }
pub fn saludar() {
    CONTENTA.set(tick() + 2500);
    crate::alma::tocada();
    decir(&crate::alma::respuesta_toque());
}
/// Lo que está diciendo ahora, si dice algo.
pub fn dicho() -> Option<String> { FRASE.with_borrow(|f| (tick() < f.1).then(|| f.0.clone())) }
pub fn frase(cpu: f32) -> String {
    let (f, hasta) = FRASE.with_borrow(|f| f.clone());
    if tick() < hasta { return f; }
    let t = unsafe { GetLocalTime() };
    if cpu > 0.85 { return "¡Uf, cuánto trabajo!".into(); }
    if medios::sonando() { return "♪ ¡Buena canción! ♪".into(); }
    match (t.wMonth, t.wDay) { (12, 24 | 25) => return "¡Feliz Navidad!".into(), (1, 1) => return "¡Feliz año nuevo!".into(), (9, 18) => return "¡Tiqui tiqui tí!".into(), _ => {} }
    match t.wHour { 0..=5 => "Zzz…", 6..=11 => "¡Buenos días!", 12..=19 => "¡Buenas tardes!", _ => "¡Buenas noches!" }.into()
}

// ---------- pétalos ----------
struct Petalo { h: HWND, x: f32, y: f32, v: f32, fase: f32, vaiven: f32 }

unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_TIMER { mover(); return LRESULT(0); }
    DefWindowProcW(h, m, w, l)
}
pub fn petalo(d: i32, giro: f32, i: usize) -> Pix {
    let mut p = Pix { w: d, h: d, d: vec![0; (d * d) as usize] };
    let g = G::en_memoria(p.d.as_mut_ptr(), d, d, d as f32 / 20.0);
    let pt = |x: f32, y: f32| (10.0 + x * giro.cos() - y * giro.sin(), 10.0 + x * giro.sin() + y * giro.cos());
    let v: Vec<(f32, f32)> = (0..28).map(|k| { let t = k as f32 / 28.0 * 6.283; let e = 1.0 - 0.28 * (-((t - 1.571) / 0.35).powi(2)).exp(); pt(t.cos() * 4.8 * (1.0 + 0.25 * t.sin()), t.sin() * 8.5 * e) }).collect();
    tema::crudo(|| g.poligono(&v, [0xF0FFC3DA, 0xF0FFDCE9, 0xE8FF9FC4][i % 3]));
    drop(g);
    p
}
/// Cada pétalo es una ventanita que deja pasar los clics y vive detrás de las demás.
pub fn petalos(si: bool) {
    let v = PETALOS.take();
    for p in v { unsafe { let _ = DestroyWindow(p.h); } }
    if !si { return; }
    clase(w!("LonghornPetalo"), Some(wp));
    let (w, a) = unsafe { (GetSystemMetrics(SM_CXSCREEN) as f32, GetSystemMetrics(SM_CYSCREEN) as f32) };
    let mut v = vec![];
    for i in 0..12 {
        let d = ((12.0 + azar() * 12.0) * escala()) as i32;
        let Ok(h) = (unsafe { CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("LonghornPetalo"), None, WS_POPUP, 0, 0, d, d, None, None, None, None) }) else { continue };
        let p = petalo(d, azar() * 6.28, i);
        unsafe {
            if let Some((m, b, bits)) = dib(d, d) {
                let o = SelectObject(m, b.into());
                std::ptr::copy_nonoverlapping(p.d.as_ptr(), bits, p.d.len());
                let _ = GdiFlush();
                let bf = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 1 };
                let _ = UpdateLayeredWindow(h, None, None, Some(&SIZE { cx: d, cy: d }), Some(m), Some(&POINT::default()), COLORREF(0), Some(&bf), ULW_ALPHA);
                SelectObject(m, o);
                let _ = DeleteObject(b.into());
                let _ = DeleteDC(m);
            }
            let (x, y) = (azar() * w, azar() * a);
            let _ = SetWindowPos(h, Some(HWND_BOTTOM), x as i32, y as i32, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
            if v.is_empty() { SetTimer(Some(h), 1, 33, None); }
            v.push(Petalo { h, x, y, v: 0.7 + azar() * 1.1, fase: azar() * 6.28, vaiven: 0.4 + azar() * 0.9 });
        }
    }
    PETALOS.set(v);
}
fn mover() {
    unsafe {
        // con una ventana maximizada no se verían: no se gasta nada en ellos
        let f = GetForegroundWindow();
        if !f.is_invalid() && IsZoomed(f).as_bool() { return; }
        let s = escala();
        // caen solo donde se ve el escritorio, sin pasar por nuestras barras
        let (w, a) = ((GetSystemMetrics(SM_CXSCREEN) - crate::lateral::ocupa()) as f32 - 24.0 * s, GetSystemMetrics(SM_CYSCREEN) as f32 - (crate::barra::ALTO + 24.0) * s);
        PETALOS.with_borrow_mut(|v| for p in v {
            p.fase += 0.035;
            p.y += p.v * s;
            p.x += (p.fase.sin() * p.vaiven + 0.55) * s;
            if p.y > a { p.y = -30.0 * s; p.x = azar() * w * 1.1 - w * 0.1; }
            // de vez en cuando se devuelve al fondo, por si otra ventana lo subió
            let fondo = p.fase % 3.0 < 0.035 && !crate::aurora::activa();
            if p.x > w { p.x = -30.0 * s; }
            let _ = SetWindowPos(p.h, if fondo { Some(HWND_BOTTOM) } else { None }, p.x as i32, p.y as i32, 0, 0, SWP_NOSIZE | if fondo { Default::default() } else { SWP_NOZORDER } | SWP_NOACTIVATE | SWP_NOREDRAW | SWP_NOSENDCHANGING);
        });
    }
}
