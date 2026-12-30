//! Panel rápido: volumen, brillo, música, accesos e historial del portapapeles.
use crate::{anime, barra, explorador::vista::{equis, pildora}, gfx::*, medios::{self, Orden}, portapapeles as pp, sistema::*};
use std::cell::{Cell, RefCell};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const AN: f32 = 348.0;
const AL: f32 = 500.0;
const FILA: f32 = 40.0;
const CIAN: u32 = 0xFF8FD8FF;
const LISTA: R = R { x: 12.0, y: 56.0, w: AN - 24.0, h: AL - 108.0 };

#[derive(Clone, Copy, PartialEq)]
enum Z { Rapidos, Portapapeles, Wifi, Bluetooth, Luz, Juego, Captura, Anime, Mudo, Volumen, /** la fila que dice por dónde suena */ Salidas, Salida(usize), MasSonido, /** clic fuera de la lista abierta */ Fuera, Brillo, Musica(Orden), Avisos, Windows, Ajustes, Copia(usize), Fijar(usize), Quitar(usize), Vaciar }

#[derive(Clone)]
struct Copia { t: String, fija: bool }
thread_local! {
    static H: Cell<HWND> = Cell::default();
    static ZONAS: RefCell<Vec<(R, Z)>> = RefCell::default();
    static RATON: Cell<(f32, f32)> = const { Cell::new((-999.0, 0.0)) };
    static SOBRE: Cell<Option<Z>> = const { Cell::new(None) };
    static TIRA: Cell<Option<Z>> = const { Cell::new(None) };
    static VOL: Cell<Option<(f32, bool)>> = const { Cell::new(None) };
    static PORTA: Cell<bool> = const { Cell::new(false) };
    /// la lista de salidas de sonido está abierta
    static SALIDAS: Cell<bool> = const { Cell::new(false) };
    static COPIAS: RefCell<Vec<Copia>> = RefCell::default();
    static DESP: Cell<f32> = const { Cell::new(0.0) };
    static CERRADO: Cell<u64> = const { Cell::new(0) };
    /// cada cuántos milisegundos se redibuja: seguido mientras suena música, y si no dos veces por segundo
    static RITMO: Cell<u32> = const { Cell::new(500) };
}

pub fn crear() -> Result<()> {
    unsafe {
        clase(w!("LonghornPanel"), Some(wp));
        let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST, w!("LonghornPanel"), w!("Panel rápido"), WS_POPUP, 0, 0, 10, 10, None, None, None, None)?;
        acrilico(h);
        redondear(h);
        H.set(h);
        let v: Vec<String> = leer("fijados.json").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        COPIAS.set(v.into_iter().map(|t| Copia { t, fija: true }).collect());
        let _ = AddClipboardFormatListener(h);
        Ok(())
    }
}
pub fn abierto() -> bool { unsafe { IsWindowVisible(H.get()).as_bool() } }
fn cerrar() { unsafe { let _ = ShowWindow(H.get(), SW_HIDE); let _ = KillTimer(Some(H.get()), 1); let _ = InvalidateRect(Some(barra::hwnd()), None, false); } }
pub fn alternar(portapapeles: bool) {
    unsafe {
        let h = H.get();
        if abierto() { cerrar(); return; }
        if GetTickCount64() - CERRADO.get() < 250 { return; }
        PORTA.set(portapapeles);
        SALIDAS.set(false);
        DESP.set(0.0);
        VOL.set(medios::volumen());
        medios::poner_brillo(None);
        let s = escala();
        let mut b = RECT::default();
        let _ = GetWindowRect(barra::hwnd(), &mut b);
        let (w, a, m) = ((AN * s) as i32, (AL * s) as i32, (8.0 * s) as i32);
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), b.right - w - m, b.top - a - m, w, a, SWP_SHOWWINDOW);
        CAMBIO.set(CAMBIO.get() + 1);
        let _ = SetForegroundWindow(h);
        SetTimer(Some(h), 1, 500, None);
        RITMO.set(500);
        let _ = InvalidateRect(Some(h), None, false);
    }
}

