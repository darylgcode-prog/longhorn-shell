//! Longhorn Shell: barra, menú Inicio, barra lateral y explorador para Windows 11.
//! No modifica archivos del sistema; al salir deja todo como estaba.
#![windows_subsystem = "windows"]
#![allow(unsafe_op_in_unsafe_fn)]
mod adornos;
mod alma;
mod ancla;
mod tareas;
mod anime;
mod apagar;
mod archivos;
mod arranque;
mod aurora;
mod aviso;
mod bandeja;
mod barra;
mod barra2;
mod ajustes;
mod bloc;
mod bloqueo;
mod buscador;
mod calculadora;
mod calculo;
mod cambio;
mod cascada;
mod charla;
mod cielo;
mod campo;
mod clima;
mod asoma;
mod vecindad;
mod comprimidos;
mod compas;
mod config;
mod cuidado;
mod cursores;
mod diseno;
mod efectos;
mod ejecutar;
mod entrada;
mod escritorio;
mod estilo;
mod explorador;
mod fondos;
mod gfx;
mod globos;
mod imagenes;
mod imprimir;
mod inicio;
mod lateral;
mod instalar;
mod letras;
mod marco;
mod medios;
mod musica;
mod mira;
mod ops;
mod osd;
mod panel;
mod partes;
mod paseo;
mod portapapeles;
mod protector;
mod red;
mod renueva;
mod repisa;
mod reproductor;
mod sistema;
mod sonidos;
mod tema;
mod transicion;
mod visor;
mod windows11;
mod guion;
mod wmz;

use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub static BARRA: AtomicIsize = AtomicIsize::new(0);
static SOLA: AtomicBool = AtomicBool::new(false);

