//! Barra de tareas: Inicio, ventanas abiertas, bandeja y reloj.
use crate::{ancla, anime, bandeja, efectos::{self, K}, gfx::*, inicio, lateral, sistema::*, tema};
use std::cell::{Cell, RefCell};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::System::Power::*;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Accessibility::SetWinEventHook;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const ALTO: f32 = 40.0;
static PEDIDAS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
pub const WM_INICIO: u32 = WM_USER + 10;
pub const WM_EXPLORADOR: u32 = WM_USER + 11;
pub const WM_BANDEJA: u32 = WM_USER + 13;
pub const WM_DESPEJAR: u32 = WM_USER + 14;
pub const WM_NUMERO: u32 = WM_USER + 15;
pub const WM_CONFIG: u32 = WM_USER + 18;
const WM_MENU: u32 = WM_USER + 16;
/// wparam: 0 avanza (lparam pasos), 1 elige, 2 cancela, 3 abre y se queda
pub const WM_CASCADA: u32 = WM_USER + 17;
pub fn cascada_luego() { unsafe { let _ = PostMessageW(Some(hwnd()), WM_CASCADA, WPARAM(3), LPARAM(0)); } }
/// Abre un menú cuando ya se atendió la tecla Enter; si no, esa misma tecla lo cerraría.
/// 0 colores, 1 widgets, 2 movimiento y sonidos.
pub fn menu_luego(cual: usize) { unsafe { let _ = PostMessageW(Some(hwnd()), WM_MENU, WPARAM(cual), LPARAM(0)); } }
fn menu_movimiento() {
    let v: Vec<_> = efectos::TODOS.iter().enumerate().map(|(i, t)| (i + 1, t.2, efectos::on(t.0))).collect();
    let n = menu(&v);
    if n > 0 { let k = efectos::TODOS[n - 1].0; efectos::poner(k, !efectos::on(k)); repintar(); }
}
pub fn cerrar_ventana(v: HWND) { crate::sonidos::tocar(crate::sonidos::S::Cerrar); unsafe { let _ = PostMessageW(Some(v), WM_CLOSE, WPARAM(0), LPARAM(0)); } }
fn menu_widgets() { if !crate::escritorio::activo() { crate::escritorio::elegir(true); } crate::adornos::menu(hwnd()); }

#[derive(Clone, Copy, PartialEq)]
enum Z { Inicio, Explorador, Ventana(isize), Ancla(usize), Rapidos, Reloj, Escritorio, Icono(isize, u32), Mas }

struct V { h: HWND, t: String, i: Option<std::rc::Rc<Pix>>, q: ancla::Quien }
/// Un botón de la barra: un anclado cerrado, o una ventana abierta.
#[derive(Clone, Copy)]
enum B { Ancla(usize), Ventana(usize) }

#[derive(Default)]
struct E {
    hwnd: Cell<HWND>, s: Cell<f32>, zonas: RefCell<Vec<(R, Z)>>, encima: Cell<Option<Z>>,
    lista: RefCell<Vec<V>>, activa: Cell<HWND>, tema: RefCell<Vec<isize>>, creada: Cell<u32>, color: Cell<u32>, minuto: Cell<u16>,
    bandeja: RefCell<Vec<bandeja::Visto>>, abierta: Cell<bool>, pista: Cell<HWND>, pista_t: RefCell<String>, guardadas: RefCell<Vec<isize>>,
    /// botón apretado, dónde, y si ya se está moviendo
    baja: Cell<Option<(Z, f32, bool)>>, soltando: Cell<bool>,
    raton: Cell<(f32, f32)>, destellos: RefCell<Vec<(Z, std::time::Instant)>>, listo: Cell<bool>, fondo: RefCell<Guardado>,
}
thread_local! { static ES: E = E::default(); }

pub fn hwnd() -> HWND { ES.with(|e| e.hwnd.get()) }

pub fn crear() -> Result<HWND> {
    unsafe {
        clase(w!("LonghornBarra"), Some(wp));
        let s = escala();
        ES.with(|e| { e.s.set(s); e.creada.set(RegisterWindowMessageW(w!("TaskbarCreated"))); });
        let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, w!("LonghornBarra"), w!("Barra Longhorn"), WS_POPUP, 0, 0, 10, 10, None, None, None, None)?;
        ES.with(|e| e.hwnd.set(h));
        acrilico(h);
        ocultar_barra();
        acoplar(h, ABE_BOTTOM, (ALTO * s) as i32, true);
        refrescar();
        SetTimer(Some(h), 1, 400, None);
        ES.with(|e| e.abierta.set(leer("bandeja.txt").as_deref() == Some("1")));
        SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(al_frente), 0, 0, WINEVENT_OUTOFCONTEXT);
        ancla::iniciar();
        ancla::recibir_en(h);
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        Ok(h)
    }
}

