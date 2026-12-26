//! Versiones nuevas desde GitHub. Solo pregunta cuál es la última publicada; no envía nada.
//! La descarga se comprueba con la huella SHA-256 que publica GitHub antes de reemplazar el programa.
use crate::{alma, efectos, red, sistema::*};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Security::Cryptography::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const REPO: &str = "darylgcode-prog/longhorn-shell";
const YO: &str = env!("CARGO_PKG_VERSION");
#[derive(Clone)]
pub struct Version { pub numero: String, pub notas: String, ruta: String, huella: String }
static HAY: Mutex<Option<Version>> = Mutex::new(None);
static BAJANDO: AtomicBool = AtomicBool::new(false);
pub fn hay() -> Option<Version> { HAY.lock().unwrap().clone() }

fn partes(t: &str) -> Vec<u32> { t.trim_start_matches(['v', 'V']).split('.').map(|p| p.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0)).collect() }
fn mayor(a: &str, b: &str) -> bool { let (mut a, mut b) = (partes(a), partes(b)); a.resize(4, 0); b.resize(4, 0); a > b }

/// Ok(None) si ya está al día.
fn consultar() -> std::result::Result<Option<Version>, String> {
    let v: Value = red::json("api.github.com", &format!("/repos/{REPO}/releases/latest"))?;
    let n = v["tag_name"].as_str().unwrap_or("");
    if !mayor(n, YO) { return Ok(None); }
    let a = v["assets"].as_array().into_iter().flatten().find(|a| a["name"] == "longhorn.exe").ok_or("La versión nueva todavía se está preparando")?;
    let ruta = a["browser_download_url"].as_str().unwrap_or("").strip_prefix("https://github.com").ok_or("Dirección inesperada")?.to_string();
    let huella = a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).ok_or("Falta la huella para comprobar la descarga")?.to_lowercase();
    Ok(Some(Version { numero: n.trim_start_matches('v').into(), notas: v["body"].as_str().unwrap_or("").chars().take(700).collect(), ruta, huella }))
}
pub fn iniciar() {
    limpiar();
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(if cfg!(feature = "volcar") { 5 } else { 100 }));
        let mut dicha = String::new();
        loop {
            if efectos::on(efectos::K::Avisos) && !juego() {
                if let Ok(v) = consultar() {
                    *HAY.lock().unwrap() = v.clone();
                    if let Some(v) = v { if dicha != v.numero { dicha = v.numero.clone(); alma::anunciar(&format!("¡Salió Longhorn {}! Hazme clic y me actualizo", v.numero), alma::Hacer::Actualizar); } }
                }
            }
            std::thread::sleep(Duration::from_secs(6 * 3600));
            // cada día se puede volver a decir
            if alma::segundos() / 21600 % 4 == 0 { dicha.clear(); }
        }
    });
}
/// A pedido: siempre contesta algo.
pub fn buscar_ahora() {
    std::thread::spawn(|| match consultar() {
        Ok(Some(v)) => { *HAY.lock().unwrap() = Some(v.clone()); alma::anunciar(&format!("¡Salió Longhorn {}! Hazme clic y me actualizo", v.numero), alma::Hacer::Actualizar); }
        Ok(None) => alma::anunciar(&format!("Ya tienes la última versión, la {YO}"), alma::Hacer::Nada),
        Err(e) => alma::anunciar(&format!("No pude ver si hay versión nueva. {e}"), alma::Hacer::Nada),
    });
}
fn huella(b: &[u8]) -> String {
    let mut o = [0u8; 32];
    unsafe { if BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, b, &mut o).0 != 0 { return String::new(); } }
    o.iter().map(|x| format!("{x:02x}")).collect()
}
fn vieja() -> std::path::PathBuf { std::path::PathBuf::from(yo()).with_extension("anterior.exe") }
/// La versión anterior se guarda hasta que la nueva lleve un rato funcionando.
fn limpiar() { std::thread::spawn(|| { std::thread::sleep(Duration::from_secs(90)); let _ = std::fs::remove_file(vieja()); }); }

/// Pregunta, descarga, comprueba y se reemplaza.
pub fn actualizar() {
    let Some(v) = hay() else { return buscar_ahora() };
    if BAJANDO.swap(true, Relaxed) { return; }
    let t = ws(&format!("Hay una versión nueva: Longhorn {} (tienes la {YO}).\n\n{}\n\nSe descarga de GitHub, se comprueba y Longhorn se reinicia solo. ¿La instalo?", v.numero, v.notas.trim()));
    std::thread::spawn(move || {
        if unsafe { MessageBoxW(None, PCWSTR(t.as_ptr()), w!("Actualizar Longhorn"), MB_YESNO | MB_ICONINFORMATION | MB_TOPMOST | MB_SETFOREGROUND) } == IDYES {
            alma::anunciar("Descargando… no apagues el computador", alma::Hacer::Nada);
            if let Err(e) = instalar(&v) { alma::anunciar(&format!("No pude actualizarme. {e}"), alma::Hacer::Nada); }
        }
        BAJANDO.store(false, Relaxed);
    });
}
fn instalar(v: &Version) -> std::result::Result<(), String> {
    let (c, b) = red::bajar("github.com", &v.ruta, 80_000_000, &|_, _| true)?;
    if c != 200 { return Err(format!("GitHub respondió con el error {c}")); }
    if !b.starts_with(b"MZ") || huella(&b) != v.huella { return Err("La descarga llegó dañada y la descarté".into()); }
    let mio = std::path::PathBuf::from(yo());
    let nuevo = mio.with_extension("nuevo.exe");
    std::fs::write(&nuevo, &b).map_err(|_| "No puedo escribir en la carpeta donde está Longhorn")?;
    let _ = std::fs::remove_file(vieja());
    // Windows deja cambiarle el nombre a un programa abierto, no borrarlo
    std::fs::rename(&mio, vieja()).map_err(|_| "Windows no me dejó cambiar el programa")?;
    if std::fs::rename(&nuevo, &mio).is_err() { let _ = std::fs::rename(vieja(), &mio); return Err("Windows no me dejó cambiar el programa".into()); }
    // la nueva le pide a esta que cierre y toma su lugar
    abrir(&mio.to_string_lossy(), "");
    Ok(())
}
#[cfg(test)]
mod tests { #[test] fn orden() { assert!(super::mayor("v0.15.0", "0.14.0")); assert!(super::mayor("0.14.1", "0.14")); assert!(!super::mayor("v0.14.0", "0.14.0")); assert!(super::mayor("0.100.0", "0.99.9")); assert!(!super::mayor("", "0.1.0")); } }
