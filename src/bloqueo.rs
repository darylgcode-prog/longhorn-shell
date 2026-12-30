//! La pantalla de bloqueo, a juego con Longhorn. Guarda la imagen que había para poder devolverla.
use crate::{gfx::*, sistema::*};
use std::path::Path;
use windows::core::*;
use windows::Storage::{StorageFile, Streams::DataReader};
use windows::System::UserProfile::LockScreen;
use windows::Win32::System::Com::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Donde Windows anota si la pantalla de bloqueo va cambiando sola de imagen.
const GIRA: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager";
const ANTES: &str = "bloqueo_antes.jpg";

pub fn activo() -> bool { leer("bloqueo.txt").as_deref() == Some("1") }
/// Windows contesta en otro hilo; si no acepta el cambio, el interruptor vuelve solo a como estaba.
pub fn poner(si: bool) {
    guardar("bloqueo.txt", if si { "1" } else { "0" });
    let cual = if crate::diseno::colina() { 1 } else if crate::anime::activo() { 2 } else { 0 };
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        if !(if si { vestir(cual) } else { devolver() }) { guardar("bloqueo.txt", if si { "0" } else { "1" }); }
    });
}
fn fijar(p: &Path) -> Result<()> {
    let f = StorageFile::GetFileFromPathAsync(&HSTRING::from(p.to_string_lossy().as_ref()))?.join()?;
    LockScreen::SetImageFileAsync(&f)?.join()
}
/// La imagen del diseño en uso: la colina, el fondo de Tsuno, o la aurora de noche al tamaño de la pantalla.
fn imagen(p: &Path, cual: u8) -> bool {
    match cual {
        1 => std::fs::write(p, crate::diseno::FONDO).is_ok(),
        2 => std::fs::write(p, crate::anime::FONDO).is_ok(),
        _ => {
            let (w, a) = unsafe { (GetSystemMetrics(SM_CXSCREEN).max(640), GetSystemMetrics(SM_CYSCREEN).max(400)) };
            let mut px = vec![0xFF00_0000u32; (w * a) as usize];
            crate::cielo::Cielo::nuevo(w as usize, a as usize).pintar(&mut px, 37.0, 22.5, false, 4);
            guardar_jpg(&Pix { w, h: a, d: px }, p)
        }
    }
}
fn vestir(cual: u8) -> bool {
    let antes = carpeta().join(ANTES);
    if leer("bloqueo_antes.json").is_none() {
        // si Windows iba cambiando la imagen solo, basta con devolverle ese ajuste; si era una foto fija, se guarda
        let giraba = reg_num(GIRA, "RotatingLockScreenEnabled") == Some(1);
        reg_recordar("bloqueo_antes.json", &[(GIRA.into(), "RotatingLockScreenEnabled".into()), (GIRA.into(), "RotatingLockScreenOverlayEnabled".into())]);
        let b = (|| -> Result<Vec<u8>> {
            if giraba { return Ok(vec![]); }
            let s = LockScreen::GetImageStream()?;
            let n = s.Size()? as u32;
            let l = DataReader::CreateDataReader(&s.GetInputStreamAt(0)?)?;
            l.LoadAsync(n)?.join()?;
            let mut b = vec![0u8; n as usize];
            l.ReadBytes(&mut b)?;
            Ok(b)
        })();
        if let Ok(b) = b { if !b.is_empty() { let _ = std::fs::write(&antes, b); } }
    }
    let p = carpeta().join("bloqueo.jpg");
    imagen(&p, cual) && fijar(&p).is_ok()
}
/// Vuelve la imagen que había. No hace nada si nunca se cambió.
fn devolver() -> bool {
    if leer("bloqueo_antes.json").is_none() { return true; }
    let antes = carpeta().join(ANTES);
    if antes.exists() && fijar(&antes).is_err() { return false; }
    // si Windows iba cambiando la imagen solo, vuelve a hacerlo
    reg_devolver("bloqueo_antes.json");
    let _ = std::fs::remove_file(antes);
    true
}
/// Para cuando se quita Longhorn: espera a que Windows termine.
pub fn devolver_ya() {
    borrar("bloqueo.txt");
    let _ = std::thread::spawn(|| unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); devolver() }).join();
}
/// Solo para pruebas: pone o devuelve la imagen esperando la respuesta de Windows.
#[cfg(feature = "volcar")]
pub fn probar(si: bool) -> bool {
    let cual = if crate::diseno::colina() { 1 } else if crate::anime::activo() { 2 } else { 0 };
    std::thread::spawn(move || unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); if si { vestir(cual) } else { devolver() } }).join().unwrap_or(false)
}