/// Solo atiende la tecla Windows (abre este Inicio) y Win+E (este explorador). No guarda nada.
static TAB: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
unsafe extern "system" fn teclado(n: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if n == 0 {
        let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
        let baja = matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        let v = VIRTUAL_KEY(k.vkCode as u16);
        // se ignoran solo las pulsaciones nuestras: las de escritorio remoto o remapeadores sí cuentan
        if k.dwExtraInfo != sistema::NUESTRA {
            let b = HWND(BARRA.load(Relaxed) as *mut _);
            // una tecla sin significado evita que Windows abra su propio menú
            let tapar = || sistema::teclas(&[VIRTUAL_KEY(0xE8)]);
            // las teclas de volumen: el indicador es nuestro, así que el de Windows 11 no llega a salir
            if matches!(v, VK_VOLUME_UP | VK_VOLUME_DOWN | VK_VOLUME_MUTE) && osd::activo() && !sistema::juego_solo() {
                if baja { let _ = PostMessageW(Some(b), barra::WM_VOLUMEN, WPARAM(match v { VK_VOLUME_UP => 0, VK_VOLUME_DOWN => 1, _ => 2 }), LPARAM(0)); }
                return LRESULT(1);
            }
            // Alt+Tab: el cuadro para cambiar de ventana es nuestro
            if cambio::activo() {
                let abajo = |m: VIRTUAL_KEY| GetAsyncKeyState(m.0 as i32) < 0;
                let manda = |q: usize, n: isize| { let _ = PostMessageW(Some(b), barra::WM_CAMBIO, WPARAM(q), LPARAM(n)); };
                if v == VK_TAB && k.flags.0 & 0x20 != 0 && !abajo(VK_CONTROL) && !abajo(VK_LWIN) && !abajo(VK_RWIN) && !cascada::abierta() && !sistema::juego_solo() && !sistema::frente_elevado() {
                    if baja {
                        // una tecla sin significado: así el programa de delante no abre su menú al soltar Alt
                        if !cambio::EN_CURSO.swap(true, Relaxed) { tapar(); }
                        manda(0, if abajo(VK_SHIFT) { -1 } else { 1 });
                    }
                    return LRESULT(1);
                }
                if cambio::EN_CURSO.load(Relaxed) {
                    if !baja && matches!(v, VK_MENU | VK_LMENU | VK_RMENU) { cambio::EN_CURSO.store(false, Relaxed); manda(1, 0); }
                    else if baja && v == VK_ESCAPE { cambio::EN_CURSO.store(false, Relaxed); manda(2, 0); return LRESULT(1); }
                    else if baja && matches!(v, VK_LEFT | VK_RIGHT) { manda(0, if v == VK_LEFT { -1 } else { 1 }); return LRESULT(1); }
                }
            }
            if v == VK_LWIN || v == VK_RWIN {
                // si ya figuraba abajo es la repetición automática; así no importa si se perdió algún aviso (Win+L)
                // con un programa de administrador delante, Windows descarta lo que mandemos: retener la tecla la
                // dejaría pegada. Se deja pasar y `barra::al_frente` cambia un Inicio por el otro.
                if sistema::frente_elevado() { SOLA.store(false, Relaxed); return CallNextHookEx(None, n, w, l); }
                if baja { if GetAsyncKeyState(v.0 as i32) >= 0 { SOLA.store(true, Relaxed); } }
                else {
                    if cascada::abierta() && !cascada::fija() { let _ = PostMessageW(Some(b), barra::WM_CASCADA, WPARAM(1), LPARAM(0)); }
                    if SOLA.swap(false, Relaxed) {
                        let _ = PostMessageW(Some(b), barra::WM_INICIO, WPARAM(0), LPARAM(0));
                        if sistema::soltar_tapada(v, k.scanCode) { return LRESULT(1); }
                        tapar();
                    }
                }
            } else if !baja && v == VK_TAB && cascada::abierta() {
                return LRESULT(1);
            } else if baja {
                SOLA.store(false, Relaxed);
                let abajo = |m: VIRTUAL_KEY| GetAsyncKeyState(m.0 as i32) < 0;
                let win = abajo(VK_LWIN) || abajo(VK_RWIN);
                let manda = |m: u32, n: usize| { let _ = PostMessageW(Some(b), m, WPARAM(n), LPARAM(0)); };
                if win && (matches!(v.0, 0x31..=0x39 | 0x44 | 0x45) || v.0 == 0x49 && windows11::win_i() || v.0 == 0x52 && windows11::win_r()) && ![VK_SHIFT, VK_CONTROL, VK_MENU].into_iter().any(abajo) && !sistema::frente_elevado() {
                    // Win+I la configuración y Win+R el cuadro Ejecutar (si se eligieron), Win+E el explorador, Win+D el escritorio, Win+1 a 9 las ventanas de la barra
                    let hecho = match v.0 { 0x45 => { manda(barra::WM_EXPLORADOR, 0); true } 0x44 => { manda(barra::WM_DESPEJAR, 0); true } 0x49 => { manda(barra::WM_CONFIG, 0); true } 0x52 => { manda(barra::WM_ACCESORIO, 0); true } n @ 0x31..=0x39 => { manda(barra::WM_NUMERO, n as usize - 0x31); true } _ => false };
                    if hecho { tapar(); return LRESULT(1); }
                }
                if win && v == VK_TAB && !abajo(VK_CONTROL) && !abajo(VK_MENU) && efectos::on(efectos::K::Cascada) && !sistema::frente_elevado() {
                    // al dejarla apretada avanza a un ritmo que se alcanza a ver
                    if k.time.wrapping_sub(TAB.swap(k.time, Relaxed)) < 110 { TAB.store(k.time.wrapping_sub(60), Relaxed); return LRESULT(1); }
                    let _ = PostMessageW(Some(b), barra::WM_CASCADA, WPARAM(0), LPARAM(if abajo(VK_SHIFT) { -1 } else { 1 }));
                    tapar();
                    return LRESULT(1);
                }
                if win && cascada::abierta() {
                    // Win+flechas movería la ventana de las cartas
                    let d = match v { VK_RIGHT | VK_DOWN => 1, VK_LEFT | VK_UP => -1, VK_ESCAPE => 0, _ => 9 };
                    if d != 9 { let _ = PostMessageW(Some(b), barra::WM_CASCADA, WPARAM(if d == 0 { 2 } else { 0 }), LPARAM(d)); return LRESULT(1); }
                }
                // la otra forma de abrir Inicio, para teclados sin tecla Windows
                if v == VK_ESCAPE && abajo(VK_CONTROL) && !win && !abajo(VK_SHIFT) && !abajo(VK_MENU) { manda(barra::WM_INICIO, 0); return LRESULT(1); }
            }
        }
    }
    CallNextHookEx(None, n, w, l)
}

