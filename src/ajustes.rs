//! Lo que muestran las páginas propias de Configuración: sonido, pantalla, Wi-Fi y programas instalados.
//! Se le pregunta a Windows en el momento y se guarda un rato, para no repetirlo en cada repintado.
use crate::sistema::*;
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::NetworkManagement::WiFi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;

fn viejo(t: Option<Instant>, ms: u64) -> bool { t.is_none_or(|t| t.elapsed() > Duration::from_millis(ms)) }
/// En las pruebas, los nombres de las redes se cambian por otros de mentira.
fn privado() -> bool { cfg!(feature = "volcar") && std::env::var_os("LH_PRIVADO").is_some() }
/// En las pruebas, el cambio de pantalla se hace de mentira: se ve todo el recorrido sin tocar la pantalla.
fn simulada() -> bool { cfg!(feature = "volcar") && std::env::var_os("LH_PANTALLA_FALSA").is_some() }
/// En las pruebas, las salidas de sonido son tres de mentira y elegir una no cambia nada en Windows.
fn falsas() -> bool { cfg!(feature = "volcar") && std::env::var_os("LH_SALIDAS_FALSAS").is_some() }
/// En las pruebas, desinstalar solo deja anotado lo que habría abierto.
fn seco() -> bool { cfg!(feature = "volcar") && std::env::var_os("LH_SECO").is_some() }

// ---------- sonido ----------
#[derive(Clone, Default)]
pub struct Aparato { id: String, pub nombre: String, pub en_uso: bool }
struct Sesion { nombre: String, ruta: String, vol: Vec<ISimpleAudioVolume> }
#[derive(Default)]
struct Sonido { salidas: Vec<Aparato>, entradas: Vec<Aparato>, sesiones: Vec<Sesion>, leido: Option<Instant>, /** cuándo se leyeron las salidas */ leidas: Option<Instant>, tocado: Option<Instant> }
thread_local! { static SONIDO: RefCell<Sonido> = RefCell::default(); static FALSA: Cell<usize> = const { Cell::new(0) }; }
const NOMBRE: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 14 };