/// Con un programa de administrador delante, Windows no nos entrega las teclas y abre su propio
/// Inicio: en cuanto aparece, el nuestro toma su lugar.
unsafe extern "system" fn al_frente(_: windows::Win32::UI::Accessibility::HWINEVENTHOOK, _: u32, h: HWND, _: i32, _: i32, _: u32, _: u32) {
    let mut c = [0u16; 64];
    let n = GetClassNameW(h, &mut c) as usize;
    let c = String::from_utf16_lossy(&c[..n]);
    // al mostrar el escritorio, Windows pone el suyo delante del nuestro
    if c == "Progman" || c == "WorkerW" { crate::escritorio::mantener(); }
    if c != "Windows.UI.Core.CoreWindow" { return; }
    let mut pid = 0;
    GetWindowThreadProcessId(h, Some(&mut pid));
    if programa_de(pid).to_lowercase().ends_with("\\startmenuexperiencehost.exe") {
        if inicio::abierto() { teclas(&[VK_ESCAPE]); } else { let _ = PostMessageW(Some(hwnd()), WM_INICIO, WPARAM(0), LPARAM(0)); }
    }
}
/// Minimiza todo para ver el escritorio; al repetirlo, devuelve las ventanas.
fn despejar() {
    unsafe {
        let v: Vec<HWND> = ventanas().into_iter().filter(|h| !IsIconic(*h).as_bool()).collect();
        if v.is_empty() {
            for h in ES.with(|e| e.guardadas.take()).into_iter().rev() { let h = HWND(h as *mut _); if IsWindow(Some(h)).as_bool() && IsIconic(h).as_bool() { let _ = ShowWindowAsync(h, SW_RESTORE); } }
        } else {
            for h in &v { let _ = ShowWindowAsync(*h, SW_SHOWMINNOACTIVE); }
            ES.with(|e| e.guardadas.replace(v.iter().map(|h| h.0 as isize).collect()));
        }
    }
}
/// Cartelito con el nombre del icono bajo el mouse.
fn pista(t: Option<(String, f32)>) {
    unsafe {
        let mut p = ES.with(|e| e.pista.get());
        let Some((t, x)) = t.filter(|t| !t.0.is_empty()) else { if !p.is_invalid() { let _ = ShowWindow(p, SW_HIDE); } return };
        if p.is_invalid() {
            clase(w!("LonghornPista"), Some(wp_pista));
            let Ok(n) = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT, w!("LonghornPista"), None, WS_POPUP, 0, 0, 10, 10, None, None, None, None) else { return };
            acrilico(n);
            redondear(n);
            ES.with(|e| e.pista.set(n));
            p = n;
        }
        let s = escala();
        let mut un = [0u32; 4];
        let (w, a) = { let g = G::en_memoria(un.as_mut_ptr(), 2, 2, s); let v: Vec<&str> = t.lines().take(4).collect(); (v.iter().map(|l| g.ancho(l, 12.0, false)).fold(20.0, f32::max).min(340.0) + 20.0, v.len().max(1) as f32 * 16.0 + 10.0) };
        ES.with(|e| e.pista_t.replace(t));
        let mut b = RECT::default();
        let _ = GetWindowRect(hwnd(), &mut b);
        let (pw, pa) = ((w * s) as i32, (a * s) as i32);
        let px = (b.left + (x * s) as i32 - pw / 2).clamp(b.left + 4, (b.right - pw - 4).max(b.left + 4));
        let _ = SetWindowPos(p, Some(HWND_TOPMOST), px, b.top - pa - (6.0 * s) as i32, pw, pa, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        let _ = InvalidateRect(Some(p), None, false);
    }
}
unsafe extern "system" fn wp_pista(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_PAINT => pintar(h, escala(), |g, w, a| ES.with(|e| {
            g.grad(r(0.0, 0.0, w, a), vid(0xD0245080), vid(0xE0071628));
            g.borde(r(0.0, 0.0, w, a), 8.0, 0x90CBEBFF);
            for (i, t) in e.pista_t.borrow().lines().take(4).enumerate() { g.texto_v(t, r(10.0, 5.0 + i as f32 * 16.0, w - 20.0, 16.0), 12.0, 0xFFFFFFFF, false, Al::Cen); }
        })),
        WM_ERASEBKGND => return LRESULT(1),
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}

pub fn rehacer() { repintar(); }
/// Algo se está arrastrando sobre la barra.
pub fn soltando(si: bool) { ES.with(|e| e.soltando.set(si)); repintar(); pista(None); if si { pista(Some(("Suelta para anclar a la barra".into(), 240.0))); } }
/// Los anclados van primero, cada uno con sus ventanas en su mismo lugar; después, el resto.
fn botones(e: &E, an: &[ancla::Ancla]) -> Vec<B> {
    let l = e.lista.borrow();
    let mut o = vec![];
    let mut puestas = vec![false; l.len()];
    for (i, a) in an.iter().enumerate() {
        let n = o.len();
        for (k, v) in l.iter().enumerate() { if !puestas[k] && a.quien.es(&v.q) { puestas[k] = true; o.push(B::Ventana(k)); } }
        if o.len() == n { o.push(B::Ancla(i)); }
    }
    o.extend((0..l.len()).filter(|k| !puestas[*k]).map(B::Ventana));
    o
}
fn ancla_de(z: Z) -> Option<usize> {
    match z { Z::Ancla(i) => Some(i), Z::Ventana(h) => ES.with(|e| e.lista.borrow().iter().find(|v| v.h.0 as isize == h).map(|v| v.q.clone())).and_then(|q| ancla::indice(&q)), _ => None }
}
/// Un reflejo cruza el botón: algo se abrió ahí.
fn destellar(z: Z) {
    if !efectos::mueve() { return; }
    ES.with(|e| e.destellos.borrow_mut().push((z, std::time::Instant::now())));
    unsafe { SetTimer(Some(hwnd()), 3, 16, None); }
}
fn nuestro(q: &ancla::Quien) -> bool { std::env::current_exe().is_ok_and(|p| p.to_string_lossy().to_lowercase() == q.exe) }

fn repintar() { unsafe { let _ = InvalidateRect(Some(hwnd()), None, false); } }