/// La captura va en un hilo que no hace nada más: si tardara en contestar, Windows la desconecta sin avisar.
/// Por si acaso, se renueva cada tanto.
fn vigilar_teclado() {
    std::thread::spawn(|| unsafe {
        use windows::Win32::System::Threading::*;
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        let poner = || SetWindowsHookExW(WH_KEYBOARD_LL, Some(teclado), None, 0).ok();
        let mut g = poner();
        SetTimer(None, 0, 15_000, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            if m.message == WM_TIMER && !SOLA.load(Relaxed) {
                let n = poner();
                if n.is_some() { if let Some(g) = std::mem::replace(&mut g, n) { let _ = UnhookWindowsHookEx(g); } }
            }
        }
    });
}

fn bucle() {
    unsafe {
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            if explorador::tecla(&m) { continue; }
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_SYSTEM_AWARE);
        match a.first().map(String::as_str) {
            Some("--guardia") => { if let Some(p) = a.get(1).and_then(|p| p.parse().ok()) { sistema::guardia(p) } return; }
            Some("--restaurar") => { sistema::restaurar(); return; }
            _ => {}
        }
        let _ = OleInitialize(None);
        gfx::iniciar();
        // sin esto, Windows podría pedir «inserte un disco» al consultar lectores vacíos
        #[link(name = "kernel32")]
        extern "system" { fn SetErrorMode(m: u32) -> u32; }
        SetErrorMode(1);
        tema::iniciar();
        // Windows nos llama así cuando somos el protector de pantalla
        if protector::atender(&a) { return; }
        // solo para pruebas: los cursores en una lámina, los sonidos de Windows en una carpeta, o el protector unos segundos
        #[cfg(feature = "volcar")]
        match (a.first().map(String::as_str), a.get(1)) {
            (Some("--cursores"), Some(r)) => { cursores::volcar(r); return; }
            (Some("--mascotas"), Some(r)) => { paseo::volcar(r); return; }
            (Some("--compas"), Some(r)) => { medios::iniciar(); compas::volcar(r); return; }
            (Some("--carpetas"), Some(r)) => { asoma::volcar(r); return; }
            (Some("--red"), Some(r)) => { vecindad::volcar(r); return; }
            (Some("--quien"), Some(r)) => { ancla::volcar_quien(r.parse().unwrap_or(0)); return; }
            (Some("--sanar"), _) => { ancla::volcar_sanar(); return; }
            (Some("--tareas"), r) => { tareas::volcar(r.map(String::as_str)); return; }
            (Some("--instalador"), _) => { instalar::probar(); return; }
            (Some("--ajustes"), _) => { ajustes::volcar(); return; }
            (Some("--cuidado"), None) => { cuidado::volcar(); return; }
            (Some("--cuidado"), Some(r)) => { cuidado::volcar_iconos(r); return; }
            (Some("--buscar-datos"), _) => { buscador::volcar(); return; }
            (Some("--musica-datos"), _) => { musica::volcar(); return; }
            (Some("--wmz"), Some(r)) => { wmz::volcar(r, a.get(2).map(String::as_str)); return; }
            (Some("--comprimido"), Some(r)) => { comprimidos::volcar(r); return; }
            (Some("--panel"), _) => { panel::probar(); return bucle(); }
            (Some("--icono"), _) => { imagenes::volcar(&a[1], a.get(2).and_then(|n| n.parse().ok()).unwrap_or(28), a.get(3).map(String::as_str)); return; }
            (Some("--antivirus"), _) => { instalar::indicaciones(); return bucle(); }
            (Some("--sonidos"), Some(r)) => { sonidos::volcar_windows(r); return; }
            (Some("--bloqueo"), Some(r)) => { eprintln!("bloqueo {r}: {}", bloqueo::probar(r == "si")); return; }
            (Some("--protector"), _) => { protector::correr(Some(a.get(1).and_then(|n| n.parse().ok()).unwrap_or(1500)), a.iter().find(|x| x.ends_with(".bgra")).map(String::as_str)); return; }
            _ => {}
        }
        if a.first().map(String::as_str) == Some("--desinstalar") { instalar::desinstalar(a.iter().any(|x| x == "--callado")); return; }
        // solo para pruebas: la Configuración sola, sin barra ni nada más
        #[cfg(feature = "volcar")]
        if a.first().map(String::as_str) == Some("--config") { config::abrir_config(a.get(1).and_then(|n| n.parse().ok()).unwrap_or(0)); return bucle(); }
        // solo para pruebas: la pantalla de apagado (no apaga nada y se cierra sola), o su cuadro dibujado a un archivo
        #[cfg(feature = "volcar")]
        if a.first().map(String::as_str) == Some("--apagar") {
            let q = if a.iter().any(|x| x == "sesion") { apagar::Que::Sesion } else { apagar::Que::Apagar };
            if let Some(r) = a.iter().find(|x| x.ends_with(".bgra")) { apagar::volcar(q, r); return; }
            apagar::probar(q, a.get(1).and_then(|n| n.parse().ok()).unwrap_or(1500));
            return bucle();
        }
        // solo para pruebas: los globos con avisos de verdad, sin barra; una ventana escondida hace de barra
        #[cfg(feature = "volcar")]
        if a.first().map(String::as_str) == Some("--globos") {
            unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { if m == barra::WM_GLOBO { globos::llegar(); return LRESULT(0); } DefWindowProcW(h, m, w, l) }
            sistema::clase(w!("LonghornPrueba"), Some(wp));
            if let Ok(h) = CreateWindowExW(WS_EX_TOOLWINDOW, w!("LonghornPrueba"), None, WS_POPUP, 0, 0, 1, 1, None, None, None, None) { BARRA.store(h.0 as isize, Relaxed); }
            globos::iniciar();
            let fin = std::time::Instant::now() + std::time::Duration::from_millis(a.get(1).and_then(|n| n.parse().ok()).unwrap_or(9000));
            while std::time::Instant::now() < fin { let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); } std::thread::sleep(std::time::Duration::from_millis(30)); }
            return;
        }
        // solo para pruebas: el indicador de volumen, o las barras de las otras pantallas, unos segundos
        #[cfg(feature = "volcar")]
        if matches!(a.first().map(String::as_str), Some("--osd" | "--barra2" | "--globo" | "--cambio")) {
            let dos = a[0] == "--barra2";
            if a[0] == "--globo" { globos::probar(); }
            if a[0] == "--cambio" { cambio::paso(1); }
            let fin = std::time::Instant::now() + std::time::Duration::from_millis(a.get(1).and_then(|n| n.parse().ok()).unwrap_or(2500));
            if a[0] == "--osd" { osd::mostrar(); }
            while std::time::Instant::now() < fin {
                if dos { barra2::pulso(true); }
                for _ in 0..8 { let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); } std::thread::sleep(std::time::Duration::from_millis(50)); }
            }
            barra2::quitar();
            return;
        }
        // solo para pruebas: viste la Configuración de Windows como lo hace la barra, unos segundos
        #[cfg(feature = "volcar")]
        if a.first().map(String::as_str) == Some("--repasar") { for _ in 0..40 { windows11::repasar(&sistema::ventanas()); std::thread::sleep(std::time::Duration::from_millis(400)); } return; }
        // solo para pruebas: las propiedades de varios archivos juntas, unos segundos
        #[cfg(feature = "volcar")]
        if a.first().map(String::as_str) == Some("--propiedades") {
            let v: Vec<std::path::PathBuf> = a[1..].iter().map(Into::into).collect();
            ops::propiedades_de(HWND::default(), &v);
            let fin = std::time::Instant::now() + std::time::Duration::from_secs(6);
            while std::time::Instant::now() < fin { let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); } std::thread::sleep(std::time::Duration::from_millis(20)); }
            return;
        }
        // los accesorios: cada uno en su propio proceso
        match a.first().map(String::as_str) {
            Some("--calculadora") => { calculadora::abrir(); return bucle(); }
            Some("--bloc") => { bloc::abrir(a.get(1).map(|_| a[1..].join(" ")).as_deref()); return bucle(); }
            Some("--ejecutar") => { ejecutar::abrir_con(&a[1..].join(" ")); return bucle(); }
            Some("--musica") => { musica::abrir(a.get(1).map(|_| a[1..].join(" ")).as_deref()); return bucle(); }
            Some("--buscar") => { buscador::abrir_con(&a[1..].join(" ")); return bucle(); }
            _ => {}
        }
        if a.first().map(String::as_str) == Some("--explorador") {
            explorador::modo_solo();
            explorador::abrir_ventana(a.get(1).map(String::as_str));
            return bucle();
        }
        // Windows entrega la ruta tal cual; en «D:\» la barra final se come la comilla
        if let Some(t) = a.first().map(|t| t.trim_matches('"').to_string()).filter(|t| !t.starts_with("--")) {
            let t = if t.len() == 2 && t.ends_with(':') { t + "\\" } else { t };
            let p = std::path::PathBuf::from(&t);
            if visor::sirve(&p) && p.is_file() { explorador::modo_solo(); visor::abrir_archivo(&p); return bucle(); }
            if sistema::entregar(&t) { return; }
            explorador::modo_solo();
            explorador::abrir_ventana(Some(&t));
            return bucle();
        }
        if instalar::ofrecer(a.first().map(String::as_str) == Some("--instalar")) { return; }
        sistema::relevar();
        let _mutex = CreateMutexW(None, false, w!("LonghornShellUnico"));
        if GetLastError() == ERROR_ALREADY_EXISTS { return; }
        sistema::lanzar_guardia();
        let r = barra::crear().and_then(|h| { BARRA.store(h.0 as isize, Relaxed); lateral::crear()?; inicio::crear()?; panel::crear() });
        if let Err(e) = r {
            sistema::restaurar();
            let u = sistema::ws(&format!("Longhorn no pudo iniciar:\n{}", e.message()));
            MessageBoxW(None, PCWSTR(u.as_ptr()), w!("Longhorn"), MB_ICONERROR);
            return;
        }
        sistema::revisar_inicio();
        estilo::poner_al_dia();
        if sistema::quiere_carpetas() { sistema::carpetas(true); }
        medios::iniciar();
        tema::sigue_la_musica();
        clima::iniciar();
        if anime::activo() { anime::petalos(true); }
        if escritorio::quiere() { escritorio::iniciar(); }
        #[cfg(feature = "volcar")]
        arranque::volcar();
        if efectos::on(efectos::K::Arranque) { arranque::mostrar(); }
        alma::iniciar();
        efectos::iniciar();
        renueva::iniciar();
        globos::iniciar();
        cursores::al_dia();
        #[cfg(feature = "volcar")]
        charla::probar_frases();
        vigilar_teclado();
        bandeja::iniciar(barra::hwnd());
        bucle();
        bandeja::cerrar();
        aurora::quitar();
        alma::guardar_alma();
        paseo::quitar();
        escritorio::quitar();
        explorador::guardar_todo();
        lateral::quitar();
        barra2::quitar();
        sistema::desacoplar(barra::hwnd());
        sistema::restaurar();
    }
}