/// Texto que entrega COM y hay que liberar.
unsafe fn texto_com(p: PWSTR) -> Option<String> { if p.is_null() { return None; } let t = p.to_string().ok(); CoTaskMemFree(Some(p.0 as *const _)); t }
unsafe fn aparatos(e: &IMMDeviceEnumerator, flujo: EDataFlow) -> Vec<Aparato> {
    if falsas() && flujo == eRender { return ["Altavoces de prueba", "Audífonos de prueba (Bluetooth)", "Pantalla de prueba con un nombre bien largo (HDMI)"].iter().enumerate().map(|(i, n)| Aparato { id: format!("falsa:{i}"), nombre: n.to_string(), en_uso: i == FALSA.get() }).collect(); }
    let actual = e.GetDefaultAudioEndpoint(flujo, eMultimedia).ok().and_then(|d| texto_com(d.GetId().ok()?));
    let Ok(c) = e.EnumAudioEndpoints(flujo, DEVICE_STATE_ACTIVE) else { return vec![] };
    (0..c.GetCount().unwrap_or(0)).filter_map(|i| {
        let d = c.Item(i).ok()?;
        let id = texto_com(d.GetId().ok()?)?;
        let nombre = d.OpenPropertyStore(STGM_READ).and_then(|p| p.GetValue(&NOMBRE)).map(|v| v.to_string()).unwrap_or_default();
        Some(Aparato { en_uso: actual.as_deref() == Some(id.as_str()), id, nombre: if nombre.is_empty() { "Dispositivo de sonido".into() } else { nombre } })
    }).collect()
}
/// Nombre con que se presenta un programa: el de las propiedades de su archivo.
fn descripcion(ruta: &str) -> Option<String> {
    use windows::Win32::Storage::FileSystem::*;
    unsafe {
        let r = ws(ruta);
        let n = GetFileVersionInfoSizeW(PCWSTR(r.as_ptr()), None);
        if n == 0 { return None; }
        let mut b = vec![0u8; n as usize];
        GetFileVersionInfoW(PCWSTR(r.as_ptr()), None, n, b.as_mut_ptr() as *mut _).ok()?;
        let (mut p, mut l) = (std::ptr::null_mut(), 0u32);
        if !VerQueryValueW(b.as_ptr() as *const _, w!("\\VarFileInfo\\Translation"), &mut p, &mut l).as_bool() || l < 4 { return None; }
        let t = std::slice::from_raw_parts(p as *const u16, 2);
        let k = ws(&format!("\\StringFileInfo\\{:04x}{:04x}\\FileDescription", t[0], t[1]));
        if !VerQueryValueW(b.as_ptr() as *const _, PCWSTR(k.as_ptr()), &mut p, &mut l).as_bool() || l == 0 { return None; }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p as *const u16, l as usize));
        let s = s.trim_matches('\0').trim();
        (!s.is_empty()).then(|| s.to_string())
    }
}
fn sin_extension(ruta: &str) -> String {
    let n = std::path::Path::new(ruta).file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut c = n.chars();
    c.next().map(|p| p.to_uppercase().chain(c).collect()).unwrap_or_default()
}
/// Lo que suena o puede sonar por la salida en uso. Un programa con varias pistas aparece una sola vez.
unsafe fn sesiones_de(e: &IMMDeviceEnumerator) -> Vec<Sesion> {
    let mut v: Vec<Sesion> = vec![];
    let Ok(l) = e.GetDefaultAudioEndpoint(eRender, eMultimedia).and_then(|d| d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)).and_then(|m| m.GetSessionEnumerator()) else { return v };
    for i in 0..l.GetCount().unwrap_or(0) {
        let Ok(s) = l.GetSession(i) else { continue };
        if s.GetState().is_ok_and(|e| e == AudioSessionStateExpired) { continue; }
        let (Ok(c), Ok(vol)) = (s.cast::<IAudioSessionControl2>(), s.cast::<ISimpleAudioVolume>()) else { continue };
        let (nombre, ruta) = if c.IsSystemSoundsSession() == S_OK { ("Sonidos del sistema".to_string(), String::new()) } else {
            let ruta = programa_de(c.GetProcessId().unwrap_or(0));
            if ruta.is_empty() { continue; }
            (descripcion(&ruta).unwrap_or_else(|| sin_extension(&ruta)), ruta)
        };
        match v.iter_mut().find(|x| x.nombre == nombre) { Some(x) => x.vol.push(vol), None => v.push(Sesion { nombre, ruta, vol: vec![vol] }) }
    }
    v.sort_by_key(|s| (!s.ruta.is_empty(), s.nombre.to_lowercase()));
    v
}
/// Se vuelve a leer cada par de segundos, salvo mientras se arrastra un volumen: las filas no deben cambiar de lugar.
fn sonido<T>(f: impl FnOnce(&Sonido) -> T) -> T {
    if SONIDO.with_borrow(|s| viejo(s.leido, 1800) && viejo(s.tocado, 900)) {
        SONIDO.with_borrow_mut(|s| unsafe {
            s.leido = Some(Instant::now());
            s.leidas = s.leido;
            let Ok(e) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return };
            s.salidas = aparatos(&e, eRender);
            s.entradas = aparatos(&e, eCapture);
            s.sesiones = sesiones_de(&e);
        });
    }
    SONIDO.with_borrow(f)
}
pub fn salidas() -> Vec<Aparato> { sonido(|s| s.salidas.clone()) }
/// Solo las salidas, sin mirar qué programas suenan: para el panel rápido, que las pide seguido.
pub fn solo_salidas() -> Vec<Aparato> {
    if SONIDO.with_borrow(|s| viejo(s.leidas, 1500)) {
        SONIDO.with_borrow_mut(|s| unsafe {
            s.leidas = Some(Instant::now());
            if let Ok(e) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) { s.salidas = aparatos(&e, eRender); }
        });
    }
    SONIDO.with_borrow(|s| s.salidas.clone())
}
pub fn entradas() -> Vec<Aparato> { sonido(|s| s.entradas.clone()) }
pub fn sesiones() -> Vec<String> { sonido(|s| s.sesiones.iter().map(|x| x.nombre.clone()).collect()) }
pub fn ruta_sesion(n: usize) -> Option<String> { SONIDO.with_borrow(|s| s.sesiones.get(n).map(|x| x.ruta.clone())) }
pub fn es_salida(n: usize) -> bool { SONIDO.with_borrow(|s| s.salidas.get(n).is_some_and(|a| a.en_uso)) }
pub fn es_entrada(n: usize) -> bool { SONIDO.with_borrow(|s| s.entradas.get(n).is_some_and(|a| a.en_uso)) }
/// Deja un aparato como el de uso normal, para todo: música, avisos y llamadas.
/// Es la misma interfaz interna que usa la página de sonido de Windows; no figura en sus encabezados públicos.
unsafe fn por_defecto(id: &str) -> bool {
    const CLASE: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    const INTERFAZ: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
    let Ok(u) = CoCreateInstance::<_, IUnknown>(&CLASE, None, CLSCTX_ALL) else { return false };
    let mut p: *mut core::ffi::c_void = std::ptr::null_mut();
    if u.query(&INTERFAZ, &mut p).is_err() || p.is_null() { return false; }
    // sus funciones van en orden fijo: la 13 elige el aparato y la 2 suelta la interfaz
    let tabla = *(p as *const *const usize);
    let elegir: unsafe extern "system" fn(*mut core::ffi::c_void, PCWSTR, i32) -> HRESULT = std::mem::transmute(*tabla.add(13));
    let soltar: unsafe extern "system" fn(*mut core::ffi::c_void) -> u32 = std::mem::transmute(*tabla.add(2));
    let w = ws(id);
    let ok = (0..3).all(|rol| elegir(p, PCWSTR(w.as_ptr()), rol).is_ok());
    soltar(p);
    ok
}
fn elegir_aparato(id: Option<String>) {
    if let Some(id) = id { match id.strip_prefix("falsa:") { Some(n) => FALSA.set(n.parse().unwrap_or(0)), None => unsafe { por_defecto(&id); } } }
    SONIDO.with_borrow_mut(|s| { s.leido = None; s.leidas = None; });
}
pub fn poner_salida(n: usize) { elegir_aparato(SONIDO.with_borrow(|s| s.salidas.get(n).filter(|a| !a.en_uso).map(|a| a.id.clone()))); }
pub fn poner_entrada(n: usize) { elegir_aparato(SONIDO.with_borrow(|s| s.entradas.get(n).filter(|a| !a.en_uso).map(|a| a.id.clone()))); }
pub fn vol_sesion(n: usize) -> Option<f32> { SONIDO.with_borrow(|s| unsafe { s.sesiones.get(n)?.vol.first()?.GetMasterVolume().ok() }) }
pub fn poner_vol_sesion(n: usize, x: f32) {
    SONIDO.with_borrow_mut(|s| {
        s.tocado = Some(Instant::now());
        for v in s.sesiones.get(n).map(|q| q.vol.as_slice()).unwrap_or_default() { unsafe { let _ = v.SetMasterVolume(x.clamp(0.0, 1.0), std::ptr::null()); } }
    });
}
fn microfono() -> Option<IAudioEndpointVolume> { unsafe { CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?.GetDefaultAudioEndpoint(eCapture, eMultimedia).ok()?.Activate(CLSCTX_ALL, None).ok() } }
pub fn mic() -> Option<f32> { unsafe { microfono()?.GetMasterVolumeLevelScalar().ok() } }
pub fn poner_mic(x: f32) { if let Some(m) = microfono() { unsafe { let _ = m.SetMasterVolumeLevelScalar(x.clamp(0.0, 1.0), std::ptr::null()); } } }

