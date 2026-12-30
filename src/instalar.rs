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
const H: f32 = 356.0;
/// La pantalla del antivirus lleva más texto.
const W2: f32 = 548.0;
const H2: f32 = 470.0;
fn destino() -> Option<PathBuf> { Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Programs").join("Longhorn").join("longhorn.exe")) }
fn iguales(a: &Path, b: &Path) -> bool { a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy()) }
fn instalado() -> bool { destino().is_some_and(|d| iguales(&d, Path::new(&yo()))) }

thread_local! { static ELIGE: Cell<u8> = const { Cell::new(0) }; static SOBRE: Cell<u8> = const { Cell::new(0) }; static ESCR: Cell<bool> = const { Cell::new(true) }; static YA: Cell<bool> = const { Cell::new(false) };
    /** 0: instalar o probar; 1: qué hacer con el antivirus */ static PASO: Cell<u8> = const { Cell::new(0) }; /** cómo se llegó al antivirus: 0 instalando, 1 por el enlace, 2 desde Configuración */ static VIA: Cell<u8> = const { Cell::new(0) };
    static COPIADA: Cell<bool> = const { Cell::new(false) }; /** estaba instalado y el programa ya no está: casi siempre lo borró el antivirus */ static FUE: Cell<bool> = const { Cell::new(false) }; }

