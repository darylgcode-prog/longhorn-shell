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
/// Una tecla de volumen que el gancho retuvo. wparam: 0 sube, 1 baja, 2 silencia.
pub const WM_VOLUMEN: u32 = WM_USER + 19;
/// Alt+Tab. wparam: 0 avanza (lparam pasos), 1 elige, 2 cancela.
pub const WM_CAMBIO: u32 = WM_USER + 20;
/// Llegó un aviso de otro programa para mostrar como globo.
pub const WM_GLOBO: u32 = WM_USER + 21;
/// Win+R: el cuadro Ejecutar, que corre en su propio proceso.
pub const WM_ACCESORIO: u32 = WM_USER + 22;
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
enum Z { Inicio, Explorador, Ventana(isize), Ancla(usize), Rapidos, Reloj, Escritorio, Icono(isize, u32), Mas, /** la canción que suena */ Musica }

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
    /// huella de la música que se dibujó: al cambiar de canción, pausar o seguir, se dibuja de nuevo
    musica: Cell<u64>,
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
/// Los botones en el orden de la barra, cada uno con la clave de su grupo. Un grupo es un anclado con todas sus ventanas, o
/// una ventana de un programa sin anclar; los grupos van en el orden de `ORDEN`, y dentro de un anclado, sus ventanas en el
/// orden en que aparecieron.
fn botones(e: &E, an: &[ancla::Ancla]) -> Vec<(B, u64)> {
    let l = e.lista.borrow();
    let mut puestas = vec![false; l.len()];
    let mut grupos: Vec<(u64, Vec<B>)> = vec![];
    for (i, a) in an.iter().enumerate() {
        let mut g = vec![];
        for (k, v) in l.iter().enumerate() { if !puestas[k] && a.quien.es(&v.q) { puestas[k] = true; g.push(B::Ventana(k)); } }
        if g.is_empty() { g.push(B::Ancla(i)); }
        grupos.push((clave_ancla(&a.id), g));
    }
    let anclas = grupos.len();
    grupos.extend((0..l.len()).filter(|k| !puestas[*k]).map(|k| (l[k].h.0 as u64, vec![B::Ventana(k)])));
    let orden = ORDEN.with_borrow_mut(|o| {
        // lo que ya no está, sale; un anclado nuevo entra tras el último anclado y una ventana nueva, al final
        o.retain(|c| grupos.iter().any(|g| g.0 == *c));
        for (n, g) in grupos.iter().enumerate() {
            if o.contains(&g.0) { continue; }
            if n < anclas { let p = o.iter().rposition(|c| c >> 63 == 1).map_or(0, |p| p + 1); o.insert(p, g.0); } else { o.push(g.0); }
        }
        // entre ellos, los anclados van siempre en su orden guardado
        let mut a = grupos[..anclas].iter().map(|g| g.0);
        for c in o.iter_mut() { if *c >> 63 == 1 { *c = a.next().unwrap_or(*c); } }
        o.clone()
    });
    let mut o = vec![];
    for c in orden { if let Some(n) = grupos.iter().position(|g| g.0 == c) { let g = grupos.remove(n); o.extend(g.1.into_iter().map(|b| (b, c))); } }
    // (por si dos claves coincidieran: nada se queda sin botón)
    for g in grupos { o.extend(g.1.into_iter().map(|b| (b, g.0))); }
    o
}
/// Un lugar de la barra: de qué grupo es el botón, dónde empieza y cuánto mide.
type Lugar = (u64, f32, f32);
/// Los lugares de los botones, de izquierda a derecha, con las medidas del último dibujo.
fn lugares() -> Vec<(Z, Lugar)> {
    let (pa, ancho) = MEDIDAS.get();
    ES.with(|e| {
        let l = e.lista.borrow();
        let mut x = 142.0;
        botones(e, &ancla::todas()).into_iter().map(|(b, c)| { let (z, w) = match b { B::Ancla(i) => (Z::Ancla(i), pa), B::Ventana(k) => (Z::Ventana(l[k].h.0 as isize), ancho) }; x += w; (z, (c, x - w, w)) }).collect()
    })
}
/// Con el botón `yo` agarrado y el mouse en `x`, el paso que toca dar: cambiar de lugar con la vecina `n` de su mismo grupo
/// (`Err(n)`), o llevar el grupo entero al otro lado de un grupo vecino (`Ok`: cuál, y si queda después de él). Se da recién
/// cuando el mouse le pasa la mitad al otro: así dos botones nunca se turnan sin parar. Solo cuenta la x: da lo mismo si el
/// mouse se salió de la barra, y un tirón largo o más allá de la punta llega igual, repitiendo pasos.
fn paso(ls: &[Lugar], yo: usize, x: f32) -> Option<std::result::Result<(u64, bool), usize>> {
    let g = ls[yo].0;
    // la mitad del tramo que va del lugar `a` al lugar `b`
    let medio = |a: usize, b: usize| (ls[a].1 + ls[b].1 + ls[b].2) / 2.0;
    if yo + 1 < ls.len() && ls[yo + 1].0 == g && x > medio(yo + 1, yo + 1) { return Some(Err(yo + 1)); }
    if yo > 0 && ls[yo - 1].0 == g && x < medio(yo - 1, yo - 1) { return Some(Err(yo - 1)); }
    let (ini, fin) = (ls.iter().position(|q| q.0 == g)?, ls.iter().rposition(|q| q.0 == g)?);
    if fin + 1 < ls.len() { let o = ls[fin + 1].0; if x > medio(fin + 1, ls.iter().rposition(|q| q.0 == o)?) { return Some(Ok((o, true))); } }
    if ini > 0 { let o = ls[ini - 1].0; if x < medio(ls.iter().position(|q| q.0 == o)?, ini - 1) { return Some(Ok((o, false))); } }
    None
}
/// Lleva el grupo `g` al otro lado del grupo `otro`. Si con eso cambia el orden entre los anclados, se guarda; el lugar de
/// las ventanas sin anclar dura mientras estén abiertas. Devuelve el número nuevo del anclado, si `g` es uno.
fn mover_grupo(g: u64, otro: u64, despues: bool) -> Option<usize> {
    ORDEN.with_borrow_mut(|o| { o.retain(|c| *c != g); let p = o.iter().position(|c| *c == otro).map_or(o.len(), |p| p + despues as usize); o.insert(p, g); });
    if g >> 63 == 0 { return None; }
    let i = ancla::todas().iter().position(|a| clave_ancla(&a.id) == g)?;
    let j = ORDEN.with_borrow(|o| o.iter().take_while(|c| **c != g).filter(|c| **c >> 63 == 1).count());
    if i != j { ancla::mover(i, j); }
    Some(j)
}
thread_local! {
    /// dónde se está dibujando cada botón (por su clave), camino a su lugar
    static DONDE: RefCell<Vec<(u64, f32)>> = RefCell::default();
    /// cuándo se dibujó el cuadro anterior, y si quedó algo moviéndose
    static CUADRO: Cell<Option<std::time::Instant>> = const { Cell::new(None) };
    static DESLIZA: Cell<bool> = const { Cell::new(false) };
    /// la música de la barra se está moviendo
    static BAILA: Cell<bool> = const { Cell::new(false) };
    /// del botón que se lleva: por dónde va el mouse y a qué distancia de su borde izquierdo se lo agarró
    static LLEVA: Cell<(f32, f32)> = const { Cell::new((0.0, 0.0)) };
    /// el orden de los grupos de la barra: los anclados (clave con el bit alto) y las ventanas sin anclar
    static ORDEN: RefCell<Vec<u64>> = RefCell::default();
    /// del último dibujo: el ancho de un anclado cerrado y el de una ventana
    static MEDIDAS: Cell<(f32, f32)> = const { Cell::new((36.0, 172.0)) };
}
/// Clave de un anclado para seguirlo mientras cambia de lugar (su número de orden cambia al moverlo).
fn clave_ancla(id: &str) -> u64 { use std::hash::{Hash, Hasher}; let mut h = std::collections::hash_map::DefaultHasher::new(); id.hash(&mut h); h.finish() | 1 << 63 }
/// Un reflejo cruza el botón: algo se abrió ahí.
fn destellar(z: Z) {
    if !efectos::mueve() { return; }
    ES.with(|e| e.destellos.borrow_mut().push((z, std::time::Instant::now())));
    unsafe { SetTimer(Some(hwnd()), 3, 16, None); }
}
fn nuestro(q: &ancla::Quien) -> bool { std::env::current_exe().is_ok_and(|p| p.to_string_lossy().to_lowercase() == q.exe) }

