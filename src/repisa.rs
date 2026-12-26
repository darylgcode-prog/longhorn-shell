//! Repisa: un lugar donde dejar archivos de varias carpetas y llevárselos juntos. Guarda solo la ubicación, no copias.
use crate::{portapapeles as pp, sistema::*};
use std::cell::RefCell;
use std::path::PathBuf;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::*;

thread_local! { static COSAS: RefCell<Option<Vec<PathBuf>>> = const { RefCell::new(None) }; }
fn con<T>(f: impl FnOnce(&mut Vec<PathBuf>) -> T) -> T {
    COSAS.with_borrow_mut(|c| f(c.get_or_insert_with(|| leer("repisa.txt").unwrap_or_default().lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect())))
}
fn anotar() { let t = con(|v| v.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n")); guardar("repisa.txt", &t); }
pub fn cosas() -> Vec<PathBuf> { con(|v| v.clone()) }
pub fn quitar(i: usize) { con(|v| if i < v.len() { v.remove(i); }); anotar(); }
pub fn vaciar() { con(|v| v.clear()); anotar(); }
/// Saca de la lista lo que ya no está donde estaba. Se llama después de arrastrar.
pub fn limpiar() { con(|v| v.retain(|p| p.to_string_lossy().starts_with("\\\\") || p.symlink_metadata().is_ok())); anotar(); }

#[implement(IDropTarget)]
pub struct Recibe { h: HWND, aviso: fn(bool), sirve: RefCell<bool> }
pub fn registrar(h: HWND, aviso: fn(bool)) { let t: IDropTarget = Recibe { h, aviso, sirve: RefCell::new(false) }.into(); unsafe { let _ = RegisterDragDrop(h, &t); } }

fn formato() -> FORMATETC { FORMATETC { cfFormat: pp::ARCHIVOS as u16, dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32, ..Default::default() } }
/// Solo se anota dónde está: se pide «vínculo», o «copia» si el origen no lo admite. Nunca «mover».
fn efecto(si: bool, posibles: DROPEFFECT) -> DROPEFFECT { if !si { DROPEFFECT_NONE } else if posibles.0 & DROPEFFECT_LINK.0 != 0 { DROPEFFECT_LINK } else { DROPEFFECT(posibles.0 & DROPEFFECT_COPY.0) } }
impl IDropTarget_Impl for Recibe_Impl {
    fn DragEnter(&self, o: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            let si = o.as_ref().is_some_and(|o| o.QueryGetData(&formato()) == S_OK);
            *self.sirve.borrow_mut() = si;
            *e = efecto(si, *e);
        }
        (self.aviso)(true);
        Ok(())
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, _: &POINTL, e: *mut DROPEFFECT) -> Result<()> { unsafe { *e = efecto(*self.sirve.borrow(), *e); } Ok(()) }
    fn DragLeave(&self) -> Result<()> { (self.aviso)(false); Ok(()) }
    fn Drop(&self, o: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        let _ = self.h;
        unsafe {
            let v = o.as_ref().and_then(|o| o.GetData(&formato()).ok()).map(|mut m| { let v = pp::rutas(HDROP(m.u.hGlobal.0)); ReleaseStgMedium(&mut m); v }).unwrap_or_default();
            *e = efecto(!v.is_empty(), *e);
            con(|c| for p in v { if !c.contains(&p) { c.push(p); } });
            anotar();
        }
        (self.aviso)(false);
        Ok(())
    }
}
