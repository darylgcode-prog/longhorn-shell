//! Configuración propia: lo de Longhorn se cambia aquí mismo y lo de Windows abre su página oficial.
use crate::{alma, anime, barra, campo::Campo, charla, diseno, efectos::{self, K}, escritorio, explorador::vista::{boton_nav, equis, pildora}, fondos, gfx::*, inicio, lateral, medios, renueva, sistema::*, tema};
use std::cell::{Cell, RefCell};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{InvalidateRect, MonitorFromWindow, GetMonitorInfoW, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::System::Power::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const W: f32 = 940.0;
const H: f32 = 640.0;
const TIT: f32 = 36.0;
const NAV: f32 = 46.0;
const LAT: f32 = 218.0;
const PAGINAS: [(&str, u8); 11] = [("Inicio", 0), ("Sistema", 1), ("Red y Bluetooth", 2), ("Personalización", 3), ("Tsuno", 4), ("Aplicaciones", 5), ("Cuentas", 6), ("Hora e idioma", 7), ("Accesibilidad", 8), ("Privacidad y seguridad", 9), ("Actualizaciones", 10)];

#[derive(Clone, Copy)]
enum A {
    /// página de la Configuración de Windows, o un programa
    Abre(&'static str),
    Hace(fn()),
    Alterna(fn() -> bool, fn(bool)),
    Efecto(K),
    Desliza(fn() -> Option<f32>, fn(f32)),
    Elige(fn() -> usize, fn(usize), &'static [&'static str]),
    Temas,
    Nada,
}
#[derive(Clone)]
struct C { t: String, d: String, i: u8, a: A }
fn c(t: &str, d: &str, i: u8, a: A) -> C { C { t: t.into(), d: d.into(), i, a } }
fn seccion(t: &str) -> C { c(t, "", 99, A::Nada) }

#[derive(Clone, Copy, PartialEq, Debug)]
enum Z { Mover, Cerrar, Minimizar, Atras, Buscar, Pagina(usize), Tarjeta(usize), Opcion(usize, usize), Tira(usize), Windows }
#[derive(Default)]
struct E { h: Cell<HWND>, p: Cell<usize>, antes: RefCell<Vec<usize>>, q: RefCell<Campo>, busca: Cell<bool>, z: RefCell<Vec<(R, Z)>>, sobre: Cell<Option<Z>>, desp: Cell<f32>, alto: Cell<f32>, v: RefCell<Vec<C>>, tira: Cell<Option<(usize, R)>>, fondo: RefCell<Guardado>, equipo: RefCell<Vec<(String, String)>>, mini: RefCell<Option<(u32, Pix)>> }
thread_local! { static ES: E = E::default(); }
fn rep() { ES.with(|e| if !e.h.get().is_invalid() { unsafe { let _ = InvalidateRect(Some(e.h.get()), None, false); } }) }

// ---------- contenido ----------
fn lateral_n() -> usize { match lateral::modo() { lateral::Modo::Fija => 0, lateral::Modo::Auto => 1, lateral::Modo::Nunca => 2 } }
fn lateral_p(n: usize) { lateral::poner([lateral::Modo::Fija, lateral::Modo::Auto, lateral::Modo::Nunca][n.min(2)]) }
fn vidrio_n() -> usize { nivel() as usize }
fn vidrio_p(n: usize) { poner_nivel(n as u8); tema::renovar(); }
fn vol() -> Option<f32> { medios::volumen().map(|v| v.0) }
fn guarda_ciudad() { crate::entrada::pedir("Tu ciudad", "Por ejemplo, Caldera", "", |t| if !t.trim().is_empty() { crate::clima::ciudad(&t) }) }
fn guarda_nombre() { crate::entrada::pedir("¿Cómo te llama Tsuno?", "Tu nombre", &alma::ver().nombre, |t| { alma::con(|a| a.nombre = t.trim().chars().take(30).collect()); alma::guardar_alma(); rep(); }) }

fn pagina(p: usize) -> Vec<C> {
    use A::*;
    let ms = |t: &str, d: &str, i: u8, u: &'static str| c(t, d, i, Abre(u));
    match p {
        0 => vec![
            seccion("Lo más usado"),
            c("Diseño", "Longhorn o Colina, el XP moderno", 3, Elige(diseno::cual, |n| diseno::elegir(n), &["Longhorn", "Colina"])),
            c("Volumen", "Del parlante o los audífonos en uso", 11, Desliza(vol, medios::poner_volumen)),
            ms("Wi-Fi", "Redes y contraseña", 2, "ms-settings:network-wifi"),
            ms("Pantalla", "Tamaño, brillo y monitores", 12, "ms-settings:display"),
            ms("Aplicaciones instaladas", "Ver y desinstalar programas", 5, "ms-settings:appsfeatures"),
            c("Fondo de pantalla", "Los tuyos o de internet", 13, Hace(fondos::abrir_ventana)),
        ],
        1 => vec![
            seccion("Sonido y pantalla"),
            c("Volumen", "Del parlante o los audífonos en uso", 11, Desliza(vol, medios::poner_volumen)),
            c("Brillo", "En portátiles y algunos monitores", 12, Desliza(medios::brillo, |x| medios::poner_brillo(Some(x)))),
            ms("Pantalla", "Tamaño, resolución y varios monitores", 12, "ms-settings:display"),
            ms("Sonido", "Salidas, micrófono y volumen por programa", 11, "ms-settings:sound"),
            ms("Notificaciones", "Qué programas avisan", 14, "ms-settings:notifications"),
            seccion("Equipo"),
            ms("Energía y batería", "Suspensión y ahorro", 15, "ms-settings:powersleep"),
            ms("Almacenamiento", "Qué ocupa espacio y limpieza de Windows", 16, "ms-settings:storagesense"),
            c("Administrador de tareas", "Qué está usando el equipo", 1, Abre("taskmgr.exe")),
            c("Modo juego", "Quita efectos y barras mientras juegas", 17, Alterna(juego_a_mano, barra::modo_juego)),
            c("Panel de control clásico", "El de toda la vida", 1, Abre("control.exe")),
        ],
        2 => vec![
            seccion("Conexiones"),
            ms("Wi-Fi", "Redes y contraseña", 2, "ms-settings:network-wifi"),
            ms("Bluetooth y dispositivos", "Audífonos, mouse, celular", 18, "ms-settings:bluetooth"),
            ms("Cable de red", "Ethernet", 2, "ms-settings:network-ethernet"),
            ms("Zona con cobertura", "Compartir internet con otros", 2, "ms-settings:network-mobilehotspot"),
            ms("VPN", "Conexiones privadas", 9, "ms-settings:network-vpn"),
            seccion("Dispositivos"),
            ms("Impresoras y escáneres", "Agregar o quitar", 19, "ms-settings:printers"),
            ms("Mouse", "Velocidad y botones", 20, "ms-settings:mousetouchpad"),
            ms("Panel táctil", "Gestos del trackpad", 20, "ms-settings:devices-touchpad"),
        ],
        3 => vec![
            seccion("Aspecto"),
            c("Diseño", "Cambia todo de una vez", 3, Elige(diseno::cual, |n| diseno::elegir(n), &["Longhorn", "Colina"])),
            c("Color", "Toca uno, o automático según el fondo", 3, Temas),
            c("Fondo de pantalla", "Los tuyos o de internet", 13, Hace(fondos::abrir_ventana)),
            c("Vidrio", "Cuánto se ve lo que hay detrás", 12, Elige(vidrio_n, vidrio_p, &["Poco", "Medio", "Mucho"])),
            c("Modo anime", "Pétalos y colores de Tsuno", 4, Alterna(anime::activo, anime::activar)),
            c("Pintar los títulos de los programas", "Con el color del diseño, donde el programa lo permite", 21, Alterna(quiere_titulos, poner_titulos)),
            seccion("Barra y escritorio"),
            c("Barra lateral", "Reloj, clima, notas y discos", 21, Elige(lateral_n, lateral_p, &["Siempre", "Al borde", "Nunca"])),
            c("Escritorio Longhorn", "Iconos y widgets propios", 13, Alterna(escritorio::activo, escritorio::elegir)),
            c("Ocultar los iconos del escritorio", "Los archivos siguen ahí", 13, Alterna(escritorio::ocultos, escritorio::ocultar_iconos)),
            c("Abrir las carpetas con Longhorn", "En vez del Explorador de Windows", 16, Alterna(quiere_carpetas, |s| { guardar("carpetas.txt", if s { "1" } else { "0" }); carpetas(s) })),
            c("Iniciar con Windows", "Longhorn parte solo al encender", 15, Alterna(inicio_auto, elegir_inicio)),
            c("Clima", "Elegir la ciudad", 7, Hace(guarda_ciudad)),
            seccion("Movimiento y sonidos"),
            c(nombre_ef(K::Aurora), "Se mueve detrás de los iconos", 13, Efecto(K::Aurora)),
            c(nombre_ef(K::Vistas), "", 21, Efecto(K::Vistas)),
            c(nombre_ef(K::Reflejos), "", 3, Efecto(K::Reflejos)),
            c(nombre_ef(K::Cascada), "", 21, Efecto(K::Cascada)),
            c(nombre_ef(K::Sonidos), "Al abrir, cerrar y avisar", 11, Efecto(K::Sonidos)),
            c(nombre_ef(K::Arranque), "", 15, Efecto(K::Arranque)),
        ],
        4 => vec![
            seccion("Tsuno"),
            c("Conversar", "Órdenes, recordatorios y charla", 4, Hace(|| charla::abrir_charla(0))),
            c("Cómo está y qué recuerda", "Su ánimo, sus regalos y lo que le has contado", 4, Hace(|| charla::abrir_charla(1))),
            c("Conectar una IA", "Opcional: Ollama gratis, o Claude con tu clave", 4, Hace(|| charla::abrir_charla(2))),
            c("Cómo te llama", "", 6, Hace(guarda_nombre)),
            c(nombre_ef(K::Paseo), "", 4, Efecto(K::Paseo)),
            c(nombre_ef(K::Voz), "Soniditos, no palabras", 11, Efecto(K::Voz)),
        ],
        5 => vec![
            seccion("Programas"),
            ms("Aplicaciones instaladas", "Ver y desinstalar", 5, "ms-settings:appsfeatures"),
            ms("Programas predeterminados", "Con qué se abre cada archivo", 5, "ms-settings:defaultapps"),
            ms("Inicio automático", "Qué programas parten con Windows", 15, "ms-settings:startupapps"),
            ms("Características opcionales", "Partes de Windows que se agregan o quitan", 5, "ms-settings:optionalfeatures"),
        ],
        6 => vec![
            seccion("Tu cuenta"),
            ms("Tu información", "Foto y datos", 6, "ms-settings:yourinfo"),
            ms("Opciones de inicio de sesión", "PIN, huella y contraseña", 9, "ms-settings:signinoptions"),
            ms("Otros usuarios", "Familia y otras personas", 6, "ms-settings:otherusers"),
            ms("Copia de seguridad", "Qué se guarda en la nube", 16, "ms-settings:backup"),
        ],
        7 => vec![
            seccion("Hora e idioma"),
            ms("Fecha y hora", "Zona horaria", 7, "ms-settings:dateandtime"),
            ms("Idioma y región", "Idiomas y formatos", 7, "ms-settings:regionlanguage"),
            ms("Escritura", "Teclado y correcciones", 20, "ms-settings:typing"),
        ],
        8 => vec![
            seccion("Ver, oír y usar"),
            ms("Tamaño del texto", "Letras más grandes", 8, "ms-settings:easeofaccess-display"),
            ms("Lupa", "Agranda la pantalla", 8, "ms-settings:easeofaccess-magnifier"),
            ms("Narrador", "Lee la pantalla en voz alta", 11, "ms-settings:easeofaccess-narrator"),
            ms("Contraste", "Temas de alto contraste", 8, "ms-settings:easeofaccess-highcontrast"),
            ms("Efectos visuales", "Animaciones y transparencia de Windows", 8, "ms-settings:easeofaccess-visualeffects"),
            ms("Teclado", "Teclas especiales y en pantalla", 20, "ms-settings:easeofaccess-keyboard"),
        ],
        9 => vec![
            seccion("Seguridad"),
            ms("Seguridad de Windows", "Antivirus y firewall", 9, "ms-settings:windowsdefender"),
            ms("Buscar mi dispositivo", "Por si se pierde", 9, "ms-settings:findmydevice"),
            seccion("Permisos"),
            ms("Ubicación", "Qué programas la usan", 9, "ms-settings:privacy-location"),
            ms("Cámara", "Qué programas la usan", 9, "ms-settings:privacy-webcam"),
            ms("Micrófono", "Qué programas lo usan", 11, "ms-settings:privacy-microphone"),
            ms("Diagnóstico", "Datos que se envían a Microsoft", 9, "ms-settings:privacy-feedback"),
        ],
        _ => vec![
            seccion("Longhorn"),
            C { t: format!("Longhorn {}", env!("CARGO_PKG_VERSION")), d: match renueva::hay() { Some(v) => format!("Hay una nueva: la {}. Clic para instalarla", v.numero), None => "Buscar una versión nueva".into() }, i: 10, a: Hace(|| if renueva::hay().is_some() { renueva::actualizar() } else { renueva::buscar_ahora() }) },
            c(nombre_ef(K::Avisos), "Tsuno te cuenta cuando sale", 14, Efecto(K::Avisos)),
            seccion("Windows"),
            ms("Windows Update", "Buscar e instalar actualizaciones", 10, "ms-settings:windowsupdate"),
            ms("Historial", "Qué se instaló", 10, "ms-settings:windowsupdate-history"),
            ms("Recuperación", "Restablecer el equipo", 9, "ms-settings:recovery"),
            ms("Acerca de", "Nombre y datos del equipo", 1, "ms-settings:about"),
        ],
    }
}
fn nombre_ef(k: K) -> &'static str { efectos::TODOS.iter().find(|t| t.0 == k).map_or("", |t| t.2) }
/// Lo que se ve ahora: la página, o lo encontrado en todas.
fn contenido(e: &E) -> Vec<C> {
    let q = e.q.borrow().texto();
    let q = inicio::llano(q.trim());
    if q.is_empty() { return pagina(e.p.get()); }
    let mut o: Vec<C> = vec![];
    for (p, (n, _)) in PAGINAS.iter().enumerate().skip(1) {
        for x in pagina(p) {
            if x.i == 99 || o.iter().any(|y| y.t == x.t) { continue; }
            let t = inicio::llano(&format!("{} {} {n}", x.t, x.d));
            if q.split_whitespace().all(|w| t.contains(w)) { o.push(x); }
        }
    }
    o.insert(0, seccion(if o.is_empty() { "No encontré nada con ese nombre" } else { "Encontrado" }));
    o
}
fn valor(k: PCWSTR, n: PCWSTR) -> String {
    let mut b = [0u16; 256];
    let mut t = size_of_val(&b) as u32;
    if unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, k, n, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as *mut _), Some(&mut t)) }.is_err() { return String::new(); }
    String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]).trim().into()
}
fn datos() -> Vec<(String, String)> {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe { let _ = GlobalMemoryStatusEx(&mut m); }
    let w = w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
    let mut v = vec![
        ("Procesador".into(), valor(w!("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0"), w!("ProcessorNameString"))),
        ("Memoria".into(), format!("{:.0} GB", m.ullTotalPhys as f64 / 1073741824.0)),
        ("Windows".into(), format!("versión {} ({})", valor(w, w!("DisplayVersion")), valor(w, w!("CurrentBuildNumber")))),
    ];
    let mut p = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut p).is_ok() } && p.BatteryFlag & 128 == 0 && p.BatteryLifePercent <= 100 { v.push(("Batería".into(), format!("{}%{}", p.BatteryLifePercent, if p.ACLineStatus == 1 { ", cargando" } else { "" }))); }
    v.retain(|x: &(String, String)| !x.1.is_empty() && !x.1.contains("versión  ("));
    v
}

