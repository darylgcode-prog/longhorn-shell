//! Longhorn Shell: barra, menú Inicio, barra lateral y explorador para Windows 11.
//! No modifica archivos del sistema; al salir deja todo como estaba.
#![windows_subsystem = "windows"]
#![allow(unsafe_op_in_unsafe_fn)]
mod adornos;
mod alma;
mod ancla;
mod anime;
mod archivos;
mod arranque;
mod aurora;
mod aviso;
mod bandeja;
mod barra;
mod calculo;
mod cascada;
mod charla;
mod cielo;
mod campo;
mod clima;
mod config;
mod diseno;
mod efectos;
mod entrada;
mod escritorio;
mod estilo;
mod explorador;
mod fondos;
mod gfx;
mod imagenes;
mod inicio;
mod lateral;
mod instalar;
mod letras;
mod medios;
mod mira;
mod ops;
mod panel;
mod partes;
mod paseo;
mod portapapeles;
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

use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

static BARRA: AtomicIsize = AtomicIsize::new(0);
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
                if win && (matches!(v.0, 0x31..=0x39 | 0x44 | 0x45) || v.0 == 0x49 && windows11::win_i()) && ![VK_SHIFT, VK_CONTROL, VK_MENU].into_iter().any(abajo) && !sistema::frente_elevado() {
                    // Win+I la configuración (si se eligió), Win+E el explorador, Win+D el escritorio, Win+1 a 9 las ventanas de la barra
                    let hecho = match v.0 { 0x45 => { manda(barra::WM_EXPLORADOR, 0); true } 0x44 => { manda(barra::WM_DESPEJAR, 0); true } 0x49 => { manda(barra::WM_CONFIG, 0); true } n @ 0x31..=0x39 => { manda(barra::WM_NUMERO, n as usize - 0x31); true } _ => false };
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
        if a.first().map(String::as_str) == Some("--desinstalar") { instalar::desinstalar(a.iter().any(|x| x == "--callado")); return; }
        // solo para pruebas: la Configuración sola, sin barra ni nada más
        #[cfg(feature = "volcar")]
        if a.first().map(String::as_str) == Some("--config") { config::abrir_config(a.get(1).and_then(|n| n.parse().ok()).unwrap_or(0)); return bucle(); }
        // solo para pruebas: viste la Configuración de Windows como lo hace la barra, unos segundos
        #[cfg(feature = "volcar")]
        if a.first().map(String::as_str) == Some("--repasar") { for _ in 0..40 { windows11::repasar(&sistema::ventanas()); std::thread::sleep(std::time::Duration::from_millis(400)); } return; }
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
        clima::iniciar();
        if anime::activo() { anime::petalos(true); }
        if escritorio::quiere() { escritorio::iniciar(); }
        #[cfg(feature = "volcar")]
        arranque::volcar();
        if efectos::on(efectos::K::Arranque) { arranque::mostrar(); }
        alma::iniciar();
        efectos::iniciar();
        renueva::iniciar();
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
        sistema::desacoplar(barra::hwnd());
        sistema::restaurar();
    }
}