thread_local! { static DIALOGO: Cell<isize> = const { Cell::new(0) }; }
/// Con un juego delante, o algo a pantalla completa, Longhorn se queda quieto. Devuelve true si además tapa la pantalla.
fn vigilar_juego() -> bool {
    let f = unsafe { GetForegroundWindow() };
    let ahora = pantalla_llena() || juego_exclusivo();
    // dos lecturas seguidas: así un recorte de pantalla o un cambio de ventana no hace parpadear las barras
    let lleno = ahora && (SEGUIDAS.get() >= 1 || LLENO.get()) && { let mut p = 0; unsafe { GetWindowThreadProcessId(f, Some(&mut p)); } let n = programa_de(p).to_lowercase(); !(n.ends_with("\\snippingtool.exe") || n.ends_with("\\screenclippinghost.exe") || n.ends_with("\\lockapp.exe")) };
    SEGUIDAS.set(if ahora { SEGUIDAS.get() + 1 } else { 0 });
    #[cfg(feature = "volcar")]
    unsafe { let mut q = RECT::default(); let _ = GetWindowRect(f, &mut q); let mut p = 0; GetWindowThreadProcessId(f, Some(&mut p)); crate::transicion::traza(&format!("juego lleno={lleno} de_juego={} solo={} {:?} {} {}", es_de_juego(f), juego_solo(), (q.left, q.top, q.right, q.bottom), titulo(f), programa_de(p))); }
    if lleno || es_de_juego(f) {
        FUERA.set(0);
        if !juego_solo() {
            poner_juego_solo(true);
            // si alcanzó a pintarse cuando aún tenía marco, se deja como venía
            if quiere_titulos() { tema_ventana(f, false); ES.with(|e| e.tema.borrow_mut().retain(|x| *x != f.0 as isize)); }
            pista(None);
            anime::petalos(false);
        }
        if LLENO.replace(lleno) != lleno { al_fondo(lleno); }
    } else if juego_solo() {
        // espera un par de segundos: los juegos cambian de ventana varias veces al partir
        FUERA.set(FUERA.get() + 1);
        if FUERA.get() >= 5 {
            poner_juego_solo(false);
            anime::petalos(anime::activo() && !juego());
            if LLENO.replace(false) { al_fondo(false); }
            // si el juego cambió la resolución, recién ahora se acomoda todo
            if ACOMODAR.replace(false) { acomodar(); }
            repintar();
        }
    }
    LLENO.get()
}
/// Las barras se van detrás del juego, o vuelven a su lugar.
fn al_fondo(si: bool) {
    lateral::pantalla_completa(si);
    unsafe { let _ = SetWindowPos(hwnd(), Some(if si { HWND_BOTTOM } else { HWND_TOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | if si { SWP_HIDEWINDOW } else { SWP_SHOWWINDOW }); }
}
fn acomodar() { let s = ES.with(|e| e.s.get()); acoplar(hwnd(), ABE_BOTTOM, (ALTO * s) as i32, false); lateral::acomodar(); crate::escritorio::acomodar(); }
thread_local! { static FUERA: Cell<u32> = const { Cell::new(0) }; static SEGUIDAS: Cell<u32> = const { Cell::new(0) }; static LLENO: Cell<bool> = const { Cell::new(false) }; static ACOMODAR: Cell<bool> = const { Cell::new(false) }; }
fn refrescar() {
    let hs = ventanas();
    crate::windows11::repasar(&hs);
    let act = unsafe { GetForegroundWindow() };
    let mut nuevas = vec![];
    let cambio = ES.with(|e| {
        let mut l = e.lista.borrow_mut();
        // se conserva el orden en que fueron apareciendo
        let mut n: Vec<HWND> = l.iter().map(|v| v.h).filter(|h| hs.contains(h)).collect();
        for h in hs.iter().rev() { if !n.contains(h) { n.push(*h); } }
        let mut c = n.len() != l.len() || e.activa.get() != act;
        let nl: Vec<V> = n.into_iter().map(|h| {
            let t = titulo(h);
            match l.iter().find(|v| v.h == h && v.t == t) {
                Some(v) => V { h, t, i: v.i.clone(), q: v.q.clone() },
                None => { c = true; V { h, t, q: ancla::de_ventana(h), i: icono_ventana(h).and_then(|i| Pix::de_hicon(i, (16.0 * escala()).round() as i32)).map(Into::into) } }
            }
        }).collect();
        *l = nl;
        e.activa.set(act);
        let mut t = e.tema.borrow_mut();
        // cambió el tema: se vuelven a teñir todas las ventanas
        if e.color.replace(tema::version()) != tema::version() { t.clear(); c = true; }
        t.retain(|x| hs.iter().any(|h| h.0 as isize == *x));
        for h in &hs { if !t.contains(&(h.0 as isize)) { t.push(h.0 as isize); nuevas.push(*h); } }
        let m = unsafe { GetLocalTime().wMinute };
        c |= e.minuto.replace(m) != m;
        c
    });
    let listo = ES.with(|e| e.listo.replace(true));
    // los cuadros de diálogo no salen en la barra, pero también llevan título
    if quiere_titulos() && !hs.contains(&act) && !act.is_invalid() && DIALOGO.replace(act.0 as isize) != act.0 as isize {
        let ajena = unsafe { let mut p = 0; GetWindowThreadProcessId(act, Some(&mut p)); p != std::process::id() && con_titulo(act) };
        if ajena { tema_ventana(act, true); }
    }
    for h in nuevas { if quiere_titulos() && con_titulo(h) { tema_ventana(h, true); } if listo { destellar(Z::Ventana(h.0 as isize)); } }
    if cambio { repintar(); }
}

fn dibujar(e: &E, g: &G, w: f32, h: f32) {
    let mut z = vec![];
    let sobre = e.encima.get();
    // vidrio azul pizarra con brillo en la mitad superior
    let colina = crate::diseno::colina();
    g.guardado(&e.fondo, clave_fondo(), |g| {
        if colina { crate::diseno::barra(g, w, h); return; }
        g.grad(r(0.0, 0.0, w, h), vid(0xA0245080), vid(0xB0071628));
        g.halo(r(-120.0, -40.0, 460.0, 110.0), 0x702FA6F0);
        g.halo(r(w - 420.0, -50.0, 560.0, 120.0), 0x5030D8C0);
        g.grad(r(0.0, 0.0, w, h * 0.46), 0x48FFFFFF, 0x0CFFFFFF);
        g.rect(r(0.0, 0.0, w, 1.0), 0x90D5F0FF);
    });

    let ini = r(0.0, 0.0, 96.0, h);
    let ab = inicio::abierto();
    if colina { crate::diseno::boton_inicio(g, ini, ab || sobre == Some(Z::Inicio)); }
    else {
        if ab || sobre == Some(Z::Inicio) { g.grad_h(ini, 0x90A9D6F2, 0x00A9D6F2); }
        g.emblema(20.0, h / 2.0 + 0.5, 27.0, ab || sobre == Some(Z::Inicio));
    }
    g.texto_v("Inicio", r(38.0, 0.0, 58.0, h), 15.0, 0xFFFFFFFF, true, Al::Izq);
    z.push((ini, Z::Inicio));

    let ex = r(102.0, 4.0, 28.0, h - 8.0);
    if sobre == Some(Z::Explorador) { g.redondo(ex, 4.0, 0x80FFFFFF, 0x20FFFFFF); }
    carpeta_icono(g, ex.x + 5.0, ex.y + 6.0, 18.0);
    z.push((ex, Z::Explorador));
    g.rect(r(136.0, 7.0, 1.0, h - 14.0), 0x60000000);
    g.rect(r(137.0, 7.0, 1.0, h - 14.0), 0x40FFFFFF);

    if colina {
        // la bandeja celeste va detrás del reloj, los controles y los iconos
        let mut p = SYSTEM_POWER_STATUS::default();
        let bat = unsafe { GetSystemPowerStatus(&mut p).is_ok() } && p.BatteryFlag & 128 == 0 && p.BatteryLifePercent <= 100;
        let n = e.bandeja.borrow().len();
        let ver = if e.abierta.get() { n } else { n.min(3) }.min(((w * 0.45) / 24.0) as usize);
        let x = w - 72.0 - if bat { 84.0 } else { 46.0 } - 8.0 - ver as f32 * 24.0 - if n > 3 { 20.0 } else { 0.0 };
        crate::diseno::bandeja(g, r(x, 0.0, w - x, h));
    }
    // extremo derecho
    let esc = r(w - 10.0, 0.0, 10.0, h);
    g.grad(esc, if sobre == Some(Z::Escritorio) { 0xA0FFFFFF } else { 0x40FFFFFF }, 0x10FFFFFF);
    g.rect(r(esc.x, 0.0, 1.0, h), 0x80000000);
    z.push((esc, Z::Escritorio));
    let t = unsafe { GetLocalTime() };
    let rel = r(w - 72.0, 2.0, 60.0, h - 2.0);
    if sobre == Some(Z::Reloj) { g.redondo(rel.meter(3.0), 4.0, 0x60FFFFFF, 0x20FFFFFF); }
    g.texto_v(&format!("{:02}:{:02}", t.wHour, t.wMinute), rel, 14.0, 0xFFFFFFFF, true, Al::Cen);
    z.push((rel, Z::Reloj));
    let mut p = SYSTEM_POWER_STATUS::default();
    let bat = unsafe { GetSystemPowerStatus(&mut p).is_ok() } && p.BatteryFlag & 128 == 0 && p.BatteryLifePercent <= 100;
    let an = if bat { 84.0 } else { 46.0 };
    let rap = r(rel.x - an, 2.0, an, h - 2.0);
    if sobre == Some(Z::Rapidos) { g.redondo(rap.meter(3.0), 4.0, 0x60FFFFFF, 0x20FFFFFF); }
    let cy = rap.y + rap.h / 2.0;
    // parlante
    let x = rap.x + 8.0;
    g.poligono(&[(x, cy - 2.5), (x + 3.0, cy - 2.5), (x + 7.0, cy - 6.0), (x + 7.0, cy + 6.0), (x + 3.0, cy + 2.5), (x, cy + 2.5)], 0xFFFFFFFF);
    g.curva([x + 9.5, cy - 3.5, x + 11.5, cy - 1.5, x + 11.5, cy + 1.5, x + 9.5, cy + 3.5], 0xFFFFFFFF, 1.3);
    // red
    for i in 0..4 { let k = i as f32; g.rect(r(rap.x + 25.0 + k * 3.5, cy + 5.0 - (k + 1.0) * 2.7, 2.5, (k + 1.0) * 2.7), 0xFFFFFFFF); }
    if bat { g.texto_v(&format!("{}%", p.BatteryLifePercent), r(rap.x + 42.0, rap.y, 42.0, rap.h), 12.0, 0xFFFFFFFF, false, Al::Izq); }
    z.push((rap, Z::Rapidos));
    // iconos de los programas en segundo plano; la flecha muestra los que no caben
    let b = e.bandeja.borrow();
    let ver = if e.abierta.get() { b.len() } else { b.len().min(3) }.min(((w * 0.45) / 24.0) as usize);
    let mut tx = rap.x - 4.0 - ver as f32 * 24.0;
    for (i, q) in b[b.len() - ver..].iter().enumerate() {
        let a = r(tx + i as f32 * 24.0, 5.0, 24.0, h - 9.0);
        let id = Z::Icono(q.clave.0, q.clave.1);
        if sobre == Some(id) { g.redondo(a, 6.0, 0x60FFFFFF, 0x286CC6FF); g.borde(a, 6.0, 0x70B5E6FF); }
        g.imagen(&q.pix, r(a.x + 4.0, a.y + (a.h - 16.0) / 2.0, 16.0, 16.0));
        z.push((a, id));
    }
    if b.len() > 3 {
        tx -= 18.0;
        let a = r(tx, 8.0, 17.0, h - 15.0);
        if sobre == Some(Z::Mas) { g.redondo(a, 6.0, 0x60FFFFFF, 0x286CC6FF); }
        let (mx, my, d) = (a.x + a.w / 2.0, a.y + a.h / 2.0, if e.abierta.get() { 2.5 } else { -2.5 });
        g.linea(mx - d, my - 4.0, mx + d, my, 0xFFFFFFFF, 1.6);
        g.linea(mx + d, my, mx - d, my + 4.0, 0xFFFFFFFF, 1.6);
        z.push((a, Z::Mas));
    }
    let rap = r(tx - 4.0, rap.y, rap.w, rap.h);

    // ventanas
    let l = e.lista.borrow();
    let an = ancla::todas();
    let bs = botones(e, &an);
    let sueltos = bs.iter().filter(|b| matches!(b, B::Ancla(_))).count();
    // si no caben, los anclados también se angostan
    let libre = rap.x - 152.0;
    let pa = 36.0f32.min(libre * 0.6 / sueltos.max(1) as f32);
    let ancho = ((libre - sueltos as f32 * pa) / (bs.len() - sueltos).max(1) as f32).min(172.0);
    let llevado = e.baja.get().filter(|b| b.2).and_then(|b| match b.0 { Z::Ancla(i) => Some(i), _ => None });
    let mut bx = 142.0;
    if e.soltando.get() { g.redondo(r(140.0, 3.0, libre, h - 5.0), 8.0, 0x50FFFFFF, 0x306CC6FF); g.borde(r(140.0, 3.0, libre, h - 5.0), 8.0, 0xC0B5E6FF); }
    for b in bs {
        let v = match b {
            B::Ancla(i) => {
                let a = r(bx, 4.0, pa - 3.0, h - 7.0);
                bx += pa;
                let id = Z::Ancla(i);
                if sobre == Some(id) || llevado == Some(i) { g.redondo(a, 8.0, 0xA0FFFFFF, 0x50A9D6F2); g.borde(a, 8.0, 0x90CBEBFF); }
                let t = 22.0f32.min(a.w - 2.0);
                let q = r(a.x + (a.w - t) / 2.0, a.y + (a.h - t) / 2.0, t, t);
                match ancla::imagen(e.hwnd.get(), &an[i], (22.0 * g.s).round() as i32) { Some(p) => { g.encajar(&p, q); } None => g.redondo(q.meter(4.0), 4.0, 0x50CBEBFF, 0x302E8FD0) }
                z.push((a, id));
                continue;
            }
            B::Ventana(k) => &l[k],
        };
        let a = r(bx, 4.0, ancho - 3.0, h - 7.0);
        bx += ancho;
        let id = Z::Ventana(v.h.0 as isize);
        let act = v.h == e.activa.get();
        let (c1, c2) = if act { (0x805CC2FF, 0x501B6FAE) } else if sobre == Some(id) { (0xA0FFFFFF, 0x50A9D6F2) } else { (0x34FFFFFF, 0x10FFFFFF) };
        g.redondo(a, 8.0, c1, c2);
        g.borde(a, 8.0, if act { 0xB0B5E6FF } else { 0x34CBEBFF });
        if act { g.redondo(r(a.x + a.w / 2.0 - 14.0, a.y + a.h - 2.5, 28.0, 2.0), 1.0, 0xFF8FD8FF, 0xFF8FD8FF); }
        let mut tx = a.x + 7.0;
        if let Some(ic) = &v.i { g.imagen(ic, r(a.x + 7.0, a.y + (a.h - 16.0) / 2.0, 16.0, 16.0)); tx += 19.0; }
        if a.x + a.w - tx > 14.0 { g.texto_v(&v.t, r(tx, a.y, a.x + a.w - tx - 3.0, a.h), 12.5, 0xFFFFFFFF, act, Al::Izq); }
        z.push((a, id));
    }
    if efectos::on(K::Reflejos) {
        let p = e.raton.get();
        if p.0 > -900.0 {
            g.reflejo(r(0.0, 0.0, w, h), p.0, p.1, 95.0);
            // el botón de abajo del mouse enciende su borde
            if let Some((a, _)) = z.iter().find(|q| Some(q.1) == sobre && matches!(q.1, Z::Ventana(_) | Z::Ancla(_))) { g.borde(*a, 8.0, 0xC0E6F7FF); }
        }
        for (q, t) in e.destellos.borrow().iter() { if let Some((a, _)) = z.iter().find(|x| x.1 == *q) { g.destello(*a, (t.elapsed().as_secs_f32() / 0.7).min(1.0)); } }
    }
    *e.zonas.borrow_mut() = z;
}

pub fn carpeta_icono(g: &G, x: f32, y: f32, d: f32) {
    let k = d / 18.0;
    g.redondo(r(x, y, 8.0 * k, 5.0 * k), 1.5 * k, 0xFFE7C25C, 0xFFD9AC3C);
    g.redondo(r(x, y + 2.0 * k, 18.0 * k, 13.0 * k), 1.5 * k, 0xFFE3BA50, 0xFFC8962B);
    g.redondo(r(x, y + 4.5 * k, 18.0 * k, 10.5 * k), 1.5 * k, 0xFFFFF0B0, 0xFFEFC75A);
}

pub fn activar(h: HWND, cerrar_si_activa: bool) {
    unsafe {
        if IsIconic(h).as_bool() { let _ = ShowWindowAsync(h, SW_RESTORE); let _ = SetForegroundWindow(h); }
        else if cerrar_si_activa && GetForegroundWindow() == h { let _ = ShowWindowAsync(h, SW_MINIMIZE); }
        else { let _ = SetForegroundWindow(h); }
    }
}

fn menu(items: &[(usize, &str, bool)]) -> usize {
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return 0 };
        for (id, t, marca) in items {
            let u = ws(t);
            let f = if t.is_empty() { MF_SEPARATOR } else if *marca { MF_CHECKED } else { MF_STRING };
            let _ = AppendMenuW(m, f, *id, PCWSTR(u.as_ptr()));
        }
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let _ = SetForegroundWindow(hwnd());
        let x = TrackPopupMenu(m, TPM_RETURNCMD | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON, p.x, p.y, None, hwnd(), None).0 as usize;
        let _ = DestroyMenu(m);
        x
    }
}

