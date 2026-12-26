//! Operaciones con archivos a través del propio Windows: copiar, papelera, menús y arrastrar.
use crate::{portapapeles as pp, sistema::*};
use std::cell::RefCell;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn ancha(p: &Path) -> Vec<u16> { p.as_os_str().encode_wide().chain([0]).collect() }

fn en_hilo(h: HWND, que: u32, v: Vec<PathBuf>, destino: Option<PathBuf>, banderas: u32) {
    let h = h.0 as isize;
    std::thread::spawn(move || unsafe {
        let _ = OleInitialize(None);
        // al mover o copiar una carpeta, su aspecto va con ella
        let pares: Vec<(PathBuf, PathBuf)> = destino.iter().flat_map(|d| v.iter().filter_map(|p| Some((p.clone(), d.join(p.file_name()?))))).filter(|(p, q)| !q.exists() && crate::estilo::tiene(p)).collect();
        let mut a: Vec<u16> = v.iter().flat_map(|p| ancha(p)).collect();
        a.push(0);
        let mut b = destino.map(|d| ancha(&d)).unwrap_or_default();
        b.push(0);
        let mut o = SHFILEOPSTRUCTW { hwnd: HWND(h as *mut _), wFunc: que, pFrom: PCWSTR(a.as_ptr()), pTo: PCWSTR(b.as_ptr()), fFlags: banderas as u16, ..Default::default() };
        SHFileOperationW(&mut o);
        let (idos, copias): (Vec<_>, Vec<_>) = pares.into_iter().filter(|p| p.1.exists()).partition(|p| !p.0.exists());
        crate::estilo::mover(&idos);
        crate::estilo::copiar(&copias);
        crate::archivos::invalidar_indice();
    });
}
/// Papelera por defecto; Windows pide confirmación según su propia configuración.
pub fn eliminar(h: HWND, v: Vec<PathBuf>, para_siempre: bool) {
    if v.is_empty() { return; }
    en_hilo(h, FO_DELETE, v, None, if para_siempre { 0 } else { FOF_ALLOWUNDO.0 | FOF_WANTNUKEWARNING.0 });
}
pub fn llevar(h: HWND, v: Vec<PathBuf>, d: &Path, mover: bool) {
    let mismo = v.iter().all(|p| p.parent() == Some(d));
    if v.is_empty() || (mover && mismo) { return; }
    // copiar sobre la misma carpeta crea «x - copia» en vez de preguntar
    let f = FOF_ALLOWUNDO.0 | FOF_NOCONFIRMMKDIR.0 | if mismo { FOF_RENAMEONCOLLISION.0 } else { 0 };
    en_hilo(h, if mover { FO_MOVE } else { FO_COPY }, v, Some(d.into()), f);
}
pub fn pegar(h: HWND, d: &Path) {
    if let Some((v, m)) = pp::leer_archivos() { if m { pp::vaciar(); } llevar(h, v, d, m); }
}
pub fn abrir_archivo(h: HWND, p: &Path) {
    let (a, d) = (ancha(p), ancha(p.parent().unwrap_or(p)));
    unsafe { ShellExecuteW(Some(h), None, PCWSTR(a.as_ptr()), None, PCWSTR(d.as_ptr()), SW_SHOWNORMAL); }
}
/// Deja escoger el programa: si este visor es el predeterminado, «abrir» volvería aquí mismo.
pub fn elegir_programa(h: HWND, p: &Path) {
    unsafe { ShellExecuteW(Some(h), w!("openas"), PCWSTR(ancha(p).as_ptr()), None, None, SW_SHOWNORMAL); }
}
pub fn terminal(d: &Path) {
    let (dir, args) = (ancha(d), ws("-d ."));
    unsafe {
        if ShellExecuteW(None, None, w!("wt.exe"), PCWSTR(args.as_ptr()), PCWSTR(dir.as_ptr()), SW_SHOWNORMAL).0 as usize <= 32 {
            ShellExecuteW(None, None, w!("cmd.exe"), None, PCWSTR(dir.as_ptr()), SW_SHOWNORMAL);
        }
    }
}