// ---------- ventana ----------
pub fn abrir_config(p: usize) {
    ES.with(|e| unsafe {
        let mut h = e.h.get();
        e.p.set(p.min(PAGINAS.len() - 1));
        e.desp.set(0.0);
        e.q.borrow_mut().poner("");
        *e.equipo.borrow_mut() = datos();
        if !IsWindow(Some(h)).as_bool() {
            clase(w!("LonghornConfig"), Some(wp));
            let s = escala();
            let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromWindow(barra::hwnd(), MONITOR_DEFAULTTOPRIMARY), &mut m);
            let a = m.rcWork;
            let (w, t) = (((W * s) as i32).min(a.right - a.left - 16), ((H * s) as i32).min(a.bottom - a.top - 16));
            let Ok(n) = CreateWindowExW(WS_EX_APPWINDOW, w!("LonghornConfig"), w!("Configuración"), WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU, a.left + (a.right - a.left - w) / 2, a.top + (a.bottom - a.top - t) / 2, w, t, None, None, None, None) else { return };
            acrilico(n);
            redondear(n);
            if let Ok(i) = LoadIconW(Some(windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap_or_default().into()), PCWSTR(1 as _)) { SendMessageW(n, WM_SETICON, Some(WPARAM(1)), Some(LPARAM(i.0 as isize))); }
            e.h.set(n);
            h = n;
        }
        let _ = ShowWindow(h, if IsIconic(h).as_bool() { SW_RESTORE } else { SW_SHOW });
        if !SetForegroundWindow(h).as_bool() || GetForegroundWindow() != h { teclas(&[VIRTUAL_KEY(0xE8)]); let _ = SetForegroundWindow(h); }
        SetTimer(Some(h), 1, 1000, None);
        rep();
    });
}
fn ir(p: usize) { ES.with(|e| { if e.p.get() != p || !e.q.borrow().vacio() { let mut a = e.antes.borrow_mut(); a.push(e.p.get()); if a.len() > 30 { a.remove(0); } } e.p.set(p); e.q.borrow_mut().poner(""); e.busca.set(false); e.desp.set(0.0); }); rep(); }
fn hacer(i: usize) {
    let Some(x) = ES.with(|e| e.v.borrow().get(i).cloned()) else { return };
    match x.a {
        A::Abre(u) => if u.starts_with("ms-") { abrir("explorer.exe", u) } else { abrir(u, "") },
        A::Hace(f) => f(),
        A::Alterna(f, g) => g(!f()),
        A::Efecto(k) => efectos::poner(k, !efectos::on(k)),
        _ => {}
    }
    rep();
}
fn deslizar(i: usize, a: R, x: f32) { if let Some(A::Desliza(_, g)) = ES.with(|e| e.v.borrow().get(i).map(|c| c.a)) { g(((x - a.x) / a.w).clamp(0.0, 1.0)); rep(); } }