// ---------- pantalla ----------
#[derive(Clone, Default)]
pub struct Pantalla {
    dev: Vec<u16>, pub principal: bool, pub ancho: u32, pub alto: u32, pub hz: u32,
    /// todo lo que admite: (ancho, alto, frecuencia)
    todos: Vec<(u32, u32, u32)>,
    /// resoluciones, de mayor a menor
    pub modos: Vec<(u32, u32)>,
    /// frecuencias de la resolución puesta, de mayor a menor
    pub frecuencias: Vec<u32>,
}
/// Un cambio que todavía no se confirma.
struct Prueba { dev: Vec<u16>, w: u32, a: u32, hz: u32, desde: Instant }
const ESPERA: u64 = 15;
/// El número del cambio a prueba que sigue pendiente (0: ninguno). También lo mira el vigilante, desde otro hilo.
static PENDIENTE: AtomicU64 = AtomicU64::new(0);
static TURNO: AtomicU64 = AtomicU64::new(0);
thread_local! {
    static PANTALLAS: RefCell<(Vec<Pantalla>, Option<Instant>)> = RefCell::default();
    static ELEGIDA: Cell<usize> = const { Cell::new(0) };
    static PRUEBA: RefCell<Option<Prueba>> = const { RefCell::new(None) };
}
fn modo_vacio() -> DEVMODEW { DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() } }
fn leer_pantallas() -> Vec<Pantalla> {
    let mut v = vec![];
    unsafe {
        for i in 0..16 {
            let mut d = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
            if !EnumDisplayDevicesW(None, i, &mut d, 0).as_bool() { break; }
            if d.StateFlags.0 & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP.0 == 0 { continue; }
            let dev = d.DeviceName.to_vec();
            let mut m = modo_vacio();
            if !EnumDisplaySettingsW(PCWSTR(dev.as_ptr()), ENUM_CURRENT_SETTINGS, &mut m).as_bool() { continue; }
            let (w, a, hz, bits) = (m.dmPelsWidth, m.dmPelsHeight, m.dmDisplayFrequency, m.dmBitsPerPel);
            let mut todos = vec![];
            for k in 0..4000 {
                let mut q = modo_vacio();
                if !EnumDisplaySettingsW(PCWSTR(dev.as_ptr()), ENUM_DISPLAY_SETTINGS_MODE(k), &mut q).as_bool() { break; }
                let x = (q.dmPelsWidth, q.dmPelsHeight, q.dmDisplayFrequency);
                if q.dmBitsPerPel == bits && x.0 >= 800 && x.1 >= 600 && !todos.contains(&x) { todos.push(x); }
            }
            let mut modos: Vec<(u32, u32)> = vec![];
            for x in &todos { if !modos.contains(&(x.0, x.1)) { modos.push((x.0, x.1)); } }
            modos.sort_by(|x, y| (y.0 * y.1, y.0).cmp(&(x.0 * x.1, x.0)));
            modos.truncate(8);
            // la que está puesta siempre figura, aunque sea de las chicas
            if !modos.contains(&(w, a)) { modos.push((w, a)); }
            let mut frecuencias: Vec<u32> = todos.iter().filter(|x| (x.0, x.1) == (w, a)).map(|x| x.2).collect();
            frecuencias.sort_by(|x, y| y.cmp(x));
            v.push(Pantalla { dev, principal: d.StateFlags.0 & DISPLAY_DEVICE_PRIMARY_DEVICE.0 != 0, ancho: w, alto: a, hz, todos, modos, frecuencias });
        }
    }
    v.sort_by_key(|p| !p.principal);
    v
}
pub fn pantallas() -> Vec<Pantalla> {
    if PANTALLAS.with_borrow(|p| viejo(p.1, 2000)) { let v = leer_pantallas(); PANTALLAS.with_borrow_mut(|p| *p = (v, Some(Instant::now()))); }
    PANTALLAS.with_borrow(|p| p.0.clone())
}
fn olvidar_pantallas() { PANTALLAS.with_borrow_mut(|p| p.1 = None); }
pub fn elegida() -> usize { ELEGIDA.get().min(PANTALLAS.with_borrow(|p| p.0.len()).saturating_sub(1)) }
pub fn elegir(n: usize) { ELEGIDA.set(n); }
fn pantalla() -> Option<Pantalla> { PANTALLAS.with_borrow(|p| p.0.get(elegida()).cloned()) }
unsafe fn cambiar(dev: &[u16], w: u32, a: u32, hz: u32, como: CDS_TYPE) -> bool {
    let mut m = modo_vacio();
    (m.dmPelsWidth, m.dmPelsHeight, m.dmDisplayFrequency) = (w, a, hz);
    m.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY;
    if simulada() && como != CDS_TEST { return true; }
    ChangeDisplaySettingsExW(PCWSTR(dev.as_ptr()), Some(&m), None, como, None) == DISP_CHANGE_SUCCESSFUL
}
/// Cambia a prueba: primero se le pregunta a Windows si la pantalla lo admite, y no se guarda hasta que se confirme.
fn probar(w: u32, a: u32, hz: u32) {
    let Some(p) = pantalla() else { return };
    if (w, a, hz) == (p.ancho, p.alto, p.hz) || !p.todos.contains(&(w, a, hz)) { return; }
    unsafe {
        if !cambiar(&p.dev, w, a, hz, CDS_TEST) { return; }
        if cambiar(&p.dev, w, a, hz, CDS_TYPE(0)) {
            let n = TURNO.fetch_add(1, Relaxed) + 1;
            PENDIENTE.store(n, Relaxed);
            PRUEBA.with_borrow_mut(|x| *x = Some(Prueba { dev: p.dev.clone(), w, a, hz, desde: Instant::now() }));
            // un vigilante aparte: aunque esta ventana se quede pegada, la pantalla vuelve igual
            let dev = p.dev.clone();
            std::thread::spawn(move || { std::thread::sleep(Duration::from_secs(ESPERA + 3)); if PENDIENTE.compare_exchange(n, 0, Relaxed, Relaxed).is_ok() { deshacer(&dev); } });
        }
    }
    olvidar_pantallas();
}
pub fn es_res(n: usize) -> bool { pantalla().is_some_and(|p| p.modos.get(n) == Some(&(p.ancho, p.alto))) }
pub fn poner_res(n: usize) {
    let Some(p) = pantalla() else { return };
    let Some(&(w, a)) = p.modos.get(n) else { return };
    // la misma frecuencia si existe a ese tamaño; si no, la más alta
    let hz = p.todos.iter().filter(|x| (x.0, x.1) == (w, a)).map(|x| x.2).max_by_key(|h| (*h == p.hz, *h)).unwrap_or(p.hz);
    probar(w, a, hz);
}
pub fn es_hz(n: usize) -> bool { pantalla().is_some_and(|p| p.frecuencias.get(n) == Some(&p.hz)) }
pub fn poner_hz(n: usize) { if let Some(p) = pantalla() { if let Some(&hz) = p.frecuencias.get(n) { probar(p.ancho, p.alto, hz); } } }
/// Segundos que quedan para confirmar el cambio, si hay uno a prueba.
pub fn en_prueba() -> Option<u64> { PRUEBA.with_borrow(|p| p.as_ref().map(|p| ESPERA.saturating_sub(p.desde.elapsed().as_secs()))) }
/// Lo deja guardado. Si el vigilante ya lo deshizo, no hay nada que conservar.
pub fn conservar() { if let Some(p) = PRUEBA.take() { if PENDIENTE.swap(0, Relaxed) != 0 { unsafe { cambiar(&p.dev, p.w, p.a, p.hz, CDS_UPDATEREGISTRY); } } } olvidar_pantallas(); }
/// La pantalla vuelve a lo que Windows tiene guardado.
fn deshacer(dev: &[u16]) { if !simulada() { unsafe { let _ = ChangeDisplaySettingsExW(PCWSTR(dev.as_ptr()), None, None, CDS_TYPE(0), None); } } }
pub fn volver() { if let Some(p) = PRUEBA.take() { if PENDIENTE.swap(0, Relaxed) != 0 { deshacer(&p.dev); } olvidar_pantallas(); } }
/// Cada segundo: si nadie confirmó, o el vigilante ya actuó, el cambio se da por deshecho.
pub fn latido() { if en_prueba() == Some(0) || PRUEBA.with_borrow(|p| p.is_some()) && PENDIENTE.load(Relaxed) == 0 { volver(); } }