fn menu_barra() {
    let n = menu(&[
        (1, "Barra lateral siempre visible", lateral::modo() == lateral::Modo::Fija),
        (5, "Barra lateral al acercar el mouse al borde", lateral::modo() == lateral::Modo::Auto),
        (18, "Sin barra lateral", lateral::modo() == lateral::Modo::Nunca),
        (0, "", false),
        (22, "Configuración…", false),
        (6, "Colores…", false),
        (10, "Modo anime", anime::activo()),
        (11, "Modo juego", juego_a_mano()),
        (12, "Elegir fondo de pantalla…", false),
        (21, "Diseño: Longhorn o XP moderno…", false),
        (23, "Editor de estilos…", false),
        (13, "Efecto al cambiar el fondo…", false),
        (16, "Movimiento y sonidos…", false),
        (14, "Escritorio Longhorn", crate::escritorio::activo()),
        (17, "Ocultar los iconos del escritorio", crate::escritorio::ocultos()),
        (15, "Widgets del escritorio…", false),
        (2, "Fondo de pantalla Longhorn", fondo_tipo() == Some("longhorn")),
        (7, "Abrir las carpetas con Longhorn", quiere_carpetas()),
        (3, "Iniciar con Windows", inicio_auto()),
        (0, "", false),
        (4, "Administrador de tareas", false),
        (0, "", false),
        (19, "Conversar con Tsuno…", false),
        (20, "Buscar una versión nueva", false),
        (8, concat!("Longhorn ", env!("CARGO_PKG_VERSION")), false),
        (9, "Salir y volver a Windows 11", false),
    ]);
    match n {
        1 => lateral::poner(lateral::Modo::Fija),
        5 => lateral::poner(lateral::Modo::Auto),
        18 => lateral::poner(lateral::Modo::Nunca),
        6 => menu_colores(),
        13 => menu_efectos(),
        14 => crate::escritorio::elegir(!crate::escritorio::activo()),
        15 => menu_widgets(),
        16 => menu_movimiento(),
        22 => crate::config::abrir_config(0),
        21 => crate::diseno::abrir_selector(),
        23 => crate::config::abrir_config(crate::config::ESTILOS),
        19 => crate::charla::abrir_charla(0),
        20 => crate::renueva::buscar_ahora(),
        17 => crate::escritorio::ocultar_iconos(!crate::escritorio::ocultos()),
        12 => crate::fondos::abrir_ventana(),
        10 => anime::activar(!anime::activo()),
        11 => modo_juego(!juego_a_mano()),
        2 => poner_fondo(if fondo_tipo() == Some("longhorn") { None } else { Some("longhorn") }),
        7 => { let q = !quiere_carpetas(); guardar("carpetas.txt", if q { "1" } else { "0" }); carpetas(q); }
        3 => elegir_inicio(!inicio_auto()),
        4 => abrir("taskmgr.exe", ""),
        9 => unsafe { PostQuitMessage(0) },
        _ => {}
    }
}
/// Apaga lo que gasta o distrae: barra lateral, pétalos y consultas frecuentes.
pub fn modo_juego(si: bool) {
    if si == juego_a_mano() { return; }
    poner_juego(si);
    lateral::pausa(si);
    anime::petalos(anime::activo() && !si);
}
fn color_propio() {
    use windows::Win32::UI::Controls::Dialogs::*;
    unsafe {
        let mut q = [COLORREF(0x00FFFFFF); 16];
        let mut c = CHOOSECOLORW { lStructSize: size_of::<CHOOSECOLORW>() as u32, hwndOwner: hwnd(), rgbResult: COLORREF(0x00B06F1C), lpCustColors: q.as_mut_ptr(), Flags: CC_FULLOPEN | CC_RGBINIT, ..Default::default() };
        if ChooseColorW(&mut c).as_bool() { let c = c.rgbResult.0; tema::elegir_propio((c & 255) << 16 | (c & 0xFF00) | (c >> 16 & 255)); }
    }
}
pub fn menu_efectos() {
    use crate::transicion as t;
    let e = t::elegido();
    let mut v = vec![(100, "Automático (Aurora; Pétalos en modo anime)", e.is_none()), (0, "", false)];
    v.extend(t::EFECTOS.iter().enumerate().map(|(i, x)| (i + 1, x.1, e == Some(x.2))));
    match menu(&v) { 0 => {} 100 => t::elegir(None), n => t::elegir(Some(t::EFECTOS[n - 1].2)) }
}
pub fn menu_colores() {
    let e = tema::elegido();
    let mut v = vec![(100, "Automático, según el fondo", tema::es_auto()), (101, "Color propio…", tema::es_propio()), (0, "", false)];
    v.extend(tema::TEMAS.iter().enumerate().map(|(i, t)| (i + 1, t.0, e == Some(i))));
    match menu(&v) { 0 => {} 100 => tema::elegir(None), 101 => color_propio(), n => tema::elegir(Some(n - 1)) }
}