struct Pidls(Vec<*mut ITEMIDLIST>);
impl Drop for Pidls { fn drop(&mut self) { for p in &self.0 { unsafe { CoTaskMemFree(Some(*p as *const _)) } } } }

/// Objeto del shell (menú, datos…) para varios archivos de una misma carpeta.
fn objeto<T: Interface>(h: HWND, v: &[PathBuf]) -> Option<T> {
    unsafe {
        let padre = v.first()?.parent();
        let mut ps = Pidls(vec![]);
        let mut carpeta: Option<IShellFolder> = None;
        let mut hijos = vec![];
        for p in v.iter().filter(|p| p.parent() == padre) {
            let mut id = std::ptr::null_mut();
            SHParseDisplayName(PCWSTR(ancha(p).as_ptr()), None, &mut id, 0, None).ok()?;
            ps.0.push(id);
            let mut c = std::ptr::null_mut();
            let f: IShellFolder = SHBindToParent(id, Some(&mut c)).ok()?;
            hijos.push(c as *const ITEMIDLIST);
            carpeta.get_or_insert(f);
        }
        carpeta?.GetUIObjectOf(h, &hijos, None).ok()
    }
}

thread_local! { static MENU: RefCell<Option<IContextMenu2>> = const { RefCell::new(None) }; }
/// Los submenús de Windows («Abrir con», «Enviar a») se dibujan solos si se les pasan sus mensajes.
pub fn mensaje_menu(m: u32, w: WPARAM, l: LPARAM) -> bool {
    if !matches!(m, WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM) { return false; }
    let c = MENU.with(|x| x.borrow().clone());
    c.is_some_and(|c| unsafe { c.HandleMenuMsg(m, w, l).is_ok() })
}

pub enum Eleccion { Nada, Extra(usize), Renombrar, Navegar }
/// Menú contextual real de Windows, con opciones nuestras al principio.
pub fn menu(h: HWND, v: &[PathBuf], carpeta: bool, extras: &[&str]) -> Eleccion {
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return Eleccion::Nada };
        for (i, t) in extras.iter().enumerate() { let _ = AppendMenuW(m, MF_STRING, 0x7000 + i, PCWSTR(ws(t).as_ptr())); }
        if !extras.is_empty() { let _ = AppendMenuW(m, MF_SEPARATOR, 0, None); }
        let cm: Option<IContextMenu> = objeto(h, v);
        if let Some(c) = &cm {
            let f = CMF_CANRENAME | if GetKeyState(VK_SHIFT.0 as i32) < 0 { CMF_EXTENDEDVERBS } else { CMF_NORMAL };
            let _ = c.QueryContextMenu(m, GetMenuItemCount(Some(m)) as u32, 1, 0x6FFF, f);
            MENU.with(|x| *x.borrow_mut() = c.cast().ok());
        }
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let n = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, None, h, None).0 as usize;
        let mut o = Eleccion::Nada;
        if n >= 0x7000 { o = Eleccion::Extra(n - 0x7000); }
        else if let (true, Some(c)) = (n > 0, &cm) {
            let mut b = [0u16; 64];
            let _ = c.GetCommandString(n - 1, GCS_VERBW, None, PSTR(b.as_mut_ptr() as *mut u8), 64);
            let verbo = String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]).to_lowercase();
            match verbo.as_str() {
                "rename" => o = Eleccion::Renombrar,
                "open" | "explore" if carpeta => o = Eleccion::Navegar,
                "cut" => pp::poner_archivos(v, true),
                "copy" => pp::poner_archivos(v, false),
                _ => {
                    let i = CMINVOKECOMMANDINFO { cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32, hwnd: h, lpVerb: PCSTR((n - 1) as *const u8), nShow: SW_SHOWNORMAL.0, ..Default::default() };
                    let _ = c.InvokeCommand(&i);
                }
            }
        }
        MENU.with(|x| *x.borrow_mut() = None);
        let _ = DestroyMenu(m);
        o
    }
}
pub fn menu_simple(h: HWND, items: &[(&str, bool)]) -> Option<usize> {
    unsafe {
        let m = CreatePopupMenu().ok()?;
        for (i, (t, activo)) in items.iter().enumerate() {
            let f = if t.is_empty() { MF_SEPARATOR } else if *activo { MF_STRING } else { MF_GRAYED };
            let _ = AppendMenuW(m, f, i + 1, PCWSTR(ws(t).as_ptr()));
        }
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let n = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, None, h, None).0 as usize;
        let _ = DestroyMenu(m);
        n.checked_sub(1)
    }
}
pub fn propiedades(h: HWND, p: &Path) { unsafe { let _ = SHObjectProperties(Some(h), SHOP_FILEPATH, PCWSTR(ancha(p).as_ptr()), None); } }