/// Guarda lo copiado, salvo lo que un gestor de claves marca como privado.
fn anotar() {
    unsafe {
        for f in [w!("ExcludeClipboardContentFromMonitorProcessing"), w!("CanIncludeInClipboardHistory"), w!("Clipboard Viewer Ignore")] {
            if IsClipboardFormatAvailable(RegisterClipboardFormatW(f)).is_ok() { return; }
        }
    }
    let Some(t) = pp::leer_texto() else { return };
    if t.trim().is_empty() || t.len() > 200_000 { return; }
    COPIAS.with_borrow_mut(|v| {
        if v.iter().any(|c| c.fija && c.t == t) { return; }
        v.retain(|c| c.t != t);
        let i = v.iter().filter(|c| c.fija).count();
        v.insert(i, Copia { t, fija: false });
        v.truncate(i + 30);
    });
}
fn guardar_fijas() { COPIAS.with_borrow(|v| guardar("fijados.json", &serde_json::to_string(&v.iter().filter(|c| c.fija).map(|c| &c.t).collect::<Vec<_>>()).unwrap_or_default())); }

pub fn deslizador(g: &G, a: R, v: f32, vivo: bool) {
    let c = r(a.x, a.y + a.h / 2.0 - 4.0, a.w, 8.0);
    g.redondo(c, 4.0, 0xA0020812, 0x60305878);
    if !vivo { return; }
    let x = c.w * v.clamp(0.0, 1.0);
    g.redondo(r(c.x, c.y, x.max(8.0), 8.0), 4.0, 0xFFB5F0FF, 0xFF2C9AE0);
    g.halo(r(c.x + x - 15.0, c.y - 11.0, 30.0, 30.0), 0x904FC3FF);
    g.elipse(r(c.x + x - 8.0, c.y - 4.0, 16.0, 16.0), 0xFFFFFFFF, 0xFFA9D6F2);
}
const DESL: (f32, f32) = (58.0, AN - 58.0 - 62.0);

pub fn botones_musica(g: &G, cx: f32, cy: f32, suena: bool, sobre: impl Fn(Orden) -> bool, mut zona: impl FnMut(R, Orden)) {
    for (i, o) in [Orden::Anterior, Orden::Pausa, Orden::Siguiente].into_iter().enumerate() {
        let x = cx + (i as f32 - 1.0) * 32.0;
        let d = if i == 1 { 28.0 } else { 24.0 };
        let a = r(x - d / 2.0, cy - d / 2.0, d, d);
        let s = sobre(o);
        if i == 1 { g.elipse(a, if s { 0xF0D8F4FF } else { 0xD07FC4EE }, 0xD0145A92); g.aro(a, 0xB0D6F3FF, 1.0); } else if s { g.elipse(a, 0x50FFFFFF, 0x20FFFFFF); }
        let w = 0xFFFFFFFF;
        match o {
            Orden::Pausa if suena => { g.rect(r(x - 4.5, cy - 5.0, 3.0, 10.0), w); g.rect(r(x + 1.5, cy - 5.0, 3.0, 10.0), w); }
            Orden::Pausa => g.poligono(&[(x - 3.5, cy - 6.0), (x - 3.5, cy + 6.0), (x + 6.5, cy)], w),
            _ => { let k = if o == Orden::Siguiente { 1.0 } else { -1.0 }; g.poligono(&[(x - 5.0 * k, cy - 5.0), (x - 5.0 * k, cy + 5.0), (x + 3.0 * k, cy)], w); g.rect(r(x + if k > 0.0 { 3.5 } else { -5.5 }, cy - 5.0, 2.0, 10.0), w); }
        }
        zona(a, o);
    }
}

