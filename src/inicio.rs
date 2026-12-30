//! Menú Inicio: todas las aplicaciones con búsqueda al escribir, lugares y apagado.
use crate::{imagenes, barra, gfx::*, sistema::*};
use std::cell::{Cell, RefCell};
use std::sync::Mutex;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const AN: f32 = 430.0;
const AL: f32 = 500.0;
const FILA: f32 = 30.0;
const LISTA: R = R { x: 8.0, y: 62.0, w: 246.0, h: 390.0 };

/// (nombre, dirección que entiende el shell)
static APPS: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
/// Aviso a la ventana de Inicio: la lista de apps ya se cargó.
const WM_APPS: u32 = WM_USER + 33;

const LUGARES: [(&str, &str); 12] = [
    ("Documentos", "e:shell:Personal"), ("Imágenes", "e:shell:My Pictures"), ("Música", "e:shell:My Music"),
    ("Descargas", "e:shell:Downloads"), ("Este equipo", "e:shell:MyComputerFolder"), ("", ""),
    ("Configuración", "cmd:config"), ("Panel de control", "control.exe"), ("Símbolo del sistema", "cmd.exe"),
    ("Buscar", "cmd:buscar"), ("Ejecutar…", "cmd:ejecutar"), ("Salir de Longhorn", "salir"),
];

#[derive(Clone, Copy, PartialEq)]
enum Z { App(usize), Lugar(usize), Apagar, Reiniciar, Sesion }

#[derive(Default)]
struct E {
    h: Cell<HWND>, zonas: RefCell<Vec<(R, Z)>>, encima: Cell<Option<Z>>, filtro: RefCell<String>,
    desp: Cell<f32>, sel: Cell<usize>, /// sube con cada icono que llega
    iconos: Cell<u32>, lista: RefCell<Option<((String, usize), std::rc::Rc<Vec<(String, String)>>)>>, capa: RefCell<Option<Capa>>, meta: Cell<f32>, cerrado: Cell<u64>,
    /// animación al abrir: cuándo partió y dónde termina
    abre: Cell<Option<(std::time::Instant, i32, i32)>>, raton: Cell<(f32, f32)>,
}
thread_local! { static ES: E = E::default(); }

pub fn crear() -> Result<()> {
    unsafe {
        clase(w!("LonghornInicio"), Some(wp));
        let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST, w!("LonghornInicio"), w!("Inicio"), WS_POPUP, 0, 0, 10, 10, None, None, None, None)?;
        acrilico(h);
        redondear(h);
        ES.with(|e| e.h.set(h));
    }
    cargar();
    Ok(())
}
fn ventana() -> HWND { ES.with(|e| e.h.get()) }
pub fn abierto() -> bool { unsafe { IsWindowVisible(ventana()).as_bool() } }