// ---------- dibujo ----------
/// Iconos propios, 22 x 22.
fn icono(g: &G, k: u8, x: f32, y: f32) {
    let o = 0xFFFFFFFF;
    let az = (0xFF7CCBFF, 0xFF1D6FD0);
    let ve = (0xFF8BDD68, 0xFF2A8A28);
    let na = (0xFFFFCB6A, 0xFFE07A1C);
    let gr = (0xFFE3EBF5, 0xFF8197B2);
    match k {
        0 => { g.poligono(&[(x + 1.0, y + 11.5), (x + 11.0, y + 2.0), (x + 21.0, y + 11.5)], 0xFFE0552C); g.redondo(r(x + 4.0, y + 10.5, 14.0, 10.0), 1.5, 0xFFFFF6E4, 0xFFF0D6A8); g.rect(r(x + 9.0, y + 14.0, 4.0, 6.5), 0xFF8A5A2C); }
        1 | 12 => { g.redondo(r(x + 1.0, y + 2.0, 20.0, 14.0), 2.5, gr.0, gr.1); g.redondo(r(x + 2.8, y + 3.8, 16.4, 10.2), 1.0, az.0, az.1); g.redondo(r(x + 6.0, y + 17.5, 10.0, 2.8), 1.3, gr.0, gr.1); if k == 12 { g.elipse(r(x + 7.5, y + 5.5, 7.0, 7.0), 0xFFFFF0A0, 0xFFFFC22E); } }
        2 => { for q in 0..3 { let d = 5.0 + q as f32 * 5.0; g.curva([x + 11.0 - d * 0.75, y + 17.0 - d * 0.75, x + 11.0 - d * 0.3, y + 17.0 - d * 1.15, x + 11.0 + d * 0.3, y + 17.0 - d * 1.15, x + 11.0 + d * 0.75, y + 17.0 - d * 0.75], az.1, 2.6); } g.elipse(r(x + 8.8, y + 15.0, 4.4, 4.4), az.0, az.1); }
        3 => { g.girar(x + 11.0, y + 11.0, 40.0, |g| { g.redondo(r(x + 9.0, y - 1.0, 4.0, 12.0), 2.0, 0xFFFFC76A, 0xFFC97E1C); g.rect(r(x + 8.5, y + 10.0, 5.0, 3.0), 0xFFB9C8DA); g.poligono(&[(x + 8.0, y + 13.0), (x + 14.0, y + 13.0), (x + 12.5, y + 21.0), (x + 10.0, y + 22.0)], 0xFF3FA535); }); }
        4 => { g.elipse(r(x + 2.0, y + 3.0, 18.0, 17.0), 0xFFB9A8FF, 0xFF6A5AD0); g.elipse(r(x + 5.0, y + 8.0, 12.0, 10.5), 0xFFFFF0E4, 0xFFFFDDC8); g.elipse(r(x + 7.2, y + 11.5, 2.4, 3.2), 0xFF5A3A20, 0xFF5A3A20); g.elipse(r(x + 12.4, y + 11.5, 2.4, 3.2), 0xFF5A3A20, 0xFF5A3A20); g.curva([x + 4.0, y + 6.0, x + 2.0, y + 5.0, x + 1.0, y + 3.0, x + 2.5, y + 0.8], 0xFFE8C98A, 2.4); g.curva([x + 18.0, y + 6.0, x + 20.0, y + 5.0, x + 21.0, y + 3.0, x + 19.5, y + 0.8], 0xFFE8C98A, 2.4); }
        5 => { for (q, (a, b)) in [az, ve, na, (0xFFF7906E, 0xFFC83414)].into_iter().enumerate() { g.redondo(r(x + 2.0 + (q % 2) as f32 * 9.5, y + 2.0 + (q / 2) as f32 * 9.5, 8.5, 8.5), 2.2, a, b); } }
        6 => { g.elipse(r(x + 6.5, y + 1.5, 9.0, 9.0), 0xFFFFE2C8, 0xFFE0A878); g.redondo(r(x + 3.0, y + 12.0, 16.0, 9.0), 4.5, ve.0, ve.1); }
        7 => { g.elipse(r(x + 1.5, y + 1.5, 19.0, 19.0), o, 0xFFD3E2F5); g.aro(r(x + 1.5, y + 1.5, 19.0, 19.0), az.1, 1.8); g.linea(x + 11.0, y + 11.0, x + 11.0, y + 5.5, 0xFF24405F, 1.7); g.linea(x + 11.0, y + 11.0, x + 15.0, y + 13.0, 0xFF24405F, 1.7); }
        8 => { g.elipse(r(x + 1.5, y + 1.5, 19.0, 19.0), az.0, az.1); g.elipse(r(x + 9.2, y + 4.3, 3.6, 3.6), o, o); g.linea(x + 6.0, y + 9.6, x + 16.0, y + 9.6, o, 1.8); g.linea(x + 11.0, y + 9.6, x + 11.0, y + 13.2, o, 2.4); g.linea(x + 11.0, y + 13.0, x + 8.2, y + 17.6, o, 1.8); g.linea(x + 11.0, y + 13.0, x + 13.8, y + 17.6, o, 1.8); }
        9 => { g.poligono(&[(x + 11.0, y + 1.0), (x + 19.5, y + 4.0), (x + 18.8, y + 12.0), (x + 11.0, y + 21.0), (x + 3.2, y + 12.0), (x + 2.5, y + 4.0)], 0xFF2C6FD0); g.poligono(&[(x + 11.0, y + 1.0), (x + 19.5, y + 4.0), (x + 18.8, y + 12.0), (x + 11.0, y + 21.0)], 0xFF57A8F5); g.linea(x + 7.2, y + 10.0, x + 10.2, y + 13.0, o, 2.0); g.linea(x + 10.2, y + 13.0, x + 15.2, y + 7.2, o, 2.0); }
        10 => { g.elipse(r(x + 1.5, y + 1.5, 19.0, 19.0), ve.0, ve.1); g.curva([x + 6.0, y + 12.0, x + 6.0, y + 5.0, x + 14.0, y + 4.0, x + 15.6, y + 9.0], o, 2.0); g.poligono(&[(x + 12.6, y + 8.6), (x + 18.2, y + 8.0), (x + 15.8, y + 12.8)], o); g.linea(x + 7.5, y + 15.5, x + 13.0, y + 16.0, o, 2.0); }
        11 => { g.poligono(&[(x + 2.0, y + 8.0), (x + 6.0, y + 8.0), (x + 11.5, y + 3.0), (x + 11.5, y + 19.0), (x + 6.0, y + 14.0), (x + 2.0, y + 14.0)], 0xFF5F7894); g.curva([x + 14.0, y + 7.5, x + 16.0, y + 9.5, x + 16.0, y + 12.5, x + 14.0, y + 14.5], az.1, 1.9); g.curva([x + 16.5, y + 5.0, x + 20.5, y + 8.5, x + 20.5, y + 13.5, x + 16.5, y + 17.0], az.1, 1.9); }
        13 => { g.redondo(r(x + 1.0, y + 3.0, 20.0, 16.0), 2.0, o, 0xFFDCE8F6); g.grad(r(x + 2.8, y + 4.8, 16.4, 12.4), 0xFF4C97EE, 0xFFBFE4FF); g.poligono(&[(x + 2.8, y + 17.2), (x + 2.8, y + 14.0), (x + 8.5, y + 10.5), (x + 19.2, y + 15.0), (x + 19.2, y + 17.2)], 0xFF4CB23A); g.elipse(r(x + 13.5, y + 6.2, 3.6, 3.6), 0xFFFFF0A0, 0xFFFFC22E); }
        14 => { g.elipse(r(x + 9.0, y + 1.0, 4.0, 4.0), na.0, na.1); g.redondo(r(x + 5.0, y + 3.0, 12.0, 14.0), 5.5, na.0, na.1); g.redondo(r(x + 2.5, y + 14.0, 17.0, 3.6), 1.8, na.0, na.1); g.elipse(r(x + 8.8, y + 17.0, 4.4, 4.4), na.0, na.1); }
        15 => { g.elipse(r(x + 1.5, y + 1.5, 19.0, 19.0), ve.0, ve.1); g.curva([x + 7.5, y + 7.0, x + 3.0, y + 12.0, x + 7.0, y + 17.5, x + 11.0, y + 17.0], o, 2.0); g.curva([x + 14.5, y + 7.0, x + 19.0, y + 12.0, x + 15.0, y + 17.5, x + 11.0, y + 17.0], o, 2.0); g.linea(x + 11.0, y + 4.8, x + 11.0, y + 10.5, o, 2.2); }
        16 => { barra::carpeta_icono(g, x + 1.0, y + 1.0, 20.0); }
        17 => { g.redondo(r(x + 1.0, y + 6.0, 20.0, 11.5), 5.5, 0xFF8FA2C0, 0xFF44597A); g.linea(x + 4.5, y + 11.5, x + 9.0, y + 11.5, o, 1.8); g.linea(x + 6.75, y + 9.2, x + 6.75, y + 13.8, o, 1.8); g.elipse(r(x + 13.0, y + 11.5, 3.0, 3.0), 0xFFFF8A6A, 0xFFE0442A); g.elipse(r(x + 16.0, y + 8.5, 3.0, 3.0), ve.0, ve.1); }
        18 => { g.redondo(r(x + 5.0, y + 1.0, 12.0, 20.0), 6.0, az.0, az.1); for (a, b, d, e) in [(11.0, 4.5, 11.0, 17.5), (11.0, 4.5, 14.2, 7.7), (14.2, 7.7, 7.8, 14.0), (11.0, 17.5, 14.2, 14.3), (14.2, 14.3, 7.8, 8.0)] { g.linea(x + a, y + b, x + d, y + e, o, 1.4); } }
        19 => { g.rect(r(x + 5.5, y + 2.0, 11.0, 7.0), o); g.redondo(r(x + 1.5, y + 7.5, 19.0, 9.0), 2.5, gr.0, gr.1); g.rect(r(x + 5.5, y + 13.0, 11.0, 7.0), o); g.linea(x + 7.5, y + 15.5, x + 14.5, y + 15.5, 0xFF8197B2, 1.2); g.linea(x + 7.5, y + 17.7, x + 12.5, y + 17.7, 0xFF8197B2, 1.2); }
        20 => { g.redondo(r(x + 5.0, y + 1.5, 12.0, 19.0), 6.0, o, 0xFFB9C8DA); g.borde(r(x + 5.0, y + 1.5, 12.0, 19.0), 6.0, 0xFF6C84A4); g.linea(x + 11.0, y + 2.0, x + 11.0, y + 9.0, 0xFF6C84A4, 1.2); g.linea(x + 5.5, y + 9.0, x + 16.5, y + 9.0, 0xFF6C84A4, 1.2); }
        _ => { g.redondo(r(x + 1.0, y + 3.0, 20.0, 16.0), 2.5, o, 0xFFDCE8FA); g.redondo(r(x + 1.0, y + 3.0, 20.0, 5.5), 2.0, 0xFF4A9BF8, 0xFF1D55CC); g.elipse(r(x + 16.5, y + 4.4, 2.6, 2.6), 0xFFFF9A7A, 0xFFD23A18); }
    }
}
fn flecha(g: &G, x: f32, y: f32, viva: bool) { boton_nav(g, x, y, 22.0, true, viva, true); }
fn llave(g: &G, a: R, si: bool) {
    tema::con_piel(tema::Piel::Vidrio, || {
        let colina = diseno::colina();
        let (c1, c2) = if si { (0xFF2C7FE0, 0xFF5DB4FF) } else if colina { (0xFF9FB2CA, 0xFFC6D4E6) } else { (0xA0020812, 0x90304A68) };
        g.redondo(a, a.h / 2.0, c1, c2);
        g.borde(a, a.h / 2.0, if colina { 0x805A7CB0 } else { 0x90CBEBFF });
        let d = a.h - 5.0;
        g.elipse(r(if si { a.x + a.w - d - 2.5 } else { a.x + 2.5 }, a.y + 2.5, d, d), 0xFFFFFFFF, 0xFFC9D8EA);
    });
}
fn dibujar(e: &E, g: &G, w: f32, h: f32) {
    let colina = diseno::colina();
    let vidrio = |f: &mut dyn FnMut()| tema::con_piel(tema::Piel::Vidrio, || f());
    g.guardado(&e.fondo, clave_fondo(), |g| {
        if colina {
            tema::con_piel(tema::Piel::Vidrio, || {
                g.grad(r(0.0, 0.0, w, h), 0xFFDCE8FB, 0xFFC4D8F7);
                g.grad(r(LAT, TIT + NAV, w - LAT, h - TIT - NAV), 0xFF6F9CF0, 0xFF4F7FE0);
                g.halo(r(w - 420.0, TIT, 520.0, 320.0), 0x60BFE0FF);
                diseno::titulo(g, r(0.0, 0.0, w, TIT));
                g.grad(r(0.0, TIT, w, NAV), 0xFFFAFCFF, 0xFFDDE8F8);
                g.rect(r(0.0, TIT + NAV - 1.0, w, 1.0), 0xFF9DBDEA);
                for i in 0..3 { let d = i as f32; g.borde(r(d, d, w - 2.0 * d, h - 2.0 * d), 8.0 - d, 0xFF2466DC); }
            });
        } else {
            g.grad(r(0.0, 0.0, w, h), vid(0xB0245080), vid(0xD0071628));
            g.halo(r(-140.0, -180.0, 560.0, 440.0), 0x702FA6F0);
            g.halo(r(w - 340.0, h - 320.0, 520.0, 460.0), 0x5030D8C0);
            g.grad(r(0.0, 0.0, w, TIT), 0x40FFFFFF, 0x06FFFFFF);
            g.rect(r(LAT, TIT + NAV, 1.0, h), 0x30CBEBFF);
            g.borde(r(0.0, 0.0, w, h), 8.0, 0x90CBEBFF);
        }
    });
    let sobre = e.sobre.get();
    let mut z = vec![(r(0.0, 0.0, w, TIT), Z::Mover)];
    // título y botones
    vidrio(&mut || {
        icono(g, 1, 10.0, 7.0);
        g.texto_v("Configuración", r(38.0, 0.0, 300.0, TIT), 13.5, 0xFFFFFFFF, true, Al::Izq);
        for (i, q) in [Z::Cerrar, Z::Minimizar].into_iter().enumerate() {
            let a = r(w - 42.0 - i as f32 * 34.0, 0.0, 34.0, TIT);
            let s = sobre == Some(q);
            if colina { diseno::boton_ventana(g, a, i == 0, s); } else if s { g.redondo(r(a.x + 2.0, 6.0, 30.0, 24.0), 6.0, if i == 0 { 0xF0F08A70 } else { 0x70FFFFFF }, if i == 0 { 0xF0A8351A } else { 0x30FFFFFF }); }
            if i == 0 { equis(g, a.x + 17.0, 18.0, 4.3, 0xFFFFFFFF, 1.8); } else { g.linea(a.x + 12.5, 22.0, a.x + 21.5, 22.0, 0xFFFFFFFF, 1.8); }
        }
    });
    z.push((r(w - 42.0, 0.0, 34.0, TIT), Z::Cerrar));
    z.push((r(w - 76.0, 0.0, 34.0, TIT), Z::Minimizar));
    // navegación
    let hay = !e.antes.borrow().is_empty();
    boton_nav(g, 26.0, TIT + NAV / 2.0, 28.0, false, sobre == Some(Z::Atras), hay);
    if hay { z.push((r(10.0, TIT + 6.0, 34.0, 34.0), Z::Atras)); }
    let b = r(w - 262.0, TIT + 9.0, 248.0, 28.0);
    let ruta = r(50.0, TIT + 9.0, b.x - 60.0, 28.0);
    let caja = |a: R, viva: bool| if colina { vidrio(&mut || { g.redondo(a, 6.0, 0xFFFFFFFF, 0xFFFFFFFF); g.borde(a, 6.0, if viva { 0xFF2C7CE8 } else { 0xFF9DBDEA }); }) } else { g.redondo(a, 14.0, 0xA0020812, 0x800A2038); g.borde(a, 14.0, if viva { 0xF08FD8FF } else { 0x70CBEBFF }); };
    caja(ruta, false);
    caja(b, e.busca.get());
    let buscando = !e.q.borrow().vacio();
    let p = e.p.get();
    let n = if buscando { "Búsqueda" } else { PAGINAS[p].0 };
    tema::con_piel(tema::Piel::Vidrio, || icono(g, if buscando { 1 } else { PAGINAS[p].1 }, ruta.x + 6.0, ruta.y + 3.0));
    g.texto_v(&if p == 0 && !buscando { "Configuración".into() } else { format!("Configuración   ›   {n}") }, r(ruta.x + 36.0, ruta.y, ruta.w - 44.0, 28.0), 13.0, 0xFFFFFFFF, false, Al::Izq);
    e.q.borrow().dibujar(g, r(b.x + 12.0, b.y + 1.0, b.w - 20.0, 26.0), 13.0, e.busca.get(), "Buscar un ajuste…");
    z.push((b, Z::Buscar));
    // columna de páginas
    let y0 = TIT + NAV + 10.0;
    let cuenta = r(10.0, y0, LAT - 20.0, 58.0);
    vidrio(&mut || {
        if colina { diseno::titulo(g, cuenta); g.borde(cuenta, 4.0, 0xFF1D55CC); } else { g.redondo(cuenta, 10.0, 0x50FFFFFF, 0x18FFFFFF); g.borde(cuenta, 10.0, 0x50CBEBFF); }
        if let Some(i) = anime::imagen(anime::Pose::Feliz, (46.0 * g.s) as i32) { g.encajar(&i, r(cuenta.x + 6.0, cuenta.y + 4.0, 44.0, 50.0)); }
        let a = alma::ver();
        let n = if a.nombre.is_empty() { std::env::var("USERNAME").unwrap_or_default() } else { a.nombre };
        g.texto_v(&n, r(cuenta.x + 56.0, cuenta.y + 9.0, cuenta.w - 62.0, 22.0), 14.5, 0xFFFFFFFF, true, Al::Izq);
        g.texto_v(&std::env::var("COMPUTERNAME").unwrap_or_default(), r(cuenta.x + 56.0, cuenta.y + 29.0, cuenta.w - 62.0, 18.0), 11.5, 0xFFDDEEFF, false, Al::Izq);
    });
    let paso = ((h - y0 - 68.0 - 44.0) / PAGINAS.len() as f32).min(36.0);
    if colina { let a = r(10.0, y0 + 62.0, LAT - 20.0, paso * PAGINAS.len() as f32 + 8.0); vidrio(&mut || { g.redondo(a, 5.0, 0xFFFFFFFF, 0xFFEAF1FC); g.borde(a, 5.0, 0xFFB4CCF0); }); }
    for (i, (t, k)) in PAGINAS.iter().enumerate() {
        let a = r(14.0, y0 + 66.0 + i as f32 * paso, LAT - 28.0, paso - 2.0);
        let (m, s) = (i == p && !buscando, sobre == Some(Z::Pagina(i)));
        if m { if colina { diseno::elegido(g, a); } else { g.redondo(a, 7.0, 0x805CC2FF, 0x601B6FAE); g.borde(a, 7.0, 0x80B5E6FF); } } else if s { g.redondo(a, 7.0, 0x505CC2FF, 0x301B6FAE); }
        tema::con_piel(tema::Piel::Vidrio, || icono(g, *k, a.x + 7.0, a.y + (a.h - 22.0) / 2.0));
        tema::con_piel(if m { tema::Piel::Vidrio } else { tema::piel() }, || g.texto_v(t, r(a.x + 37.0, a.y, a.w - 40.0, a.h), 13.0, 0xFFFFFFFF, m, Al::Izq));
        z.push((a, Z::Pagina(i)));
    }
    let a = r(10.0, h - 38.0, LAT - 20.0, 28.0);
    pildora(g, a, 14.0, sobre == Some(Z::Windows));
    g.texto_v("Abrir la de Windows", a, 12.0, 0xFFFFFFFF, false, Al::Cen);
    z.push((a, Z::Windows));
    // tarjetas
    let v = contenido(e);
    let area = r(LAT + 1.0, TIT + NAV, w - LAT - 4.0, h - TIT - NAV - 3.0);
    let (x0, an) = (LAT + 18.0, w - LAT - 42.0);
    g.recorte(Some(area));
    let mut y = area.y + 14.0 - e.desp.get();
    if p == 0 && !buscando { y = portada(e, g, x0, y, an, colina); }
    for (i, c) in v.iter().enumerate() {
        if c.i == 99 {
            vidrio(&mut || g.texto_v(&c.t, r(x0 + 2.0, y + if i == 0 { 0.0 } else { 8.0 }, an, 26.0), 16.0, 0xFFFFFFFF, true, Al::Izq));
            y += if i == 0 { 32.0 } else { 40.0 };
            continue;
        }
        let a = r(x0, y, an, 50.0);
        y += 56.0;
        if a.y > area.y + area.h || a.y + a.h < area.y { continue; }
        let s = matches!(sobre, Some(Z::Tarjeta(k) | Z::Opcion(k, _) | Z::Tira(k)) if k == i);
        if colina { vidrio(&mut || { g.redondo(r(a.x + 1.0, a.y + 2.0, a.w, a.h), 6.0, 0x40102C70, 0x40102C70); g.redondo(a, 6.0, 0xFFFFFFFF, if s { 0xFFD4E6FF } else { 0xFFE6EFFC }); g.borde(a, 6.0, if s { 0xFF5C9CF4 } else { 0xFFF6FAFF }); }); }
        else { g.redondo(a, 9.0, if s { 0x50FFFFFF } else { 0x2CFFFFFF }, if s { 0x245CC2FF } else { 0x10FFFFFF }); g.borde(a, 9.0, if s { 0xA0B5E6FF } else { 0x40CBEBFF }); }
        tema::con_piel(tema::Piel::Vidrio, || icono(g, c.i, a.x + 14.0, a.y + 14.0));
        let clic = r(a.x, a.y.max(area.y), a.w, (a.y + a.h).min(area.y + area.h) - a.y.max(area.y));
        z.push((clic, Z::Tarjeta(i)));
        // lo que se maneja, a la derecha
        let der = a.x + a.w - 14.0;
        let ocupa = match c.a {
            A::Alterna(..) | A::Efecto(_) => { let si = match c.a { A::Alterna(f, _) => f(), A::Efecto(k) => efectos::on(k), _ => false }; llave(g, r(der - 44.0, a.y + 14.0, 44.0, 22.0), si); g.texto_v(if si { "Sí" } else { "No" }, r(der - 82.0, a.y, 30.0, a.h), 12.0, 0xFFC9E6F8, false, Al::Der); 90.0 }
            A::Desliza(f, _) => match f() {
                Some(x) => {
                    let t = r(der - 226.0, a.y + 22.0, 180.0, 6.0);
                    if colina { vidrio(&mut || g.redondo(t, 3.0, 0xFFB4C8E6, 0xFFD3E0F2)); } else { g.redondo(t, 3.0, 0xA0020812, 0x90305070); }
                    g.redondo(r(t.x, t.y, (t.w * x).max(6.0), 6.0), 3.0, 0xFF8FD8FF, 0xFF2C9AE0);
                    vidrio(&mut || { let q = r(t.x + t.w * x - 8.0, t.y - 5.0, 16.0, 16.0); g.elipse(q, 0xFFFFFFFF, 0xFFBFD6F2); g.aro(q, 0xFF3C7FD8, 1.3); });
                    g.texto_v(&format!("{:.0}%", x * 100.0), r(der - 40.0, a.y, 40.0, a.h), 12.5, 0xFFFFFFFF, true, Al::Der);
                    z.push((r(t.x - 8.0, a.y + 6.0, t.w + 16.0, 38.0), Z::Tira(i)));
                    240.0
                }
                None => { g.texto_v("No disponible aquí", r(der - 150.0, a.y, 150.0, a.h), 12.0, 0xFFA9CBE2, false, Al::Der); 160.0 }
            },
            A::Elige(f, _, o) => {
                let m = f();
                let l: Vec<f32> = o.iter().map(|t| g.ancho(t, 12.5, true) + 24.0).collect();
                let mut x = der - l.iter().sum::<f32>();
                let t = der - x;
                for (k, n) in o.iter().enumerate() {
                    let q = r(x, a.y + 11.0, l[k] - 4.0, 28.0);
                    if k == m && colina { diseno::elegido(g, q); } else { pildora(g, q, if colina { 6.0 } else { 14.0 }, k == m || sobre == Some(Z::Opcion(i, k))); }
                    tema::con_piel(if k == m { tema::Piel::Vidrio } else { tema::piel() }, || g.texto_v(n, q, 12.5, 0xFFFFFFFF, k == m, Al::Cen));
                    z.push((q, Z::Opcion(i, k)));
                    x += l[k];
                }
                t + 10.0
            }
            A::Temas => {
                let el = tema::elegido();
                let mut x = der - tema::TEMAS.len() as f32 * 25.0;
                let auto = r(x - 62.0, a.y + 12.0, 54.0, 26.0);
                pildora(g, auto, 13.0, tema::es_auto() || sobre == Some(Z::Opcion(i, 100)));
                g.texto_v("Auto", auto, 12.0, 0xFFFFFFFF, tema::es_auto(), Al::Cen);
                z.push((auto, Z::Opcion(i, 100)));
                for (k, (_, p)) in tema::TEMAS.iter().enumerate() {
                    let q = r(x + 2.0, a.y + 15.0, 20.0, 20.0);
                    let (c1, c2) = (tema::traducir(0xFF9FD8F8, *p), tema::traducir(0xFF1D6FB8, *p));
                    tema::crudo(|| { g.elipse(q, c1, c2); g.aro(r(q.x - 1.0, q.y - 1.0, 22.0, 22.0), if el == Some(k) { if colina { 0xFF14305C } else { 0xFFFFFFFF } } else { 0x60FFFFFF }, if el == Some(k) { 2.2 } else { 1.0 }); });
                    z.push((q, Z::Opcion(i, k)));
                    x += 25.0;
                }
                tema::TEMAS.len() as f32 * 25.0 + 74.0
            }
            A::Nada => 0.0,
            _ => { flecha(g, der - 11.0, a.y + 25.0, s); 34.0 }
        };
        let q = r(a.x + 48.0, a.y, a.w - 62.0 - ocupa, a.h);
        if c.d.is_empty() { g.texto_v(&c.t, q, 14.0, 0xFFFFFFFF, true, Al::Izq); }
        else { g.texto_v(&c.t, r(q.x, a.y + 6.0, q.w, 21.0), 14.0, 0xFFFFFFFF, true, Al::Izq); g.texto_v(&c.d, r(q.x, a.y + 25.0, q.w, 18.0), 12.0, 0xFFC9E6F8, false, Al::Izq); }
    }
    g.recorte(None);
    let total = y + e.desp.get() - area.y + 10.0;
    e.alto.set((total - area.h).max(0.0));
    if e.desp.get() > e.alto.get() { e.desp.set(e.alto.get()); }
    if e.alto.get() > 0.0 {
        let l = (area.h * area.h / total).max(40.0);
        let q = r(w - 13.0, area.y + 4.0 + (area.h - l - 8.0) * e.desp.get() / e.alto.get(), 6.0, l);
        vidrio(&mut || g.redondo(q, 3.0, 0xC0FFFFFF, 0x90C9E2FF));
    }
    *e.v.borrow_mut() = v;
    // lo recortado por arriba no debe quitarle el clic a la barra de navegación
    z.retain(|x| x.0.h > 0.0);
    for x in z.iter_mut() { if matches!(x.1, Z::Opcion(..) | Z::Tira(_)) && x.0.y < area.y { x.0 = r(-9.0, -9.0, 0.0, 0.0); } }
    *e.z.borrow_mut() = z;
}
/// Arriba del Inicio: el fondo actual, el nombre del equipo y sus datos.
fn portada(e: &E, g: &G, x: f32, y: f32, an: f32, colina: bool) -> f32 {
    let a = r(x, y, an, 132.0);
    tema::con_piel(tema::Piel::Vidrio, || {
        g.redondo(a, 9.0, if colina { 0x60FFFFFF } else { 0x34FFFFFF }, 0x18FFFFFF);
        g.borde(a, 9.0, 0x90FFFFFF);
        let f = r(a.x + 12.0, a.y + 12.0, 192.0, 108.0);
        let (pw, ph) = ((f.w * g.s) as i32, (f.h * g.s) as i32);
        let k = tema::version();
        let mut m = e.mini.borrow_mut();
        if m.as_ref().is_none_or(|x| x.0 != k) { *m = Some((k, fondos::miniatura_actual(pw, ph).unwrap_or_else(|| pix_fondo(pw, ph)))); }
        if let Some((_, i)) = m.as_ref() { g.imagen(i, f); }
        g.borde(f, 2.0, 0xFFFFFFFF);
        g.texto_v(&std::env::var("COMPUTERNAME").unwrap_or("Este equipo".into()), r(f.x + f.w + 18.0, a.y + 10.0, an - 236.0, 28.0), 18.0, 0xFFFFFFFF, true, Al::Izq);
        for (i, (n, v)) in e.equipo.borrow().iter().enumerate() {
            let y = a.y + 40.0 + i as f32 * 21.0;
            g.texto_v(n, r(f.x + f.w + 18.0, y, 80.0, 20.0), 12.0, 0xFFF4FAFF, false, Al::Izq);
            g.texto_v(v, r(f.x + f.w + 96.0, y, an - 318.0, 20.0), 12.5, 0xFFFFFFFF, true, Al::Izq);
        }
    });
    y + 146.0
}
unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let zona = || ES.with(|e| { let (x, y) = raton(l, escala()); e.z.borrow().iter().rev().find(|z| z.0.contiene(x, y)).copied() });
    match m {
        WM_PAINT => pintar(h, escala(), |g, w, a| ES.with(|e| dibujar(e, g, w, a))),
        WM_ERASEBKGND => return LRESULT(1),
        // el volumen y los interruptores pueden cambiar por fuera
        WM_TIMER => if !IsIconic(h).as_bool() && IsWindowVisible(h).as_bool() { rep(); },
        WM_MOUSEMOVE => {
            let (x, _) = raton(l, escala());
            if let Some((i, a)) = ES.with(|e| e.tira.get()) { deslizar(i, a, x); return LRESULT(0); }
            let z = zona().map(|z| z.1);
            if ES.with(|e| e.sobre.replace(z)) != z { seguir_raton(h); rep(); }
        }
        WM_MOUSELEAVE => { ES.with(|e| e.sobre.set(None)); rep(); }
        WM_LBUTTONDOWN => match zona() {
            Some((_, Z::Mover)) => { let _ = ReleaseCapture(); SendMessageW(h, WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), Some(LPARAM(0))); }
            Some((a, Z::Tira(i))) => { let a = r(a.x + 8.0, a.y, a.w - 16.0, a.h); ES.with(|e| e.tira.set(Some((i, a)))); SetCapture(h); deslizar(i, a, raton(l, escala()).0); }
            q => { ES.with(|e| e.busca.set(matches!(q, Some((_, Z::Buscar))))); rep(); }
        },
        WM_CAPTURECHANGED => ES.with(|e| e.tira.set(None)),
        WM_LBUTTONUP => {
            if ES.with(|e| e.tira.take()).is_some() { let _ = ReleaseCapture(); return LRESULT(0); }
            match zona().map(|z| z.1) {
                Some(Z::Cerrar) => { let _ = DestroyWindow(h); }
                Some(Z::Minimizar) => { let _ = ShowWindow(h, SW_MINIMIZE); }
                Some(Z::Atras) => { if let Some(p) = ES.with(|e| e.antes.borrow_mut().pop()) { ES.with(|e| { e.p.set(p); e.desp.set(0.0); e.q.borrow_mut().poner(""); }); rep(); } }
                Some(Z::Pagina(p)) => ir(p),
                Some(Z::Windows) => abrir("explorer.exe", "ms-settings:"),
                Some(Z::Opcion(i, k)) => { match ES.with(|e| e.v.borrow().get(i).map(|c| c.a)) { Some(A::Elige(_, g, _)) => g(k), Some(A::Temas) => tema::elegir(if k == 100 { None } else { Some(k) }), _ => {} } rep(); }
                Some(Z::Tarjeta(i)) => hacer(i),
                _ => {}
            }
        }
        WM_MOUSEWHEEL => { let d = (w.0 >> 16) as i16 as f32 / 120.0 * 62.0; ES.with(|e| e.desp.set((e.desp.get() - d).clamp(0.0, e.alto.get()))); rep(); }
        WM_XBUTTONUP => { if let Some(p) = ES.with(|e| e.antes.borrow_mut().pop()) { ES.with(|e| { e.p.set(p); e.desp.set(0.0); }); rep(); } }
        // escribir en cualquier parte busca
        WM_CHAR => { if let Some(c) = char::from_u32(w.0 as u32) { ES.with(|e| if e.q.borrow_mut().caracter(c) { e.busca.set(true); e.desp.set(0.0); }); rep(); } }
        WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) {
            VK_ESCAPE => if ES.with(|e| e.q.borrow().vacio()) { let _ = DestroyWindow(h); } else { ES.with(|e| { e.q.borrow_mut().poner(""); e.busca.set(false); }); rep(); },
            VK_NEXT | VK_PRIOR => { let d = if w.0 as u16 == VK_NEXT.0 { 380.0 } else { -380.0 }; ES.with(|e| e.desp.set((e.desp.get() + d).clamp(0.0, e.alto.get()))); rep(); }
            k => { ES.with(|e| e.q.borrow_mut().tecla(k, GetKeyState(VK_CONTROL.0 as i32) < 0, GetKeyState(VK_SHIFT.0 as i32) < 0)); rep(); }
        },
        WM_CLOSE => { let _ = DestroyWindow(h); }
        WM_DESTROY => { let _ = KillTimer(Some(h), 1); ES.with(|e| { e.h.set(HWND::default()); e.antes.borrow_mut().clear(); *e.mini.borrow_mut() = None; }); }
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