// sin barra (un accesorio abierto aparte) no hay nada que pintar: una ventana nula repintaría toda la pantalla
fn repintar() { let h = hwnd(); if !h.is_invalid() { unsafe { let _ = InvalidateRect(Some(h), None, false); } } }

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
thread_local! { static FUERA: Cell<u32> = const { Cell::new(0) }; static SEGUIDAS: Cell<u32> = const { Cell::new(0) }; static LLENO: Cell<bool> = const { Cell::new(false) }; static ACOMODAR: Cell<bool> = const { Cell::new(false) }; /** el arrastre en curso ya cambió algo de lugar */ static MOVIO: Cell<bool> = const { Cell::new(false) }; }
fn refrescar() {
    let hs = ventanas();
    crate::windows11::repasar(&hs);
    let act = unsafe { GetForegroundWindow() };
    let mut nuevas = vec![];
    let (cambio, estaban) = ES.with(|e| {
        let mut l = e.lista.borrow_mut();
        let estaban: Vec<HWND> = l.iter().map(|v| v.h).collect();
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
        let k = if !crate::compas::puesto() { 0 } else { crate::medios::musica().map_or(1, |m| { use std::hash::{Hash, Hasher}; let mut s = std::collections::hash_map::DefaultHasher::new(); (&m.titulo, &m.artista, m.sonando, m.tapa.is_some()).hash(&mut s); s.finish() | 2 }) };
        c |= e.musica.replace(k) != k;
        (c, estaban)
    });
    let listo = ES.with(|e| e.listo.replace(true));
    // los cuadros de diálogo no salen en la barra, pero también llevan título
    if quiere_titulos() && !hs.contains(&act) && !act.is_invalid() && DIALOGO.replace(act.0 as isize) != act.0 as isize {
        let ajena = unsafe { let mut p = 0; GetWindowThreadProcessId(act, Some(&mut p)); p != std::process::id() && con_titulo(act) };
        if ajena { tema_ventana(act, true); if esquinas_ajenas() != 0 { esquinar(act, true); } }
    }
    let esq = esquinas_ajenas() != 0;
    // al cambiar los colores (con cada canción, si siguen a la música) las ventanas se tiñen de nuevo, pero solo las recién abiertas destellan
    for h in nuevas { if quiere_titulos() && con_titulo(h) { tema_ventana(h, true); } if esq && con_titulo(h) { esquinar(h, true); } if listo && !estaban.contains(&h) { destellar(Z::Ventana(h.0 as isize)); } }
    if cambio { repintar(); }
    crate::barra2::pulso(cambio);
}