thread_local! {
    static FONDO: RefCell<Guardado> = RefCell::default();
    static LLENO: RefCell<Guardado> = RefCell::default();
    /// sube cuando algo cambió; si solo se movió el mouse, se reusa lo ya dibujado
    static CAMBIO: Cell<u32> = const { Cell::new(0) };
}
fn dibujar(g: &G, w: f32, h: f32) {
    LLENO.with(|l| g.guardado(l, format!("{}|{}", CAMBIO.get(), clave_fondo()), |g| contenido(g, w, h)));
    let p = RATON.get();
    if p.0 > -900.0 && crate::efectos::on(crate::efectos::K::Reflejos) { g.reflejo(r(0.0, 0.0, w, h), p.0, p.1, 140.0); }
}
fn contenido(g: &G, w: f32, h: f32) {
    let mut z = vec![];
    let sobre = SOBRE.get();
    FONDO.with(|f| g.guardado(f, clave_fondo(), |g| {
        g.grad(r(0.0, 0.0, w, h), vid(0x98245080), vid(0xB4071628));
        g.halo(r(-140.0, -160.0, 460.0, 380.0), 0x702FA6F0);
        g.halo(r(w - 240.0, h - 240.0, 400.0, 380.0), 0x5030D8C0);
        g.grad(r(0.0, 0.0, w, 30.0), 0x40FFFFFF, 0x04FFFFFF);
    }));
    g.borde(r(0.0, 0.0, w, h), 8.0, 0x70CBEBFF);
    let porta = PORTA.get();
    for (i, (t, q)) in [("Rápidos", Z::Rapidos), ("Portapapeles", Z::Portapapeles)].into_iter().enumerate() {
        let a = r(12.0 + i as f32 * 164.0, 12.0, 160.0, 30.0);
        let act = porta == (i == 1);
        if act || sobre == Some(q) { pildora(g, a, 10.0, act); }
        g.texto_v(t, a, 13.5, if act { 0xFFFFFFFF } else { 0xFFC9E2F4 }, act, Al::Cen);
        z.push((a, q));
    }
    if porta { lista_copias(g, w, h, &mut z); ZONAS.set(z); return; }

    let tejas: [(&str, &str, Z, bool); 6] = [("Wi-Fi", "Abrir", Z::Wifi, false), ("Bluetooth", "Abrir", Z::Bluetooth, false), ("Luz nocturna", "Abrir", Z::Luz, false),
        ("Modo juego", if juego_a_mano() { "Activado" } else { "Apagado" }, Z::Juego, juego_a_mano()), ("Captura", "Recortar pantalla", Z::Captura, false), ("Modo anime", if anime::activo() { "Activado" } else { "Apagado" }, Z::Anime, anime::activo())];
    let an = (w - 24.0 - 8.0) / 2.0;
    for (i, (t, d, q, act)) in tejas.into_iter().enumerate() {
        let a = r(12.0 + (i % 2) as f32 * (an + 8.0), 56.0 + (i / 2) as f32 * 58.0, an, 50.0);
        let s = sobre == Some(q);
        g.redondo(a, 12.0, if act { 0xB05CC2FF } else if s { 0x58FFFFFF } else { 0x34FFFFFF }, if act { 0x981B6FAE } else { 0x12FFFFFF });
        g.redondo(r(a.x + 6.0, a.y + 2.0, a.w - 12.0, 16.0), 7.0, 0x30FFFFFF, 0x02FFFFFF);
        g.borde(a, 12.0, if act || s { 0xC0B5E6FF } else { 0x44CBEBFF });
        glifo(g, q, a.x + 24.0, a.y + 25.0);
        g.texto_v(t, r(a.x + 44.0, a.y + 7.0, a.w - 48.0, 20.0), 13.0, 0xFFFFFFFF, true, Al::Izq);
        g.texto_v(d, r(a.x + 44.0, a.y + 25.0, a.w - 48.0, 16.0), 11.0, 0xFFC9E6F8, false, Al::Izq);
        z.push((a, q));
    }
    // deslizadores
    let v = VOL.get();
    let y = 236.0;
    let m = r(16.0, y, 30.0, 30.0);
    if sobre == Some(Z::Mudo) { pildora(g, m, 9.0, true); }
    parlante(g, m.x + 8.0, m.y + 15.0, v.is_none_or(|v| v.1));
    z.push((m, Z::Mudo));
    let a = r(DESL.0, y, DESL.1, 30.0);
    deslizador(g, a, v.map_or(0.0, |v| if v.1 { 0.0 } else { v.0 }), v.is_some());
    g.texto_v(&v.map_or("—".into(), |v| format!("{:.0}%", v.0 * 100.0)), r(w - 56.0, y, 42.0, 30.0), 12.5, 0xFFFFFFFF, false, Al::Der);
    z.push((r(a.x - 10.0, a.y, a.w + 20.0, a.h), Z::Volumen));
    // por dónde suena: un clic abre la lista de salidas
    let sal = crate::ajustes::solo_salidas();
    let abierta = SALIDAS.get() && !sal.is_empty();
    let dq = r(DESL.0 - 6.0, y + 31.0, w - DESL.0 - 8.0, 24.0);
    if abierta || sobre == Some(Z::Salidas) { pildora(g, dq, 9.0, abierta); } else { g.redondo(dq, 9.0, 0x26FFFFFF, 0x0EFFFFFF); }
    g.texto_v(sal.iter().find(|a| a.en_uso).or(sal.first()).map_or("Sin salida de sonido", |a| a.nombre.as_str()), r(dq.x + 10.0, dq.y, dq.w - 36.0, dq.h), 11.5, 0xFFDCEEFA, false, Al::Izq);
    if !sal.is_empty() {
        let (fx, fy, d) = (dq.x + dq.w - 15.0, dq.y + 12.0, if abierta { -2.5 } else { 2.5 });
        g.linea(fx - 4.5, fy - d, fx, fy + d, 0xFFFFFFFF, 1.6);
        g.linea(fx + 4.5, fy - d, fx, fy + d, 0xFFFFFFFF, 1.6);
        z.push((dq, Z::Salidas));
    }
    let b = medios::brillo();
    let y = y + 62.0;
    let c = if b.is_some() { 0xFFFFFFFF } else { 0x60FFFFFF };
    g.aro(r(26.0, y + 10.0, 10.0, 10.0), c, 1.6);
    for i in 0..8 { let t = i as f32 * 0.785; g.linea(31.0 + t.cos() * 8.0, y + 15.0 + t.sin() * 8.0, 31.0 + t.cos() * 10.5, y + 15.0 + t.sin() * 10.5, c, 1.5); }
    let a = r(DESL.0, y, DESL.1, 30.0);
    deslizador(g, a, b.unwrap_or(0.0), b.is_some());
    g.texto_v(&b.map_or("—".into(), |b| format!("{:.0}%", b * 100.0)), r(w - 56.0, y, 42.0, 30.0), 12.5, 0xFFFFFFFF, false, Al::Der);
    if b.is_some() { z.push((r(a.x - 10.0, a.y, a.w + 20.0, a.h), Z::Brillo)); }

    // música
    let a = r(12.0, 340.0, w - 24.0, 96.0);
    g.redondo(a, 12.0, vid(0x96040E1C), vid(0x78102C48));
    g.borde(a, 12.0, 0x50CBEBFF);
    match medios::musica() {
        Some(m) => {
            // con la música en movimiento: el disco asoma tras la carátula y bajo el artista va la onda del avance
            let (viva, p) = (crate::compas::puesto(), crate::compas::pulso());
            let q = r(a.x + 10.0, a.y + 10.0, 76.0, 76.0);
            let tx = (a.x + 98.0).max(crate::compas::caratula(g, &m, q, &p, false) + 9.0);
            let an = a.x + a.w - 10.0 - tx;
            g.texto_v(&m.titulo, r(tx, a.y + 10.0, an, 20.0), 13.5, 0xFFFFFFFF, true, Al::Izq);
            g.texto_v(&m.artista, r(tx, a.y + 30.0, an, 18.0), 12.0, 0xFFC9E6F8, false, Al::Izq);
            if viva { crate::compas::onda(g, r(tx + 1.0, a.y + 48.0, an - 4.0, 10.0), (m.dura > 0.0).then(|| m.ahora() / m.dura), &p); }
            botones_musica(g, tx + an / 2.0, a.y + if viva { 74.0 } else { 70.0 }, m.sonando, |o| sobre == Some(Z::Musica(o)), |q, o| z.push((q, Z::Musica(o))));
        }
        None => g.texto_v("No hay música sonando", a, 12.5, 0xFFA9CBE2, false, Al::Cen),
    }
    let an = (w - 24.0 - 12.0) / 3.0;
    for (i, (t, q)) in [("Avisos", Z::Avisos), ("De Windows", Z::Windows), ("Configuración", Z::Ajustes)].into_iter().enumerate() {
        let a = r(12.0 + i as f32 * (an + 6.0), h - 46.0, an, 30.0);
        pildora(g, a, 15.0, sobre == Some(q));
        g.texto_v(t, a, 12.0, 0xFFFFFFFF, false, Al::Cen);
        z.push((a, q));
    }
    // la lista de salidas va encima de todo; se abre hacia abajo y, si no cabe, hacia arriba
    if abierta {
        const F: f32 = 28.0;
        let n = sal.len().min(8);
        let alto = n as f32 * F + F + 13.0;
        let c = r(dq.x, if dq.y + dq.h + 4.0 + alto <= h - 8.0 { dq.y + dq.h + 4.0 } else { (dq.y - 4.0 - alto).max(8.0) }, dq.w, alto);
        g.redondo(c, 10.0, 0xFA0C2740, 0xFA061628);
        g.borde(c, 10.0, 0x90CBEBFF);
        let mut arriba = vec![];
        for (i, s) in sal.iter().take(n).enumerate() {
            let f = r(c.x + 4.0, c.y + 4.0 + i as f32 * F, c.w - 8.0, F);
            if sobre == Some(Z::Salida(i)) { pildora(g, f, 7.0, true); }
            if s.en_uso { g.linea(f.x + 9.0, f.y + 14.5, f.x + 13.0, f.y + 18.5, CIAN, 2.0); g.linea(f.x + 13.0, f.y + 18.5, f.x + 20.0, f.y + 9.5, CIAN, 2.0); }
            g.texto_v(&s.nombre, r(f.x + 28.0, f.y, f.w - 34.0, f.h), 12.0, 0xFFFFFFFF, s.en_uso, Al::Izq);
            arriba.push((f, Z::Salida(i)));
        }
        let f = r(c.x + 4.0, c.y + 9.0 + n as f32 * F, c.w - 8.0, F);
        g.linea(c.x + 10.0, f.y - 2.5, c.x + c.w - 10.0, f.y - 2.5, 0x48CBEBFF, 1.0);
        if sobre == Some(Z::MasSonido) { pildora(g, f, 7.0, true); }
        g.texto_v("Más opciones de sonido", r(f.x + 28.0, f.y, f.w - 34.0, f.h), 12.0, 0xFFC9E6F8, false, Al::Izq);
        arriba.push((f, Z::MasSonido));
        // un clic en cualquier otra parte solo cierra la lista
        arriba.push((r(0.0, 0.0, w, h), Z::Fuera));
        arriba.extend(z);
        z = arriba;
    }
    ZONAS.set(z);
}
pub fn nota(g: &G, q: R) {
    g.redondo(q, 8.0, 0x805CC2FF, 0x601B6FAE);
    let (x, y, k) = (q.x + q.w / 2.0, q.y + q.h / 2.0, q.w / 40.0);
    g.elipse(r(x - 9.0 * k, y + 4.0 * k, 8.0 * k, 6.0 * k), 0xFFFFFFFF, 0xFFFFFFFF);
    g.elipse(r(x + 3.0 * k, y + 2.0 * k, 8.0 * k, 6.0 * k), 0xFFFFFFFF, 0xFFFFFFFF);
    g.linea(x - 1.8 * k, y + 6.0 * k, x - 1.8 * k, y - 8.0 * k, 0xFFFFFFFF, 1.8 * k);
    g.linea(x + 10.2 * k, y + 4.0 * k, x + 10.2 * k, y - 10.0 * k, 0xFFFFFFFF, 1.8 * k);
    g.linea(x - 1.8 * k, y - 8.0 * k, x + 10.2 * k, y - 10.0 * k, 0xFFFFFFFF, 3.0 * k);
}
pub fn parlante(g: &G, x: f32, cy: f32, mudo: bool) {
    g.poligono(&[(x, cy - 2.5), (x + 3.0, cy - 2.5), (x + 7.0, cy - 6.0), (x + 7.0, cy + 6.0), (x + 3.0, cy + 2.5), (x, cy + 2.5)], 0xFFFFFFFF);
    if mudo { equis(g, x + 12.0, cy, 2.8, 0xFFFFB59A, 1.6); } else { g.curva([x + 9.5, cy - 4.0, x + 12.0, cy - 1.5, x + 12.0, cy + 1.5, x + 9.5, cy + 4.0], 0xFFFFFFFF, 1.5); }
}
fn glifo(g: &G, q: Z, x: f32, y: f32) {
    let c = 0xFFFFFFFF;
    let l = |a: f32, b: f32, d: f32, e: f32| g.linea(x + a, y + b, x + d, y + e, c, 1.7);
    match q {
        Z::Wifi => { for k in 1..=3 { let n = k as f32 * 3.6; g.curva([x - n, y + 5.0 - n, x - n * 0.5, y + 5.0 - n * 1.55, x + n * 0.5, y + 5.0 - n * 1.55, x + n, y + 5.0 - n], c, 1.7); } g.elipse(r(x - 1.8, y + 4.0, 3.6, 3.6), c, c); }
        Z::Bluetooth => { l(0.0, -9.0, 0.0, 9.0); l(0.0, -9.0, 5.0, -4.5); l(5.0, -4.5, -5.0, 4.5); l(-5.0, -4.5, 5.0, 4.5); l(5.0, 4.5, 0.0, 9.0); }
        Z::Luz => crate::clima::icono(g, 0, false, x - 18.0, y - 20.0, 40.0),
        Z::Juego => { g.borde(r(x - 11.0, y - 6.5, 22.0, 14.0), 6.5, c); l(-6.0, 0.5, -1.0, 0.5); l(-3.5, -2.0, -3.5, 3.0); g.elipse(r(x + 2.0, y + 0.5, 3.0, 3.0), c, c); g.elipse(r(x + 5.5, y - 2.5, 3.0, 3.0), c, c); }
        Z::Captura => { l(-9.0, -4.0, -9.0, -8.0); l(-9.0, -8.0, -5.0, -8.0); l(9.0, 4.0, 9.0, 8.0); l(9.0, 8.0, 5.0, 8.0); l(9.0, -4.0, 9.0, -8.0); l(9.0, -8.0, 5.0, -8.0); l(-9.0, 4.0, -9.0, 8.0); l(-9.0, 8.0, -5.0, 8.0); g.aro(r(x - 3.0, y - 3.0, 6.0, 6.0), c, 1.6); }
        _ => { for i in 0..5 { let a = i as f32 * 1.2566 - 1.571; g.elipse(r(x + a.cos() * 5.4 - 4.0, y + a.sin() * 5.4 - 4.0, 8.0, 8.0), 0xFFFFE3EE, 0xFFFF9FC4); } g.elipse(r(x - 2.0, y - 2.0, 4.0, 4.0), 0xFFFFD76A, 0xFFFFD76A); }
    }
}
fn lista_copias(g: &G, w: f32, h: f32, z: &mut Vec<(R, Z)>) {
    let sobre = SOBRE.get();
    COPIAS.with_borrow(|v| {
        let max = (v.len() as f32 * FILA - LISTA.h).max(0.0);
        DESP.set(DESP.get().clamp(0.0, max));
        if v.is_empty() { g.texto_v("Lo que copies aparecerá aquí", r(0.0, 120.0, w, 30.0), 13.0, 0xFFA9CBE2, false, Al::Cen); }
        g.recorte(Some(LISTA));
        for (i, c) in v.iter().enumerate() {
            let a = r(LISTA.x, LISTA.y + i as f32 * FILA - DESP.get(), LISTA.w, FILA - 4.0);
            if a.y + a.h < LISTA.y || a.y > LISTA.y + LISTA.h { continue; }
            let s = matches!(sobre, Some(Z::Copia(k) | Z::Fijar(k) | Z::Quitar(k)) if k == i);
            pildora(g, a, 8.0, s);
            let t: String = c.t.split_whitespace().take(40).collect::<Vec<_>>().join(" ");
            g.texto_v(&t, r(a.x + 12.0, a.y, a.w - 72.0, a.h), 12.5, 0xFFFFFFFF, false, Al::Izq);
            let (p, q) = (r(a.x + a.w - 54.0, a.y + 7.0, 22.0, 22.0), r(a.x + a.w - 28.0, a.y + 7.0, 22.0, 22.0));
            // pines y cruces primero: están encima de la fila
            for (b, n) in [(p, Z::Fijar(i)), (q, Z::Quitar(i))] { if b.y > LISTA.y - 4.0 && b.y + b.h < LISTA.y + LISTA.h + 4.0 { z.push((b, n)); } if sobre == Some(n) { g.redondo(b, 6.0, 0x50FFFFFF, 0x28FFFFFF); } }
            let col = if c.fija { CIAN } else { 0x70FFFFFF };
            g.elipse(r(p.x + 7.0, p.y + 4.0, 8.0, 8.0), col, col);
            g.linea(p.x + 11.0, p.y + 12.0, p.x + 11.0, p.y + 18.0, col, 1.6);
            if s { equis(g, q.x + 11.0, q.y + 11.0, 3.6, 0xFFFFFFFF, 1.4); }
            let y0 = a.y.max(LISTA.y);
            z.push((r(a.x, y0, a.w, (a.y + a.h).min(LISTA.y + LISTA.h) - y0), Z::Copia(i)));
        }
        g.recorte(None);
        if v.iter().any(|c| !c.fija) {
            let a = r(w - 104.0, h - 42.0, 92.0, 28.0);
            pildora(g, a, 14.0, sobre == Some(Z::Vaciar));
            g.texto_v("Vaciar", a, 12.0, 0xFFFFFFFF, false, Al::Cen);
            z.push((a, Z::Vaciar));
        }
        g.texto_v("Clic para copiar otra vez", r(16.0, h - 42.0, 200.0, 28.0), 11.5, 0xFF9CCDEB, false, Al::Izq);
    });
}