/// Al abrirse desde otra carpeta ofrece instalarse. Devuelve true si ya no hay que seguir.
pub fn ofrecer(directo: bool) -> bool {
    if instalado() { registrar(); if let Some(d) = destino() { barrer(&d); } return false; }
    let Some(d) = destino() else { return false };
    let marca = format!("{VERSION} {}", yo());
    if !directo && leer("portatil.txt").as_deref() == Some(marca.as_str()) { return false; }
    YA.set(d.exists());
    FUE.set(!d.exists() && d.parent().is_some_and(|p| p.exists()));
    let n = if directo { 1 } else { preguntar() };
    // la carpeta se crea antes de instalar para poder elegirla en el antivirus: si al final no se instaló, no queda
    if n != 1 && !YA.get() { if let Some(c) = d.parent() { let _ = std::fs::remove_dir(c); } }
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
/// Borra los programas de versiones anteriores que quedaron con otro nombre porque estaban en uso al instalar.
fn barrer(d: &Path) {
    for f in d.parent().and_then(|c| std::fs::read_dir(c).ok()).into_iter().flatten().flatten() {
        let n = f.file_name().to_string_lossy().to_lowercase();
        if n.starts_with("longhorn.ocupado.") && n.ends_with(".exe") { let _ = std::fs::remove_file(f.path()); }
    }
}
fn poner(d: &Path) -> std::result::Result<(), String> {
    let b = std::fs::read(yo()).map_err(|e| e.to_string())?;
    // si ya hay uno abierto, que guarde lo suyo y se cierre
    relevar();
    std::fs::create_dir_all(d.parent().unwrap_or(d)).map_err(|e| e.to_string())?;
    barrer(d);
    // un accesorio abierto (el reproductor, el bloc…) tiene ocupado el programa instalado y no deja escribirle encima,
    // pero sí cambiarle el nombre: el accesorio sigue con el suyo, que se borra cuando ya nadie lo usa
    if let Err(e) = std::fs::write(d, &b) {
        let libre = (0..40).map(|n| d.with_extension(format!("ocupado.{n}.exe"))).find(|v| !v.exists());
        let Some(viejo) = libre.filter(|v| std::fs::rename(d, v).is_ok()) else { return Err(e.to_string()) };
        if let Err(e) = std::fs::write(d, &b) { let _ = std::fs::rename(&viejo, d); return Err(e.to_string()); }
    }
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
    let todo = !callado && aviso("¿Borrar también tus ajustes, tareas, notas y los recuerdos de tu mascota?\n\nSi eliges «No», seguirán ahí por si vuelves a instalarlo. Tus archivos no se tocan.", MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) == IDYES;
    relevar();
    restaurar();
    // lo que se le puso a Windows por fuera: cursores, sonidos, pantalla de bloqueo y protector
    crate::cursores::devolver();
    crate::sonidos::devolver_windows();
    crate::protector::devolver();
    crate::bloqueo::devolver_ya();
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
    if !callado { aviso("Listo, Longhorn ya no está. ¡Gracias por probarlo!\n\nSi habías agregado su carpeta a las exclusiones del antivirus, ya puedes quitarla de ahí.", MB_ICONINFORMATION); }
    if instalado() {
        use std::os::windows::process::CommandExt;
        let y = PathBuf::from(yo());
        let d = y.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        // un programa no puede borrarse a sí mismo mientras corre: espera un poco y lo hace la consola
        let o = format!("/c ping -n 3 127.0.0.1 >nul & del /q \"{0}\\longhorn.exe\" \"{0}\\longhorn.anterior.exe\" \"{0}\\longhorn.nuevo.exe\" \"{0}\\longhorn.ocupado.*.exe\" & rmdir \"{0}\"", d.display());
        let _ = std::process::Command::new("cmd.exe").raw_arg(o).current_dir(std::env::temp_dir()).creation_flags(0x0800_0000).spawn();
    }
}

// ---------- ventana ----------
fn carpeta_nuestra() -> String { destino().and_then(|d| d.parent().map(|p| p.to_string_lossy().into_owned())).unwrap_or_default() }
/// Qué se excluye: instalado o instalándose, la carpeta del programa, que es solo suya y cubre también las versiones que baja;
/// usado suelto desde otra carpeta, solo el archivo, para no dejar sin revisar una carpeta donde hay más cosas.
fn excluir() -> (bool, String) { if VIA.get() == 2 && !instalado() { (false, yo()) } else { (true, carpeta_nuestra()) } }
unsafe fn crear(paso: u8) -> Option<HWND> {
    clase(w!("LonghornInstalar"), Some(wp));
    PASO.set(paso);
    COPIADA.set(false);
    SOBRE.set(0);
    let s = escala();
    let (w, a) = if paso == 1 { ((W2 * s) as i32, (H2 * s) as i32) } else { ((W * s) as i32, (H * s) as i32) };
    let h = CreateWindowExW(WS_EX_APPWINDOW, w!("LonghornInstalar"), if paso == 1 { w!("Longhorn y el antivirus") } else { w!("Instalar Longhorn") }, WS_POPUP, (GetSystemMetrics(SM_CXSCREEN) - w) / 2, (GetSystemMetrics(SM_CYSCREEN) - a) / 2, w, a, None, None, None, None).ok()?;
    acrilico(h);
    redondear(h);
    if crate::marco::quieta() { let _ = SetWindowPos(h, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE); }
    else { let _ = ShowWindow(h, SW_SHOW); let _ = SetForegroundWindow(h); }
    Some(h)
}
fn preguntar() -> u8 {
    unsafe {
        ELIGE.set(0);
        VIA.set(0);
        let Some(h) = crear(0) else { return 2 };
        let mut m = MSG::default();
        while IsWindow(Some(h)).as_bool() && GetMessageW(&mut m, None, 0, 0).0 > 0 { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
        ELIGE.get()
    }
}
/// Las indicaciones del antivirus por sí solas: se abren desde Configuración.
pub fn indicaciones() {
    unsafe {
        if let Ok(h) = FindWindowW(w!("LonghornInstalar"), None) { let _ = SetForegroundWindow(h); return; }
        VIA.set(2);
        FUE.set(false);
        let _ = crear(1);
    }
}
#[cfg(feature = "volcar")]
pub fn probar() -> u8 { YA.set(false); FUE.set(false); preguntar() }
/// Cambia de pantalla sin mover el centro de la ventana.
unsafe fn a_paso(h: HWND, p: u8) {
    // la carpeta tiene que existir ya para poder elegirla en el antivirus
    if p == 1 { if let Some(c) = destino().and_then(|d| d.parent().map(Path::to_path_buf)) { let _ = std::fs::create_dir_all(c); } }
    PASO.set(p);
    SOBRE.set(0);
    let s = escala();
    let (w, a) = if p == 1 { ((W2 * s) as i32, (H2 * s) as i32) } else { ((W * s) as i32, (H * s) as i32) };
    let mut q = RECT::default();
    let _ = GetWindowRect(h, &mut q);
    let _ = SetWindowPos(h, None, (q.left + q.right - w) / 2, (q.top + q.bottom - a) / 2, w, a, SWP_NOZORDER | SWP_NOACTIVATE);
    let _ = InvalidateRect(Some(h), None, false);
}
/// 1 instalar, 2 solo probar, 3 acceso en el escritorio, 4 cerrar, 5 abrir Seguridad de Windows, 6 copiar la carpeta, 7 seguir, 8 ver lo del antivirus.
fn zonas() -> Vec<(R, u8)> {
    if PASO.get() == 1 { vec![(r(24.0, H2 - 62.0, 272.0, 40.0), 5), (r(306.0, H2 - 62.0, W2 - 330.0, 40.0), 7), (r(W2 - 24.0 - 104.0, H2 - 158.0, 104.0, 30.0), 6), (r(W2 - 38.0, 12.0, 26.0, 26.0), 4)] }
    else { vec![(r(24.0, H - 62.0, 230.0, 40.0), 1), (r(264.0, H - 62.0, W - 288.0, 40.0), 2), (r(24.0, H - 100.0, 300.0, 26.0), 3), (r(24.0, H - 130.0, 290.0, 24.0), 8), (r(W - 38.0, 12.0, 26.0, 26.0), 4)] }
}
fn fondo(g: &G, w: f32, a: f32) {
    g.grad(r(0.0, 0.0, w, a), vid(0xD0245080), vid(0xF0071628));
    g.halo(r(-120.0, -160.0, 480.0, 380.0), 0x802FA6F0);
    g.halo(r(w - 260.0, a - 220.0, 420.0, 380.0), 0x6030D8C0);
    g.grad(r(0.0, 0.0, w, 34.0), 0x48FFFFFF, 0x04FFFFFF);
    g.borde(r(0.0, 0.0, w, a), 8.0, 0x90CBEBFF);
}
fn parrafo(g: &G, t: &str, x: f32, y: &mut f32, ancho: f32, tam: f32, c: u32) { for l in g.lineas(t, ancho, tam, 5) { g.texto_v(&l, r(x, *y, ancho, 19.0), tam, c, false, Al::Izq); *y += 19.0; } }
fn bienvenida(g: &G, w: f32, a: f32) {
    fondo(g, w, a);
    if let Some(i) = crate::anime::imagen(crate::anime::Pose::Feliz, (150.0 * g.s) as i32) { g.encajar(&i, r(w - 160.0, 62.0, 150.0, 160.0)); }
    let ya = YA.get();
    g.texto_v(if ya { "Actualizar Longhorn" } else { "Instalar Longhorn" }, r(24.0, 26.0, w - 60.0, 34.0), 24.0, 0xFFFFFFFF, true, Al::Izq);
    g.texto_v(&format!("Versión {VERSION}"), r(24.0, 60.0, 200.0, 20.0), 12.5, 0xFF9CCDEB, false, Al::Izq);
    let t = if ya { "Reemplaza la versión que tienes instalada. Tus ajustes, tus notas y tu mascota se conservan." } else { "Queda en tu menú Inicio, se abre con Windows y se actualiza sola. No pide permisos de administrador, y se quita desde Configuración > Aplicaciones." };
    for (i, t) in g.lineas(t, w - 200.0, 13.5, 6).iter().enumerate() { g.texto_v(t, r(24.0, 92.0 + i as f32 * 19.0, w - 190.0, 19.0), 13.5, 0xFFE4F4FF, false, Al::Izq); }
    let so = SOBRE.get();
    for (z, n) in zonas() {
        match n {
            3 => { let c = r(z.x, z.y + 5.0, 16.0, 16.0); g.redondo(c, 4.0, 0xB0020812, 0x900A2038); g.borde(c, 4.0, 0xE08FD8FF); if ESCR.get() { g.linea(c.x + 3.5, c.y + 8.0, c.x + 7.0, c.y + 11.5, 0xFFFFFFFF, 2.0); g.linea(c.x + 7.0, c.y + 11.5, c.x + 12.5, c.y + 4.5, 0xFFFFFFFF, 2.0); } g.texto_v("Acceso directo en el escritorio", r(z.x + 24.0, z.y, z.w - 24.0, z.h), 13.0, 0xFFFFFFFF, false, Al::Izq); }
            4 => { if so == 4 { g.redondo(z, 7.0, 0xF0F08A70, 0xF0A8351A); } crate::explorador::vista::equis(g, z.x + 13.0, z.y + 13.0, 4.0, 0xFFFFFFFF, 1.7); }
            8 => { let t = "¿El antivirus lo bloquea? Mira qué hacer"; g.texto_v(t, z, 12.5, if so == 8 { 0xFFFFFFFF } else { 0xFFBFE6FF }, false, Al::Izq); if so == 8 { g.rect(r(z.x + 2.0, z.y + z.h - 4.0, g.ancho(t, 12.5, false) - 4.0, 1.0), 0xFFFFFFFF); } }
            _ => { pildora(g, z, 20.0, n == 1 || so == n); g.texto_v(if n == 1 { if ya { "Actualizar" } else { "Instalar" } } else { "Solo probar" }, z, 14.5, 0xFFFFFFFF, n == 1, Al::Cen); }
        }
    }
}
/// Cómo dejar a Longhorn como confiable. Solo se explica: la exclusión la agrega la persona, no el programa.
fn antivirus(g: &G, w: f32, a: f32) {
    fondo(g, w, a);
    g.texto_v("Si el antivirus lo bloquea", r(24.0, 26.0, w - 70.0, 34.0), 22.0, 0xFFFFFFFF, true, Al::Izq);
    g.texto_v(if FUE.get() { "Longhorn estaba instalado y desapareció: suele ser por esto." } else { "Un paso opcional, por si hace falta." }, r(24.0, 60.0, w - 48.0, 20.0), 12.5, 0xFF9CCDEB, false, Al::Izq);
    let (carpeta, mut ruta) = excluir();
    let mut y = 90.0;
    parrafo(g, &format!("Longhorn es nuevo y no lleva firma, así que Windows Defender a veces lo confunde con un virus y lo borra. Para que no pase, agrega {} a las exclusiones:", if carpeta { "su carpeta" } else { "el programa" }), 24.0, &mut y, w - 48.0, 13.5, 0xFFE4F4FF);
    let pasos = ["Pulsa «Abrir Seguridad de Windows». Si no llega sola a Exclusiones, entra a Protección antivirus y contra amenazas > Administrar la configuración > Exclusiones.".to_string(), format!("Pulsa «Agregar o quitar exclusiones», acepta el permiso de Windows y elige Agregar una exclusión > {}.", if carpeta { "Carpeta" } else { "Archivo" }), format!("Pega {} (ya quedó copiada) y acepta:", if carpeta { "esta carpeta" } else { "la ruta de este archivo" })];
    for (n, t) in pasos.iter().enumerate() {
        y += 6.0;
        g.texto_v(&format!("{}.", n + 1), r(24.0, y, 20.0, 19.0), 13.5, 0xFFFFFFFF, true, Al::Izq);
        parrafo(g, t, 46.0, &mut y, w - 70.0, 13.5, 0xFFE4F4FF);
    }
    let c = r(24.0, a - 158.0, w - 48.0 - 112.0, 30.0);
    g.redondo(c, 8.0, 0xB0020812, 0x900A2038);
    g.borde(c, 8.0, 0xE08FD8FF);
    let (mut tam, cabe) = (12.5, c.w - 22.0);
    while tam > 10.5 && g.ancho(&ruta, tam, false) > cabe { tam -= 0.5; }
    // si ni así cabe se recorta por delante: lo que hay que reconocer es el final
    if g.ancho(&ruta, tam, false) > cabe {
        let l: Vec<char> = ruta.chars().collect();
        let cola = |i: usize| format!("…{}", l[i..].iter().collect::<String>());
        let mut i = 1;
        while i + 1 < l.len() && g.ancho(&cola(i), tam, false) > cabe { i += 1; }
        ruta = cola(i);
    }
    g.texto_v(&ruta, r(c.x + 10.0, c.y, c.w - 16.0, c.h), tam, 0xFFFFFFFF, false, Al::Izq);
    let mut y = a - 120.0;
    parrafo(g, &format!("Defender deja de revisar solo {}. Con otro antivirus, busca «exclusiones» o «excepciones» en su configuración y agrega lo mismo.", if carpeta { "esa carpeta" } else { "ese archivo" }), 24.0, &mut y, w - 48.0, 12.0, 0xFFBFDDF0);
    let so = SOBRE.get();
    for (z, n) in zonas() {
        match n {
            4 => { if so == 4 { g.redondo(z, 7.0, 0xF0F08A70, 0xF0A8351A); } crate::explorador::vista::equis(g, z.x + 13.0, z.y + 13.0, 4.0, 0xFFFFFFFF, 1.7); }
            5 => { pildora(g, z, 20.0, so == 5); g.texto_v("Abrir Seguridad de Windows", z, 14.0, 0xFFFFFFFF, false, Al::Cen); }
            6 => { pildora(g, z, 15.0, so == 6); g.texto_v(if COPIADA.get() { "Copiada" } else { "Copiar" }, z, 13.0, 0xFFFFFFFF, false, Al::Cen); }
            _ => { pildora(g, z, 20.0, true); g.texto_v(match VIA.get() { 0 => "Seguir instalando", 1 => "Volver", _ => "Listo" }, z, 14.5, 0xFFFFFFFF, true, Al::Cen); }
        }
    }
}
unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let zona = || { let (x, y) = raton(l, escala()); zonas().into_iter().find(|z| z.0.contiene(x, y)).map_or(0, |z| z.1) };
    let fin = |n: u8| { ELIGE.set(n); let _ = DestroyWindow(h); };
    let rep = || { let _ = InvalidateRect(Some(h), None, false); };
    let copiar = || { crate::portapapeles::poner_texto(&excluir().1); COPIADA.set(true); };
    let pulsar = |n: u8| match n {
        // al actualizar se instala de una vez; la primera vez (o si desapareció) pasa antes por el antivirus
        1 => if YA.get() { fin(1) } else { VIA.set(0); a_paso(h, 1); },
        2 => fin(2),
        3 => { ESCR.set(!ESCR.get()); rep(); }
        4 => fin(0),
        5 => { copiar(); abrir("windowsdefender://exclusions", ""); rep(); }
        6 => { copiar(); rep(); }
        7 => match VIA.get() { 0 => fin(1), 1 => a_paso(h, 0), _ => fin(0) },
        8 => { VIA.set(1); a_paso(h, 1); }
        _ => {}
    };
    match m {
        WM_PAINT => pintar(h, escala(), |g, w, a| if PASO.get() == 1 { antivirus(g, w, a) } else { bienvenida(g, w, a) }),
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEMOVE => { let z = zona(); if SOBRE.replace(z) != z { rep(); } }
        WM_LBUTTONDOWN => if zona() == 0 { let _ = ReleaseCapture(); SendMessageW(h, WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), Some(LPARAM(0))); },
        WM_LBUTTONUP => pulsar(zona()),
        WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) { VK_RETURN => pulsar(if PASO.get() == 1 { 7 } else { 1 }), VK_ESCAPE => if PASO.get() == 1 && VIA.get() == 1 { a_paso(h, 0) } else { fin(0) }, _ => {} },
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