fn dibujar(e: &E, g: &G, w: f32, h: f32) {
    let mut z = vec![];
    let sobre = e.encima.get();
    // vidrio azul pizarra con brillo en la mitad superior
    let colina = crate::diseno::colina();
    g.guardado(&e.fondo, clave_fondo(), |g| fondo(g, w, h));

    let ini = boton_inicio(g, h, (inicio::abierto() && inicio::desde() == e.hwnd.get()) || sobre == Some(Z::Inicio));
    z.push((ini, Z::Inicio));

    let ex = r(102.0, 4.0, 28.0, h - 8.0);
    if sobre == Some(Z::Explorador) { g.redondo(ex, 4.0, 0x80FFFFFF, 0x20FFFFFF); }
    // siempre ámbar: del color del tema se perdería sobre la barra
    carpeta_chica(g, ex.x + 5.0, ex.y + 6.0, 18.0, None);
    z.push((ex, Z::Explorador));
    g.rect(r(136.0, 7.0, 1.0, h - 14.0), 0x60000000);
    g.rect(r(137.0, 7.0, 1.0, h - 14.0), 0x40FFFFFF);

    if colina {
        // la bandeja celeste va detrás del reloj, los controles y los iconos
        let mut p = SYSTEM_POWER_STATUS::default();
        let bat = unsafe { GetSystemPowerStatus(&mut p).is_ok() } && p.BatteryFlag & 128 == 0 && p.BatteryLifePercent <= 100;
        let n = e.bandeja.borrow().len();
        let ver = if e.abierta.get() { n } else { n.min(3) }.min(((w * 0.45) / 24.0) as usize);
        let x = w - 72.0 - if bat { 84.0 } else { 46.0 } - 8.0 - ver as f32 * 24.0 - if n > 3 { 20.0 } else { 0.0 } - if crate::compas::puesto() && crate::medios::musica().is_some() { crate::compas::FICHA } else { 0.0 };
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
    // la canción que suena: su carátula con un resplandor que late y unas barritas que bailan; un clic la pausa
    let mut baila = false;
    if crate::compas::puesto() { if let Some(m) = crate::medios::musica() {
        tx -= crate::compas::FICHA;
        let a = r(tx, 5.0, crate::compas::FICHA - 3.0, h - 9.0);
        crate::compas::ficha(g, a, &m, &crate::compas::pulso(), sobre == Some(Z::Musica));
        z.push((a, Z::Musica));
        baila = crate::compas::sigue();
    } }
    if baila != BAILA.replace(baila) { unsafe { if baila { SetTimer(Some(e.hwnd.get()), 5, 66, None); } else { let _ = KillTimer(Some(e.hwnd.get()), 5); } } }
    let rap = r(tx - 4.0, rap.y, rap.w, rap.h);

    // ventanas
    let l = e.lista.borrow();
    let an = ancla::todas();
    let bs = botones(e, &an);
    let sueltos = bs.iter().filter(|b| matches!(b.0, B::Ancla(_))).count();
    // si no caben, los anclados también se angostan
    let libre = rap.x - 152.0;
    let pa = 36.0f32.min(libre * 0.6 / sueltos.max(1) as f32);
    let ancho = ((libre - sueltos as f32 * pa) / (bs.len() - sueltos).max(1) as f32).min(172.0);
    MEDIDAS.set((pa, ancho));
    let llevada = e.baja.get().filter(|b| b.2).map(|b| b.0);
    let mut bx = 142.0;
    if e.soltando.get() { g.redondo(r(140.0, 3.0, libre, h - 5.0), 8.0, 0x50FFFFFF, 0x306CC6FF); g.borde(r(140.0, 3.0, libre, h - 5.0), 8.0, 0xC0B5E6FF); }
    // hace cuánto se pulsó un botón o apareció una ventana, mientras dure su destello
    let hace = |id: Z| if efectos::mueve() { e.destellos.borrow().iter().rev().find(|x| x.0 == id).map(|x| x.1.elapsed().as_secs_f32()) } else { None };
    let pinta = |b: B, a: R, vivo: bool| match b {
        B::Ancla(i) => {
            if vivo { g.redondo(a, 8.0, 0xA0FFFFFF, 0x50A9D6F2); g.borde(a, 8.0, 0x90CBEBFF); }
            let t = 22.0f32.min(a.w - 2.0);
            // recién pulsado da dos saltitos, como diciendo «ya voy»
            let dy = hace(Z::Ancla(i)).map_or(0.0, |s| { let v = (s / 0.7).min(1.0); -6.0 * (v * std::f32::consts::TAU).sin().abs() * (1.0 - v) });
            let q = r(a.x + (a.w - t) / 2.0, a.y + (a.h - t) / 2.0 + dy, t, t);
            match ancla::imagen(e.hwnd.get(), &an[i], (22.0 * g.s).round() as i32) { Some(p) => { g.encajar(&p, q); } None => g.redondo(q.meter(4.0), 4.0, 0x50CBEBFF, 0x302E8FD0) }
        }
        B::Ventana(k) => {
            // una ventana recién abierta entra creciendo desde su centro
            let a = match hace(Z::Ventana(l[k].h.0 as isize)) { Some(s) if s < 0.26 => { let v = 1.0 - (1.0 - s / 0.26).powi(3); let an = a.w * (0.55 + 0.45 * v); r(a.x + (a.w - an) / 2.0, a.y + (1.0 - v) * 4.0, an, a.h) } _ => a };
            boton_ventana(g, a, l[k].h == e.activa.get(), vivo, l[k].i.as_deref(), &l[k].t)
        }
    };
    // Cada botón se desliza hacia su lugar en vez de saltar. El que se lleva con el mouse lo sigue y va encima de
    // los demás; su lugar queda vacío, y es donde cae al soltarlo. Las zonas de clic son siempre los lugares.
    let k = if !efectos::mueve() { 1.0 } else { 1.0 - (-(if DESLIZA.get() { CUADRO.get().map_or(0.016, |t| t.elapsed().as_secs_f32().min(0.05)) } else { 0.016 }) / 0.055).exp() };
    CUADRO.set(Some(std::time::Instant::now()));
    let (mx, agarre) = LLEVA.get();
    let (mut donde, mut vistas, mut falta, mut arriba) = (DONDE.take(), vec![], llevada.is_some(), None);
    for (b, _) in bs {
        let (id, clave, an_b) = match b { B::Ancla(i) => (Z::Ancla(i), clave_ancla(&an[i].id), pa), B::Ventana(k) => (Z::Ventana(l[k].h.0 as isize), l[k].h.0 as u64, ancho) };
        let lugar = r(bx, 4.0, an_b - 3.0, h - 7.0);
        bx += an_b;
        z.push((lugar, id));
        vistas.push(clave);
        let i = donde.iter().position(|x| x.0 == clave).unwrap_or_else(|| { donde.push((clave, lugar.x)); donde.len() - 1 });
        if llevada == Some(id) {
            donde[i].1 = (mx - agarre).clamp(142.0, (142.0 + libre - lugar.w).max(142.0));
            arriba = Some((b, R { x: donde[i].1, ..lugar }));
            continue;
        }
        let d = lugar.x - donde[i].1;
        if d.abs() < 0.5 { donde[i].1 = lugar.x; } else { donde[i].1 += d * k; falta = true; }
        pinta(b, R { x: donde[i].1, ..lugar }, sobre == Some(id));
    }
    // (con un fondo propio, para que no se le lea por debajo el botón que tiene detrás)
    if let Some((b, a)) = arriba { g.redondo(r(a.x + 1.0, a.y + 2.0, a.w, a.h), 8.0, 0x40000814, 0x40000814); g.redondo(a, 8.0, 0xD00D2434, 0xD0071622); pinta(b, a, true); }
    donde.retain(|x| vistas.contains(&x.0));
    DONDE.set(donde);
    // mientras algo se mueva, la barra se sigue dibujando
    if falta != DESLIZA.replace(falta) { unsafe { if falta { SetTimer(Some(e.hwnd.get()), 4, 15, None); } else { let _ = KillTimer(Some(e.hwnd.get()), 4); } } }
    if efectos::on(K::Reflejos) {
        let p = e.raton.get();
        if p.0 > -900.0 {
            g.reflejo(r(0.0, 0.0, w, h), p.0, p.1, 95.0);
            // el botón de abajo del mouse enciende su borde
            if llevada.is_none() { if let Some((a, _)) = z.iter().find(|q| Some(q.1) == sobre && matches!(q.1, Z::Ventana(_) | Z::Ancla(_))) { g.borde(*a, 8.0, 0xC0E6F7FF); } }
        }
        for (q, t) in e.destellos.borrow().iter() { if let Some((a, _)) = z.iter().find(|x| x.1 == *q) { g.destello(*a, (t.elapsed().as_secs_f32() / 0.7).min(1.0)); } }
    }
    *e.zonas.borrow_mut() = z;
}

/// Vidrio azul pizarra con brillo en la mitad superior; en Colina, la barra azul.
pub fn fondo(g: &G, w: f32, h: f32) {
    if crate::diseno::colina() { crate::diseno::barra(g, w, h); return; }
    g.grad(r(0.0, 0.0, w, h), vid(0xA0245080), vid(0xB0071628));
    g.halo(r(-120.0, -40.0, 460.0, 110.0), 0x702FA6F0);
    g.halo(r(w - 420.0, -50.0, 560.0, 120.0), 0x5030D8C0);
    g.grad(r(0.0, 0.0, w, h * 0.46), 0x48FFFFFF, 0x0CFFFFFF);
    g.rect(r(0.0, 0.0, w, 1.0), 0x90D5F0FF);
}
/// El botón «Inicio» en el extremo izquierdo. Devuelve la zona que ocupa.
pub fn boton_inicio(g: &G, h: f32, vivo: bool) -> R {
    let ini = r(0.0, 0.0, 96.0, h);
    if crate::diseno::colina() { crate::diseno::boton_inicio(g, ini, vivo); }
    else {
        if vivo { g.grad_h(ini, 0x90A9D6F2, 0x00A9D6F2); }
        g.emblema(20.0, h / 2.0 + 0.5, 27.0, vivo);
    }
    g.texto_v("Inicio", r(38.0, 0.0, 58.0, h), 15.0, 0xFFFFFFFF, true, Al::Izq);
    ini
}
/// El botón de una ventana abierta.
pub fn boton_ventana(g: &G, a: R, act: bool, sobre: bool, ic: Option<&Pix>, t: &str) {
    let (c1, c2) = if act { (0x805CC2FF, 0x501B6FAE) } else if sobre { (0xA0FFFFFF, 0x50A9D6F2) } else { (0x34FFFFFF, 0x10FFFFFF) };
    g.redondo(a, 8.0, c1, c2);
    g.borde(a, 8.0, if act { 0xB0B5E6FF } else { 0x34CBEBFF });
    if act { g.redondo(r(a.x + a.w / 2.0 - 14.0, a.y + a.h - 2.5, 28.0, 2.0), 1.0, 0xFF8FD8FF, 0xFF8FD8FF); }
    let mut tx = a.x + 7.0;
    if let Some(ic) = ic { g.imagen(ic, r(a.x + 7.0, a.y + (a.h - 16.0) / 2.0, 16.0, 16.0)); tx += 19.0; }
    if a.x + a.w - tx > 14.0 { g.texto_v(t, r(tx, a.y, a.x + a.w - tx - 3.0, a.h), 12.5, 0xFFFFFFFF, act, Al::Izq); }
}
/// Para las barras de las otras pantallas: ventana, título, icono y si es la activa.
pub fn abiertas() -> Vec<(HWND, String, Option<std::rc::Rc<Pix>>, bool)> {
    // en el mismo orden en que están en esta barra
    ES.with(|e| { let (a, l) = (e.activa.get(), e.lista.borrow()); botones(e, &ancla::todas()).into_iter().filter_map(|b| match b.0 { B::Ventana(k) => l.get(k), _ => None }).map(|v| (v.h, v.t.clone(), v.i.clone(), v.h == a)).collect() })
}
/// El menú de una ventana, igual desde cualquier barra.
pub fn menu_ventana(v: HWND) {
    let q = ES.with(|e| e.lista.borrow().iter().find(|x| x.h == v).map(|x| x.q.clone())).unwrap_or_default();
    let k = ancla::indice(&q);
    // primero lo que ofrece el propio programa («Nueva ventana de incógnito» y parecidas)
    let tareas = if nuestro(&q) { vec![] } else { crate::tareas::de(&q.exe, &q.app) };
    let mut o: Vec<(usize, &str, bool)> = tareas.iter().enumerate().map(|(i, t)| (TAREA + i, t.titulo.as_str(), false)).collect();
    if !o.is_empty() { o.push((0, "", false)); }
    if k.is_some() { o.push((5, "Desanclar de la barra", false)); } else if !q.nadie() && !nuestro(&q) { o.push((5, "Anclar a la barra", false)); }
    if k.is_some() { o.push((6, "Abrir otra ventana", false)); }
    if o.last().is_some_and(|u| u.0 != 0) { o.push((0, "", false)); }
    o.extend([(1, "Restaurar", false), (2, "Minimizar", false), (3, "Maximizar", false), (0, "", false), (4, "Cerrar", false)]);
    unsafe {
        match menu(&o) {
            5 => match k { Some(k) => ancla::sacar(k), None => ancla::anclar_ventana(&q) },
            6 => if let Some(k) = k { ancla::abrir_ancla(k) },
            1 => { let _ = ShowWindowAsync(v, SW_RESTORE); let _ = SetForegroundWindow(v); }
            2 => { let _ = ShowWindowAsync(v, SW_MINIMIZE); }
            3 => { let _ = ShowWindowAsync(v, SW_MAXIMIZE); }
            4 => cerrar_ventana(v),
            n if n >= TAREA => if let Some(t) = tareas.get(n - TAREA) { crate::tareas::abrir(t) },
            _ => {}
        }
    }
}
/// Desde este número, las opciones del menú son tareas del programa.
const TAREA: usize = 100;
/// El menú de un programa anclado que no está abierto.
fn menu_ancla(i: usize) {
    let tareas = ancla::todas().get(i).map(|a| crate::tareas::de(&a.quien.exe, &a.quien.app)).unwrap_or_default();
    let mut o: Vec<(usize, &str, bool)> = tareas.iter().enumerate().map(|(i, t)| (TAREA + i, t.titulo.as_str(), false)).collect();
    if !o.is_empty() { o.push((0, "", false)); }
    o.extend([(1, "Abrir", false), (2, "Desanclar de la barra", false)]);
    match menu(&o) { 1 => ancla::abrir_ancla(i), 2 => ancla::sacar(i), n if n >= TAREA => if let Some(t) = tareas.get(n - TAREA) { crate::tareas::abrir(t) }, _ => {} }
}

/// La carpeta chica de las listas: del color del tema si así se pidió.
pub fn carpeta_icono(g: &G, x: f32, y: f32, d: f32) { carpeta_chica(g, x, y, d, crate::asoma::tinte()) }
/// `color` None es el ámbar de siempre.
pub fn carpeta_chica(g: &G, x: f32, y: f32, d: f32, color: Option<u32>) {
    let k = d / 18.0;
    let dibuja = |v: [u32; 6]| {
        g.redondo(r(x, y, 8.0 * k, 5.0 * k), 1.5 * k, v[0], v[1]);
        g.redondo(r(x, y + 2.0 * k, 18.0 * k, 13.0 * k), 1.5 * k, v[2], v[3]);
        g.redondo(r(x, y + 4.5 * k, 18.0 * k, 10.5 * k), 1.5 * k, v[4], v[5]);
    };
    match color {
        None => dibuja([0xFFE7C25C, 0xFFD9AC3C, 0xFFE3BA50, 0xFFC8962B, 0xFFFFF0B0, 0xFFEFC75A]),
        Some(c) => {
            let t = |m: f32| 0xFF000000 | if m >= 0.0 { crate::estilo::mezcla(c, 0xFFFFFF, m) } else { crate::estilo::mezcla(c, 0x101820, -m) };
            // el color ya viene del tema: no se traduce otra vez
            crate::tema::crudo(|| dibuja([t(0.18), t(-0.04), t(0.08), t(-0.22), t(0.66), t(0.16)]));
        }
    }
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
    let conversar = format!("Conversar con {}…", crate::anime::nombre());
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
        (19, conversar.as_str(), false),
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
            4 | 5 => repintar(),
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
            // un clic con el mouse algo movido sigue siendo un clic: solo deja de serlo si algo cambió de lugar
            let clic = |ya: bool| !(ya && MOVIO.get());
            match b {
                Some((q @ Z::Ancla(i), _, ya)) if zona(l) == Some(q) && clic(ya) => { pista(None); destellar(q); ancla::abrir_ancla(i); }
                Some((q @ Z::Ventana(v), _, ya)) if zona(l) == Some(q) && clic(ya) => { activar(HWND(v as *mut _), true); refrescar(); }
                _ => {}
            }
        }
        WM_MOUSEMOVE => {
            let z = zona(l);
            if let Some((b, x0, ya)) = ES.with(|e| e.baja.get()) {
                let x = raton(l, ES.with(|e| e.s.get())).0;
                LLEVA.set((x, LLEVA.get().1));
                if !ya && (x - x0).abs() < 7.0 { return LRESULT(0); }
                if !ya { pista(None); ES.with(|e| e.encima.set(None)); }
                ES.with(|e| e.baja.set(Some((b, x0, true))));
                let (mut b, mut algo) = (b, false);
                for _ in 0..64 {
                    let ls = lugares();
                    let Some(yo) = ls.iter().position(|q| q.0 == b) else { break };
                    match paso(&ls.iter().map(|q| q.1).collect::<Vec<_>>(), yo, x) {
                        // dos ventanas del mismo programa anclado
                        Some(Err(n)) => {
                            let (Z::Ventana(v), Z::Ventana(u)) = (ls[yo].0, ls[n].0) else { break };
                            ES.with(|e| { let mut l = e.lista.borrow_mut(); if let (Some(i), Some(j)) = (l.iter().position(|y| y.h.0 as isize == v), l.iter().position(|y| y.h.0 as isize == u)) { l.swap(i, j); } });
                        }
                        // el grupo entero: un anclado con sus ventanas, o una ventana sin anclar
                        Some(Ok((otro, despues))) => if let (Some(j), Z::Ancla(_)) = (mover_grupo(ls[yo].1.0, otro, despues), b) { b = Z::Ancla(j); ES.with(|e| e.baja.set(Some((b, x0, true)))); },
                        None => break,
                    }
                    MOVIO.set(true);
                    algo = true;
                }
                if algo { crate::barra2::repintar(); }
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
                    Some(Z::Musica) => ES.with(|e| { let t = crate::medios::musica().map(|m| { let t: String = if m.artista.is_empty() { m.titulo.clone() } else { format!("{} — {}", m.titulo, m.artista) }.chars().take(70).collect(); format!("{t}  ·  clic: {}", if m.sonando { "pausar" } else { "seguir" }) }); let x = e.zonas.borrow().iter().find(|q| Some(q.1) == z).map(|q| q.0.x + q.0.w / 2.0); t.zip(x) }),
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
            Some(q @ (Z::Ventana(_) | Z::Ancla(_))) => { crate::mira::cerrar(); let x = raton(l, ES.with(|e| e.s.get())).0; SetCapture(h); MOVIO.set(false); LLEVA.set((x, ES.with(|e| e.zonas.borrow().iter().find(|y| y.1 == q).map_or(0.0, |y| x - y.0.x)))); ES.with(|e| e.baja.set(Some((q, x, false)))); }
            Some(Z::Rapidos) => crate::panel::alternar(false),
            Some(Z::Musica) => { pista(None); crate::medios::mandar(crate::medios::Orden::Pausa); repintar(); }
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
                menu_ventana(HWND(v as *mut _));
            }
            Some(Z::Ancla(i)) => { pista(None); menu_ancla(i); }
            Some(Z::Icono(a, b)) => { pista(None); bandeja::clic((a, b), bandeja::Clic::Menu); }
            _ => menu_barra(),
        },
        WM_INICIO => { inicio::alternar_en(HWND(w.0 as *mut _)); repintar(); crate::barra2::repintar(); }
        WM_VOLUMEN => crate::osd::tecla(w.0),
        WM_CAMBIO => match w.0 { 0 => crate::cambio::paso(l.0), 1 => crate::cambio::elegir(), _ => crate::cambio::cancelar() },
        WM_GLOBO => crate::globos::llegar(),
        WM_CONFIG => crate::config::abrir_config(if w.0 < 14 { w.0 } else { 0 }),
        WM_ACCESORIO => crate::marco::lanzar("--ejecutar"),
        WM_BANDEJA => { let v = bandeja::vistos(); ES.with(|e| e.bandeja.replace(v)); repintar(); }
        WM_DESPEJAR => despejar(),
        WM_MENU => match w.0 { 1 => menu_widgets(), 2 => menu_movimiento(), _ => menu_colores() },
        WM_CASCADA => { crate::mira::cerrar(); match w.0 { 0 => crate::cascada::paso(l.0), 1 => crate::cascada::elegir(), 2 => crate::cascada::cancelar(), _ => crate::cascada::abrir_cascada(true) } }
        crate::imagenes::WM_IMAGEN => repintar(),
        WM_NUMERO => {
            let b = ES.with(|e| botones(e, &ancla::todas()).get(w.0).map(|b| match b.0 { B::Ancla(i) => Ok(i), B::Ventana(k) => Err(e.lista.borrow()[k].h) }));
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

#[cfg(test)]
mod pruebas {
    use super::*;
    /// Una barra de mentira: grupos de botones (clave, botones, ancho de cada uno). Devuelve los lugares y qué botón hay en cada uno.
    fn tender(gs: &[(u64, Vec<u32>, f32)]) -> (Vec<Lugar>, Vec<u32>) {
        let (mut ls, mut ids, mut x) = (vec![], vec![], 142.0);
        for g in gs { for b in &g.1 { ls.push((g.0, x, g.2)); ids.push(*b); x += g.2; } }
        (ls, ids)
    }
    /// Lleva el botón `b` con el mouse en `x` hasta que no haya más pasos; devuelve cuántos dio.
    fn llevar(gs: &mut Vec<(u64, Vec<u32>, f32)>, b: u32, x: f32) -> usize {
        for n in 0..200 {
            let (ls, ids) = tender(gs);
            let yo = ids.iter().position(|i| *i == b).unwrap();
            match paso(&ls, yo, x) {
                None => return n,
                Some(Err(v)) => { let g = gs.iter_mut().find(|g| g.0 == ls[yo].0).unwrap(); let (i, j) = (g.1.iter().position(|i| *i == b).unwrap(), g.1.iter().position(|i| *i == ids[v]).unwrap()); g.1.swap(i, j); }
                Some(Ok((otro, despues))) => { let i = gs.iter().position(|g| g.0 == ls[yo].0).unwrap(); let g = gs.remove(i); let p = gs.iter().position(|g| g.0 == otro).unwrap() + despues as usize; gs.insert(p, g); }
            }
        }
        panic!("los botones se turnan sin parar");
    }
    fn barra() -> Vec<(u64, Vec<u32>, f32)> { vec![(1, vec![10], 36.0), (2, vec![20, 21, 22], 172.0), (3, vec![30], 36.0), (4, vec![40], 172.0), (5, vec![50], 172.0), (6, vec![60, 61], 172.0)] }
    #[test]
    fn hasta_las_puntas() {
        // más allá del último botón, o sobre Inicio: llega a la punta igual
        for b in [10, 21, 30, 40, 50, 61] {
            let mut gs = barra();
            llevar(&mut gs, b, 5000.0);
            assert_eq!(*tender(&gs).1.last().unwrap(), b, "al final");
            llevar(&mut gs, b, -300.0);
            assert_eq!(tender(&gs).1[0], b, "al principio");
        }
    }
    #[test]
    fn cualquiera_a_cualquier_lugar() {
        // una ventana sin anclar entre los anclados, y un anclado entre las ventanas sin anclar
        let mut gs = barra();
        llevar(&mut gs, 50, 170.0);
        assert_eq!(gs.iter().map(|g| g.0).collect::<Vec<_>>(), [1, 5, 2, 3, 4, 6]);
        let mut gs = barra();
        llevar(&mut gs, 10, 1030.0);
        assert_eq!(gs.iter().map(|g| g.0).collect::<Vec<_>>(), [2, 3, 4, 5, 1, 6]);
        // las ventanas de un mismo anclado cambian de lugar entre ellas sin mover el grupo
        let mut gs = barra();
        llevar(&mut gs, 20, 178.0 + 172.0 * 2.5 + 1.0);
        assert_eq!(gs[1].1, [21, 22, 20]);
        assert_eq!(gs.iter().map(|g| g.0).collect::<Vec<_>>(), [1, 2, 3, 4, 5, 6]);
    }
    #[test]
    fn nunca_se_turnan() {
        // un mouse que va a cualquier parte: siempre se asienta, el botón queda donde el mouse (o en la punta), y quieto no da más pasos
        let mut s = 12345u32;
        let mut azar = move |n: u32| { s = s.wrapping_mul(1664525).wrapping_add(1013904223); (s >> 8) % n };
        for _ in 0..400 {
            let mut gs: Vec<(u64, Vec<u32>, f32)> = (0..2 + azar(6)).map(|g| { let pin = azar(2) == 0; let n = if pin { azar(4) } else { 1 }; (g as u64, (0..n.max(1)).map(|i| g * 10 + i).collect(), if pin && n == 0 { 12.0 + azar(30) as f32 } else { 40.0 + azar(140) as f32 }) }).collect();
            let ids = tender(&gs).1;
            let b = ids[azar(ids.len() as u32) as usize];
            for _ in 0..30 {
                let x = azar(1800) as f32 - 100.0;
                assert!(llevar(&mut gs, b, x) <= ids.len() * 2, "demasiados pasos");
                assert_eq!(llevar(&mut gs, b, x), 0);
                let (ls, ids) = tender(&gs);
                let yo = ids.iter().position(|i| *i == b).unwrap();
                // a cada lado, o no queda nadie, o el mouse no le ha pasado la mitad al vecino
                if yo > 0 && ls[yo - 1].0 == ls[yo].0 { assert!(x >= ls[yo - 1].1 + ls[yo - 1].2 / 2.0); }
                if yo + 1 < ls.len() && ls[yo + 1].0 == ls[yo].0 { assert!(x <= ls[yo + 1].1 + ls[yo + 1].2 / 2.0); }
            }
        }
    }
}
