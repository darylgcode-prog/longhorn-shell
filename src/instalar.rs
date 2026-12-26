//! Instalación para esta cuenta, sin permisos de administrador: el programa se copia a su propia carpeta,
//! queda en el menú Inicio y en «Aplicaciones instaladas», desde donde se quita.
use crate::{explorador::vista::pildora, gfx::*, sistema::*};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const CLAVE: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\LonghornShell");
const VERSION: &str = env!("CARGO_PKG_VERSION");
const W: f32 = 460.0;
const H: f32 = 330.0;
fn destino() -> Option<PathBuf> { Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Programs").join("Longhorn").join("longhorn.exe")) }
fn iguales(a: &Path, b: &Path) -> bool { a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy()) }
fn instalado() -> bool { destino().is_some_and(|d| iguales(&d, Path::new(&yo()))) }

thread_local! { static ELIGE: Cell<u8> = const { Cell::new(0) }; static SOBRE: Cell<u8> = const { Cell::new(0) }; static ESCR: Cell<bool> = const { Cell::new(true) }; static YA: Cell<bool> = const { Cell::new(false) }; }

/// Al abrirse desde otra carpeta ofrece instalarse. Devuelve true si ya no hay que seguir.
pub fn ofrecer(directo: bool) -> bool {
    if instalado() { registrar(); return false; }
    let Some(d) = destino() else { return false };
    let marca = format!("{VERSION} {}", yo());
    if !directo && leer("portatil.txt").as_deref() == Some(marca.as_str()) { return false; }
    YA.set(d.exists());
    let n = if directo { 1 } else { preguntar() };
    match n {
        1 => match poner(&d) {
            Ok(()) => { abrir(&d.to_string_lossy(), ""); true }
            Err(e) => { aviso(&format!("No se pudo instalar.\n{e}\n\nPuedes seguir usándolo desde aquí."), MB_ICONWARNING); false }
        },
        2 => { guardar("portatil.txt", &marca); false }
        _ => true,
    }
}
fn aviso(t: &str, k: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT { let t = ws(t); unsafe { MessageBoxW(None, PCWSTR(t.as_ptr()), w!("Longhorn"), k | MB_TOPMOST | MB_SETFOREGROUND) } }
fn poner(d: &Path) -> std::result::Result<(), String> {
    let b = std::fs::read(yo()).map_err(|e| e.to_string())?;
    // si ya hay uno abierto, que guarde lo suyo y se cierre
    relevar();
    std::fs::create_dir_all(d.parent().unwrap_or(d)).map_err(|e| e.to_string())?;
    std::fs::write(d, b).map_err(|e| e.to_string())?;
    unsafe {
        for f in [Some(&FOLDERID_Programs), ESCR.get().then_some(&FOLDERID_Desktop)].into_iter().flatten() {
            if let Some(p) = crate::explorador::conocida(f) { let _ = acceso(d, &p.join("Longhorn.lnk")); }
        }
    }
    borrar("portatil.txt");
    registrar_en(d);
    Ok(())
}
unsafe fn acceso(d: &Path, a: &Path) -> Result<()> {
    let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
    let t = ws(&d.to_string_lossy());
    l.SetPath(PCWSTR(t.as_ptr()))?;
    l.SetIconLocation(PCWSTR(t.as_ptr()), 0)?;
    l.SetDescription(w!("Barra, escritorio y explorador Longhorn"))?;
    l.cast::<IPersistFile>()?.Save(PCWSTR(ws(&a.to_string_lossy()).as_ptr()), true)
}
pub fn registrar() { if let Some(d) = destino() { registrar_en(&d); } }
fn registrar_en(d: &Path) {
    let e = d.to_string_lossy();
    let texto = |k: PCWSTR, v: &str| unsafe { let v = ws(v); let _ = RegSetKeyValueW(HKEY_CURRENT_USER, CLAVE, k, REG_SZ.0, Some(v.as_ptr() as *const _), (v.len() * 2) as u32); };
    texto(w!("DisplayName"), "Longhorn");
    texto(w!("DisplayVersion"), VERSION);
    texto(w!("Publisher"), "Longhorn Shell");
    texto(w!("DisplayIcon"), &e);
    texto(w!("InstallLocation"), &d.parent().unwrap_or(d).to_string_lossy());
    texto(w!("UninstallString"), &format!("\"{e}\" --desinstalar"));
    let kb = std::fs::metadata(d).map_or(0, |m| (m.len() / 1024) as u32);
    for (k, v) in [(w!("NoModify"), 1u32), (w!("NoRepair"), 1), (w!("EstimatedSize"), kb)] { unsafe { let _ = RegSetKeyValueW(HKEY_CURRENT_USER, CLAVE, k, REG_DWORD.0, Some(&v as *const _ as *const _), 4); } }
}

/// Deja Windows como estaba.
pub fn desinstalar(callado: bool) {
    if !callado && aviso("¿Quitar Longhorn de este computador?\n\nVuelven la barra, el escritorio y las carpetas de Windows.", MB_YESNO | MB_ICONQUESTION) != IDYES { return; }
    let todo = !callado && aviso("¿Borrar también tus ajustes, tareas, notas y los recuerdos de Tsuno?\n\nSi eliges «No», seguirán ahí por si vuelves a instalarlo. Tus archivos no se tocan.", MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) == IDYES;
    relevar();
    restaurar();
    carpetas(false);
    quitar_inicio_auto();
    for f in [&FOLDERID_Programs, &FOLDERID_Desktop] {
        // solo nuestro acceso directo: podría haber otro con el mismo nombre
        if let Some(p) = crate::explorador::conocida(f).map(|p| p.join("Longhorn.lnk")) { if crate::ancla::acceso(&p).is_some_and(|a| destino().is_some_and(|d| iguales(&a.0, &d))) { let _ = std::fs::remove_file(p); } }
    }
    unsafe { let _ = RegDeleteTreeW(HKEY_CURRENT_USER, CLAVE); }
    if todo {
        // quedan solo los iconos de las carpetas que personalizó, y el fondo, porque Windows los sigue mostrando
        for e in std::fs::read_dir(carpeta()).into_iter().flatten().flatten() { if e.path().is_file() && e.path().extension().is_none_or(|x| x != "ico") && !e.file_name().to_string_lossy().starts_with("fondo") { let _ = std::fs::remove_file(e.path()); } }
    }
    if !callado { aviso("Listo, Longhorn ya no está. ¡Gracias por probarlo!", MB_ICONINFORMATION); }
    if instalado() {
        use std::os::windows::process::CommandExt;
        let y = PathBuf::from(yo());
        let d = y.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        // un programa no puede borrarse a sí mismo mientras corre: espera un poco y lo hace la consola
        let o = format!("/c ping -n 3 127.0.0.1 >nul & del /q \"{0}\\longhorn.exe\" \"{0}\\longhorn.anterior.exe\" \"{0}\\longhorn.nuevo.exe\" & rmdir \"{0}\"", d.display());
        let _ = std::process::Command::new("cmd.exe").raw_arg(o).current_dir(std::env::temp_dir()).creation_flags(0x0800_0000).spawn();
    }
}

// ---------- ventana ----------
fn preguntar() -> u8 {
    unsafe {
        clase(w!("LonghornInstalar"), Some(wp));
        let s = escala();
        let (w, a) = ((W * s) as i32, (H * s) as i32);
        let Ok(h) = CreateWindowExW(WS_EX_APPWINDOW, w!("LonghornInstalar"), w!("Instalar Longhorn"), WS_POPUP, (GetSystemMetrics(SM_CXSCREEN) - w) / 2, (GetSystemMetrics(SM_CYSCREEN) - a) / 2, w, a, None, None, None, None) else { return 2 };
        acrilico(h);
        redondear(h);
        let _ = ShowWindow(h, SW_SHOW);
        let _ = SetForegroundWindow(h);
        let mut m = MSG::default();
        while IsWindow(Some(h)).as_bool() && GetMessageW(&mut m, None, 0, 0).0 > 0 { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
        ELIGE.get()
    }
}
fn zonas() -> [(R, u8); 4] { [(r(24.0, H - 62.0, 230.0, 40.0), 1), (r(264.0, H - 62.0, W - 288.0, 40.0), 2), (r(24.0, H - 100.0, 300.0, 26.0), 3), (r(W - 38.0, 12.0, 26.0, 26.0), 4)] }
unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let zona = || { let (x, y) = raton(l, escala()); zonas().into_iter().find(|z| z.0.contiene(x, y)).map_or(0, |z| z.1) };
    let fin = |n: u8| { ELIGE.set(n); let _ = DestroyWindow(h); };
    match m {
        WM_PAINT => pintar(h, escala(), |g, w, a| {
            g.grad(r(0.0, 0.0, w, a), vid(0xD0245080), vid(0xF0071628));
            g.halo(r(-120.0, -160.0, 480.0, 380.0), 0x802FA6F0);
            g.halo(r(w - 260.0, a - 220.0, 420.0, 380.0), 0x6030D8C0);
            g.grad(r(0.0, 0.0, w, 34.0), 0x48FFFFFF, 0x04FFFFFF);
            g.borde(r(0.0, 0.0, w, a), 8.0, 0x90CBEBFF);
            if let Some(i) = crate::anime::imagen(crate::anime::Pose::Feliz, (150.0 * g.s) as i32) { g.encajar(&i, r(w - 160.0, 62.0, 150.0, 160.0)); }
            let ya = YA.get();
            g.texto_v(if ya { "Actualizar Longhorn" } else { "Instalar Longhorn" }, r(24.0, 26.0, w - 60.0, 34.0), 24.0, 0xFFFFFFFF, true, Al::Izq);
            g.texto_v(&format!("Versión {VERSION}"), r(24.0, 60.0, 200.0, 20.0), 12.5, 0xFF9CCDEB, false, Al::Izq);
            let t = if ya { "Reemplaza la versión que tienes instalada. Tus ajustes, notas y Tsuno se conservan." } else { "Queda en tu menú Inicio, se abre con Windows y se actualiza sola. No pide permisos de administrador, y se quita desde Configuración > Aplicaciones." };
            for (i, t) in g.lineas(t, w - 200.0, 13.5, 6).iter().enumerate() { g.texto_v(t, r(24.0, 92.0 + i as f32 * 19.0, w - 190.0, 19.0), 13.5, 0xFFE4F4FF, false, Al::Izq); }
            let so = SOBRE.get();
            for (z, n) in zonas() {
                match n {
                    3 => { let c = r(z.x, z.y + 5.0, 16.0, 16.0); g.redondo(c, 4.0, 0xB0020812, 0x900A2038); g.borde(c, 4.0, 0xE08FD8FF); if ESCR.get() { g.linea(c.x + 3.5, c.y + 8.0, c.x + 7.0, c.y + 11.5, 0xFFFFFFFF, 2.0); g.linea(c.x + 7.0, c.y + 11.5, c.x + 12.5, c.y + 4.5, 0xFFFFFFFF, 2.0); } g.texto_v("Acceso directo en el escritorio", r(z.x + 24.0, z.y, z.w - 24.0, z.h), 13.0, 0xFFFFFFFF, false, Al::Izq); }
                    4 => { if so == 4 { g.redondo(z, 7.0, 0xF0F08A70, 0xF0A8351A); } crate::explorador::vista::equis(g, z.x + 13.0, z.y + 13.0, 4.0, 0xFFFFFFFF, 1.7); }
                    _ => { pildora(g, z, 20.0, n == 1 || so == n); g.texto_v(if n == 1 { if ya { "Actualizar" } else { "Instalar" } } else { "Solo probar" }, z, 14.5, 0xFFFFFFFF, n == 1, Al::Cen); }
                }
            }
        }),
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEMOVE => { let z = zona(); if SOBRE.replace(z) != z { let _ = InvalidateRect(Some(h), None, false); } }
        WM_LBUTTONDOWN => if zona() == 0 { let _ = ReleaseCapture(); SendMessageW(h, WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), Some(LPARAM(0))); },
        WM_LBUTTONUP => match zona() { 3 => { ESCR.set(!ESCR.get()); let _ = InvalidateRect(Some(h), None, false); } 4 => fin(0), n @ 1..=2 => fin(n), _ => {} },
        WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) { VK_RETURN => fin(1), VK_ESCAPE => fin(0), _ => {} },
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
