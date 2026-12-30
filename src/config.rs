//! Configuración propia: lo de Longhorn se cambia aquí mismo y lo de Windows abre su página oficial.
use crate::{ajustes, alma, anime, barra, campo::Campo, charla, cuidado, diseno, efectos::{self, K}, escritorio, explorador::vista::{boton_nav, borde_max, equis, pildora, punto}, fondos, gfx::*, imagenes, inicio, lateral, medios, partes::{self, Parte, TODO}, renueva, sistema::*, tema, windows11};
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

const W: f32 = 1040.0;
const H: f32 = 720.0;
const TIT: f32 = 36.0;
const NAV: f32 = 46.0;
const LAT: f32 = 218.0;
/// Más ancho que esto, los controles quedan demasiado lejos de su nombre.
const ANCHO: f32 = 900.0;
pub const ESTILOS: usize = 3;
const PAGINAS: [(&str, u8); 14] = [("Inicio", 0), ("Sistema", 1), ("Red y Bluetooth", 2), ("Estilos", 3), ("Escritorio y barra", 13), ("Movimiento y sonidos", 11), ("Mascota", 4), ("Aspecto de Windows", 21), ("Aplicaciones", 5), ("Cuentas", 6), ("Hora e idioma", 7), ("Accesibilidad", 8), ("Privacidad y seguridad", 9), ("Actualizaciones", 10)];
/// Páginas que cuelgan de otra: (nombre, icono, de cuál). Se numeran a continuación de las principales.
const SUB: [(&str, u8, usize); 8] = [("Sonido", 11, 1), ("Pantalla", 12, 1), ("Wi-Fi", 2, 2), ("Aplicaciones instaladas", 5, 8), ("Cuidado del equipo", 9, 1), ("Limpieza", 16, 1), ("Programas al encender", 15, 1), ("Energía", 15, 1)];
pub const SONIDO: usize = PAGINAS.len();
pub const PANTALLA: usize = SONIDO + 1;
pub const WIFI: usize = SONIDO + 2;
pub const PROGRAMAS: usize = SONIDO + 3;
pub const CUIDADO: usize = SONIDO + 4;
const LIMPIEZA: usize = SONIDO + 5;
const ARRANQUE: usize = SONIDO + 6;
const ENERGIA: usize = SONIDO + 7;
/// (nombre, icono, página principal a la que pertenece)
fn pag(p: usize) -> (&'static str, u8, usize) { match p.checked_sub(PAGINAS.len()) { Some(k) => SUB[k.min(SUB.len() - 1)], None => (PAGINAS[p].0, PAGINAS[p].1, p) } }
static CUALES: [&str; 4] = ["Pantalla 1", "Pantalla 2", "Pantalla 3", "Pantalla 4"];

/// Lo que se ajusta con un deslizador en el editor de estilos.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Q { Tono, Tono2, Viveza, Vidrio, Esquinas, Tam }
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
    /// escritorio en miniatura: se toca una parte para editarla
    Maqueta,
    Partes,
    Rango(Q),
    Acento,
    /// un estilo guardado
    Estilo(usize),
    /// como `Hace`, para una fila de una lista: recibe su número
    HaceN(fn(usize), usize),
    /// una de varias que se excluyen: la que está puesta lleva una marca
    Marca(fn(usize) -> bool, fn(usize), usize),
    DeslizaN(fn(usize) -> Option<f32>, fn(usize, f32), usize),
    /// un botón a la derecha, con el texto que toque en cada momento
    Boton(fn(usize) -> &'static str, fn(usize), usize),
    /// como `Alterna`, para una fila de una lista: el segundo la da vuelta
    AlternaN(fn(usize) -> bool, fn(usize), usize),
    /// solo informa: una barra con cuánto va de 0 a 1, en rojo si hay que fijarse
    Nivel(f32, bool),
    Nada,
}
impl A { fn alto(self) -> f32 { match self { A::Maqueta => 236.0, A::Partes => 82.0, _ => 54.0 } } }
#[derive(Clone)]
struct C { t: String, d: String, i: u8, a: A }
fn c(t: &str, d: &str, i: u8, a: A) -> C { C { t: t.into(), d: d.into(), i, a } }
fn seccion(t: &str) -> C { c(t, "", 99, A::Nada) }

#[derive(Clone, Copy, PartialEq, Debug)]
enum Z { Mover, Cerrar, Minimizar, Maximizar, Deshacer, Fabrica, Guardar, Parte(usize), Atras, Buscar, Pagina(usize), Tarjeta(usize), Opcion(usize, usize), Tira(usize), Windows }
#[derive(Default)]
struct E { h: Cell<HWND>, p: Cell<usize>, antes: RefCell<Vec<usize>>, q: RefCell<Campo>, busca: Cell<bool>, z: RefCell<Vec<(R, Z)>>, sobre: Cell<Option<Z>>, desp: Cell<f32>, alto: Cell<f32>, v: RefCell<Vec<C>>, tira: Cell<Option<(usize, R)>>, fondo: RefCell<Guardado>, equipo: RefCell<Vec<(String, String)>>, mini: RefCell<Option<(u32, Pix)>>, /** parte que se edita */ sel: Cell<usize>, /** estilo que espera confirmación para borrarse */ borra: Cell<Option<usize>> }
thread_local! { static ES: E = E { sel: Cell::new(TODO), ..Default::default() }; }
fn rep() { ES.with(|e| if !e.h.get().is_invalid() { unsafe { let _ = InvalidateRect(Some(e.h.get()), None, false); } }) }

// ---------- contenido ----------
fn lateral_n() -> usize { match lateral::modo() { lateral::Modo::Fija => 0, lateral::Modo::Auto => 1, lateral::Modo::Nunca => 2 } }
fn lateral_p(n: usize) { lateral::poner([lateral::Modo::Fija, lateral::Modo::Auto, lateral::Modo::Nunca][n.min(2)]) }
// ---------- editor de estilos ----------
fn sel() -> usize { ES.with(|e| e.sel.get()) }
fn editar(f: impl FnOnce(&mut Parte)) { let i = sel(); let mut p = partes::ver(i); f(&mut p); partes::poner(i, p); }
fn diseno_n() -> usize { if sel() == TODO { diseno::general() } else { partes::ver(sel()).diseno.map_or(0, |d| d as usize + 1) } }
fn diseno_p(n: usize) { partes::anotar(); if sel() == TODO { diseno::elegir(n) } else { editar(|p| p.diseno = n.checked_sub(1).map(|n| n as u8)) } }
/// En las partes, la primera opción es heredar.
fn letra_n() -> usize { let l = partes::ver(sel()).letra; if sel() == TODO { l.unwrap_or(0) as usize } else { l.map_or(0, |l| l as usize + 1) } }
fn letra_p(n: usize) { partes::anotar(); let t = sel() == TODO; editar(|p| p.letra = if t { Some(n as u8) } else { n.checked_sub(1).map(|n| n as u8) }) }
fn paleta() -> tema::Paleta { partes::ver(sel()).color.unwrap_or_else(tema::vigente) }
fn poner_paleta(q: tema::Paleta) { if sel() == TODO { tema::poner_propia(q) } else { editar(|p| p.color = Some(q)) } }
/// Valor de 0 a 1, cómo se escribe, y si es propio de la parte.
fn rango(q: Q) -> (f32, String, bool) {
    let (p, d, c) = (partes::ver(sel()), partes::de(sel()), paleta());
    let (x, t, si) = match q {
        Q::Tono => (c.h1.rem_euclid(360.0) / 360.0, format!("{:.0}°", c.h1.rem_euclid(360.0)), p.color.is_some()),
        Q::Tono2 => (c.h2.rem_euclid(360.0) / 360.0, format!("{:.0}°", c.h2.rem_euclid(360.0)), p.color.is_some()),
        Q::Viveza => (c.s, format!("{:.0}%", c.s * 100.0), p.color.is_some()),
        Q::Vidrio => (d.vidrio, format!("{:.0}%", d.vidrio * 100.0), p.vidrio.is_some()),
        Q::Esquinas => (d.esquinas / 2.0, format!("{:.0}%", d.esquinas * 100.0), p.esquinas.is_some()),
        Q::Tam => ((d.tam - 0.85) / 0.3, format!("{:.0}%", d.tam * 100.0), p.tam.is_some()),
    };
    (x.clamp(0.0, 1.0), t, si && sel() != TODO)
}
fn poner_rango(q: Q, x: f32) {
    let mut c = paleta();
    match q {
        Q::Tono => { let d = c.h2 - c.h1; c.h1 = (x * 360.0).min(359.0).round(); c.h2 = (c.h1 + d).rem_euclid(360.0); poner_paleta(c) }
        Q::Tono2 => { c.h2 = (x * 360.0).min(359.0).round(); poner_paleta(c) }
        Q::Viveza => { c.s = (x * 100.0).round() / 100.0; poner_paleta(c) }
        Q::Vidrio => editar(|p| p.vidrio = Some((x * 100.0).round() as u8)),
        Q::Esquinas => editar(|p| p.esquinas = Some((x * 20.0).round() as u8 * 10)),
        Q::Tam => editar(|p| p.tam = Some(85 + (x * 6.0).round() as u8 * 5)),
    }
}
fn heredar(q: Q) { partes::anotar(); editar(|p| match q { Q::Tono | Q::Tono2 | Q::Viveza => p.color = None, Q::Vidrio => p.vidrio = None, Q::Esquinas => p.esquinas = None, Q::Tam => p.tam = None }); }
fn color_actual() -> u32 { tema::traducir(0xFF1D6FB8, paleta()) }
fn pide_color() {
    crate::entrada::pedir("Color exacto", "Por ejemplo, #2C7CE8", &format!("#{:06X}", color_actual() & 0xFF_FFFF), |t| {
        let t = t.trim().trim_start_matches('#');
        if t.len() == 6 { if let Ok(c) = u32::from_str_radix(t, 16) { partes::anotar(); poner_paleta(tema::paleta_de(0xFF00_0000 | c)); rep(); } }
    });
}
fn pide_nombre() { crate::entrada::pedir("Guardar este estilo", "Un nombre", &format!("Mi estilo {}", partes::estilos().len() + 1), |t| { partes::guardar_estilo(&t); rep(); }); }
fn acento_nuestro() { windows11::poner_acento(windows11::color_nuestro()); }
fn vol() -> Option<f32> { medios::volumen().map(|v| v.0) }
fn guarda_ciudad() { crate::entrada::pedir("Tu ciudad", "Por ejemplo, Caldera", "", |t| if !t.trim().is_empty() { crate::clima::ciudad(&t) }) }
fn guarda_nombre() { crate::entrada::pedir(&format!("¿Cómo te llama {}?", anime::nombre()), "Tu nombre", &alma::ver().nombre, |t| { alma::con(|a| a.nombre = t.trim().chars().take(30).collect()); alma::guardar_alma(); rep(); }) }

fn pagina(p: usize) -> Vec<C> {
    use A::*;
    let ms = |t: &str, d: &str, i: u8, u: &'static str| c(t, d, i, Abre(u));
    match p {
        0 => vec![
            seccion("Lo más usado"),
            c("Diseño", "Longhorn o Colina, el XP moderno", 3, Elige(diseno::general, |n| { partes::anotar(); diseno::elegir(n) }, &["Longhorn", "Colina"])),
            c("Volumen", "Del parlante o los audífonos en uso", 11, Desliza(vol, medios::poner_volumen)),
            c("Wi-Fi", "Redes a la vista y conexión", 2, HaceN(ir, WIFI)),
            c("Pantalla", "Resolución, brillo y varias pantallas", 12, HaceN(ir, PANTALLA)),
            c("Aplicaciones instaladas", "Ver y desinstalar programas", 5, HaceN(ir, PROGRAMAS)),
            c("Cuidado del equipo", "Espacio, limpieza, programas al encender y energía", 9, HaceN(ir, CUIDADO)),
            c("Editor de estilos", "Diseño, colores, transparencia y letra de cada parte", 3, Hace(|| ir(ESTILOS))),
            c("Fondo de pantalla", "Los tuyos o de internet", 13, Hace(fondos::abrir_ventana)),
        ],
        1 => vec![
            seccion("Sonido y pantalla"),
            c("Volumen", "Del parlante o los audífonos en uso", 11, Desliza(vol, medios::poner_volumen)),
            c("Brillo", "En portátiles y algunos monitores", 12, Desliza(medios::brillo, |x| medios::poner_brillo(Some(x)))),
            c("Pantalla", "Resolución, frecuencia y varias pantallas", 12, HaceN(ir, PANTALLA)),
            c("Sonido", "Salidas, micrófono y volumen por programa", 11, HaceN(ir, SONIDO)),
            ms("Notificaciones", "Qué programas avisan", 14, "ms-settings:notifications"),
            seccion("Equipo"),
            c("Cuidado del equipo", "Espacio, limpieza, programas al encender y energía", 9, HaceN(ir, CUIDADO)),
            ms("Energía y batería", "Suspensión y ahorro", 15, "ms-settings:powersleep"),
            ms("Almacenamiento", "Qué ocupa espacio y limpieza de Windows", 16, "ms-settings:storagesense"),
            c("Administrador de tareas", "Qué está usando el equipo", 1, Abre("taskmgr.exe")),
            c("Modo juego", "Quita efectos y barras mientras juegas", 17, Alterna(juego_a_mano, barra::modo_juego)),
            c("Panel de control clásico", "El de toda la vida", 1, Abre("control.exe")),
        ],
        2 => vec![
            seccion("Conexiones"),
            c("Wi-Fi", "Redes a la vista y conexión", 2, HaceN(ir, WIFI)),
            ms("Bluetooth y dispositivos", "Audífonos, mouse, celular", 18, "ms-settings:bluetooth"),
            ms("Cable de red", "Ethernet", 2, "ms-settings:network-ethernet"),
            ms("Zona con cobertura", "Compartir internet con otros", 2, "ms-settings:network-mobilehotspot"),
            ms("VPN", "Conexiones privadas", 9, "ms-settings:network-vpn"),
            seccion("Dispositivos"),
            ms("Impresoras y escáneres", "Agregar o quitar", 19, "ms-settings:printers"),
            ms("Mouse", "Velocidad y botones", 20, "ms-settings:mousetouchpad"),
            ms("Panel táctil", "Gestos del trackpad", 20, "ms-settings:devices-touchpad"),
        ],
        3 => {
            let todo = sel() == TODO;
            let mut v = vec![
                seccion("Estilo"),
                c("", "", 98, Maqueta),
                c("", "", 98, Partes),
                c("Estilos listos", "Los tres de XP y el vidrio de Longhorn", 3, Elige(partes::listo, partes::usar_listo, &["Luna", "Oliva", "Plateado", "Longhorn"])),
                C { t: if todo { "Todo Longhorn".into() } else { partes::PARTES[sel()].1.into() }, d: String::new(), i: 99, a: Nada },
            ];
            // el visor siempre es oscuro, para que las fotos se vean bien
            if sel() != 7 { v.push(c("Diseño", if todo { "También cambia el fondo de pantalla" } else { "Vidrio oscuro o XP moderno" }, 21, Elige(diseno_n, diseno_p, if todo { &["Longhorn", "Colina"] } else { &["Heredar", "Longhorn", "Colina"] }))); }
            v.extend([
                c("Transparencia", "Cuánto se ve lo que hay detrás", 23, Rango(Q::Vidrio)),
                c("Esquinas", "De rectas a muy redondas", 24, Rango(Q::Esquinas)),
                seccion("Color"),
                c("Color", if todo { "Uno listo, o automático según el fondo" } else { "Uno listo, o el mismo de todo" }, 3, Temas),
                c("Tono", "El color principal", 25, Rango(Q::Tono)),
                c("Segundo tono", "Luces y aurora", 26, Rango(Q::Tono2)),
                c("Viveza", "De gris a intenso", 27, Rango(Q::Viveza)),
                C { t: "Color exacto".into(), d: format!("Con su código. Ahora: #{:06X}", color_actual() & 0xFF_FFFF), i: 28, a: Hace(pide_color) },
                seccion("Letra"),
                c("Tipo de letra", "La de todos los textos", 22, Elige(letra_n, letra_p, if todo { &["Segoe UI", "Tahoma", "Trebuchet", "Verdana", "Calibri"] } else { &["Heredar", "Segoe UI", "Tahoma", "Trebuchet", "Verdana", "Calibri"] })),
                c("Tamaño", "Entre 85% y 115%", 29, Rango(Q::Tam)),
                seccion("Mis estilos"),
            ]);
            v.extend(partes::estilos().into_iter().enumerate().map(|(i, n)| C { t: n, d: "Diseño, colores y todas las partes".into(), i: 3, a: Estilo(i) }));
            v.push(c("Guardar el estilo actual", "Para volver a él cuando quieras", 16, Hace(pide_nombre)));
            v
        }
        4 => vec![
            seccion("Escritorio"),
            c("Fondo de pantalla", "Los tuyos o de internet", 13, Hace(fondos::abrir_ventana)),
            c("Escritorio Longhorn", "Iconos y widgets propios", 13, Alterna(escritorio::activo, escritorio::elegir)),
            c("Ocultar los iconos del escritorio", "Los archivos siguen ahí", 13, Alterna(escritorio::ocultos, escritorio::ocultar_iconos)),
            c("Modo anime", "Pétalos, fondo y colores de sakura", 4, Alterna(anime::activo, anime::activar)),
            seccion("Barra"),
            c("Barra lateral", "Reloj, clima, notas y discos", 21, Elige(lateral_n, lateral_p, &["Siempre", "Al borde", "Nunca"])),
            c("Clima", "Elegir la ciudad", 7, Hace(guarda_ciudad)),
            seccion("Integración con Windows"),
            c("Abrir las carpetas con Longhorn", "En vez del Explorador de Windows", 16, Alterna(quiere_carpetas, |s| { guardar("carpetas.txt", if s { "1" } else { "0" }); carpetas(s) })),
            c("Win+I abre esta Configuración", "La de Windows queda en «Abrir la de Windows»", 20, Alterna(windows11::win_i, windows11::poner_win_i)),
            c("Win+R abre el Ejecutar de Longhorn", "También «Ejecutar…» del menú Inicio. Apagado, vuelve el de Windows", 20, Alterna(windows11::win_r, windows11::poner_win_r)),
            c("Iniciar con Windows", "Longhorn parte solo al encender", 15, Alterna(inicio_auto, elegir_inicio)),
        ],
        5 => vec![
            seccion("Movimiento"),
            c(nombre_ef(K::Reflejos), "Brillos que siguen al mouse y transiciones", 3, Efecto(K::Reflejos)),
            c(nombre_ef(K::Aurora), "Se mueve detrás de los iconos", 13, Efecto(K::Aurora)),
            c(nombre_ef(K::Vistas), "Lo que muestra cada ventana, en chico", 21, Efecto(K::Vistas)),
            c(nombre_ef(K::Cascada), "En vez de la vista de tareas de Windows", 21, Efecto(K::Cascada)),
            c(nombre_ef(K::Arranque), "Unos segundos al encender", 15, Efecto(K::Arranque)),
            c("Efecto al cambiar el fondo", "Elegir la transición", 13, Hace(barra::menu_efectos)),
            seccion("Música"),
            c(nombre_ef(K::Cancion), "Toda Longhorn se tiñe con los de la carátula", 11, Efecto(K::Cancion)),
            c(nombre_ef(K::Compas), "En la barra, el panel rápido y el widget", 11, Efecto(K::Compas)),
            seccion("Carpetas"),
            c(nombre_ef(K::Tinte), "En el escritorio y el Explorador de Longhorn; las que tienen color propio lo conservan", 16, Efecto(K::Tinte)),
            c(nombre_ef(K::Vivas), "Al dejarles el mouse encima; los .zip corren su cierre", 16, Efecto(K::Vivas)),
            seccion("Sonidos"),
            c(nombre_ef(K::Sonidos), "Al abrir, cerrar y avisar", 11, Efecto(K::Sonidos)),
        ],
        7 => {
            let mut v = vec![
                seccion("Ventana de Configuración de Windows"),
                c("Transparencia", "Toda la ventana, también su texto", 23, Desliza(windows11::transparencia, windows11::poner_transparencia)),
                c("Borde con mi color", "El marco fino de la ventana", 3, Alterna(windows11::borde, windows11::poner_borde)),
                c("Esquinas", "Las que permite Windows", 24, Elige(windows11::esquinas, windows11::poner_esquinas, &["Normales", "Rectas", "Pequeñas"])),
                ms("Abrir la Configuración de Windows", "Para ver cómo queda", 1, "ms-settings:"),
                seccion("Colores de todo Windows"),
                c("Modo", "También tiñe la Configuración por dentro", 12, Elige(windows11::modo, windows11::poner_modo, &["Claro", "Oscuro"])),
                c("Color de énfasis", "Botones, interruptores y selección", 3, Acento),
                c("Usar el color de Longhorn", "Lleva tu tono actual al énfasis de Windows", 3, Hace(acento_nuestro)),
                c("Efectos de transparencia", "Vidrio en los menús y ventanas de Windows", 23, Alterna(windows11::translucido, windows11::poner_translucido)),
            ];
            if windows11::hay_respaldo() { v.push(c("Volver a los colores que tenía Windows", "Como estaban antes de cambiarlos aquí", 10, Hace(windows11::devolver))); }
            v.extend([
                seccion("Ventanas de los programas"),
                c("Pintar los títulos de los programas", "Donde el programa lo permite", 21, Alterna(quiere_titulos, poner_titulos)),
                c("Esquinas de las ventanas", "Rectas como en XP, o como las trae Windows", 24, Elige(esquinas_ajenas, poner_esquinas_ajenas, &["De Windows", "Rectas", "Pequeñas", "Redondas"])),
                seccion("En lugar de las piezas de Windows 11"),
                c("Barra en las otras pantallas", "La de Longhorn en vez de la de Windows", 21, Alterna(crate::barra2::activo, crate::barra2::poner)),
                c("Indicador de volumen", "El que sale al usar las teclas de volumen", 11, Alterna(crate::osd::activo, crate::osd::poner)),
                c("Cambiar de ventana con Alt+Tab", "Un cuadro con los iconos, como en XP", 21, Alterna(crate::cambio::activo, crate::cambio::poner)),
                c("Avisos de los programas", "Como globos de Longhorn en la esquina", 14, Alterna(crate::globos::activo, crate::globos::poner)),
                seccion("Vestir a Windows"),
                c("Cursores de Longhorn", "Flecha, mano y espera propias, en todos los programas", 20, Alterna(crate::cursores::activo, crate::cursores::poner)),
                c("Sonidos de Longhorn", "Avisos, errores y dispositivos suenan a vidrio y agua", 11, Alterna(crate::sonidos::en_windows, crate::sonidos::poner_en_windows)),
                c("Pantalla de bloqueo", "La imagen de Longhorn al bloquear el equipo", 9, Alterna(crate::bloqueo::activo, crate::bloqueo::poner)),
                c("Protector de pantalla", "La aurora en movimiento, con la hora", 13, Alterna(crate::protector::activo, crate::protector::poner)),
            ]);
            if crate::protector::activo() {
                v.push(c("Empieza tras", "Minutos sin tocar el equipo", 7, Elige(crate::protector::espera, crate::protector::poner_espera, &["5", "10", "20", "30"])));
                v.push(c("Ver el protector ahora", "Se cierra al mover el mouse", 13, Hace(crate::protector::probar)));
            }
            v
        }
        6 => vec![
            seccion("Mascota"),
            c("Quién te acompaña", &format!("{}, {}", anime::nombre(), anime::esta().titulo), 4, Elige(anime::mascota, anime::elegir_mascota, &["Tsuno", "Kai", "Tora", "Yoru", "Hoshi", "Ren"])),
            c("Mostrar su poder", &format!("{} Cada una tiene el suyo", anime::esta().poder), 4, Hace(crate::paseo::pedir_poder)),
            c("Conversar", "Órdenes, recordatorios y charla", 4, Hace(|| charla::abrir_charla(0))),
            c("Cómo está y qué recuerda", "Su ánimo, sus regalos y lo que le has contado", 4, Hace(|| charla::abrir_charla(1))),
            c("Conectar una IA", "Opcional: Ollama gratis, o Claude con tu clave", 4, Hace(|| charla::abrir_charla(2))),
            c("Cómo te llama", "El nombre que usa al hablarte", 6, Hace(guarda_nombre)),
            c(nombre_ef(K::Paseo), "Camina, se sienta y juega", 4, Efecto(K::Paseo)),
            c(nombre_ef(K::Voz), "Soniditos, no palabras", 11, Efecto(K::Voz)),
        ],
        8 => vec![
            seccion("Programas"),
            c("Aplicaciones instaladas", "Ver y desinstalar", 5, HaceN(ir, PROGRAMAS)),
            ms("Programas predeterminados", "Con qué se abre cada archivo", 5, "ms-settings:defaultapps"),
            c("Programas al encender", "Qué programas parten con Windows", 15, HaceN(ir, ARRANQUE)),
            ms("Características opcionales", "Partes de Windows que se agregan o quitan", 5, "ms-settings:optionalfeatures"),
        ],
        9 => vec![
            seccion("Tu cuenta"),
            ms("Tu información", "Foto y datos", 6, "ms-settings:yourinfo"),
            ms("Opciones de inicio de sesión", "PIN, huella y contraseña", 9, "ms-settings:signinoptions"),
            ms("Otros usuarios", "Familia y otras personas", 6, "ms-settings:otherusers"),
            ms("Copia de seguridad", "Qué se guarda en la nube", 16, "ms-settings:backup"),
        ],
        10 => vec![
            seccion("Hora e idioma"),
            ms("Fecha y hora", "Zona horaria", 7, "ms-settings:dateandtime"),
            ms("Idioma y región", "Idiomas y formatos", 7, "ms-settings:regionlanguage"),
            ms("Escritura", "Teclado y correcciones", 20, "ms-settings:typing"),
        ],
        11 => vec![
            seccion("Ver, oír y usar"),
            ms("Tamaño del texto", "Letras más grandes", 8, "ms-settings:easeofaccess-display"),
            ms("Lupa", "Agranda la pantalla", 8, "ms-settings:easeofaccess-magnifier"),
            ms("Narrador", "Lee la pantalla en voz alta", 11, "ms-settings:easeofaccess-narrator"),
            ms("Contraste", "Temas de alto contraste", 8, "ms-settings:easeofaccess-highcontrast"),
            ms("Efectos visuales", "Animaciones y transparencia de Windows", 8, "ms-settings:easeofaccess-visualeffects"),
            ms("Teclado", "Teclas especiales y en pantalla", 20, "ms-settings:easeofaccess-keyboard"),
        ],
        12 => vec![
            seccion("Seguridad"),
            ms("Seguridad de Windows", "Antivirus y firewall", 9, "ms-settings:windowsdefender"),
            c("Si el antivirus bloquea a Longhorn", "Cómo agregar su carpeta a las exclusiones de Windows Defender", 9, Hace(crate::instalar::indicaciones)),
            ms("Buscar mi dispositivo", "Por si se pierde", 9, "ms-settings:findmydevice"),
            seccion("Permisos"),
            ms("Ubicación", "Qué programas la usan", 9, "ms-settings:privacy-location"),
            ms("Cámara", "Qué programas la usan", 9, "ms-settings:privacy-webcam"),
            ms("Micrófono", "Qué programas lo usan", 11, "ms-settings:privacy-microphone"),
            ms("Diagnóstico", "Datos que se envían a Microsoft", 9, "ms-settings:privacy-feedback"),
        ],
        SONIDO => {
            let mut v = vec![seccion("Salida"), c("Volumen", "Del parlante o los audífonos en uso", 11, Desliza(vol, medios::poner_volumen))];
            v.extend(ajustes::salidas().into_iter().enumerate().map(|(n, a)| C { t: a.nombre, d: if a.en_uso { "Por aquí suena ahora" } else { "Clic para que suene por aquí" }.into(), i: 11, a: Marca(ajustes::es_salida, ajustes::poner_salida, n) }));
            v.extend([seccion("Micrófono"), c("Volumen del micrófono", "Qué tan fuerte te escuchan", 11, Desliza(ajustes::mic, ajustes::poner_mic))]);
            v.extend(ajustes::entradas().into_iter().enumerate().map(|(n, a)| C { t: a.nombre, d: if a.en_uso { "El que se usa ahora" } else { "Clic para usar este" }.into(), i: 11, a: Marca(ajustes::es_entrada, ajustes::poner_entrada, n) }));
            let s = ajustes::sesiones();
            if !s.is_empty() { v.push(seccion("Volumen de cada programa")); }
            v.extend(s.into_iter().enumerate().map(|(n, t)| C { t, d: String::new(), i: 91, a: DeslizaN(ajustes::vol_sesion, ajustes::poner_vol_sesion, n) }));
            v.extend([seccion("Más"), ms("Más opciones de sonido", "Formatos, mejoras y aparatos desactivados, en la página de Windows", 11, "ms-settings:sound")]);
            v
        }
        PANTALLA => {
            let ps = ajustes::pantallas();
            let mut v = vec![];
            // un cambio a prueba se confirma arriba de todo; si nadie responde, vuelve solo
            if let Some(s) = ajustes::en_prueba() {
                v.push(seccion("¿Se ve bien?"));
                v.push(C { t: "Conservar este cambio".into(), d: format!("Si no respondes, vuelve a como estaba en {s} s"), i: 12, a: Boton(|_| "Conservar", |_| ajustes::conservar(), 0) });
                v.push(c("Volver a como estaba", "Ahora mismo", 12, Boton(|_| "Volver", |_| ajustes::volver(), 0)));
            }
            v.push(seccion("Pantalla"));
            if ps.len() > 1 { v.push(c("Cuál", "La principal va primero", 12, Elige(ajustes::elegida, ajustes::elegir, &CUALES[..ps.len().min(4)]))); }
            v.push(c("Brillo", "En portátiles y algunos monitores", 12, Desliza(medios::brillo, |x| medios::poner_brillo(Some(x)))));
            if let Some(q) = ps.get(ajustes::elegida()) {
                v.push(seccion("Resolución"));
                v.extend(q.modos.iter().enumerate().map(|(n, (w, a))| C { t: format!("{w} × {a}"), d: if n == 0 { "La mayor que admite esta pantalla".into() } else { String::new() }, i: 12, a: Marca(ajustes::es_res, ajustes::poner_res, n) }));
                if q.frecuencias.len() > 1 {
                    v.push(seccion("Frecuencia"));
                    v.extend(q.frecuencias.iter().enumerate().map(|(n, hz)| C { t: format!("{hz} Hz"), d: if n == 0 { "La más fluida".into() } else { String::new() }, i: 12, a: Marca(ajustes::es_hz, ajustes::poner_hz, n) }));
                }
            }
            v.extend([seccion("Más"), c("Varias pantallas", "Duplicar, extender o usar solo una", 12, Abre("DisplaySwitch.exe")), ms("Tamaño del texto, orientación y luz nocturna", "En la página de Windows", 12, "ms-settings:display")]);
            v
        }
        WIFI => {
            let (estado, redes) = ajustes::wifi();
            let senal = |x: u32| match x { 75.. => "señal excelente", 50.. => "señal buena", 25.. => "señal regular", _ => "señal débil" };
            let mut v = vec![seccion("Redes a la vista")];
            match estado {
                ajustes::Wifi::SinAdaptador => v.push(c("Este equipo no tiene Wi-Fi", "O su adaptador está desactivado", 2, Nada)),
                ajustes::Wifi::SinPermiso => v.push(ms("Windows no deja ver las redes", "Falta permitir la ubicación a las aplicaciones de escritorio. Clic para abrir ese ajuste", 2, "ms-settings:privacy-location")),
                ajustes::Wifi::Apagado => v.push(ms("El Wi-Fi está apagado", "Clic para encenderlo en el panel de Windows", 2, "ms-availablenetworks:")),
                ajustes::Wifi::Lista if redes.is_empty() => v.push(c("No hay redes a la vista", "Se vuelve a buscar sola cada tanto", 2, Nada)),
                ajustes::Wifi::Lista => v.extend(redes.into_iter().enumerate().map(|(n, r)| C { d: format!("{}  ·  {}", if r.conectada { "Conectada" } else if r.guardada { "Guardada" } else if r.segura { "Con clave" } else { "Abierta" }, senal(r.senal)), t: r.nombre, i: 2, a: Boton(ajustes::boton_red, ajustes::conectar, n) })),
            }
            v.extend([seccion("Más"), ms("Opciones de Wi-Fi de Windows", "Redes guardadas, uso de datos y propiedades", 2, "ms-settings:network-wifi")]);
            v
        }
        PROGRAMAS => {
            let ps = ajustes::programas();
            let mut v = vec![seccion(&format!("{} programas instalados", ps.len()))];
            v.extend(ps.into_iter().enumerate().map(|(n, q)| C { t: q.nombre, d: q.detalle, i: 90, a: Boton(ajustes::boton_programa, ajustes::desinstalar, n) }));
            v.extend([seccion("Más"), ms("Aplicaciones de la Tienda y de Windows", "Se quitan desde la página de Windows", 5, "ms-settings:appsfeatures")]);
            v
        }
        CUIDADO => {
            let tam = crate::explorador::tam;
            let mut v = vec![seccion("Cómo está el equipo")];
            v.extend(cuidado::discos().into_iter().map(|d| { let uso = 1.0 - d.libre as f32 / d.total as f32; C { t: format!("Disco {}", d.letra), d: format!("Quedan {} libres de {}", tam(d.libre), tam(d.total)), i: 16, a: Nivel(uso, uso > 0.9) } }));
            let (uso, total) = cuidado::memoria();
            v.push(C { t: "Memoria".into(), d: format!("En uso {} de {}", tam(uso), tam(total)), i: 1, a: Nivel(uso as f32 / total.max(1) as f32, false) });
            if let Some((x, enchufado)) = cuidado::bateria() { v.push(C { t: "Batería".into(), d: if enchufado { "Enchufado a la corriente" } else { "Usando la batería" }.into(), i: 15, a: Nivel(x, !enchufado && x < 0.2) }); }
            v.extend([
                seccion("Mantenimiento"),
                C { t: "Limpieza".into(), d: cuidado::resumen_limpieza(), i: 16, a: HaceN(ir, LIMPIEZA) },
                C { t: "Programas al encender".into(), d: cuidado::resumen_arranque(), i: 15, a: HaceN(ir, ARRANQUE) },
                C { t: "Energía".into(), d: cuidado::resumen_energia(), i: 15, a: HaceN(ir, ENERGIA) },
                c("Desinstalar programas", "Ver lo instalado y quitar lo que no uses", 5, HaceN(ir, PROGRAMAS)),
                seccion("Más"),
                c("Administrador de tareas", "Qué está usando el equipo", 1, Abre("taskmgr.exe")),
                ms("Almacenamiento", "Qué ocupa espacio y limpieza de Windows", 16, "ms-settings:storagesense"),
            ]);
            v
        }
        LIMPIEZA => {
            let tam = crate::explorador::tam;
            let (cl, ultimo) = cuidado::limpieza();
            let mut v = vec![seccion("Qué se borra")];
            v.extend(cl.iter().enumerate().map(|(n, x)| { let (nombre, que) = cuidado::CLASES[n]; C { t: if x.listo { format!("{nombre}: {}", tam(x.bytes)) } else { nombre.into() }, d: if x.listo { format!("{} {que}", cuidado::cuenta(x.cuantos, "elemento", "elementos")) } else { "Midiendo…".into() }, i: 16, a: AlternaN(cuidado::marcada, cuidado::marcar, n) } }));
            v.extend([
                seccion("Antes de borrar"),
                c("Ver la lista completa", "Abre en el Bloc de notas todo lo que se borraría, archivo por archivo", 16, Boton(|_| "Ver", cuidado::ver_lista, 0)),
                C { t: cuidado::titulo_borrar(), d: cuidado::detalle_borrar(), i: 16, a: Boton(cuidado::boton_limpiar, cuidado::limpiar, 0) },
            ]);
            if let Some(u) = ultimo { v.push(C { t: "Última limpieza".into(), d: u, i: 16, a: Nada }); }
            v.extend([seccion("Más"), c("Liberador de espacio de Windows", "Para los archivos del sistema, que piden permiso de administrador", 16, Abre("cleanmgr.exe")), ms("Sensor de almacenamiento", "La limpieza automática de Windows", 16, "ms-settings:storagepolicies")]);
            v
        }
        ARRANQUE => {
            let ps = cuidado::arranque();
            let mut v = vec![seccion("Parten al encender el equipo")];
            if ps.is_empty() { v.push(c("Ningún programa parte desde aquí", "Las aplicaciones de la Tienda se ven más abajo", 15, Nada)); }
            v.extend(ps.into_iter().enumerate().map(|(n, q)| C { t: q.nombre, d: q.detalle, i: 92, a: if q.mio { AlternaN(cuidado::arranca, cuidado::alternar, n) } else { Boton(|_| "Cambiar…", cuidado::en_tareas, n) } }));
            v.extend([
                seccion("Más"),
                c("Iniciar Longhorn con Windows", "Longhorn parte solo al encender", 15, Alterna(inicio_auto, elegir_inicio)),
                ms("Aplicaciones de la Tienda", "Las que parten solas se manejan en la página de Windows", 15, "ms-settings:startupapps"),
                c("Administrador de tareas", "Ahí se cambia lo que vale para todos los usuarios", 1, Abre("taskmgr.exe")),
            ]);
            v
        }
        ENERGIA => {
            let mut v = vec![];
            if let Some((x, enchufado)) = cuidado::bateria() { v.extend([seccion("Batería"), C { t: format!("Batería al {:.0}%", x * 100.0), d: if enchufado { "Enchufado a la corriente" } else { "Usando la batería" }.into(), i: 15, a: Nivel(x, !enchufado && x < 0.2) }]); }
            if cuidado::modo().is_some() {
                v.push(seccion("Modo de energía"));
                v.extend(cuidado::MODOS.iter().enumerate().map(|(n, (t, d))| c(t, d, 15, Marca(cuidado::es_modo, cuidado::poner_modo, n))));
            }
            let ps = cuidado::planes();
            if !ps.is_empty() { v.push(seccion("Plan de energía")); }
            v.extend(ps.into_iter().enumerate().map(|(n, q)| C { t: q.nombre, d: q.detalle.into(), i: 15, a: Marca(cuidado::es_plan, cuidado::poner_plan, n) }));
            v.extend([seccion("Más"), ms("Pantalla y suspensión", "Cuándo se apaga la pantalla y se duerme el equipo", 15, "ms-settings:powersleep"), c("Opciones de energía clásicas", "Crear planes y cambiar sus detalles", 15, Abre("powercfg.cpl"))]);
            v
        }
        _ => vec![
            seccion("Longhorn"),
            C { t: format!("Longhorn {}", env!("CARGO_PKG_VERSION")), d: match renueva::hay() { Some(v) => format!("Hay una nueva: la {}. Clic para instalarla", v.numero), None => "Buscar una versión nueva".into() }, i: 10, a: Hace(|| if renueva::hay().is_some() { renueva::actualizar() } else { renueva::buscar_ahora() }) },
            c(nombre_ef(K::Avisos), &format!("{} te cuenta cuando sale", anime::nombre()), 14, Efecto(K::Avisos)),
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
    for p in 1..PAGINAS.len() + SUB.len() {
        let n = pag(p).0;
        for x in pagina(p) {
            if x.i >= 98 || o.iter().any(|y| y.t == x.t) { continue; }
            // («1920 × 1080» también se encuentra escribiendo «1920 x 1080» o «1920x1080»)
            let t = inicio::llano(&format!("{} {} {} {n}", x.t.replace('×', "x"), x.t.replace(" × ", "x"), x.d));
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
        e.p.set(p.min(PAGINAS.len() + SUB.len() - 1));
        e.desp.set(0.0);
        e.q.borrow_mut().poner("");
        *e.equipo.borrow_mut() = datos();
        // el brillo se pregunta aparte y llega un momento después
        medios::poner_brillo(None);
        if !IsWindow(Some(h)).as_bool() {
            clase(w!("LonghornConfig"), Some(wp));
            let s = escala();
            let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromWindow(barra::hwnd(), MONITOR_DEFAULTTOPRIMARY), &mut m);
            let a = m.rcWork;
            let (w, t) = (((W * s) as i32).min(a.right - a.left - 16), ((H * s) as i32).min(a.bottom - a.top - 16));
            let Ok(n) = CreateWindowExW(WS_EX_APPWINDOW, w!("LonghornConfig"), w!("Configuración"), WS_POPUP | WS_THICKFRAME | WS_CAPTION | WS_MINIMIZEBOX | WS_MAXIMIZEBOX, a.left + (a.right - a.left - w) / 2, a.top + (a.bottom - a.top - t) / 2, w, t, None, None, None, None) else { return };
            vidrio_ventana(n);
            let _ = SetWindowPos(n, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
            if let Ok(i) = LoadIconW(Some(windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap_or_default().into()), PCWSTR(1 as _)) { SendMessageW(n, WM_SETICON, Some(WPARAM(1)), Some(LPARAM(i.0 as isize))); }
            e.h.set(n);
            h = n;
        }
        // en las pruebas se abre al fondo, sin quitarle el teclado a nadie
        if crate::marco::quieta() { let _ = SetWindowPos(h, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE); }
        else {
            let _ = ShowWindow(h, if IsIconic(h).as_bool() { SW_RESTORE } else { SW_SHOW });
            if !SetForegroundWindow(h).as_bool() || GetForegroundWindow() != h { teclas(&[VIRTUAL_KEY(0xE8)]); let _ = SetForegroundWindow(h); }
        }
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
        A::HaceN(f, n) | A::Marca(_, f, n) | A::AlternaN(_, f, n) => f(n),
        _ => {}
    }
    // un cambio de pantalla a prueba se confirma arriba de la página
    // (si se llegó por la búsqueda, se va a la página de Pantalla, que es donde se confirma)
    if matches!(x.a, A::Marca(..)) && ajustes::en_prueba().is_some() {
        if ES.with(|e| e.p.get() != PANTALLA || !e.q.borrow().vacio()) { return ir(PANTALLA); }
        ES.with(|e| e.desp.set(0.0));
    }
    rep();
}
fn accion(i: usize) -> Option<A> { ES.with(|e| e.v.borrow().get(i).map(|c| c.a)) }
fn deslizar(i: usize, a: R, x: f32) {
    let x = ((x - a.x) / a.w).clamp(0.0, 1.0);
    match accion(i) { Some(A::Desliza(_, g)) => g(x), Some(A::DeslizaN(_, g, n)) => g(n, x), Some(A::Rango(q)) => poner_rango(q, x), _ => return }
    rep();
}
fn opcion(i: usize, k: usize) {
    match accion(i) {
        Some(A::Elige(_, g, _)) => g(k),
        Some(A::Temas) => {
            partes::anotar();
            match (sel() == TODO, k) { (true, 100) => tema::elegir(None), (true, _) => tema::elegir(Some(k)), (_, 100) => editar(|p| p.color = None), _ => editar(|p| p.color = Some(tema::TEMAS[k].1)) }
        }
        Some(A::Rango(q)) => heredar(q),
        Some(A::Boton(_, f, n)) => f(n),
        Some(A::Acento) => windows11::poner_acento(tema::traducir(0xFF1D6FB8, tema::TEMAS[k].1)),
        // borrar pide un segundo clic
        Some(A::Estilo(n)) => match (k, ES.with(|e| e.borra.take())) { (0, _) => partes::usar_estilo(n), (_, Some(b)) if b == n => partes::borrar_estilo(n), _ => ES.with(|e| e.borra.set(Some(n))) },
        _ => {}
    }
    rep();
}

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
        22 => { g.redondo(r(x + 1.0, y + 1.0, 20.0, 20.0), 4.0, az.0, az.1); g.linea(x + 6.0, y + 16.5, x + 11.0, y + 5.5, o, 2.2); g.linea(x + 11.0, y + 5.5, x + 16.0, y + 16.5, o, 2.2); g.linea(x + 8.0, y + 12.8, x + 14.0, y + 12.8, o, 1.8); }
        // transparencia: un vidrio sobre algo sólido
        23 => { g.redondo(r(x + 1.0, y + 1.0, 13.0, 13.0), 2.5, az.0, az.1); let q = r(x + 8.0, y + 8.0, 13.0, 13.0); g.redondo(q, 2.5, 0xC8FFFFFF, 0x98DCE8F6); g.borde(q, 2.5, 0xFF8197B2); }
        // esquinas: se redondea igual que lo que se está editando
        24 => { let q = r(x + 2.0, y + 2.0, 18.0, 18.0); g.redondo(q, 5.5, o, 0xFFDCE8FA); g.borde(q, 5.5, az.1); g.borde(r(q.x + 0.8, q.y + 0.8, q.w - 1.6, q.h - 1.6), 4.7, az.1); }
        // tono: la rueda de colores
        25 => tema::crudo(|| {
            let (cx, cy) = (x + 11.0, y + 11.0);
            for (q, c) in [0xFFE8483Au32, 0xFFF2B21E, 0xFF58B848, 0xFF2CB8C8, 0xFF3C7FE8, 0xFFA85AE0].into_iter().enumerate() {
                let p = |k: f32| { let a = (q as f32 + k) * std::f32::consts::FRAC_PI_3; (cx + 10.0 * a.cos(), cy + 10.0 * a.sin()) };
                g.poligono(&[(cx, cy), p(0.0), p(0.34), p(0.67), p(1.0)], c);
            }
            g.elipse(r(cx - 3.2, cy - 3.2, 6.4, 6.4), o, o);
        }),
        // segundo tono: dos colores que se cruzan
        26 => { g.elipse(r(x + 1.0, y + 4.5, 13.0, 13.0), az.0, az.1); g.elipse(r(x + 8.0, y + 4.5, 13.0, 13.0), 0xD0A8F0D0, 0xD02EA884); g.aro(r(x + 8.0, y + 4.5, 13.0, 13.0), 0xFFFFFFFF, 1.0); }
        // viveza: de gris a intenso
        27 => { g.redondo(r(x + 2.0, y + 12.0, 5.0, 8.0), 1.5, 0xFFC4CCD6, 0xFF8E9AA8); g.redondo(r(x + 8.5, y + 7.0, 5.0, 13.0), 1.5, 0xFFA9C4E0, 0xFF6289B8); g.redondo(r(x + 15.0, y + 2.0, 5.0, 18.0), 1.5, az.0, az.1); }
        // color exacto: su código
        28 => { g.redondo(r(x + 1.0, y + 1.0, 20.0, 20.0), 4.0, az.0, az.1); for d in [8.2, 13.8] { g.linea(x + d + 1.0, y + 5.5, x + d - 1.0, y + 16.5, o, 1.7); g.linea(x + 5.0, y + d, x + 17.0, y + d, o, 1.7); } }
        // tamaño de letra: una chica y una grande
        29 => {
            g.redondo(r(x + 1.0, y + 1.0, 20.0, 20.0), 4.0, az.0, az.1);
            let a = |x0: f32, t: f32, w: f32| { let (b, p) = (y + 17.0, x0 + t * 0.45); g.linea(x0, b, p, b - t, o, w); g.linea(p, b - t, x0 + t * 0.9, b, o, w); g.linea(x0 + t * 0.2, b - t * 0.36, x0 + t * 0.7, b - t * 0.36, o, w * 0.85); };
            a(x + 3.0, 6.5, 1.4);
            a(x + 9.2, 12.0, 2.0);
        }
        _ => { g.redondo(r(x + 1.0, y + 3.0, 20.0, 16.0), 2.5, o, 0xFFDCE8FA); g.redondo(r(x + 1.0, y + 3.0, 20.0, 5.5), 2.0, 0xFF4A9BF8, 0xFF1D55CC); g.elipse(r(x + 16.5, y + 4.4, 2.6, 2.6), 0xFFFF9A7A, 0xFFD23A18); }
    }
}
/// El icono de la fila: uno propio, o el del programa cuando la fila es de un programa.
fn icono_fila(e: &E, g: &G, c: &C, x: f32, y: f32) {
    let ruta = match (c.i, c.a) { (90, A::Boton(_, _, n)) => ajustes::icono_programa(n), (91, A::DeslizaN(_, _, n)) => ajustes::ruta_sesion(n), (92, A::AlternaN(_, _, n) | A::Boton(_, _, n)) => cuidado::icono_arranque(n), _ => None };
    let px = (24.0 * g.s) as i32;
    match ruta.filter(|t| !t.is_empty()).and_then(|t| imagenes::pedir(e.h.get(), format!("config:{px}:{t}"), t.into(), px, imagenes::Tipo::Icono)) {
        Some(i) => { g.encajar(&i, r(x - 1.0, y - 1.0, 24.0, 24.0)); }
        None => tema::con_piel(tema::Piel::Vidrio, || icono(g, match c.i { 90 => 5, 91 => 11, 92 => 15, k => k }, x, y)),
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
                g.grad(r(0.0, 0.0, w, h), cuerpo(0xFFEAF2FD), cuerpo(0xFFD6E4F9));
                diseno::titulo(g, r(0.0, 0.0, w, TIT));
                g.grad(r(0.0, TIT, w, NAV), cuerpo(0xFFFAFCFF), cuerpo(0xFFE4EDFA));
                g.rect(r(0.0, TIT + NAV - 1.0, w, 1.0), 0xFFB4CCF0);
                g.rect(r(LAT, TIT + NAV, 1.0, h), 0xFFB4CCF0);
            });
        } else {
            g.grad(r(0.0, 0.0, w, h), vid(0xB0245080), vid(0xD0071628));
            g.halo(r(-140.0, -180.0, 560.0, 440.0), 0x702FA6F0);
            g.halo(r(w - 340.0, h - 320.0, 520.0, 460.0), 0x5030D8C0);
            g.grad(r(0.0, 0.0, w, TIT), 0x40FFFFFF, 0x06FFFFFF);
            g.rect(r(LAT, TIT + NAV, 1.0, h), 0x30CBEBFF);
        }
    });
    let sobre = e.sobre.get();
    let mut z = vec![(r(0.0, 0.0, w, TIT), Z::Mover)];
    // título y botones
    vidrio(&mut || {
        icono(g, 1, 10.0, 7.0);
        g.texto_v("Configuración", r(38.0, 0.0, 300.0, TIT), 13.5, 0xFFFFFFFF, true, Al::Izq);
        for (i, q) in [Z::Cerrar, Z::Maximizar, Z::Minimizar].into_iter().enumerate() {
            let a = r(w - 42.0 - i as f32 * 34.0, 0.0, 34.0, TIT);
            let s = sobre == Some(q);
            if colina { diseno::boton_ventana(g, a, i == 0, s); } else if s { g.redondo(r(a.x + 2.0, 6.0, 30.0, 24.0), 6.0, if i == 0 { 0xF0F08A70 } else { 0x70FFFFFF }, if i == 0 { 0xF0A8351A } else { 0x30FFFFFF }); }
            let (cx, cy) = (a.x + 17.0, 18.0);
            match i {
                0 => equis(g, cx, cy, 4.3, 0xFFFFFFFF, 1.8),
                1 if unsafe { IsZoomed(e.h.get()).as_bool() } => { g.borde(r(cx - 5.0, cy - 2.5, 8.0, 8.0), 1.5, 0xFFFFFFFF); g.linea(cx - 2.0, cy - 5.0, cx + 5.0, cy - 5.0, 0xFFFFFFFF, 1.2); g.linea(cx + 5.0, cy - 5.0, cx + 5.0, cy + 2.0, 0xFFFFFFFF, 1.2); }
                1 => { g.borde(r(cx - 5.0, cy - 5.0, 10.0, 10.0), 1.5, 0xFFFFFFFF); g.linea(cx - 4.0, cy - 4.0, cx + 4.0, cy - 4.0, 0xFFFFFFFF, 1.6); }
                _ => g.linea(cx - 4.5, 22.0, cx + 4.5, 22.0, 0xFFFFFFFF, 1.8),
            }
        }
    });
    for (i, q) in [Z::Cerrar, Z::Maximizar, Z::Minimizar].into_iter().enumerate() { z.push((r(w - 42.0 - i as f32 * 34.0, 0.0, 34.0, TIT), q)); }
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
    let (nom, ico, madre) = pag(p);
    let n = if buscando { "Búsqueda" } else { nom };
    tema::con_piel(tema::Piel::Vidrio, || icono(g, if buscando { 1 } else { ico }, ruta.x + 6.0, ruta.y + 3.0));
    g.texto_v(&if p == 0 && !buscando { "Configuración".into() } else if madre != p && !buscando { format!("Configuración   ›   {}   ›   {n}", PAGINAS[madre].0) } else { format!("Configuración   ›   {n}") }, r(ruta.x + 36.0, ruta.y, ruta.w - 44.0, 28.0), 13.0, 0xFFFFFFFF, false, Al::Izq);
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
        let (m, s) = (i == madre && !buscando, sobre == Some(Z::Pagina(i)));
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
    let an = (w - LAT - 46.0).min(ANCHO);
    let x0 = LAT + (w - LAT - an) / 2.0 - 2.0;
    g.recorte(Some(area));
    let mut y = area.y + 14.0 - e.desp.get();
    if p == 0 && !buscando { y = portada(e, g, x0, y, an, colina); }
    for (i, c) in v.iter().enumerate() {
        if c.i == 99 {
            y += if i == 0 { 0.0 } else { 16.0 };
            g.texto_v(&c.t, r(x0 + 2.0, y, an, 22.0), 13.5, 0xFFFFFFFF, true, Al::Izq);
            y += 27.0;
            // todo el grupo comparte un solo panel
            let alto: f32 = v[i + 1..].iter().take_while(|c| c.i != 99).map(|c| c.a.alto()).sum();
            let q = r(x0, y, an, alto);
            if alto == 0.0 || q.y > area.y + area.h || q.y + q.h < area.y { continue; }
            if colina { vidrio(&mut || { g.redondo(r(q.x, q.y + 1.0, q.w, q.h), 7.0, 0x28102C70, 0x28102C70); g.redondo(q, 7.0, 0xFFFFFFFF, 0xFFFAFCFF); g.borde(q, 7.0, 0xFFC3D5EF); }); }
            else { g.redondo(q, 9.0, 0x26FFFFFF, 0x14FFFFFF); g.borde(q, 9.0, 0x40CBEBFF); }
            continue;
        }
        let a = r(x0, y, an, c.a.alto());
        y += a.h;
        if a.y > area.y + area.h || a.y + a.h < area.y { continue; }
        if v.get(i + 1).is_some_and(|n| n.i != 99) { vidrio(&mut || g.rect(r(a.x + if c.i == 98 { 14.0 } else { 48.0 }, a.y + a.h - 0.5, a.w - if c.i == 98 { 28.0 } else { 62.0 }, 1.0), if colina { 0xFFE1EAF6 } else { 0x22CBEBFF })); }
        match c.a { A::Maqueta => { maqueta(e, g, a, sobre, colina, &mut z); continue; } A::Partes => { chips(g, a, sobre, colina, &mut z); continue; } _ => {} }
        let s = matches!(sobre, Some(Z::Tarjeta(k) | Z::Opcion(k, _) | Z::Tira(k)) if k == i);
        // solo se enciende lo que responde a un clic en cualquier parte del renglón
        if s && matches!(c.a, A::Abre(_) | A::Hace(_) | A::Alterna(..) | A::Efecto(_) | A::HaceN(..) | A::Marca(..) | A::AlternaN(..)) { let q = r(a.x + 4.0, a.y + 3.0, a.w - 8.0, a.h - 6.0); if colina { vidrio(&mut || g.redondo(q, 5.0, 0xFFE4EFFF, 0xFFD8E7FE)); } else { g.redondo(q, 7.0, 0x30FFFFFF, 0x205CC2FF); } }
        icono_fila(e, g, c, a.x + 14.0, a.y + (a.h - 22.0) / 2.0);
        let clic = r(a.x, a.y.max(area.y), a.w, (a.y + a.h).min(area.y + area.h) - a.y.max(area.y));
        z.push((clic, Z::Tarjeta(i)));
        // lo que se maneja, a la derecha
        let der = a.x + a.w - 14.0;
        let ocupa = match c.a {
            A::Alterna(..) | A::Efecto(_) | A::AlternaN(..) => { let si = match c.a { A::Alterna(f, _) => f(), A::Efecto(k) => efectos::on(k), A::AlternaN(f, _, n) => f(n), _ => false }; llave(g, r(der - 44.0, a.y + 16.0, 44.0, 22.0), si); g.texto_v(if si { "Sí" } else { "No" }, r(der - 82.0, a.y, 30.0, a.h), 12.0, 0xFFC9E6F8, false, Al::Der); 90.0 }
            A::Desliza(f, _) => match f() {
                Some(x) => { tira(g, a, der, x, &format!("{:.0}%", x * 100.0), None, colina); z.push((r(der - 234.0, a.y + 8.0, 196.0, 38.0), Z::Tira(i))); 240.0 }
                None => { g.texto_v("No disponible aquí", r(der - 150.0, a.y, 150.0, a.h), 12.0, 0xFFA9CBE2, false, Al::Der); 160.0 }
            },
            A::Rango(q) => {
                let (x, t, propio) = rango(q);
                tira(g, a, der, x, &t, Some(q), colina);
                z.push((r(der - 234.0, a.y + 8.0, 196.0, 38.0), Z::Tira(i)));
                if propio { boton(g, r(der - 316.0, a.y + 13.0, 72.0, 28.0), "Heredar", sobre == Some(Z::Opcion(i, 0)), true, colina); z.push((r(der - 316.0, a.y + 13.0, 72.0, 28.0), Z::Opcion(i, 0))); 326.0 } else { 240.0 }
            }
            A::Estilo(n) => {
                let seguro = e.borra.get() == Some(n);
                for (k, t, q) in [(0, "Usar", r(der - 164.0, a.y + 13.0, 64.0, 28.0)), (1, if seguro { "¿Seguro?" } else { "Borrar" }, r(der - 92.0, a.y + 13.0, 92.0, 28.0))] { boton(g, q, t, sobre == Some(Z::Opcion(i, k)), true, colina); z.push((q, Z::Opcion(i, k))); }
                176.0
            }
            A::Elige(f, _, o) => {
                let m = f();
                let l: Vec<f32> = o.iter().map(|t| g.ancho(t, 12.5, true) + 24.0).collect();
                let mut x = der - l.iter().sum::<f32>();
                let t = der - x;
                for (k, n) in o.iter().enumerate() {
                    let q = r(x, a.y + 13.0, l[k] - 4.0, 28.0);
                    if k == m && colina { diseno::elegido(g, q); } else { pildora(g, q, if colina { 6.0 } else { 14.0 }, k == m || sobre == Some(Z::Opcion(i, k))); }
                    tema::con_piel(if k == m { tema::Piel::Vidrio } else { tema::piel() }, || g.texto_v(n, q, 12.5, 0xFFFFFFFF, k == m, Al::Cen));
                    z.push((q, Z::Opcion(i, k)));
                    x += l[k];
                }
                t + 10.0
            }
            A::Temas | A::Acento => {
                let ac = matches!(c.a, A::Acento);
                let todo = sel() == TODO;
                let mio = if todo { None } else { partes::ver(sel()).color };
                let (el, auto) = if ac { let c = windows11::acento(); (tema::TEMAS.iter().position(|t| tema::traducir(0xFF1D6FB8, t.1) == c), false) } else if todo { (tema::elegido(), tema::es_auto()) } else { (mio.and_then(|m| tema::TEMAS.iter().position(|t| t.1 == m)), mio.is_none()) };
                let mut x = der - tema::TEMAS.len() as f32 * 26.0;
                // el color que está puesto, aunque no sea uno de los listos
                let m = r(x - 32.0, a.y + 16.0, 22.0, 22.0);
                let puesto = if ac { windows11::acento() } else { color_actual() };
                tema::crudo(|| { g.redondo(m, 5.0, puesto, puesto); g.borde(m, 5.0, if colina { 0xFF9DB4D4 } else { 0x90FFFFFF }); });
                if !ac {
                    let q = r(x - 116.0, a.y + 13.0, 74.0, 28.0);
                    if auto && colina { diseno::elegido(g, q); } else { pildora(g, q, if colina { 6.0 } else { 14.0 }, auto || sobre == Some(Z::Opcion(i, 100))); }
                    tema::con_piel(if auto { tema::Piel::Vidrio } else { tema::piel() }, || g.texto_v(if todo { "Auto" } else { "Heredar" }, q, 12.5, 0xFFFFFFFF, auto, Al::Cen));
                    z.push((q, Z::Opcion(i, 100)));
                }
                for (k, (_, p)) in tema::TEMAS.iter().enumerate() {
                    let q = r(x + 3.0, a.y + 17.0, 20.0, 20.0);
                    let (c1, c2) = (tema::traducir(0xFF9FD8F8, *p), tema::traducir(0xFF1D6FB8, *p));
                    let (si, s) = (el == Some(k), sobre == Some(Z::Opcion(i, k)));
                    tema::crudo(|| { g.elipse(q, c1, c2); g.aro(r(q.x - 1.5, q.y - 1.5, 23.0, 23.0), if si || s { if colina { 0xFF14305C } else { 0xFFFFFFFF } } else { 0x40FFFFFF }, if si { 2.2 } else { 1.0 }); });
                    z.push((r(x, a.y + 12.0, 26.0, 30.0), Z::Opcion(i, k)));
                    x += 26.0;
                }
                tema::TEMAS.len() as f32 * 26.0 + if ac { 44.0 } else { 126.0 }
            }
            A::DeslizaN(f, _, n) => match f(n) {
                Some(x) => { tira(g, a, der, x, &format!("{:.0}%", x * 100.0), None, colina); z.push((r(der - 234.0, a.y + 8.0, 196.0, 38.0), Z::Tira(i))); 240.0 }
                None => 0.0,
            },
            A::Marca(f, _, n) => if f(n) {
                tema::con_piel(tema::Piel::Vidrio, || { let q = r(der - 22.0, a.y + (a.h - 22.0) / 2.0, 22.0, 22.0); g.elipse(q, 0xFF5DB4FF, 0xFF2C7FE0); g.linea(q.x + 6.0, q.y + 11.5, q.x + 9.5, q.y + 15.0, 0xFFFFFFFF, 2.0); g.linea(q.x + 9.5, q.y + 15.0, q.x + 16.0, q.y + 7.5, 0xFFFFFFFF, 2.0); });
                g.texto_v("En uso", r(der - 92.0, a.y, 62.0, a.h), 12.0, 0xFFC9E6F8, false, Al::Der);
                102.0
            } else { 0.0 },
            A::Boton(f, _, n) => {
                let t = f(n);
                let an = g.ancho(t, 12.5, false) + 30.0;
                let q = r(der - an, a.y + (a.h - 28.0) / 2.0, an, 28.0);
                boton(g, q, t, sobre == Some(Z::Opcion(i, 0)), true, colina);
                z.push((q, Z::Opcion(i, 0)));
                an + 10.0
            }
            A::Nivel(x, ojo) => {
                let (x, q) = (x.clamp(0.0, 1.0), r(der - 176.0, a.y + (a.h - 10.0) / 2.0, 128.0, 10.0));
                vidrio(&mut || {
                    g.redondo(q, 5.0, if colina { 0xFFD3DEEE } else { 0xA0020812 }, if colina { 0xFFE6EDF8 } else { 0x80304A68 });
                    if x > 0.0 { g.redondo(r(q.x, q.y, (q.w * x).max(8.0), q.h), 5.0, if ojo { 0xFFFFA070 } else { 0xFF5DB4FF }, if ojo { 0xFFE0502A } else { 0xFF2C7FE0 }); }
                    g.borde(q, 5.0, if colina { 0x805A7CB0 } else { 0x90CBEBFF });
                });
                g.texto_v(&format!("{:.0}%", x * 100.0), r(der - 42.0, a.y, 42.0, a.h), 12.0, 0xFFC9E6F8, false, Al::Der);
                186.0
            }
            A::Nada => 0.0,
            _ => { flecha(g, der - 11.0, a.y + 27.0, s); 34.0 }
        };
        let q = r(a.x + 48.0, a.y, a.w - 62.0 - ocupa, a.h);
        if c.d.is_empty() { g.texto_v(&c.t, q, 14.0, 0xFFFFFFFF, true, Al::Izq); }
        else { g.texto_v(&c.t, r(q.x, a.y + 7.0, q.w, 21.0), 14.0, 0xFFFFFFFF, true, Al::Izq); g.texto_v(&c.d, r(q.x, a.y + 27.0, q.w, 18.0), 12.0, 0xFFC9E6F8, false, Al::Izq); }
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
    for x in z.iter_mut() { if matches!(x.1, Z::Opcion(..) | Z::Tira(_) | Z::Parte(_) | Z::Deshacer | Z::Fabrica | Z::Guardar) && x.0.y < area.y { x.0 = r(-9.0, -9.0, 0.0, 0.0); } }
    *e.z.borrow_mut() = z;
}
fn boton(g: &G, a: R, t: &str, sobre: bool, vivo: bool, colina: bool) {
    if colina { tema::con_piel(tema::Piel::Vidrio, || { g.redondo(a, 6.0, 0xFFFFFFFF, if sobre && vivo { 0xFFD4E6FF } else { 0xFFE9F0FA }); g.borde(a, 6.0, if sobre && vivo { 0xFF5C9CF4 } else { 0xFFB4C8E6 }); }); } else { pildora(g, a, 14.0, sobre && vivo); }
    g.texto(t, a, 12.5, if vivo { 0xFFFFFFFF } else { 0x70D8ECFA }, false, Al::Cen);
}
/// Deslizador con su valor. Los de color muestran el resultado en la misma pista.
fn tira(g: &G, a: R, der: f32, x: f32, valor: &str, q: Option<Q>, colina: bool) {
    let t = r(der - 226.0, a.y + 24.0, 180.0, 6.0);
    if let Some(q @ (Q::Tono | Q::Tono2 | Q::Viveza)) = q {
        let p = paleta();
        let t = r(t.x, t.y - 2.0, t.w, 10.0);
        tema::crudo(|| for k in 0..45 {
            let v = (k as f32 + 0.5) / 45.0;
            let c = tema::traducir(0xFF2F8FD8, match q { Q::Viveza => tema::Paleta { s: v, ..p }, _ => tema::Paleta { h1: v * 360.0, h2: v * 360.0, s: p.s.max(0.55) } });
            g.rect(r(t.x + k as f32 * 4.0, t.y, 4.3, t.h), c);
        });
        tema::con_piel(tema::Piel::Vidrio, || g.borde(r(t.x - 0.5, t.y - 0.5, t.w + 1.0, t.h + 1.0), 2.0, if colina { 0xFF9DB4D4 } else { 0x90FFFFFF }));
    } else {
        if colina { tema::con_piel(tema::Piel::Vidrio, || g.redondo(t, 3.0, 0xFFB4C8E6, 0xFFD3E0F2)); } else { g.redondo(t, 3.0, 0xA0020812, 0x90305070); }
        g.redondo(r(t.x, t.y, (t.w * x).max(6.0), 6.0), 3.0, 0xFF8FD8FF, 0xFF2C9AE0);
    }
    tema::con_piel(tema::Piel::Vidrio, || { let q = r(t.x + t.w * x - 8.0, t.y - 5.0, 16.0, 16.0); g.elipse(q, 0xFFFFFFFF, 0xFFBFD6F2); g.aro(q, 0xFF3C7FD8, 1.3); });
    g.texto_v(valor, r(der - 40.0, a.y, 40.0, a.h), 12.5, 0xFFFFFFFF, true, Al::Der);
}
/// Botones para elegir qué parte se edita. Un punto marca las que tienen algo propio.
fn chips(g: &G, a: R, sobre: Option<Z>, colina: bool, z: &mut Vec<(R, Z)>) {
    let an = (a.w - 28.0) / 5.0;
    for k in 0..=TODO {
        // «Todo» va primero
        let i = if k == 0 { TODO } else { k - 1 };
        let q = r(a.x + 14.0 + (k % 5) as f32 * an, a.y + 10.0 + (k / 5) as f32 * 33.0, an - 6.0, 28.0);
        let m = sel() == i;
        if m && colina { diseno::elegido(g, q); } else { boton(g, q, "", m || sobre == Some(Z::Parte(i)), true, colina); }
        tema::con_piel(if m { tema::Piel::Vidrio } else { tema::piel() }, || g.texto_v(partes::PARTES.get(i).map_or("Todo", |p| p.1), q, 12.5, 0xFFFFFFFF, m, Al::Cen));
        if i != TODO && partes::ver(i) != Parte::default() { tema::crudo(|| g.elipse(r(q.x + q.w - 12.0, q.y + 5.0, 6.0, 6.0), 0xFFFFC04A, 0xFFF08A1C)); }
        z.push((q, Z::Parte(i)));
    }
}
/// Superficie de una parte en la maqueta, con el diseño y el vidrio que le tocan.
fn losa(g: &G, a: R, rad: f32) {
    if diseno::colina() { g.redondo(a, rad, cuerpo(0xFFF4F8FF), cuerpo(0xFFDDE9FB)); g.borde(a, rad, 0xFF1D55CC); } else { g.redondo(a, rad, vid(0xC0245080), vid(0xD0071628)); g.halo(r(a.x, a.y, a.w * 0.7, a.h * 0.6), 0x402FA6F0); g.borde(a, rad, 0x90CBEBFF); }
}
fn maqueta(e: &E, g: &G, a: R, sobre: Option<Z>, colina: bool, z: &mut Vec<(R, Z)>) {
    let f = r(a.x + 14.0, a.y + 14.0, 370.0, 208.0);
    let viva = tema::Piel::Vidrio;
    let mut partes_z: Vec<(usize, R)> = vec![];
    tema::con_piel(viva, || {
        let (pw, ph) = ((f.w * g.s) as i32, (f.h * g.s) as i32);
        let k = tema::version();
        let mut m = e.mini.borrow_mut();
        // durante un arrastre el fondo no cambia: no se vuelve a leer la foto
        if m.as_ref().is_none_or(|x| (x.1.w, x.1.h) != (pw, ph) || x.0 != k && e.tira.get().is_none()) { *m = Some((k, fondos::miniatura_actual(pw, ph).unwrap_or_else(|| pix_fondo(pw, ph)))); }
        if let Some((_, i)) = m.as_ref() { g.imagen(i, f); }
        drop(m);
        let texto = |t: &str, q: R, tam: f32, al: Al| { let c = diseno::colina(); g.texto(t, q, tam, if c { 0xFF14305C } else { 0xFFFFFFFF }, false, al); };
        let mut parte = |i: usize, q: R, f: &dyn Fn(R)| { partes::con_parte(i, || f(q)); partes_z.push((i, q)); };
        // ventana del Explorador
        parte(3, r(f.x + 100.0, f.y + 12.0, 176.0, 104.0), &|q| {
            losa(g, q, 7.0);
            if diseno::colina() { g.redondo(r(q.x, q.y, q.w, 15.0), 5.0, 0xFF4A9BF8, 0xFF1D55CC); g.texto("Explorador", r(q.x + 6.0, q.y, 90.0, 15.0), 9.0, 0xFFFFFFFF, true, Al::Izq); } else { g.redondo(r(q.x + 1.0, q.y + 1.0, q.w - 2.0, 14.0), 5.0, 0x50FFFFFF, 0x08FFFFFF); texto("Explorador", r(q.x + 6.0, q.y, 90.0, 15.0), 9.0, Al::Izq); }
            for k in 0..4 { let x = q.x + 14.0 + k as f32 * 40.0; barra::carpeta_icono(g, x, q.y + 26.0, 24.0); texto("Carpeta", r(x - 10.0, q.y + 52.0, 44.0, 12.0), 8.0, Al::Cen); }
        });
        // esta ventana
        parte(4, r(f.x + 150.0, f.y + 84.0, 134.0, 78.0), &|q| {
            losa(g, q, 7.0);
            if diseno::colina() { g.redondo(r(q.x, q.y, q.w, 14.0), 5.0, 0xFF4A9BF8, 0xFF1D55CC); }
            g.texto("Configuración", r(q.x + 6.0, q.y, 100.0, 14.0), 8.5, 0xFFFFFFFF, true, Al::Izq);
            for k in 0..3 { let y = q.y + 20.0 + k as f32 * 18.0; let c = diseno::colina(); g.redondo(r(q.x + 38.0, y, q.w - 44.0, 14.0), 3.0, if c { 0xFFFFFFFF } else { 0x40FFFFFF }, if c { 0xFFF2F7FF } else { 0x20FFFFFF }); g.redondo(r(q.x + 6.0, y + 2.0, 26.0, 9.0), 2.0, if k == 0 { 0xFF4C9BFA } else { 0x505CA0E0 }, if k == 0 { 0xFF1B59D2 } else { 0x503C80C0 }); g.redondo(r(q.x + q.w - 22.0, y + 3.5, 13.0, 7.0), 3.5, 0xFF5DB4FF, 0xFF2C7FE0); }
        });
        parte(1, r(f.x + 5.0, f.y + 70.0, 90.0, 115.0), &|q| {
            losa(g, q, 6.0);
            if diseno::colina() { g.redondo(r(q.x, q.y, q.w, 18.0), 5.0, 0xFF4A9BF8, 0xFF1D55CC); g.grad(r(q.x + 1.0, q.y + q.h - 12.0, q.w - 2.0, 11.0), 0xFF4A9BF8, 0xFF1D55CC); }
            g.emblema(q.x + 10.0, q.y + 9.0, 12.0, true);
            g.texto("Inicio", r(q.x + 19.0, q.y, 60.0, 18.0), 9.5, 0xFFFFFFFF, true, Al::Izq);
            for k in 0..5 { let y = q.y + 23.0 + k as f32 * 15.0; let c = [0xFF4AA4F0, 0xFF58B848, 0xFFF0A02A, 0xFFE0553C, 0xFF9A6CF0u32][k]; tema::crudo(|| g.redondo(r(q.x + 6.0, y, 10.0, 10.0), 2.5, c, c)); texto(["Correo", "Fotos", "Música", "Juegos", "Notas"][k], r(q.x + 20.0, y - 2.0, 60.0, 14.0), 8.5, Al::Izq); }
        });
        parte(2, r(f.x + f.w - 66.0, f.y, 66.0, f.h - 20.0), &|q| {
            if diseno::colina() { g.grad(q, cuerpo(0xFFF4F8FF), cuerpo(0xFFDDE9FB)); g.rect(r(q.x, q.y, 1.0, q.h), 0xFF1D55CC); } else { g.grad(q, vid(0x90245080), vid(0xA8071628)); g.rect(r(q.x, q.y, 1.0, q.h), 0x90D5F0FF); }
            let c = r(q.x + 15.0, q.y + 9.0, 36.0, 36.0);
            g.elipse(c, 0xFFFFFFFF, 0xFFC9DDF5); g.aro(c, 0xFF2C7FE0, 1.5);
            g.linea(c.x + 18.0, c.y + 18.0, c.x + 18.0, c.y + 7.0, 0xFF24405F, 1.6); g.linea(c.x + 18.0, c.y + 18.0, c.x + 26.0, c.y + 21.0, 0xFF24405F, 1.6);
            texto("21° Sol", r(q.x, q.y + 52.0, q.w, 14.0), 9.0, Al::Cen);
            for k in 0..3 { g.redondo(r(q.x + 8.0, q.y + 74.0 + k as f32 * 13.0, q.w - 16.0, 6.0), 3.0, 0x605CA0E0, 0x605CA0E0); g.redondo(r(q.x + 8.0, q.y + 74.0 + k as f32 * 13.0, 40.0 - k as f32 * 11.0, 6.0), 3.0, 0xFF8FD8FF, 0xFF2C9AE0); }
        });
        // un aviso, por los paneles
        parte(5, r(f.x + 196.0, f.y + 150.0, 100.0, 32.0), &|q| { losa(g, q, 5.0); texto("Aviso", r(q.x + 8.0, q.y + 2.0, 80.0, 14.0), 9.0, Al::Izq); texto("Todo listo", r(q.x + 8.0, q.y + 14.0, 80.0, 14.0), 8.0, Al::Izq); });
        parte(0, r(f.x, f.y + f.h - 20.0, f.w, 20.0), &|q| {
            if diseno::colina() { g.grad(q, cuerpo(0xFF3F8DF2), cuerpo(0xFF1C4FC0)); g.redondo(r(q.x, q.y, 52.0, q.h), 7.0, 0xFF6CC64C, 0xFF257F22); g.grad(r(q.x, q.y, 8.0, q.h), 0xFF6CC64C, 0xFF257F22); g.grad(r(q.x + q.w - 52.0, q.y, 52.0, q.h), 0xFF38BDF6, 0xFF0D78D8); } else { g.grad(q, vid(0xA0245080), vid(0xB0071628)); g.grad(r(q.x, q.y, q.w, 9.0), 0x48FFFFFF, 0x0CFFFFFF); }
            g.emblema(q.x + 10.0, q.y + 10.0, 13.0, true);
            g.texto("Inicio", r(q.x + 18.0, q.y, 40.0, q.h), 9.5, 0xFFFFFFFF, true, Al::Izq);
            for k in 0..2 { g.redondo(r(q.x + 60.0 + k as f32 * 66.0, q.y + 3.0, 62.0, 14.0), 3.0, 0x50FFFFFF, 0x20FFFFFF); }
            g.texto("10:45", r(q.x + q.w - 50.0, q.y, 46.0, q.h), 9.5, 0xFFFFFFFF, true, Al::Cen);
        });
        g.borde(r(f.x - 1.0, f.y - 1.0, f.w + 2.0, f.h + 2.0), 2.0, if colina { 0xFF9DB4D4 } else { 0x90FFFFFF });
        z.push((f, Z::Parte(TODO)));
        for (i, q) in &partes_z {
            z.push((*q, Z::Parte(*i)));
            let (m, s) = (sel() == *i, sobre == Some(Z::Parte(*i)));
            if m || s { tema::crudo(|| { g.borde(r(q.x - 1.0, q.y - 1.0, q.w + 2.0, q.h + 2.0), 6.0, 0xFFFFB020); if m { g.borde(*q, 6.0, 0xFFFFB020); } }); }
        }
    });
    // a la derecha: qué se edita y qué se puede hacer con todo el estilo
    let x = f.x + f.w + 22.0;
    let an = a.x + a.w - 14.0 - x;
    let i = sel();
    g.texto_v(partes::PARTES.get(i).map_or("Todo", |p| p.1), r(x, a.y + 14.0, an, 28.0), 19.0, 0xFFFFFFFF, true, Al::Izq);
    let d = if i == TODO { "Lo que cambies aquí vale para todo Longhorn, menos las partes que tengan su propio estilo.".to_string() } else { format!("{}. Lo que no cambies se hereda de «Todo».", partes::PARTES[i].2) };
    for (k, l) in g.lineas(&d, an, 12.5, 3).iter().enumerate() { g.texto_v(l, r(x, a.y + 44.0 + k as f32 * 18.0, an, 18.0), 12.5, 0xFFC9E6F8, false, Al::Izq); }
    g.texto_v("Toca una parte de la maqueta para editarla.", r(x, a.y + 104.0, an, 18.0), 12.5, 0xFFC9E6F8, false, Al::Izq);
    let m = ((an - 8.0) / 2.0).min(130.0);
    let hay = partes::hay_antes();
    for (q, t, k, vivo) in [(r(x, a.y + 158.0, m, 28.0), "Deshacer", Z::Deshacer, hay), (r(x + m + 8.0, a.y + 158.0, m, 28.0), "Restablecer", Z::Fabrica, true), (r(x, a.y + 193.0, m * 2.0 + 8.0, 28.0), "Guardar como estilo…", Z::Guardar, true)] {
        boton(g, q, t, sobre == Some(k), vivo, colina);
        if vivo { z.push((q, k)); }
    }
}
/// Arriba del Inicio: el fondo actual, el nombre del equipo y sus datos.
fn portada(e: &E, g: &G, x: f32, y: f32, an: f32, colina: bool) -> f32 {
    let a = r(x, y, an, 132.0);
    tema::con_piel(tema::Piel::Vidrio, || {
        if colina { diseno::titulo(g, a); g.borde(a, 4.0, 0xFF1D55CC); } else { g.redondo(a, 9.0, 0x34FFFFFF, 0x18FFFFFF); g.borde(a, 9.0, 0x90FFFFFF); }
        let f = r(a.x + 12.0, a.y + 12.0, 192.0, 108.0);
        let (pw, ph) = ((f.w * g.s) as i32, (f.h * g.s) as i32);
        let k = tema::version();
        let mut m = e.mini.borrow_mut();
        if m.as_ref().is_none_or(|x| x.0 != k || (x.1.w, x.1.h) != (pw, ph)) { *m = Some((k, fondos::miniatura_actual(pw, ph).unwrap_or_else(|| pix_fondo(pw, ph)))); }
        if let Some((_, i)) = m.as_ref() { g.imagen(i, f); }
        g.borde(f, 2.0, 0xFFFFFFFF);
        g.texto_v(&std::env::var("COMPUTERNAME").unwrap_or("Este equipo".into()), r(f.x + f.w + 18.0, a.y + 10.0, an - 236.0, 28.0), 18.0, 0xFFFFFFFF, true, Al::Izq);
        for (i, (n, v)) in e.equipo.borrow().iter().enumerate() {
            let y = a.y + 40.0 + i as f32 * 21.0;
            g.texto_v(n, r(f.x + f.w + 18.0, y, 80.0, 20.0), 12.0, 0xFFF4FAFF, false, Al::Izq);
            g.texto_v(v, r(f.x + f.w + 96.0, y, an - 318.0, 20.0), 12.5, 0xFFFFFFFF, true, Al::Izq);
        }
    });
    y + 148.0
}
unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let zona = || ES.with(|e| { let (x, y) = raton(l, escala()); e.z.borrow().iter().rev().find(|z| z.0.contiene(x, y)).copied() });
    match m {
        // sin marco de Windows, pero con sus bordes para cambiar el tamaño y acoplarla
        WM_NCCALCSIZE if w.0 != 0 => { let (x, y) = borde_max(h); let q = &mut (*(l.0 as *mut NCCALCSIZE_PARAMS)).rgrc[0]; q.left += x; q.right -= x; q.bottom -= y; if IsZoomed(h).as_bool() { q.top += y; } }
        WM_NCACTIVATE => return DefWindowProcW(h, m, WPARAM(1), LPARAM(-1)),
        WM_GETMINMAXINFO => { let s = escala(); (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: (980.0 * s) as i32, y: (600.0 * s) as i32 }; }
        WM_SIZE => rep(),
        WM_NCHITTEST => {
            let d = DefWindowProcW(h, m, w, l);
            if d.0 as u32 != HTCLIENT { return d; }
            let (x, y) = punto(h, l);
            let s = escala();
            let (x, y) = (x as f32 / s, y as f32 / s);
            let z = ES.with(|e| e.z.borrow().iter().rev().find(|z| z.0.contiene(x, y)).map(|z| z.1));
            return LRESULT(match z { Some(Z::Mover) if y < 5.0 && !IsZoomed(h).as_bool() => HTTOP, Some(Z::Mover) => HTCAPTION, _ => HTCLIENT } as isize);
        }
        WM_PAINT => pintar(h, escala(), |g, w, a| ES.with(|e| dibujar(e, g, w, a))),
        WM_ERASEBKGND => return LRESULT(1),
        // el volumen y los interruptores pueden cambiar por fuera
        WM_TIMER => { ajustes::latido(); if !IsIconic(h).as_bool() && IsWindowVisible(h).as_bool() { rep(); } }
        WM_MOUSEMOVE => {
            let (x, _) = raton(l, escala());
            if let Some((i, a)) = ES.with(|e| e.tira.get()) { deslizar(i, a, x); return LRESULT(0); }
            let z = zona().map(|z| z.1);
            if ES.with(|e| e.sobre.replace(z)) != z { seguir_raton(h); rep(); }
        }
        WM_MOUSELEAVE => { ES.with(|e| e.sobre.set(None)); rep(); }
        WM_LBUTTONDOWN => match zona() {
            Some((a, Z::Tira(i))) => { if matches!(accion(i), Some(A::Rango(_))) { partes::anotar(); } let a = r(a.x + 8.0, a.y, a.w - 16.0, a.h); ES.with(|e| e.tira.set(Some((i, a)))); SetCapture(h); deslizar(i, a, raton(l, escala()).0); }
            q => { ES.with(|e| e.busca.set(matches!(q, Some((_, Z::Buscar))))); rep(); }
        },
        WM_CAPTURECHANGED => ES.with(|e| e.tira.set(None)),
        WM_LBUTTONUP => {
            if ES.with(|e| e.tira.take()).is_some() { let _ = ReleaseCapture(); return LRESULT(0); }
            match zona().map(|z| z.1) {
                Some(Z::Cerrar) => { let _ = DestroyWindow(h); }
                Some(Z::Maximizar) => { let _ = ShowWindow(h, if IsZoomed(h).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }); }
                Some(Z::Deshacer) => { partes::deshacer(); rep(); }
                Some(Z::Fabrica) => { partes::restablecer(sel()); rep(); }
                Some(Z::Guardar) => pide_nombre(),
                Some(Z::Parte(i)) => { ES.with(|e| { e.sel.set(i); e.borra.set(None); }); rep(); }
                Some(Z::Minimizar) => { let _ = ShowWindow(h, SW_MINIMIZE); }
                Some(Z::Atras) => { if let Some(p) = ES.with(|e| e.antes.borrow_mut().pop()) { ES.with(|e| { e.p.set(p); e.desp.set(0.0); e.q.borrow_mut().poner(""); }); rep(); } }
                Some(Z::Pagina(p)) => ir(p),
                Some(Z::Windows) => abrir("explorer.exe", "ms-settings:"),
                Some(Z::Opcion(i, k)) => opcion(i, k),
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
            VK_Z if GetKeyState(VK_CONTROL.0 as i32) < 0 && ES.with(|e| e.q.borrow().vacio()) => { partes::deshacer(); rep(); }
            k => { ES.with(|e| e.q.borrow_mut().tecla(k, GetKeyState(VK_CONTROL.0 as i32) < 0, GetKeyState(VK_SHIFT.0 as i32) < 0)); rep(); }
        },
        WM_CLOSE => { let _ = DestroyWindow(h); }
        WM_DESTROY => { ajustes::volver(); let _ = KillTimer(Some(h), 1); ES.with(|e| { e.h.set(HWND::default()); e.antes.borrow_mut().clear(); *e.mini.borrow_mut() = None; }); }
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