fn cargar() {
    let h = ventana().0 as isize;
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let mut v = del_sistema().unwrap_or_default();
        if v.is_empty() {
            for (var, sub) in [("ProgramData", "Microsoft\\Windows\\Start Menu\\Programs"), ("APPDATA", "Microsoft\\Windows\\Start Menu\\Programs")] {
                if let Some(b) = std::env::var_os(var) { accesos(&std::path::Path::new(&b).join(sub), &mut v, 0); }
            }
        }
        // los accesorios propios van con los demás programas
        v.extend([("Bloc de notas Longhorn".to_string(), "cmd:bloc".to_string()), ("Calculadora Longhorn".into(), "cmd:calculadora".into()), ("Buscar archivos".into(), "cmd:buscar".into()), ("Reproductor Longhorn".into(), "cmd:musica".into()), ("Cuidado del equipo".into(), "cmd:cuidado".into())]);
        v.sort_by_key(|a| a.0.to_lowercase());
        v.dedup();
        // los iconos se piden ya, para que estén antes de recorrer la lista
        let px = (24.0 * escala()) as i32;
        for a in v.iter().rev().filter(|a| !a.1.starts_with("cmd:")) { imagenes::pedir(HWND(h as *mut _), format!("inicio:{px}:{}", a.1), a.1.clone().into(), px, imagenes::Tipo::Icono); }
        *APPS.lock().unwrap() = v;
        let _ = InvalidateRect(Some(HWND(h as *mut _)), None, false);
        // con la lista lista, la barra repara los anclados que una actualización dejó sin su programa
        let _ = PostMessageW(Some(HWND(h as *mut _)), WM_APPS, WPARAM(0), LPARAM(0));
    });
}
/// Carpeta virtual de aplicaciones de Windows: incluye las de la Tienda.
unsafe fn del_sistema() -> Result<Vec<(String, String)>> {
    let c: IShellItem = SHCreateItemFromParsingName(w!("shell:AppsFolder"), None)?;
    let en: IEnumShellItems = c.BindToHandler(None, &BHID_EnumItems)?;
    let mut v = vec![];
    loop {
        let mut a = [None];
        let mut n = 0;
        if en.Next(&mut a, Some(&mut n)).is_err() || n == 0 { break; }
        if let Some(i) = a[0].take() {
            if let (Some(nm), Some(id)) = (nombre(&i, SIGDN_NORMALDISPLAY), nombre(&i, SIGDN_PARENTRELATIVEPARSING)) {
                v.push((nm, format!("shell:AppsFolder\\{id}")));
            }
        }
    }
    Ok(v)
}
fn accesos(d: &std::path::Path, v: &mut Vec<(String, String)>, n: u32) {
    if n > 5 { return; }
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() { accesos(&p, v, n + 1); }
        else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) {
            v.push((p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), p.to_string_lossy().into_owned()));
        }
    }
}
pub fn nombre(i: &IShellItem, f: SIGDN) -> Option<String> {
    unsafe {
        let p = i.GetDisplayName(f).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

/// Nombre y entrada de la app de un paquete (ver `ancla::familia`), si tiene una sola: con varias no se sabe cuál es.
pub fn app_de_familia(f: &str) -> Option<(String, String)> {
    let v = APPS.lock().unwrap();
    let mut c = v.iter().filter(|x| x.1.strip_prefix("shell:AppsFolder\\").is_some_and(|i| i.to_lowercase().strip_prefix(f).is_some_and(|r| r.starts_with('!'))));
    let a = c.next()?.clone();
    c.next().is_none().then_some(a)
}
/// Para las pruebas: carga la lista de apps sin ventana ni hilo.
#[cfg(feature = "volcar")]
pub fn cargar_ya() { *APPS.lock().unwrap() = unsafe { del_sistema() }.unwrap_or_default(); }
/// Nombre y entrada de una app según su nombre interno de Windows.
pub fn app(a: &str) -> Option<(String, String)> { APPS.lock().unwrap().iter().find(|x| x.1.strip_prefix("shell:AppsFolder\\").is_some_and(|i| i.eq_ignore_ascii_case(a))).cloned() }
thread_local! { static DESDE: Cell<HWND> = Cell::default(); }
/// La barra sobre la que se abrió: la principal, o la de otra pantalla.
pub fn desde() -> HWND { let h = DESDE.get(); if !h.is_invalid() && unsafe { IsWindow(Some(h)).as_bool() } { h } else { barra::hwnd() } }
pub fn alternar() { alternar_en(HWND::default()) }
/// Abre el menú sobre la barra `b`; con una que no existe, sobre la principal.
pub fn alternar_en(b: HWND) {
    unsafe {
        let h = ventana();
        if abierto() { let _ = ShowWindow(h, SW_HIDE); return; }
        DESDE.set(b);
        // el clic en «Inicio» ya lo cerró al perder el foco: no reabrir
        if windows::Win32::System::SystemInformation::GetTickCount64() - ES.with(|e| e.cerrado.get()) < 250 { return; }
        ES.with(|e| { e.filtro.borrow_mut().clear(); e.desp.set(0.0); e.meta.set(0.0); e.sel.set(0); e.encima.set(None); });
        cargar();
        let s = escala();
        let mut b = RECT::default();
        let _ = GetWindowRect(desde(), &mut b);
        let (w, a, m) = ((AN * s) as i32, (AL * s) as i32, (8.0 * s) as i32);
        crate::mira::cerrar();
        crate::sonidos::tocar(crate::sonidos::S::Inicio);
        let (x, y) = (b.left + m, b.top - a - m);
        ES.with(|e| e.raton.set((-999.0, 0.0)));
        if crate::efectos::mueve() {
            // sale desde detrás de la barra
            ES.with(|e| e.abre.set(Some((std::time::Instant::now(), x, y))));
            let _ = SetWindowPos(h, Some(desde()), x, y + (90.0 * s) as i32, w, a, SWP_SHOWWINDOW);
            SetTimer(Some(h), 7, 10, None);
        } else { let _ = SetWindowPos(h, Some(HWND_TOPMOST), x, y, w, a, SWP_SHOWWINDOW); }
        // Windows solo cede el primer plano a quien generó la última tecla
        if !SetForegroundWindow(h).as_bool() || GetForegroundWindow() != h { teclas(&[VIRTUAL_KEY(0xE8)]); let _ = SetForegroundWindow(h); }
        let _ = SetFocus(Some(h));
        let _ = InvalidateRect(Some(h), None, false);
    }
}
fn cerrar() { unsafe { let _ = ShowWindow(ventana(), SW_HIDE); let _ = InvalidateRect(Some(barra::hwnd()), None, false); } crate::barra2::repintar(); }

/// Busca un programa por su nombre y lo abre. Devuelve cómo se llama.
pub fn abrir_app(q: &str) -> Option<String> {
    let f = llano(q.trim());
    let a = APPS.lock().unwrap().iter().filter_map(|a| Some((calza(&llano(&a.0), &f)?, a.0.len(), a.clone()))).filter(|a| a.0 < 4).min_by_key(|a| (a.0, a.1)).map(|a| a.2)?;
    lanzar(&a.1);
    Some(a.0)
}
/// Órdenes que se escriben con «>» delante; también aparecen al buscar por su nombre.
const ORDENES: [(&str, &str); 33] = [
    ("Bloquear el equipo", "bloquear"), ("Suspender", "suspender"), ("Apagar", "apagar"), ("Reiniciar", "reiniciar"), ("Cerrar sesión", "sesion"),
    ("Captura de pantalla", "captura"), ("Administrador de tareas", "tareas"), ("Terminal", "terminal"), ("Vaciar la papelera", "papelera"),
    ("Elegir fondo de pantalla", "fondo"), ("Colores de Longhorn", "colores"), ("Modo anime", "anime"), ("Modo juego", "juego"),
    ("Escritorio Longhorn", "escritorio"), ("Widgets del escritorio", "widgets"), ("Ocultar o mostrar los iconos", "iconos"), ("Ventanas en 3D", "cascada"), ("Fondo Aurora vivo", "aurora"), ("La mascota paseando", "tsuno"), ("Conversar con la mascota", "charla"), ("Cambiar de mascota", "mascota"), ("Configuración de Longhorn", "config"), ("Diseño: Longhorn o XP moderno", "diseno"), ("Buscar una versión nueva", "renovar"), ("Sonidos de Longhorn", "sonidos"), ("Movimiento y sonidos", "efectos"), ("Barra lateral", "lateral"), ("Conexiones Wi-Fi", "wifi"), ("Sonido", "sonido"), ("Pantalla", "pantalla"), ("Desinstalar programas", "programas"), ("Ejecutar", "ejecutar"), ("Salir de Longhorn", "salir"),
];
/// Sin tildes ni mayúsculas, para que «musica» encuentre «Música».
pub fn llano(t: &str) -> String { t.to_lowercase().chars().map(|c| match c { 'á' | 'à' | 'ä' => 'a', 'é' | 'è' | 'ë' => 'e', 'í' | 'ì' | 'ï' => 'i', 'ó' | 'ò' | 'ö' => 'o', 'ú' | 'ù' | 'ü' => 'u', 'ñ' => 'n', c => c }).collect() }
/// Qué tan bien calza: menos es mejor. Acepta las letras salteadas («vsc» encuentra «Visual Studio Code»).
fn calza(n: &str, f: &str) -> Option<usize> {
    if n.starts_with(f) { return Some(0); }
    if let Some(p) = n.find(f) { return Some(if n[..p].ends_with(|c: char| !c.is_alphanumeric()) { 1 } else { 2 }); }
    let ini: String = n.split(|c: char| !c.is_alphanumeric()).filter_map(|p| p.chars().next()).collect();
    if f.len() > 1 && ini.contains(f) { return Some(3); }
    let mut it = n.chars();
    let mut saltos = 0;
    for c in f.chars() { loop { match it.next() { Some(x) if x == c => break, Some(_) => saltos += 1, None => return None } } }
    // muy desparramadas ya no es lo que se busca
    (f.chars().count() > 2 && saltos <= f.chars().count() * 3).then_some(4 + saltos)
}
fn filtradas(e: &E) -> Vec<(String, String)> {
    let t = e.filtro.borrow();
    let f = llano(t.trim());
    let v = APPS.lock().unwrap();
    if f.is_empty() { return v.clone(); }
    let orden = |f: &str| { let mut o: Vec<_> = ORDENES.iter().filter_map(|a| Some((calza(&llano(a.0), f)?, (a.0.to_string(), format!("cmd:{}", a.1))))).collect(); o.sort_by_key(|a| a.0); o };
    if let Some(f) = f.strip_prefix('>') { return if f.trim().is_empty() { ORDENES.iter().map(|a| (a.0.into(), format!("cmd:{}", a.1))).collect() } else { orden(f.trim()).into_iter().map(|a| a.1).collect() }; }
    let mut o = vec![];
    if let Some(r) = crate::calculo::calcular(&t) { let r = crate::calculo::escribir(r); o.push((format!("= {r}"), format!("calc:{r}"))); }
    let mut a: Vec<_> = v.iter().filter_map(|a| Some((calza(&llano(&a.0), &f)?, a.clone()))).collect();
    a.sort_by_key(|a| a.0);
    o.extend(a.into_iter().map(|a| a.1));
    if f.chars().count() > 2 { o.extend(orden(&f).into_iter().filter(|a| a.0 < 3).map(|a| a.1)); }
    o
}
fn alterna(k: crate::efectos::K) { crate::efectos::poner(k, !crate::efectos::on(k)); }
fn orden(o: &str) {
    match o {
        "bloquear" => unsafe { let _ = windows::Win32::System::Shutdown::LockWorkStation(); },
        "suspender" => { std::thread::spawn(|| unsafe { let _ = windows::Win32::System::Power::SetSuspendState(false, false, false); }); }
        "apagar" => salida(crate::apagar::Que::Apagar),
        "reiniciar" => salida(crate::apagar::Que::Reiniciar),
        "sesion" => salida(crate::apagar::Que::Sesion),
        "captura" => abrir("explorer.exe", "ms-screenclip:"),
        "tareas" => abrir("taskmgr.exe", ""),
        "terminal" => crate::ops::terminal(&std::path::PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_else(|| "C:\\".into()))),
        "papelera" => unsafe { let _ = SHEmptyRecycleBinW(None, None, 0); },
        "fondo" => crate::fondos::abrir_ventana(),
        "colores" => barra::menu_luego(0),
        "efectos" => barra::menu_luego(2),
        "cascada" => barra::cascada_luego(),
        "aurora" => alterna(crate::efectos::K::Aurora),
        "tsuno" => alterna(crate::efectos::K::Paseo),
        "sonidos" => alterna(crate::efectos::K::Sonidos),
        "anime" => crate::anime::activar(!crate::anime::activo()),
        "juego" => barra::modo_juego(!juego_a_mano()),
        "lateral" => { use crate::lateral::*; poner(if modo() == Modo::Fija { Modo::Auto } else { Modo::Fija }) }
        "escritorio" => crate::escritorio::elegir(!crate::escritorio::activo()),
        "charla" => crate::charla::abrir_charla(0),
        "config" => crate::config::abrir_config(0),
        "mascota" => crate::config::abrir_config(6),
        "diseno" => crate::diseno::abrir_selector(),
        "renovar" => crate::renueva::buscar_ahora(),
        "iconos" => crate::escritorio::ocultar_iconos(!crate::escritorio::ocultos()),
        "widgets" => barra::menu_luego(1),
        "wifi" => crate::config::abrir_config(crate::config::WIFI),
        "sonido" => crate::config::abrir_config(crate::config::SONIDO),
        "pantalla" => crate::config::abrir_config(crate::config::PANTALLA),
        "programas" => crate::config::abrir_config(crate::config::PROGRAMAS),
        // los accesorios corren cada uno en su proceso
        "ejecutar" => if crate::windows11::win_r() { crate::marco::lanzar("--ejecutar") } else { abrir("explorer.exe", "shell:::{2559a1f3-21d7-11d4-bdaf-00c04f60b9f0}") },
        "calculadora" => crate::marco::lanzar("--calculadora"),
        "bloc" => crate::marco::lanzar("--bloc"),
        "buscar" => crate::marco::lanzar("--buscar"),
        "musica" => crate::marco::lanzar("--musica"),
        "cuidado" => crate::config::abrir_config(crate::config::CUIDADO),
        "salir" => unsafe { PostQuitMessage(0) },
        _ => {}
    }
}

/// Lo que no depende del mouse queda dibujado: `vacia` sin textos y `llena` completa. Al pasar el
/// mouse solo se copia y se rehace el renglón señalado.
struct Capa { clave: String, w: i32, h: i32, vacia: Vec<u32>, llena: Vec<u32>, clave_vacia: String }

fn vacia(g: &G, w: f32, h: f32) {
    if crate::diseno::colina() {
        use crate::tema::{con_piel, Piel};
        let x = LISTA.x + LISTA.w + 5.0;
        con_piel(Piel::Vidrio, || {
            g.rect(r(0.0, 0.0, x, h), cuerpo(0xFFFFFFFF));
            g.grad(r(x, 0.0, w - x, h), cuerpo(0xFFDCEBFF), cuerpo(0xFFC2D9FA));
            g.rect(r(x, 50.0, 1.0, h), 0xFF9DC0F0);
            crate::diseno::titulo(g, r(0.0, 0.0, w, 50.0));
            crate::diseno::titulo(g, r(0.0, h - 46.0, w, 46.0));
            g.grad_h(r(0.0, 49.0, w, 2.0), 0xFFFFB54A, 0x00FFB54A);
            g.emblema(28.0, 25.0, 34.0, true);
            let t = crate::diseno::tiempo();
            g.texto_v(&crate::diseno::saludo(), r(54.0, if t.is_empty() { 4.0 } else { -3.0 }, w - 70.0, 42.0), 17.0, 0xFFFFFFFF, true, Al::Izq);
            if !t.is_empty() { g.texto_v(&t, r(54.0, 25.0, w - 70.0, 20.0), 12.0, 0xFFE4F2FF, false, Al::Izq); }
            // Tsuno acompaña desde el rincón libre
            if let Some(i) = crate::anime::de_colina() { let y = h - 48.0; g.encajar(&i, r(x + (w - x) / 2.0 - 32.0, y - 74.0, 64.0, 74.0)); }
            let b = r(LISTA.x - 1.0, h - 36.0, LISTA.w + 2.0, 26.0);
            g.redondo(b, 13.0, 0xFFFFFFFF, 0xFFF2F7FF);
            g.borde(b, 13.0, 0xFF0F3F9A);
        });
        return;
    }
    g.grad(r(0.0, 0.0, w, h), vid(0x98245080), vid(0xB0071628));
    g.halo(r(-140.0, -160.0, 480.0, 380.0), 0x702FA6F0);
    g.halo(r(w - 260.0, h - 260.0, 420.0, 400.0), 0x5030D8C0);
    g.grad(r(0.0, 0.0, w, 30.0), 0x40FFFFFF, 0x04FFFFFF);
    g.emblema(28.0, 27.0, 34.0, true);
    g.texto_v(&std::env::var("USERNAME").unwrap_or_default(), r(52.0, 6.0, 200.0, 42.0), 19.0, 0xFFFFFFFF, false, Al::Izq);
    let marco = r(LISTA.x - 1.0, LISTA.y - 6.0, LISTA.w + 2.0, LISTA.h + 12.0);
    g.redondo(marco, 10.0, vid(0xA8081A30), vid(0xA8050F1E));
    g.borde(marco, 10.0, 0x44CBEBFF);
    let b = r(LISTA.x - 1.0, h - 36.0, LISTA.w + 2.0, 26.0);
    g.redondo(b, 13.0, vid(0x96040E1C), vid(0x78102C48));
    g.borde(b, 13.0, 0x70CBEBFF);
}
/// Dibuja los renglones y botones; con `solo`, nada más que esos y resaltados.
fn cosas(e: &E, g: &G, w: f32, h: f32, solo: Option<&[Z]>, z: &mut Vec<(R, Z)>) {
    let va = |q: Z| solo.is_none_or(|s| s.contains(&q));
    let colina = crate::diseno::colina();
    let v = lista(e);
    let d = e.desp.get();
    g.recorte(Some(LISTA));
    let i0 = (d / FILA).max(0.0) as usize;
    for (i, (n, id)) in v.iter().enumerate().skip(i0).take((LISTA.h / FILA) as usize + 2) {
        if !va(Z::App(i)) { continue; }
        let a = r(LISTA.x + 3.0, LISTA.y + i as f32 * FILA - d, LISTA.w - 14.0, FILA);
        if a.y + FILA <= LISTA.y || a.y >= LISTA.y + LISTA.h { continue; }
        let vivo = colina && solo.is_some();
        if vivo { crate::diseno::elegido(g, a); } else if solo.is_some() { g.redondo(a, 7.0, 0x805CC2FF, 0x601B6FAE); }
        let orden = id.starts_with("cmd:");
        let propio: Option<fn(&G, f32, f32)> = match id.as_str() { "cmd:calculadora" => Some(crate::calculadora::icono), "cmd:bloc" => Some(crate::bloc::icono), "cmd:buscar" => Some(crate::buscador::icono), "cmd:musica" => Some(crate::musica::icono), "cmd:cuidado" => Some(crate::cuidado::icono), _ => None };
        if let Some(f) = propio { crate::tema::con_piel(crate::tema::Piel::Vidrio, || f(g, a.x + 6.0, a.y + 4.0)); }
        else if orden || id.starts_with("calc:") {
            let q = r(a.x + 7.0, a.y + 5.0, 20.0, 20.0);
            g.elipse(q, 0xFF7FC4EE, 0xFF145A92);
            g.elipse(r(q.x + 3.0, q.y + 1.0, 14.0, 8.0), 0xA0FFFFFF, 0x08FFFFFF);
            g.texto_v(if orden { "›" } else { "=" }, r(q.x, q.y - 1.0, 20.0, 20.0), 14.0, 0xFFFFFFFF, true, Al::Cen);
        } else {
            let px = (24.0 * g.s) as i32;
            match imagenes::pedir(e.h.get(), format!("inicio:{px}:{id}"), id.into(), px, imagenes::Tipo::Icono) {
                Some(ic) => { g.encajar(&ic, r(a.x + 5.0, a.y + 3.0, 24.0, 24.0)); }
                None => g.redondo(r(a.x + 9.0, a.y + 7.0, 16.0, 16.0), 4.0, 0x40CBEBFF, 0x202E8FD0),
            }
        }
        let cuenta = !orden && id.starts_with("calc:");
        crate::tema::con_piel(if vivo { crate::tema::Piel::Vidrio } else { crate::tema::piel() }, || g.texto_v(n, r(a.x + 34.0, a.y, a.w - 36.0, FILA), if cuenta { 15.0 } else { 13.0 }, 0xFFFFFFFF, cuenta, Al::Izq));
        let (y0, y1) = (a.y.max(LISTA.y), (a.y + FILA).min(LISTA.y + LISTA.h));
        z.push((r(a.x, y0, a.w, y1 - y0), Z::App(i)));
    }
    let f = e.filtro.borrow();
    if solo.is_none() && v.is_empty() { g.texto_v(if !f.is_empty() { "Sin resultados" } else { "Cargando…" }, r(LISTA.x, LISTA.y, LISTA.w, 40.0), 13.0, 0xFFA9CBE2, false, Al::Cen); }
    g.recorte(None);
    if solo.is_none() {
        let alto = v.len() as f32 * FILA;
        let max = alto - LISTA.h;
        if max > 0.0 {
            let l = (LISTA.h * LISTA.h / alto).max(24.0);
            g.redondo(r(LISTA.x + LISTA.w - 8.0, LISTA.y + (LISTA.h - l) * d / max, 5.0, l), 2.5, 0xA08FD8FF, 0x80519BC8);
        }
        let b = r(LISTA.x + 9.0, h - 36.0, LISTA.w - 14.0, 26.0);
        if f.is_empty() { g.texto_v("Busca, calcula o escribe >", b, 12.5, 0xFF9CCDEB, false, Al::Izq); } else { g.texto_v(&format!("{f}|"), b, 12.5, 0xFFFFFFFF, false, Al::Izq); }
    }
    // lugares
    let x = LISTA.x + LISTA.w + 10.0;
    let mut y = 56.0;
    for (i, (n, _)) in LUGARES.iter().enumerate() {
        if n.is_empty() { if solo.is_none() { g.rect(r(x + 6.0, y + 6.0, w - x - 18.0, 1.0), 0x60FFFFFF); } y += 13.0; continue; }
        let a = r(x, y, w - x - 8.0, 29.0);
        y += 30.0;
        if !va(Z::Lugar(i)) { continue; }
        if colina {
            use crate::tema::{con_piel, piel, Piel};
            if solo.is_some() { crate::diseno::elegido(g, a); }
            con_piel(Piel::Vidrio, || crate::diseno::icono_menu(g, i, a.x + 6.0, a.y + 4.5));
            con_piel(if solo.is_some() { Piel::Vidrio } else { piel() }, || g.texto_v(n, r(a.x + 32.0, a.y, a.w - 33.0, a.h), 12.5, 0xFFFFFFFF, i < 5, Al::Izq));
        } else {
            if solo.is_some() { g.redondo(a, 7.0, 0x605CC2FF, 0x401B6FAE); }
            g.texto_v(n, r(a.x + 8.0, a.y, a.w - 10.0, a.h), 13.5, 0xFFFFFFFF, i < 5, Al::Izq);
        }
        z.push((a, Z::Lugar(i)));
    }
    let ab = (w - x - 8.0) / 3.0;
    for (i, (n, q)) in [("Apagar", Z::Apagar), ("Reiniciar", Z::Reiniciar), ("Sesión", Z::Sesion)].into_iter().enumerate() {
        if !va(q) { continue; }
        let a = r(x + i as f32 * ab, h - 36.0, ab - 3.0, 26.0);
        let (c1, c2) = if i == 0 { (0xE0F0A080, 0xE0A83F1F) } else { (0x50FFFFFF, 0x20FFFFFF) };
        crate::tema::con_piel(crate::tema::Piel::Vidrio, || {
            g.redondo(a, 13.0, if solo.is_some() { 0xC0FFFFFF } else { c1 }, c2);
            g.borde(a, 13.0, 0x90CBEBFF);
            g.texto_v(n, a, 11.0, 0xFFFFFFFF, true, Al::Cen);
        });
        z.push((a, q));
    }
}
/// La lista filtrada se calcula una vez por búsqueda, no en cada cuadro.
fn lista(e: &E) -> std::rc::Rc<Vec<(String, String)>> {
    let k = (e.filtro.borrow().clone(), APPS.lock().unwrap().len());
    if let Some((q, v)) = &*e.lista.borrow() { if *q == k { return v.clone(); } }
    let v = std::rc::Rc::new(filtradas(e));
    *e.lista.borrow_mut() = Some((k, v.clone()));
    v
}
fn dibujar(e: &E, g: &G, w: f32, h: f32) {
    let n = lista(e).len();
    e.desp.set(e.desp.get().clamp(0.0, (n as f32 * FILA - LISTA.h).max(0.0)));
    let (bits, pw, ph) = g.lienzo();
    let total = (pw * ph) as usize;
    let mut capa = e.capa.borrow_mut();
    let kv = format!("{}|{}|{}|{}", crate::tema::version(), nivel(), g.s, if crate::diseno::colina() { crate::diseno::saludo() + &crate::diseno::tiempo() } else { String::new() });
    let k = format!("{kv}|{}|{n}|{}|{}", e.filtro.borrow(), e.desp.get(), e.iconos.get());
    if capa.as_ref().is_none_or(|c| (c.w, c.h) != (pw, ph)) { *capa = Some(Capa { clave: String::new(), clave_vacia: String::new(), w: pw, h: ph, vacia: vec![0; total], llena: vec![0; total] }); }
    let c = capa.as_mut().unwrap();
    if c.clave_vacia != kv {
        c.vacia.fill(0);
        vacia(&G::en_memoria(c.vacia.as_mut_ptr(), pw, ph, g.s), w, h);
        c.clave_vacia = kv;
    }
    if c.clave != k {
        let mut z = vec![];
        c.llena.copy_from_slice(&c.vacia);
        cosas(e, &G::en_memoria(c.llena.as_mut_ptr(), pw, ph, g.s), w, h, None, &mut z);
        c.clave = k;
        *e.zonas.borrow_mut() = z;
    }
    let o = unsafe { std::slice::from_raw_parts_mut(bits, total) };
    o.copy_from_slice(&c.llena);
    let mut hz: Vec<Z> = e.encima.get().into_iter().collect();
    if !e.filtro.borrow().is_empty() && !hz.contains(&Z::App(e.sel.get())) { hz.push(Z::App(e.sel.get())); }
    if !hz.is_empty() {
        for (a, q) in e.zonas.borrow().iter() {
            if !hz.contains(q) { continue; }
            // el renglón vuelve a quedar vacío antes de dibujarlo resaltado
            let f = |v: f32, m: i32| ((v * g.s) as i32).clamp(0, m) as usize;
            let (x0, x1) = (f(a.x - 1.0, pw), f(a.x + a.w + 1.0, pw));
            for y in f(a.y, ph)..f(a.y + a.h, ph) { let y = y * pw as usize; o[y + x0..y + x1].copy_from_slice(&c.vacia[y + x0..y + x1]); }
        }
        cosas(e, g, w, h, Some(&hz), &mut vec![]);
    }
    let p = e.raton.get();
    if p.0 > -900.0 && crate::efectos::on(crate::efectos::K::Reflejos) { g.reflejo(r(0.0, 0.0, w, h), p.0, p.1, 130.0); }
    if let Some((t, ..)) = e.abre.get() { let t = (t.elapsed().as_secs_f32() - 0.08) / 0.55; if (0.0..1.0).contains(&t) { g.destello(r(1.0, 1.0, w - 2.0, 50.0), t); } }
    g.borde(r(0.0, 0.0, w, h), 8.0, 0x70CBEBFF);
}

/// El menú se guarda primero, para que no salga en la pantalla de apagado.
fn salida(q: crate::apagar::Que) { unsafe { let _ = ShowWindow(ventana(), SW_HIDE); } crate::apagar::abrir(q); }
fn lanzar(id: &str) {
    // explorer.exe abre las apps de la Tienda y las normales, sin heredar permisos nuestros
    if let Some(o) = id.strip_prefix("cmd:") { return orden(o); }
    // el resultado queda copiado, sin puntos de miles para poder pegarlo en una planilla
    if let Some(c) = id.strip_prefix("calc:") { return crate::portapapeles::poner_texto(&c.replace('.', "")); }
    if id.starts_with("shell:") { abrir("explorer.exe", id) } else { abrir(id, "") }
}
fn accion(z: Z) {
    let app = if let Z::App(i) = z { ES.with(|e| lista(e).get(i).cloned()) } else { None };
    cerrar();
    match z {
        Z::App(_) => if let Some(a) = app { lanzar(&a.1) },
        Z::Lugar(i) => match LUGARES[i].1 {
            "salir" => unsafe { PostQuitMessage(0) },
            d => match d.strip_prefix("e:") { Some(d) => crate::explorador::abrir_ventana(Some(d)), None => lanzar(d) },
        },
        Z::Apagar => salida(crate::apagar::Que::Apagar),
        Z::Reiniciar => salida(crate::apagar::Que::Reiniciar),
        Z::Sesion => salida(crate::apagar::Que::Sesion),
    }
}

unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let zona = || ES.with(|e| { let (x, y) = raton(l, escala()); e.zonas.borrow().iter().find(|z| z.0.contiene(x, y)).map(|z| z.1) });
    let rep = || { let _ = InvalidateRect(Some(h), None, false); };
    match m {
        WM_PAINT => {
            #[cfg(feature = "volcar")]
            let t = std::time::Instant::now();
            pintar(h, escala(), |g, a, b| ES.with(|e| dibujar(e, g, a, b)));
            #[cfg(feature = "volcar")]
            crate::transicion::traza(&format!("inicio {}", t.elapsed().as_micros()));
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_ACTIVATE => if w.0 & 0xFFFF == 0 && abierto() {
            ES.with(|e| e.cerrado.set(windows::Win32::System::SystemInformation::GetTickCount64()));
            cerrar();
        },
        WM_TIMER if w.0 == 7 => ES.with(|e| if let Some((t, x, y)) = e.abre.get() {
            let t = t.elapsed().as_secs_f32();
            let k = (1.0 - (t / 0.24).min(1.0)).powi(3);
            let _ = SetWindowPos(h, Some(desde()), x, y + (k * 90.0 * escala()) as i32, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
            rep();
            if t > 0.65 { let _ = KillTimer(Some(h), 7); e.abre.set(None); }
        }),
        WM_MOUSEMOVE => {
            let z = zona();
            let p = raton(l, escala());
            let mueve = ES.with(|e| e.raton.replace(p)) != p && crate::efectos::on(crate::efectos::K::Reflejos);
            if ES.with(|e| e.encima.replace(z)) != z || mueve { seguir_raton(h); rep(); }
        }
        WM_MOUSELEAVE => { ES.with(|e| { e.encima.set(None); e.raton.set((-999.0, 0.0)); }); rep(); }
        WM_MOUSEWHEEL => {
            let d = (w.0 >> 16) as i16 as f32;
            ES.with(|e| {
                let max = (lista(e).len() as f32 * FILA - LISTA.h).max(0.0);
                e.meta.set((e.meta.get() - d / 120.0 * FILA * 3.0).clamp(0.0, max));
            });
            SetTimer(Some(h), 8, 10, None);
        }
        crate::imagenes::WM_IMAGEN => { SetTimer(Some(h), 9, 40, None); }
        WM_APPS => crate::ancla::sanar(),
        WM_TIMER if w.0 == 9 => { let _ = KillTimer(Some(h), 9); ES.with(|e| e.iconos.set(e.iconos.get() + 1)); rep(); }
        // el desplazamiento frena suave
        WM_TIMER if w.0 == 8 => ES.with(|e| {
            let d = e.meta.get() - e.desp.get();
            if d.abs() < 0.6 { e.desp.set(e.meta.get()); let _ = KillTimer(Some(h), 8); } else { e.desp.set(e.desp.get() + d * 0.34); }
            // el renglón bajo el mouse cambia al moverse la lista
            e.encima.set(None);
            rep();
        }),
        WM_LBUTTONUP => if let Some(z) = zona() { accion(z) },
        WM_RBUTTONUP => if let Some(Z::App(i)) = zona() {
            let Some((n, id)) = ES.with(|e| lista(e).get(i).cloned()) else { return LRESULT(0) };
            if id.starts_with("cmd:") || id.starts_with("calc:") { return LRESULT(0); }
            let q = crate::ancla::indice_id(&id);
            match crate::ops::menu_simple(h, &[("Abrir", true), (if q.is_some() { "Desanclar de la barra" } else { "Anclar a la barra" }, true)]) {
                Some(0) => accion(Z::App(i)),
                Some(1) => match q { Some(q) => crate::ancla::sacar(q), None => crate::ancla::anclar_app(&id, &n) },
                _ => {}
            }
        },
        WM_CHAR => {
            ES.with(|e| {
                let mut f = e.filtro.borrow_mut();
                match char::from_u32(w.0 as u32) { Some('\u{8}') => { f.pop(); } Some(c) if !c.is_control() => f.push(c), _ => {} }
                e.sel.set(0);
                e.desp.set(0.0);
                e.meta.set(0.0);
            });
            rep();
        }
        WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) {
            VK_ESCAPE => cerrar(),
            VK_RETURN => { let s = ES.with(|e| e.sel.get()); if ES.with(|e| !e.filtro.borrow().is_empty()) { accion(Z::App(s)); } }
            k @ (VK_UP | VK_DOWN) => {
                ES.with(|e| {
                    let n = lista(e).len();
                    let s = if k == VK_UP { e.sel.get().saturating_sub(1) } else { (e.sel.get() + 1).min(n.saturating_sub(1)) };
                    e.sel.set(s);
                    let y = s as f32 * FILA;
                    if y < e.desp.get() { e.desp.set(y) }
                    if y + FILA > e.desp.get() + LISTA.h { e.desp.set(y + FILA - LISTA.h) }
                    e.meta.set(e.desp.get());
                });
                rep();
            }
            _ => {}
        },
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