/// Datos para arrastrar archivos aunque vengan de carpetas distintas.
fn datos(h: HWND, v: &[PathBuf]) -> Option<IDataObject> {
    if v.iter().all(|p| p.parent() == v[0].parent()) { return objeto(h, v); }
    Some(Lista(v.to_vec()).into())
}
/// Lista de archivos en el formato que entienden Windows y casi todos los programas.
#[implement(IDataObject)]
struct Lista(Vec<PathBuf>);
fn es_lista(f: *const FORMATETC) -> bool { unsafe { f.as_ref().is_some_and(|f| f.cfFormat == pp::ARCHIVOS as u16 && f.tymed & TYMED_HGLOBAL.0 as u32 != 0 && f.dwAspect == DVASPECT_CONTENT.0) } }
impl IDataObject_Impl for Lista_Impl {
    fn GetData(&self, f: *const FORMATETC) -> Result<STGMEDIUM> {
        if !es_lista(f) { return Err(DV_E_FORMATETC.into()); }
        let h = unsafe { pp::memoria(&pp::dropfiles(&self.0)) }.ok_or(E_OUTOFMEMORY)?;
        Ok(STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: h }, ..Default::default() })
    }
    fn GetDataHere(&self, _: *const FORMATETC, _: *mut STGMEDIUM) -> Result<()> { Err(E_NOTIMPL.into()) }
    fn QueryGetData(&self, f: *const FORMATETC) -> HRESULT { if es_lista(f) { S_OK } else { DV_E_FORMATETC } }
    fn GetCanonicalFormatEtc(&self, _: *const FORMATETC, o: *mut FORMATETC) -> HRESULT { unsafe { if let Some(o) = o.as_mut() { o.ptd = std::ptr::null_mut(); } } E_NOTIMPL }
    fn SetData(&self, _: *const FORMATETC, _: *const STGMEDIUM, _: BOOL) -> Result<()> { Err(E_NOTIMPL.into()) }
    fn EnumFormatEtc(&self, d: u32) -> Result<IEnumFORMATETC> {
        if d != DATADIR_GET.0 as u32 { return Err(E_NOTIMPL.into()); }
        unsafe { SHCreateStdEnumFmtEtc(&[FORMATETC { cfFormat: pp::ARCHIVOS as u16, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 }]) }
    }
    fn DAdvise(&self, _: *const FORMATETC, _: u32, _: Ref<IAdviseSink>) -> Result<u32> { Err(OLE_E_ADVISENOTSUPPORTED.into()) }
    fn DUnadvise(&self, _: u32) -> Result<()> { Err(OLE_E_ADVISENOTSUPPORTED.into()) }
    fn EnumDAdvise(&self) -> Result<IEnumSTATDATA> { Err(OLE_E_ADVISENOTSUPPORTED.into()) }
}
pub fn arrastrar(h: HWND, v: &[PathBuf]) {
    if let Some(d) = datos(h, v) {
        let (f, s) = (DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK, IDropSource::from(Origen));
        unsafe {
            // la imagen que acompaña al puntero la pone el shell
            if let Ok(a) = CoCreateInstance::<_, IDragSourceHelper>(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER) { let _ = a.InitializeFromWindow(Some(h), None, &d); }
            let mut e = DROPEFFECT_NONE;
            let _ = DoDragDrop(&d, &s, f, &mut e);
        }
    }
}
#[implement(IDropSource)]
struct Origen;
impl IDropSource_Impl for Origen_Impl {
    fn QueryContinueDrag(&self, esc: BOOL, k: MODIFIERKEYS_FLAGS) -> HRESULT {
        if esc.as_bool() { DRAGDROP_S_CANCEL } else if k.0 & 1 == 0 { DRAGDROP_S_DROP } else { S_OK }
    }
    fn GiveFeedback(&self, _: DROPEFFECT) -> HRESULT { DRAGDROP_S_USEDEFAULTCURSORS }
}

