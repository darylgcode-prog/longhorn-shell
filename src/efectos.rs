//! Interruptores del movimiento y los sonidos.
use crate::{anime, sistema::*};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum K { Aurora, Vistas, Reflejos, Cascada, Paseo, Sonidos, Arranque, Voz, Avisos, Cancion, Compas, Tinte, Vivas }
pub const TODOS: [(K, &str, &str, bool); 13] = [
    (K::Aurora, "aurora", "Fondo Aurora vivo", false),
    (K::Vistas, "vistas", "Miniaturas en vivo al pasar por la barra", true),
    (K::Reflejos, "reflejos", "Reflejos y animaciones", true),
    (K::Cascada, "cascada", "Ventanas en 3D con Win+Tab", true),
    (K::Paseo, "paseo", "La mascota paseando por la pantalla", true),
    (K::Sonidos, "sonidos", "Sonidos", true),
    (K::Arranque, "arranque", "Animación al iniciar", true),
    (K::Voz, "voz", "Vocecita de la mascota", true),
    (K::Avisos, "avisos", "Avisar cuando haya una versión nueva", true),
    (K::Cancion, "cancion", "Colores según la canción que suena", true),
    (K::Compas, "compas", "La música se mueve: onda, disco y barritas", true),
    (K::Tinte, "tinte", "Carpetas del color del tema", true),
    (K::Vivas, "vivas", "Las carpetas se abren y asoman lo que guardan", true),
];
// 0 sin leer, 1 apagado, 2 encendido. El teclado lo consulta desde otro hilo.
static V: [AtomicU8; 13] = [const { AtomicU8::new(0) }; 13];

pub fn on(k: K) -> bool {
    let v = V[k as usize].load(Relaxed);
    if v == 0 { cargar(); return V[k as usize].load(Relaxed) == 2; }
    v == 2
}
fn cargar() {
    let g = leer("efectos.json").and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or_default();
    for (k, n, _, d) in TODOS { V[k as usize].store(1 + g[n].as_bool().unwrap_or(d) as u8, Relaxed); }
}
pub fn primera_vez() -> bool { leer("efectos.json").is_none() }
pub fn guardar_todo() {
    let m: serde_json::Map<String, Value> = TODOS.iter().map(|t| (t.1.into(), json!(on(t.0)))).collect();
    guardar("efectos.json", &Value::Object(m).to_string());
}
pub fn poner(k: K, si: bool) {
    let _ = on(k);
    V[k as usize].store(1 + si as u8, Relaxed);
    guardar_todo();
    match k {
        K::Aurora => if si { crate::aurora::iniciar() } else { crate::aurora::quitar() },
        K::Paseo => if si { crate::adornos::sin_tsuno(); crate::paseo::iniciar() } else { crate::paseo::quitar() },
        K::Sonidos => if si { crate::sonidos::tocar(crate::sonidos::S::Aviso) },
        K::Arranque => if si { crate::arranque::mostrar() },
        K::Voz => if si { crate::sonidos::voz("¡Hola, hola!") },
        // las carpetas ya dibujadas cambian de color
        K::Tinte => crate::tema::renovar(),
        _ => {}
    }
}
/// Hay ánimo de moverse: Windows tiene sus animaciones encendidas (Accesibilidad > Efectos visuales) y no hay juego.
pub fn anima() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::*;
    let mut b = windows::core::BOOL(1);
    unsafe { let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut b as *mut _ as *mut _), Default::default()); }
    b.as_bool() && !juego()
}
/// Animaciones propias, si además Windows las tiene encendidas.
pub fn mueve() -> bool { on(K::Reflejos) && anima() }
pub fn iniciar() {
    if primera_vez() { crate::adornos::sin_tsuno(); guardar_todo(); }
    // una sola vez: quien viene de una versión vieja cambia la Tsuno quieta por la que camina y conversa
    if leer("tsuno_viva.txt").is_none() {
        guardar("tsuno_viva.txt", "1");
        crate::adornos::sin_tsuno();
        let _ = on(K::Paseo);
        V[K::Paseo as usize].store(2, Relaxed);
        guardar_todo();
    }
    if on(K::Aurora) { crate::aurora::iniciar(); }
    if on(K::Paseo) { crate::paseo::iniciar(); }
    let _ = anime::activo();
}
