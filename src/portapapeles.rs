//! Portapapeles compatible con el Explorador de Windows: texto y listas de archivos.
use crate::sistema::ws;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::UI::Shell::*;

const TEXTO: u32 = 13;
pub const ARCHIVOS: u32 = 15;

pub unsafe fn memoria(d: &[u8]) -> Option<HGLOBAL> {
    let h = GlobalAlloc(GMEM_MOVEABLE, d.len()).ok()?;
    let p = GlobalLock(h) as *mut u8;
    if p.is_null() { return None; }
    std::ptr::copy_nonoverlapping(d.as_ptr(), p, d.len());
    let _ = GlobalUnlock(h);
    Some(h)
}
fn abierto<T>(f: impl FnOnce() -> T) -> Option<T> {
    unsafe {
        // otro programa puede tenerlo tomado un instante
        for _ in 0..8 {
            if OpenClipboard(None).is_ok() { let r = f(); let _ = CloseClipboard(); return Some(r); }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        None
    }
}
fn bytes(v: &[u16]) -> Vec<u8> { v.iter().flat_map(|c| c.to_le_bytes()).collect() }

pub fn poner_texto(s: &str) {
    abierto(|| unsafe {
        let _ = EmptyClipboard();
        if let Some(m) = memoria(&bytes(&ws(s))) { let _ = SetClipboardData(TEXTO, Some(HANDLE(m.0))); }
    });
}
pub fn leer_texto() -> Option<String> {
    abierto(|| unsafe {
        let h = HGLOBAL(GetClipboardData(TEXTO).ok()?.0);
        let p = GlobalLock(h) as *const u16;
        if p.is_null() { return None; }
        let s = PCWSTR(p).to_string().ok();
        let _ = GlobalUnlock(h);
        s
    }).flatten()
}
fn formato_efecto() -> u32 { unsafe { RegisterClipboardFormatW(w!("Preferred DropEffect")) } }

pub fn dropfiles(v: &[PathBuf]) -> Vec<u8> {
    let mut d: Vec<u8> = vec![];
    for n in [20u32, 0, 0, 0, 1] { d.extend(n.to_le_bytes()); } // DROPFILES en Unicode
    for p in v { d.extend(bytes(&p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>())); }
    d.extend([0, 0]);
    d
}
pub fn poner_archivos(v: &[PathBuf], mover: bool) {
    let d = dropfiles(v);
    abierto(|| unsafe {
        let _ = EmptyClipboard();
        if let Some(m) = memoria(&d) { let _ = SetClipboardData(ARCHIVOS, Some(HANDLE(m.0))); }
        if let Some(m) = memoria(&(if mover { 2u32 } else { 5 }).to_le_bytes()) { let _ = SetClipboardData(formato_efecto(), Some(HANDLE(m.0))); }
    });
}
pub unsafe fn rutas(h: HDROP) -> Vec<PathBuf> {
    (0..DragQueryFileW(h, u32::MAX, None)).map(|i| {
        let n = DragQueryFileW(h, i, None) as usize;
        let mut b = vec![0u16; n + 1];
        DragQueryFileW(h, i, Some(&mut b));
        PathBuf::from(std::ffi::OsString::from_wide(&b[..n]))
    }).collect()
}
/// Archivos copiados o cortados, y si hay que moverlos.
pub fn leer_archivos() -> Option<(Vec<PathBuf>, bool)> {
    abierto(|| unsafe {
        let v = rutas(HDROP(GetClipboardData(ARCHIVOS).ok()?.0));
        let mover = GetClipboardData(formato_efecto()).ok().map(|h| {
            let h = HGLOBAL(h.0);
            let p = GlobalLock(h) as *const u32;
            let e = if p.is_null() { 0 } else { *p };
            let _ = GlobalUnlock(h);
            e & 2 != 0 && e & 1 == 0
        }).unwrap_or(false);
        Some((v, mover))
    }).flatten()
}
pub fn vaciar() { abierto(|| unsafe { let _ = EmptyClipboard(); }); }