// ---------- Wi-Fi ----------
#[derive(Clone, Default)]
pub struct Red { pub nombre: String, pub senal: u32, pub segura: bool, pub guardada: bool, pub conectada: bool, perfil: Vec<u16> }
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Wifi { #[default] SinAdaptador, SinPermiso, Apagado, Lista }
#[derive(Default)]
struct Inalambrico { estado: Wifi, redes: Vec<Red>, leido: Option<Instant>, barrido: Option<Instant>, h: HANDLE, guid: GUID }
thread_local! { static INALAMBRICO: RefCell<Inalambrico> = RefCell::default(); }
unsafe fn leer_wifi(s: &mut Inalambrico) {
    s.redes.clear();
    s.estado = Wifi::SinAdaptador;
    if s.h.is_invalid() || s.h.0.is_null() { let (mut v, mut h) = (0, HANDLE::default()); if WlanOpenHandle(2, None, &mut v, &mut h) != 0 { return; } s.h = h; }
    let mut l: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
    if WlanEnumInterfaces(s.h, None, &mut l) != 0 || l.is_null() { return; }
    let guid = ((*l).dwNumberOfItems > 0).then(|| (*std::ptr::addr_of!((*l).InterfaceInfo).cast::<WLAN_INTERFACE_INFO>()).InterfaceGuid);
    WlanFreeMemory(l as *const _);
    let Some(guid) = guid else { return };
    s.guid = guid;
    // la lista que guarda Windows se refresca pidiéndole que mire de nuevo, sin apurarlo
    if viejo(s.barrido, 20_000) { let _ = WlanScan(s.h, &guid, None, None, None); s.barrido = Some(Instant::now()); }
    let mut r: *mut WLAN_AVAILABLE_NETWORK_LIST = std::ptr::null_mut();
    let e = WlanGetAvailableNetworkList(s.h, &guid, 0, None, &mut r);
    if e != 0 || r.is_null() { s.estado = if e == ERROR_ACCESS_DENIED.0 { Wifi::SinPermiso } else { Wifi::Apagado }; return; }
    let lista = std::slice::from_raw_parts(std::ptr::addr_of!((*r).Network).cast::<WLAN_AVAILABLE_NETWORK>(), (*r).dwNumberOfItems as usize);
    for x in lista {
        let nombre = String::from_utf8_lossy(&x.dot11Ssid.ucSSID[..(x.dot11Ssid.uSSIDLength as usize).min(32)]).into_owned();
        if nombre.trim_matches('\0').is_empty() { continue; }
        let perfil: Vec<u16> = x.strProfileName.iter().copied().take_while(|c| *c != 0).chain([0]).collect();
        let red = Red { nombre, senal: x.wlanSignalQuality.min(100), segura: x.bSecurityEnabled.as_bool(), guardada: x.dwFlags & 2 != 0 && perfil.len() > 1, conectada: x.dwFlags & 1 != 0, perfil };
        // la misma red aparece una vez por cada forma de conectarse: queda la mejor
        match s.redes.iter_mut().find(|y| y.nombre == red.nombre) { Some(y) => if (red.conectada, red.guardada, red.senal) > (y.conectada, y.guardada, y.senal) { *y = red; }, None => s.redes.push(red) }
    }
    WlanFreeMemory(r as *const _);
    s.redes.sort_by(|a, b| (b.conectada, b.guardada, b.senal).cmp(&(a.conectada, a.guardada, a.senal)));
    s.estado = Wifi::Lista;
}
pub fn wifi() -> (Wifi, Vec<Red>) {
    INALAMBRICO.with_borrow_mut(|s| {
        if viejo(s.leido, 3000) { unsafe { leer_wifi(s); } s.leido = Some(Instant::now()); }
        let mut v = s.redes.clone();
        if privado() { for (i, r) in v.iter_mut().enumerate() { r.nombre = format!("Red de prueba {}", i + 1); } }
        (s.estado, v)
    })
}
pub fn boton_red(n: usize) -> &'static str { INALAMBRICO.with_borrow(|s| s.redes.get(n).map_or("", |r| if r.conectada { "Desconectar" } else if r.guardada { "Conectar" } else { "Conectar…" })) }
/// Las redes ya guardadas se conectan aquí mismo; una nueva pide su clave en el panel de Windows.
pub fn conectar(n: usize) {
    INALAMBRICO.with_borrow_mut(|s| unsafe {
        let Some(r) = s.redes.get(n).cloned() else { return };
        if r.conectada { let _ = WlanDisconnect(s.h, &s.guid, None); }
        else if r.guardada {
            let p = WLAN_CONNECTION_PARAMETERS { wlanConnectionMode: wlan_connection_mode_profile, strProfile: PCWSTR(r.perfil.as_ptr()), pDot11Ssid: std::ptr::null_mut(), pDesiredBssidList: std::ptr::null_mut(), dot11BssType: dot11_BSS_type_infrastructure, dwFlags: 0 };
            let _ = WlanConnect(s.h, &s.guid, &p, None);
        } else { abrir("explorer.exe", "ms-availablenetworks:"); }
        s.leido = None;
    });
}

// ---------- programas instalados ----------
#[derive(Clone, Default)]
pub struct Programa { pub nombre: String, pub detalle: String, icono: String, quitar: String, /** su código en Windows Installer */ msi: Option<String> }
thread_local! {
    static PROGRAMAS: RefCell<(Vec<Programa>, Option<Instant>)> = RefCell::default();
    /// Desinstalar pide un segundo clic: aquí queda cuál se tocó primero.
    static ARMADO: RefCell<Option<(String, Instant)>> = const { RefCell::new(None) };
}
unsafe fn texto_reg(k: HKEY, n: PCWSTR) -> String {
    let mut b = [0u16; 1024];
    let mut t = size_of_val(&b) as u32;
    if RegGetValueW(k, None, n, RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ, None, Some(b.as_mut_ptr() as *mut _), Some(&mut t)).is_err() { return String::new(); }
    String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]).trim().into()
}
unsafe fn numero_reg(k: HKEY, n: PCWSTR) -> u32 {
    let (mut v, mut t) = (0u32, 4u32);
    if RegGetValueW(k, None, n, RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as *mut _), Some(&mut t)).is_err() { 0 } else { v }
}
/// «C:\ruta\app.exe,0» o con comillas: queda solo el archivo, si existe.
fn icono_de(t: &str) -> String {
    let t = t.trim();
    let t = match t.rsplit_once(',') { Some((a, n)) if !n.trim().is_empty() && n.trim().trim_start_matches('-').chars().all(|c| c.is_ascii_digit()) => a, _ => t };
    let t = t.trim().trim_matches('"');
    if std::path::Path::new(t).is_file() { t.to_string() } else { String::new() }
}
/// Separa el programa de sus argumentos. Muchos desinstaladores vienen sin comillas y con espacios en la ruta.
pub(crate) fn partir_orden(t: &str) -> (String, String) {
    let t = t.trim();
    if let Some(r) = t.strip_prefix('"') { if let Some(f) = r.find('"') { return (r[..f].to_string(), r[f + 1..].trim().to_string()); } }
    // sin comillas, el programa llega hasta el primer «.exe» que exista de verdad
    let bajo = t.to_ascii_lowercase();
    let mut desde = 0;
    while let Some(i) = bajo[desde..].find(".exe") {
        let fin = desde + i + 4;
        if bajo[fin..].chars().next().is_none_or(|c| c == ' ') && std::path::Path::new(&t[..fin]).is_file() { return (t[..fin].to_string(), t[fin..].trim().to_string()); }
        desde = fin;
    }
    match t.split_once(' ') { Some((a, b)) => (a.to_string(), b.trim().to_string()), None => (t.to_string(), String::new()) }
}
fn tamano(kb: u32) -> String { if kb >= 1_048_576 { format!("{:.1} GB", kb as f64 / 1_048_576.0).replace('.', ",") } else if kb >= 1024 { format!("{} MB", kb / 1024) } else { format!("{kb} KB") } }
/// Los mismos que lista el Panel de control: los de todo el equipo (de 64 y de 32 bits) y los de esta cuenta.
fn leer_programas() -> Vec<Programa> {
    let mut v: Vec<Programa> = vec![];
    for (raiz, vista) in [(HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY), (HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY), (HKEY_CURRENT_USER, REG_SAM_FLAGS(0))] {
        unsafe {
            let mut k = HKEY::default();
            if RegOpenKeyExW(raiz, w!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall"), None, KEY_READ | vista, &mut k).is_err() { continue; }
            for i in 0..5000 {
                let (mut b, mut n) = ([0u16; 256], 256u32);
                if RegEnumKeyExW(k, i, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None).is_err() { break; }
                let mut s = HKEY::default();
                if RegOpenKeyExW(k, PCWSTR(b.as_ptr()), None, KEY_READ | vista, &mut s).is_err() { continue; }
                let t = |n: PCWSTR| texto_reg(s, n);
                let (nombre, quitar, msi) = (t(w!("DisplayName")), t(w!("UninstallString")), numero_reg(s, w!("WindowsInstaller")) == 1);
                // fuera las piezas internas, los parches y lo que no trae cómo quitarse
                let oculto = nombre.is_empty() || numero_reg(s, w!("SystemComponent")) == 1 || !t(w!("ParentKeyName")).is_empty() || (quitar.is_empty() && !msi) || matches!(t(w!("ReleaseType")).as_str(), "Update" | "Hotfix" | "Security Update");
                if !oculto && !v.iter().any(|p| p.nombre == nombre) {
                    let mut d: Vec<String> = [t(w!("Publisher")), t(w!("DisplayVersion"))].into_iter().filter(|x| !x.is_empty()).collect();
                    let kb = numero_reg(s, w!("EstimatedSize"));
                    if kb > 0 { d.push(tamano(kb)); }
                    v.push(Programa { nombre, detalle: d.join("  ·  "), icono: icono_de(&t(w!("DisplayIcon"))), quitar, msi: msi.then(|| String::from_utf16_lossy(&b[..n as usize])) });
                }
                let _ = RegCloseKey(s);
            }
            let _ = RegCloseKey(k);
        }
    }
    v.sort_by_key(|p| p.nombre.to_lowercase());
    v
}
pub fn programas() -> Vec<Programa> {
    if PROGRAMAS.with_borrow(|p| viejo(p.1, 6000)) { let v = leer_programas(); PROGRAMAS.with_borrow_mut(|p| *p = (v, Some(Instant::now()))); }
    PROGRAMAS.with_borrow(|p| p.0.clone())
}
pub fn icono_programa(n: usize) -> Option<String> { PROGRAMAS.with_borrow(|p| p.0.get(n).map(|x| x.icono.clone())) }
fn armado(n: usize) -> bool { PROGRAMAS.with_borrow(|p| p.0.get(n).is_some_and(|x| ARMADO.with_borrow(|a| a.as_ref().is_some_and(|a| a.0 == x.nombre && a.1.elapsed() < Duration::from_secs(6))))) }
pub fn boton_programa(n: usize) -> &'static str { if armado(n) { "¿Seguro?" } else { "Desinstalar" } }
/// El primer clic pregunta; el segundo abre el desinstalador del propio programa, que es quien hace el trabajo.
pub fn desinstalar(n: usize) {
    let Some(p) = PROGRAMAS.with_borrow(|x| x.0.get(n).cloned()) else { return };
    if !armado(n) { ARMADO.with_borrow_mut(|a| *a = Some((p.nombre, Instant::now()))); return; }
    ARMADO.with_borrow_mut(|a| *a = None);
    let (prog, args) = match &p.msi { Some(k) => ("msiexec.exe".to_string(), format!("/x {k}")), None => partir_orden(&p.quitar) };
    if seco() { guardar("seco.txt", &format!("{prog}\n{args}")); return; }
    abrir(&prog, &args);
    PROGRAMAS.with_borrow_mut(|x| x.1 = None);
}

/// Solo para pruebas: cuenta lo que se ve, sin nombres, y comprueba lo que no cambia nada.
#[cfg(feature = "volcar")]
pub fn volcar() {
    let (s, e, p) = (salidas(), entradas(), sesiones());
    eprintln!("sonido: {} salidas ({} en uso), {} entradas, {} programas sonando, micrófono {:?}", s.len(), s.iter().filter(|a| a.en_uso).count(), e.len(), p.len(), mic().map(|x| (x * 100.0).round()));
    // elegir de nuevo el aparato que ya está en uso no cambia nada, y dice si Windows acepta la orden
    if let Some(a) = s.iter().find(|a| a.en_uso) { eprintln!("elegir la salida en uso: {}", unsafe { por_defecto(&a.id) }); }
    for (i, p) in pantallas().iter().enumerate() {
        let igual = unsafe { cambiar(&p.dev, p.ancho, p.alto, p.hz, CDS_TEST) };
        let otra = p.modos.iter().find(|m| **m != (p.ancho, p.alto)).map(|&(w, a)| (w, a, unsafe { cambiar(&p.dev, w, a, p.todos.iter().filter(|x| (x.0, x.1) == (w, a)).map(|x| x.2).max().unwrap_or(60), CDS_TEST) }));
        eprintln!("pantalla {}: {}x{} a {} Hz, principal {}, {} resoluciones {:?}, frecuencias {:?}; Windows admite la actual: {igual}; otra (solo preguntando): {otra:?}", i + 1, p.ancho, p.alto, p.hz, p.principal, p.modos.len(), p.modos, p.frecuencias);
    }
    let (w, r) = wifi();
    eprintln!("wifi: {w:?}, {} redes ({} conectada, {} guardadas, {} con clave)", r.len(), r.iter().filter(|x| x.conectada).count(), r.iter().filter(|x| x.guardada).count(), r.iter().filter(|x| x.segura).count());
    let v = programas();
    eprintln!("programas: {} ({} con icono, {} de Windows Installer, {} con detalle)", v.len(), v.iter().filter(|p| !p.icono.is_empty()).count(), v.iter().filter(|p| p.msi.is_some()).count(), v.iter().filter(|p| !p.detalle.is_empty()).count());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ordenes() {
        assert_eq!(partir_orden("\"C:\\Program Files\\App\\unins000.exe\" /SILENT"), ("C:\\Program Files\\App\\unins000.exe".into(), "/SILENT".into()));
        assert_eq!(partir_orden("MsiExec.exe /I{1234}"), ("MsiExec.exe".into(), "/I{1234}".into()));
        let yo = std::env::current_exe().unwrap().to_string_lossy().into_owned();
        assert_eq!(partir_orden(&format!("{yo} --quitar todo")), (yo.clone(), "--quitar todo".into()));
        assert_eq!(partir_orden(&yo), (yo.clone(), String::new()));
        assert_eq!(icono_de(&format!("\"{yo}\",0")), yo);
        assert_eq!(icono_de(&format!("{yo},-101")), yo);
        assert_eq!(icono_de("C:\\no\\existe.ico"), "");
        assert_eq!(tamano(512), "512 KB");
        assert_eq!(tamano(204_800), "200 MB");
        assert_eq!(tamano(1_572_864), "1,5 GB");
    }
}