fn zona(l: LPARAM) -> Option<Z> {
    ES.with(|e| {
        let (x, y) = raton(l, e.s.get());
        e.zonas.borrow().iter().find(|z| z.0.contiene(x, y)).map(|z| z.1)
    })
}

unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_PAINT => { let s = ES.with(|e| e.s.get()); pintar(h, s, |g, a, b| ES.with(|e| dibujar(e, g, a, b))); }
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_TIMER => match w.0 {
            3 => { let queda = ES.with(|e| { let mut d = e.destellos.borrow_mut(); d.retain(|x| x.1.elapsed().as_millis() < 700); !d.is_empty() }); if !queda { let _ = KillTimer(Some(h), 3); } repintar(); }
            n @ (20 | 21) => crate::mira::reloj(n),
            40 => { let _ = KillTimer(Some(h), 40); if vigilar_juego() { ACOMODAR.set(true); } else { acomodar(); } }
            _ => if !vigilar_juego() { mantener_oculta(); refrescar(); if !crate::paseo::a_la_vista() { crate::aviso::pulso(); } }
        },
        // Windows avisa así cuando otro toma el mouse a mitad del arrastre
        WM_CAPTURECHANGED => { ES.with(|e| e.baja.set(None)); repintar(); }
        WM_LBUTTONUP => {
            let b = ES.with(|e| e.baja.take());
            let _ = ReleaseCapture();
            repintar();
            match b {
                Some((q @ Z::Ancla(i), _, false)) if zona(l) == Some(q) => { pista(None); destellar(q); ancla::abrir_ancla(i); }
                Some((q @ Z::Ventana(v), _, false)) if zona(l) == Some(q) => { activar(HWND(v as *mut _), true); refrescar(); }
                _ => {}
            }
        }
        WM_MOUSEMOVE => {
            let z = zona(l);
            if let Some((b, x0, ya)) = ES.with(|e| e.baja.get()) {
                let x = raton(l, ES.with(|e| e.s.get())).0;
                if !ya && (x - x0).abs() < 7.0 { return LRESULT(0); }
                let Some(i) = ancla_de(b) else { return LRESULT(0) };
                if !ya { pista(None); }
                ES.with(|e| e.baja.set(Some((b, x0, true))));
                if let Some((j, q)) = z.and_then(|q| ancla_de(q).zip(Some(q))).filter(|j| j.0 != i) {
                    // recién al pasar la mitad del vecino; si no, los dos se turnarían sin parar
                    let c = ES.with(|e| e.zonas.borrow().iter().find(|y| y.1 == q).map_or(x, |y| y.0.x + y.0.w / 2.0));
                    if (j > i) == (x > c) {
                        ancla::mover(i, j);
                        if let Z::Ancla(_) = b { ES.with(|e| e.baja.set(Some((Z::Ancla(j), x0, true)))); }
                        ES.with(|e| e.encima.set(None));
                    }
                }
                repintar();
                return LRESULT(0);
            }
            let p = raton(l, ES.with(|e| e.s.get()));
            if ES.with(|e| e.raton.replace(p)) != p && efectos::on(K::Reflejos) { seguir_raton(h); repintar(); }
            if ES.with(|e| e.encima.replace(z)) != z {
                seguir_raton(h);
                repintar();
                let v = match z { Some(Z::Ventana(v)) => ES.with(|e| { let l = e.lista.borrow(); let q = l.iter().find(|x| x.h.0 as isize == v)?; let x = e.zonas.borrow().iter().find(|q| Some(q.1) == z).map(|q| q.0.x + q.0.w / 2.0)?; Some((q.h, x, q.t.clone(), q.i.clone())) }), _ => None };
                crate::mira::sobre(v);
                pista(match z {
                    Some(Z::Ancla(i)) => ES.with(|e| { let t = ancla::todas().get(i).map(|a| a.nombre.clone()); let x = e.zonas.borrow().iter().find(|q| Some(q.1) == z).map(|q| q.0.x + q.0.w / 2.0); t.zip(x) }),
                    Some(Z::Icono(a, b)) => ES.with(|e| { let t = e.bandeja.borrow().iter().find(|i| i.clave == (a, b)).map(|i| i.texto.clone()); let x = e.zonas.borrow().iter().find(|q| Some(q.1) == z).map(|q| q.0.x + q.0.w / 2.0); t.zip(x) }),
                    _ => None,
                });
            }
        }
        WM_MOUSELEAVE => { ES.with(|e| { e.encima.set(None); e.raton.set((-999.0, 0.0)); }); pista(None); crate::mira::sobre(None); repintar(); }
        WM_LBUTTONDBLCLK => match zona(l) {
            Some(Z::Icono(a, b)) => bandeja::clic((a, b), bandeja::Clic::Doble),
            // los demás botones responden igual a un clic rápido
            _ => { SendMessageW(h, WM_LBUTTONDOWN, Some(w), Some(l)); }
        },
        WM_LBUTTONDOWN => match zona(l) {
            Some(Z::Inicio) => { inicio::alternar(); repintar(); }
            Some(Z::Explorador) => crate::explorador::abrir_ventana(None),
            // se responde al soltar: antes puede ser un arrastre para cambiar el orden
            Some(q @ (Z::Ventana(_) | Z::Ancla(_))) => { crate::mira::cerrar(); let x = raton(l, ES.with(|e| e.s.get())).0; SetCapture(h); ES.with(|e| e.baja.set(Some((q, x, false)))); }
            Some(Z::Rapidos) => crate::panel::alternar(false),
            Some(Z::Reloj) => teclas(&[VK_LWIN, VK_N]),
            Some(Z::Escritorio) => despejar(),
            Some(Z::Icono(a, b)) => { pista(None); bandeja::clic((a, b), bandeja::Clic::Uno); }
            Some(Z::Mas) => { let q = ES.with(|e| { e.abierta.set(!e.abierta.get()); e.abierta.get() }); guardar("bandeja.txt", if q { "1" } else { "0" }); repintar(); }
            None => {}
        },
        WM_MBUTTONUP => if let Some(Z::Ventana(v)) = zona(l) { crate::mira::cerrar(); cerrar_ventana(HWND(v as *mut _)); },
        WM_RBUTTONUP => match zona(l) {
            Some(Z::Ventana(v)) => {
                crate::mira::cerrar();
                let v = HWND(v as *mut _);
                let q = ES.with(|e| e.lista.borrow().iter().find(|x| x.h == v).map(|x| x.q.clone())).unwrap_or_default();
                let k = ancla::indice(&q);
                let mut o = vec![];
                if k.is_some() { o.push((5, "Desanclar de la barra", false)); } else if !q.nadie() && !nuestro(&q) { o.push((5, "Anclar a la barra", false)); }
                if k.is_some() { o.push((6, "Abrir otra ventana", false)); }
                if !o.is_empty() { o.push((0, "", false)); }
                o.extend([(1, "Restaurar", false), (2, "Minimizar", false), (3, "Maximizar", false), (0, "", false), (4, "Cerrar", false)]);
                match menu(&o) {
                    5 => match k { Some(k) => ancla::sacar(k), None => ancla::anclar_ventana(&q) },
                    6 => if let Some(k) = k { ancla::abrir_ancla(k) },
                    1 => { let _ = ShowWindowAsync(v, SW_RESTORE); let _ = SetForegroundWindow(v); }
                    2 => { let _ = ShowWindowAsync(v, SW_MINIMIZE); }
                    3 => { let _ = ShowWindowAsync(v, SW_MAXIMIZE); }
                    4 => cerrar_ventana(v),
                    _ => {}
                }
            }
            Some(Z::Ancla(i)) => { pista(None); match menu(&[(1, "Abrir", false), (2, "Desanclar de la barra", false)]) { 1 => ancla::abrir_ancla(i), 2 => ancla::sacar(i), _ => {} } }
            Some(Z::Icono(a, b)) => { pista(None); bandeja::clic((a, b), bandeja::Clic::Menu); }
            _ => menu_barra(),
        },
        WM_INICIO => { inicio::alternar(); repintar(); }
        WM_CONFIG => crate::config::abrir_config(0),
        WM_BANDEJA => { let v = bandeja::vistos(); ES.with(|e| e.bandeja.replace(v)); repintar(); }
        WM_DESPEJAR => despejar(),
        WM_MENU => match w.0 { 1 => menu_widgets(), 2 => menu_movimiento(), _ => menu_colores() },
        WM_CASCADA => { crate::mira::cerrar(); match w.0 { 0 => crate::cascada::paso(l.0), 1 => crate::cascada::elegir(), 2 => crate::cascada::cancelar(), _ => crate::cascada::abrir_cascada(true) } }
        crate::imagenes::WM_IMAGEN => repintar(),
        WM_NUMERO => {
            let b = ES.with(|e| botones(e, &ancla::todas()).get(w.0).map(|b| match b { B::Ancla(i) => Ok(*i), B::Ventana(k) => Err(e.lista.borrow()[*k].h) }));
            match b { Some(Ok(i)) => ancla::abrir_ancla(i), Some(Err(v)) => { activar(v, true); refrescar(); } None => {} }
        }
        WM_EXPLORADOR => { let v = std::mem::take(&mut *PEDIDAS.lock().unwrap()); if v.is_empty() { crate::explorador::abrir_ventana(None) } for r in v { crate::explorador::abrir_ventana(Some(&r)) } }
        // otra copia del programa nos pasa una carpeta; se responde ya y se abre después
        WM_COPYDATA => { let Some(r) = recibir(l) else { return LRESULT(0) }; PEDIDAS.lock().unwrap().push(r); let _ = PostMessageW(Some(h), WM_EXPLORADOR, WPARAM(0), LPARAM(0)); return LRESULT(1); }
        x if x == WM_USER + 12 => PostQuitMessage(0),
        // avisos de Windows a las barras acopladas
        x if x == WM_USER + 1 => match w.0 as u32 {
            ABN_POSCHANGED => if juego_solo() { ACOMODAR.set(true); } else { let s = ES.with(|e| e.s.get()); acoplar(h, ABE_BOTTOM, (ALTO * s) as i32, false); }
            ABN_FULLSCREENAPP => { vigilar_juego(); }
            _ => {}
        },
        // puede ser un juego cambiando la resolución: se mira primero, y con calma
        WM_DISPLAYCHANGE => { SetTimer(Some(h), 40, 1200, None); }
        WM_ENDSESSION => { if w.0 != 0 { crate::explorador::guardar_todo(); restaurar(); } }
        // el explorador de Windows se reinició: volver a ocultar su barra
        x if x != 0 && x == ES.with(|e| e.creada.get()) => {
            if bandeja::anuncio_propio() { return LRESULT(0); }
            ocultar_barra();
            let s = ES.with(|e| e.s.get());
            acoplar(h, ABE_BOTTOM, (ALTO * s) as i32, true);
            lateral::reacoplar();
        }
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
