//! Iconos y miniaturas en hilos aparte: la ventana nunca espera al disco.
use crate::gfx::{icono_de, imagen_de, Pix};
use std::collections::HashMap;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, LazyLock, Mutex, Once};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const WM_IMAGEN: u32 = WM_USER + 31;

#[derive(Clone, Copy, PartialEq)]
pub enum Tipo { Icono, Miniatura, /** solo por el nombre: el archivo no está en disco */ Nombre(bool) }
struct Pedido { clave: String, ruta: PathBuf, px: i32, tipo: Tipo, h: isize }

static COLA: LazyLock<(Mutex<Vec<Pedido>>, Condvar)> = LazyLock::new(Default::default);
static LISTAS: LazyLock<Mutex<HashMap<String, Option<Arc<Pix>>>>> = LazyLock::new(Default::default);
static HILOS: Once = Once::new();

/// Devuelve la imagen si ya está; si no, la pide y avisará con WM_IMAGEN.
pub fn pedir(h: HWND, clave: String, ruta: PathBuf, px: i32, tipo: Tipo) -> Option<Arc<Pix>> {
    let mut m = LISTAS.lock().unwrap();
    if let Some(i) = m.get(&clave) { return i.clone(); }
    if m.len() > 900 { m.clear(); }
    m.insert(clave.clone(), None);
    drop(m);
    HILOS.call_once(|| for _ in 0..3 { std::thread::spawn(hilo); });
    COLA.0.lock().unwrap().push(Pedido { clave, ruta, px, tipo, h: h.0 as isize });
    COLA.1.notify_one();
    None
}
pub fn olvidar(prefijo: &str) { LISTAS.lock().unwrap().retain(|k, _| !k.starts_with(prefijo)); }

fn hilo() {
    unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
    loop {
        let mut q = COLA.0.lock().unwrap();
        // lo último pedido es lo que se está viendo ahora
        let p = loop { match q.pop() { Some(p) => break p, None => q = COLA.1.wait(q).unwrap() } };
        drop(q);
        if let Some(i) = hacer(&p) {
            LISTAS.lock().unwrap().insert(p.clave, Some(Arc::new(i)));
            unsafe { let _ = PostMessageW(Some(HWND(p.h as *mut _)), WM_IMAGEN, WPARAM(0), LPARAM(0)); }
        }
    }
}
fn hacer(p: &Pedido) -> Option<Pix> {
    let u: Vec<u16> = p.ruta.as_os_str().encode_wide().chain([0]).collect();
    unsafe {
        if let Tipo::Nombre(dir) = p.tipo {
            let mut fi = SHFILEINFOW::default();
            SHGetFileInfoW(PCWSTR(u.as_ptr()), if dir { FILE_ATTRIBUTE_DIRECTORY } else { FILE_ATTRIBUTE_NORMAL }, Some(&mut fi), size_of::<SHFILEINFOW>() as u32,
                SHGFI_USEFILEATTRIBUTES | SHGFI_ICON | if p.px > 20 { SHGFI_LARGEICON } else { SHGFI_SMALLICON });
            if fi.hIcon.is_invalid() { return None; }
            let r = Pix::de_hicon(fi.hIcon, if p.px > 20 { 32 } else { 16 });
            let _ = DestroyIcon(fi.hIcon);
            return r;
        }
        let it: IShellItem = SHCreateItemFromParsingName(PCWSTR(u.as_ptr()), None).ok()?;
        if p.tipo == Tipo::Miniatura {
            if let Some(i) = imagen_de(&it, p.px, SIIGBF_THUMBNAILONLY) { return Some(i); }
            if es_imagen(&p.ruta) { if let Some(i) = Pix::de_archivo(&p.ruta, p.px) { return Some(i); } }
        }
        icono_de(&it, p.px)
    }
}
pub fn ext(p: &std::path::Path) -> String { p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() }
pub fn es_imagen(p: &std::path::Path) -> bool { matches!(ext(p).as_str(), "png" | "jpg" | "jpeg" | "gif" | "bmp" | "tif" | "tiff" | "ico") }
pub fn con_miniatura(p: &std::path::Path) -> bool {
    es_imagen(p) || matches!(ext(p).as_str(), "webp" | "heic" | "avif" | "svg" | "jfif" | "mp4" | "m4v" | "mkv" | "mov" | "avi" | "webm" | "wmv" | "mpg" | "mpeg" | "3gp" | "mts" | "m2ts" | "m4a" | "wma" | "pdf" | "docx" | "pptx" | "xlsx" | "psd" | "mp3" | "flac")
}

/// Solo para pruebas: cómo llega el icono de un archivo y cuántos de sus píxeles no cumplen «color <= transparencia».
#[cfg(feature = "volcar")]
pub fn volcar(ruta: &str, px: i32, salida: Option<&str>) {
    unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
    let p = Pedido { clave: String::new(), ruta: ruta.into(), px, tipo: Tipo::Icono, h: 0 };
    let Some(i) = hacer(&p) else { eprintln!("sin icono"); return };
    let (mut medios, mut malos, mut peor) = (0, 0, 0);
    for q in &i.d {
        let a = q >> 24;
        if a > 0 && a < 255 { medios += 1; }
        let m = (q >> 16 & 255).max(q >> 8 & 255).max(q & 255);
        if m > a { malos += 1; peor = peor.max(m - a); }
    }
    eprintln!("{}x{}: {} a medias, {} con color mayor que su transparencia (el peor por {})", i.w, i.h, medios, malos, peor);
    // unos cuantos píxeles a medias, como (rojo, verde, azul, transparencia), repartidos por la imagen
    let m: Vec<_> = i.d.iter().filter(|q| (1..255).contains(&(*q >> 24))).collect();
    eprintln!("muestra: {:?}", m.iter().step_by((m.len() / 7).max(1)).take(7).map(|q| (*q >> 16 & 255, *q >> 8 & 255, *q & 255, *q >> 24)).collect::<Vec<_>>());
    if let Some(s) = salida { let b: Vec<u8> = i.d.iter().flat_map(|q| q.to_le_bytes()).collect(); let _ = std::fs::write(s, b); }
}