/// Recibe archivos soltados. `donde` traduce un punto de la pantalla en carpeta destino.
#[implement(IDropTarget)]
pub struct Receptor { pub h: HWND, pub donde: fn(HWND, POINT, bool) -> Option<PathBuf>, v: RefCell<Vec<PathBuf>>, ayuda: Option<IDropTargetHelper> }
impl Receptor {
    pub fn registrar(h: HWND, donde: fn(HWND, POINT, bool) -> Option<PathBuf>) {
        unsafe {
            let ayuda = CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER).ok();
            let t: IDropTarget = Receptor { h, donde, v: Default::default(), ayuda }.into();
            let _ = RegisterDragDrop(h, &t);
        }
    }
    fn efecto(&self, k: MODIFIERKEYS_FLAGS, p: &POINTL, soltar: bool) -> (DROPEFFECT, Option<PathBuf>) {
        let v = self.v.borrow();
        let Some(d) = (self.donde)(self.h, POINT { x: p.x, y: p.y }, soltar) else { return (DROPEFFECT_NONE, None) };
        // no se puede soltar una carpeta dentro de sí misma
        if v.is_empty() || v.iter().any(|x| d.starts_with(x)) { return (DROPEFFECT_NONE, None); }
        let raiz = |p: &Path| p.components().next().map(|c| c.as_os_str().to_ascii_lowercase());
        let mover = if k.0 & 8 != 0 { false } else if k.0 & 4 != 0 { true } else { raiz(&v[0]) == raiz(&d) };
        (if mover { DROPEFFECT_MOVE } else { DROPEFFECT_COPY }, Some(d))
    }
}
impl IDropTarget_Impl for Receptor_Impl {
    fn DragEnter(&self, o: Ref<IDataObject>, k: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            let f = FORMATETC { cfFormat: pp::ARCHIVOS as u16, dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32, ..Default::default() };
            *self.v.borrow_mut() = o.as_ref().and_then(|o| o.GetData(&f).ok()).map(|mut m| { let v = pp::rutas(HDROP(m.u.hGlobal.0)); ReleaseStgMedium(&mut m); v }).unwrap_or_default();
            *e = self.efecto(k, p, false).0;
            if let (Some(a), Some(o)) = (&self.ayuda, o.as_ref()) { let _ = a.DragEnter(self.h, o, &POINT { x: p.x, y: p.y }, *e); }
        }
        Ok(())
    }
    fn DragOver(&self, k: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        unsafe { *e = self.efecto(k, p, false).0; if let Some(a) = &self.ayuda { let _ = a.DragOver(&POINT { x: p.x, y: p.y }, *e); } }
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        (self.donde)(self.h, POINT { x: -30000, y: -30000 }, true);
        if let Some(a) = &self.ayuda { unsafe { let _ = a.DragLeave(); } }
        Ok(())
    }
    fn Drop(&self, o: Ref<IDataObject>, k: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        let (x, d) = self.efecto(k, p, true);
        unsafe {
            if let (Some(a), Some(o)) = (&self.ayuda, o.as_ref()) { let _ = a.Drop(o, &POINT { x: p.x, y: p.y }, x); }
            // si movemos nosotros, el origen no debe borrar nada: se le responde «ninguno»
            *e = if x == DROPEFFECT_MOVE { DROPEFFECT_NONE } else { x };
        }
        if let Some(d) = d { llevar(self.h, std::mem::take(&mut *self.v.borrow_mut()), &d, x == DROPEFFECT_MOVE); }
        Ok(())
    }
}