fn accion(q: Z) {
    match q {
        Z::Rapidos => { PORTA.set(false); SALIDAS.set(false); }
        Z::Portapapeles => { PORTA.set(true); SALIDAS.set(false); }
        Z::Salidas => SALIDAS.set(!SALIDAS.get()),
        Z::Fuera => SALIDAS.set(false),
        // el volumen que se muestra pasa a ser el de la salida elegida
        Z::Salida(i) => { crate::ajustes::poner_salida(i); SALIDAS.set(false); VOL.set(medios::volumen()); }
        Z::MasSonido => { cerrar(); crate::config::abrir_config(crate::config::SONIDO) }
        Z::Ajustes => { cerrar(); crate::config::abrir_config(0) }
        Z::Wifi | Z::Bluetooth | Z::Luz | Z::Captura => {
            cerrar();
            abrir("explorer.exe", match q { Z::Wifi => "ms-settings:network-wifi", Z::Bluetooth => "ms-settings:bluetooth", Z::Luz => "ms-settings:nightlight", _ => "ms-screenclip:" });
        }
        Z::Juego => barra::modo_juego(!juego_a_mano()),
        Z::Anime => anime::activar(!anime::activo()),
        Z::Mudo => if let Some((v, m)) = VOL.get() { medios::silenciar(!m); VOL.set(Some((v, !m))); },
        Z::Musica(o) => medios::mandar(o),
        Z::Avisos => { cerrar(); teclas(&[VK_LWIN, VK_N]) }
        Z::Windows => { cerrar(); teclas(&[VK_LWIN, VK_A]) }
        Z::Copia(i) => { let t = COPIAS.with_borrow(|v| v.get(i).map(|c| c.t.clone())); if let Some(t) = t { pp::poner_texto(&t); } cerrar(); }
        Z::Fijar(i) => { COPIAS.with_borrow_mut(|v| if i < v.len() { let mut c = v.remove(i); c.fija ^= true; let k = v.iter().filter(|c| c.fija).count(); v.insert(k, c); }); guardar_fijas(); }
        Z::Quitar(i) => { COPIAS.with_borrow_mut(|v| if i < v.len() { v.remove(i); }); guardar_fijas(); }
        Z::Vaciar => COPIAS.with_borrow_mut(|v| v.retain(|c| c.fija)),
        Z::Volumen | Z::Brillo => {}
    }
}

unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let rep = || { CAMBIO.set(CAMBIO.get() + 1); let _ = InvalidateRect(Some(h), None, false); };
    let zona = || { let (x, y) = raton(l, escala()); ZONAS.with_borrow(|z| z.iter().find(|z| z.0.contiene(x, y)).map(|z| z.1)) };
    let tirar = |q: Z| {
        let v = ((raton(l, escala()).0 - DESL.0) / DESL.1).clamp(0.0, 1.0);
        if q == Z::Volumen { if VOL.get().is_some() { medios::poner_volumen(v); VOL.set(Some((v, false))); } } else { medios::poner_brillo(Some(v)); }
    };
    match m {
        WM_PAINT => pintar(h, escala(), dibujar),
        WM_ERASEBKGND => return LRESULT(1),
        WM_CLIPBOARDUPDATE => { anotar(); if abierto() { rep(); } }
        WM_TIMER => {
            // con música sonando se redibuja seguido, para que la onda y el disco se muevan; el volumen se lee igual que antes
            let rapido = abierto() && crate::compas::sigue();
            let cada = if rapido { 50 } else { 500 };
            if RITMO.replace(cada) != cada { SetTimer(Some(h), 1, cada, None); }
            if TIRA.get().is_none() && (!rapido || GetTickCount64() % 500 < 50) { VOL.set(medios::volumen()); }
            rep();
        }
        WM_ACTIVATE => if w.0 & 0xFFFF == 0 && abierto() { CERRADO.set(GetTickCount64()); cerrar(); },
        WM_LBUTTONDOWN => if let Some(q @ (Z::Volumen | Z::Brillo)) = zona() { TIRA.set(Some(q)); SetCapture(h); tirar(q); rep(); },
        WM_MOUSEMOVE => match TIRA.get() { Some(q) => { tirar(q); rep(); } None => { let z = zona(); let p = raton(l, escala()); let m = RATON.replace(p) != p && crate::efectos::on(crate::efectos::K::Reflejos); if SOBRE.replace(z) != z { seguir_raton(h); rep(); } else if m { seguir_raton(h); let _ = InvalidateRect(Some(h), None, false); } } },
        WM_MOUSELEAVE => { RATON.set((-999.0, 0.0)); SOBRE.set(None); rep(); }
        WM_LBUTTONUP => { if TIRA.take().is_some() { let _ = ReleaseCapture(); } else if let Some(q) = zona() { accion(q); } rep(); }
        WM_MOUSEWHEEL => {
            let d = (w.0 >> 16) as i16 as f32 / 120.0;
            if PORTA.get() { DESP.set(DESP.get() - d * FILA * 2.0); } else if let Some((v, _)) = VOL.get() { let n = (v + d * 0.04).clamp(0.0, 1.0); medios::poner_volumen(n); VOL.set(Some((n, false))); }
            rep();
        }
        WM_KEYDOWN if w.0 as u16 == VK_ESCAPE.0 => cerrar(),
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}

/// Solo para pruebas: el panel sin la barra, al fondo y sin tomar el teclado.
#[cfg(feature = "volcar")]
pub fn probar() {
    unsafe {
        let _ = crear();
        let h = H.get();
        // con una canción inventada (LH_MUSICA_FALSA) se ven también el disco, la onda y los colores de la carátula
        medios::iniciar();
        crate::tema::sigue_la_musica();
        VOL.set(medios::volumen());
        medios::poner_brillo(None);
        let s = escala();
        let _ = SetWindowPos(h, Some(HWND_BOTTOM), 200, 200, (AN * s) as i32, (AL * s) as i32, SWP_SHOWWINDOW | SWP_NOACTIVATE);
        SetTimer(Some(h), 1, 500, None);
    }
}
