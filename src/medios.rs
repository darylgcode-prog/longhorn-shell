//! Música en reproducción, volumen y brillo.
use crate::{gfx::Pix, sistema::*};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::core::*;
use windows::Media::Control::*;
use windows::Storage::Streams::DataReader;
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

#[derive(Clone, Default)]
pub struct Musica { pub titulo: String, pub artista: String, pub sonando: bool, pub tapa: Option<Arc<Pix>>, /** segundos: por dónde va y cuánto dura */ pub va: f32, pub dura: f32, pub leido: Option<std::time::Instant>, /** el programa donde suena */ pub app: String }
impl Musica { pub fn ahora(&self) -> f32 { self.va + if self.sonando { self.leido.map_or(0.0, |t| t.elapsed().as_secs_f32()) } else { 0.0 } } }
static ACTUAL: Mutex<Option<Musica>> = Mutex::new(None);
static SUENA: AtomicBool = AtomicBool::new(false);
static ORDENES: Mutex<Option<Sender<Orden>>> = Mutex::new(None);
#[derive(Clone, Copy, PartialEq)]
pub enum Orden { Pausa, Siguiente, Anterior, /** saltar a este segundo de la canción */ Ir(f32) }
/// En las pruebas: una canción inventada, para no mostrar ni tocar lo que se esté oyendo de verdad.
static FALSA: AtomicBool = AtomicBool::new(false);
pub fn falsa() -> bool { FALSA.load(Relaxed) }

pub fn musica() -> Option<Musica> { ACTUAL.lock().unwrap().clone() }
pub fn sonando() -> bool { SUENA.load(Relaxed) }
pub fn mandar(o: Orden) {
    if falsa() {
        if let Some(m) = ACTUAL.lock().unwrap().as_mut() {
            m.va = match o { Orden::Pausa => m.ahora(), Orden::Ir(s) => s, _ => 0.0 };
            m.leido = Some(std::time::Instant::now());
            match o { Orden::Pausa => m.sonando = !m.sonando, Orden::Siguiente => m.titulo = "Otra canción de prueba".into(), Orden::Anterior => m.titulo = "Canción de prueba".into(), Orden::Ir(_) => {} }
            SUENA.store(m.sonando, Relaxed);
        }
        return;
    }
    if let Some(s) = &*ORDENES.lock().unwrap() { if s.send(o).is_ok() { return; } }
    // sin el servicio de medios de Windows quedan las teclas multimedia
    teclas(&[match o { Orden::Pausa => VK_MEDIA_PLAY_PAUSE, Orden::Siguiente => VK_MEDIA_NEXT_TRACK, Orden::Anterior => VK_MEDIA_PREV_TRACK, Orden::Ir(_) => return }]);
}
pub fn iniciar() {
    #[cfg(feature = "volcar")]
    if std::path::Path::new("Z:\\tmp\\musica_prueba").exists() {
        *ACTUAL.lock().unwrap() = Some(Musica { titulo: "Canción de prueba".into(), artista: "Artista de ejemplo".into(), sonando: true, tapa: Pix::de_bytes(crate::anime::FONDO).map(|p| Arc::new(p.reducir(160, 90))), va: 0.0, dura: 180.0, leido: Some(std::time::Instant::now()), app: String::new() });
        SUENA.store(true, Relaxed);
        return;
    }
    #[cfg(feature = "volcar")]
    if let Some(v) = std::env::var_os("LH_MUSICA_FALSA") {
        FALSA.store(true, Relaxed);
        // «nada»: como cuando no suena ninguna; «cuadrada»: con una carátula cuadrada, como las de los discos
        if v != "nada" {
            let alto = if v == "cuadrada" { 160 } else { 90 };
            *ACTUAL.lock().unwrap() = Some(Musica { titulo: "Canción de prueba con un nombre bien largo, para que se deslice".into(), artista: "Artista de ejemplo".into(), sonando: true, tapa: Pix::de_bytes(crate::anime::FONDO).map(|p| Arc::new(p.reducir(160, alto))), va: 42.0, dura: 215.0, leido: Some(std::time::Instant::now()), app: "Spotify".into() });
            SUENA.store(true, Relaxed);
        }
        return;
    }
    let (s, r) = channel();
    *ORDENES.lock().unwrap() = Some(s);
    std::thread::spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let g = (|| GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.join())();
        let Ok(g) = g else { *ORDENES.lock().unwrap() = None; return };
        let mut clave = String::new();
        loop {
            let s = g.GetCurrentSession().ok();
            let m = s.as_ref().and_then(|s| leer_sesion(s, &mut clave).ok());
            SUENA.store(m.as_ref().is_some_and(|m| m.sonando), Relaxed);
            *ACTUAL.lock().unwrap() = m.filter(|m| !m.titulo.is_empty());
            if let Ok(o) = r.recv_timeout(Duration::from_millis(if juego() { 5000 } else { 1000 })) {
                if let Some(s) = s { let _ = (|| match o { Orden::Pausa => s.TryTogglePlayPauseAsync()?.join(), Orden::Siguiente => s.TrySkipNextAsync()?.join(), Orden::Anterior => s.TrySkipPreviousAsync()?.join(), Orden::Ir(x) => s.TryChangePlaybackPositionAsync((x.max(0.0) as f64 * 1e7) as i64)?.join() })(); }
                std::thread::sleep(Duration::from_millis(150));
            }
        }
    });
}
fn leer_sesion(s: &GlobalSystemMediaTransportControlsSession, clave: &mut String) -> Result<Musica> {
    let p = s.TryGetMediaPropertiesAsync()?.join()?;
    let sonando = s.GetPlaybackInfo()?.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
    let mut m = Musica { titulo: p.Title()?.to_string(), artista: p.Artist().map(|a| a.to_string()).unwrap_or_default(), sonando, tapa: None, app: s.SourceAppUserModelId().map(|a| nombre_app(&a.to_string())).unwrap_or_default(), ..Default::default() };
    if let Ok(t) = s.GetTimelineProperties() {
        let seg = |d: windows::core::Result<windows::Foundation::TimeSpan>| d.map_or(0.0, |d| d.Duration as f64 / 1e7);
        let (mut va, dura) = (seg(t.Position()), seg(t.EndTime()));
        // el reproductor avisa su posición cada tanto: se suma lo que pasó desde entonces
        if let (true, Ok(u)) = (sonando, t.LastUpdatedTime()) {
            let f = unsafe { windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime() };
            let p = (((f.dwHighDateTime as i64) << 32 | f.dwLowDateTime as i64) - u.UniversalTime) as f64 / 1e7;
            if (0.0..36000.0).contains(&p) { va += p; }
        }
        if dura > 0.0 { va = va.min(dura); }
        (m.va, m.dura, m.leido) = (va as f32, dura as f32, Some(std::time::Instant::now()));
    }
    let k = format!("{}|{}", m.titulo, m.artista);
    let previa = ACTUAL.lock().unwrap().as_ref().and_then(|a| a.tapa.clone());
    // la carátula a veces llega después que el título: se reintenta mientras falte
    if k == *clave && previa.is_some() { m.tapa = previa; return Ok(m); }
    m.tapa = (|| -> Result<Vec<u8>> {
        let f = p.Thumbnail()?.OpenReadAsync()?.join()?;
        let n = f.Size()?.min(8_000_000) as u32;
        let d = DataReader::CreateDataReader(&f)?;
        d.LoadAsync(n)?.join()?;
        let mut b = vec![0u8; n as usize];
        d.ReadBytes(&mut b)?;
        Ok(b)
    })().ok().and_then(|b| Pix::de_bytes(&b)).map(|i| { let k = 160.0 / i.w.max(i.h) as f32; Arc::new(i.reducir((i.w as f32 * k) as i32, (i.h as f32 * k) as i32)) });
    *clave = k;
    Ok(m)
}

/// El nombre corriente del programa que suena, a partir de cómo se identifica ante Windows.
fn nombre_app(id: &str) -> String {
    let m = id.to_lowercase();
    for (clave, nombre) in [("spotify", "Spotify"), ("chrome", "Google Chrome"), ("msedge", "Microsoft Edge"), ("firefox", "Firefox"), ("opera", "Opera"), ("brave", "Brave"), ("vlc", "VLC"), ("zunemusic", "Reproductor multimedia"), ("zunevideo", "Películas y TV"), ("itunes", "iTunes"), ("applemusic", "Apple Music"), ("deezer", "Deezer"), ("tidal", "TIDAL"), ("youtube", "YouTube"), ("longhorn", "Longhorn")] { if m.contains(clave) { return nombre.into(); } }
    // «Programa.exe», o lo que va tras el «!» en las aplicaciones de la Tienda
    let t = id.rsplit(['!', '\\']).next().unwrap_or(id).trim_end_matches(".exe").trim_end_matches(".EXE");
    if t.len() > 28 || t.contains('_') { String::new() } else { t.to_string() }
}
thread_local! { static MEDIDOR: std::cell::RefCell<Option<(Endpoints::IAudioMeterInformation, std::time::Instant)>> = const { std::cell::RefCell::new(None) }; }
/// Qué tan fuerte suena el equipo en este instante, de 0 a 1 (izquierda, derecha). Es el mismo medidor que mueve las
/// barritas del mezclador de Windows: no graba ni guarda nada.
pub fn pico() -> Option<(f32, f32)> {
    MEDIDOR.with_borrow_mut(|m| unsafe {
        // cada tanto se pide de nuevo, por si cambió la salida de audio
        if m.as_ref().map_or(true, |x| x.1.elapsed().as_secs() >= 5) {
            let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            *m = Some((e.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?.Activate(CLSCTX_ALL, None).ok()?, std::time::Instant::now()));
        }
        let x = &m.as_ref()?.0;
        let n = x.GetMeteringChannelCount().unwrap_or(0) as usize;
        let mut c = vec![0f32; n.clamp(1, 16)];
        if n >= 2 && n <= 16 && x.GetChannelsPeakValues(&mut c).is_ok() { Some((c[0], c[1])) } else { let p = x.GetPeakValue().ok()?; Some((p, p)) }
    })
}
fn parlante() -> Result<IAudioEndpointVolume> {
    unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        e.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None)
    }
}
/// (volumen de 0 a 1, silencio). None si no hay salida de audio.
pub fn volumen() -> Option<(f32, bool)> { unsafe { let v = parlante().ok()?; Some((v.GetMasterVolumeLevelScalar().ok()?, v.GetMute().ok()?.as_bool())) } }
pub fn poner_volumen(x: f32) { if let Ok(v) = parlante() { unsafe { let _ = v.SetMasterVolumeLevelScalar(x.clamp(0.0, 1.0), std::ptr::null()); if x > 0.0 { let _ = v.SetMute(false, std::ptr::null()); } } } }
pub fn silenciar(si: bool) { if let Ok(v) = parlante() { unsafe { let _ = v.SetMute(si, std::ptr::null()); } } }

// ---------- brillo ----------
static BRILLO: Mutex<Option<f32>> = Mutex::new(None);
static PENDIENTE: Mutex<Option<f32>> = Mutex::new(None);
static OCUPADO: AtomicBool = AtomicBool::new(false);
pub fn brillo() -> Option<f32> { *BRILLO.lock().unwrap() }

/// Pantalla de notebook. Devuelve su brillo; con `poner`, lo cambia.
fn panel_interno(poner: Option<f32>) -> Option<f32> {
    use windows::Win32::Storage::FileSystem::*;
    use windows::Win32::System::IO::DeviceIoControl;
    unsafe {
        let h = CreateFileW(w!("\\\\.\\LCD"), GENERIC_READ.0 | GENERIC_WRITE.0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None).ok()?;
        let mut n = 0;
        let r = match poner {
            Some(x) => { let v = (x * 100.0).round() as u8; let b = [3u8, v, v]; DeviceIoControl(h, 0x23049C, Some(b.as_ptr() as *const _), 3, None, 0, Some(&mut n), None).ok().map(|_| x) }
            None => { let mut b = [0u8; 3]; DeviceIoControl(h, 0x230498, None, 0, Some(b.as_mut_ptr() as *mut _), 3, Some(&mut n), None).ok().filter(|_| n >= 3).map(|_| (if b[0] == 2 { b[2] } else { b[1] }) as f32 / 100.0) }
        };
        let _ = CloseHandle(h);
        r
    }
}
/// Monitores externos, por el cable de video (DDC/CI).
fn externo(poner: Option<f32>) -> Option<f32> {
    unsafe {
        let m = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
        let mut n = 0;
        GetNumberOfPhysicalMonitorsFromHMONITOR(m, &mut n).ok()?;
        let mut v = vec![PHYSICAL_MONITOR::default(); n as usize];
        GetPhysicalMonitorsFromHMONITOR(m, &mut v).ok()?;
        let mut o = None;
        for p in &v {
            let (mut a, mut b, mut c) = (0, 0, 0);
            if GetMonitorBrightness(p.hPhysicalMonitor, &mut a, &mut b, &mut c) == 0 || c <= a { continue; }
            if let Some(x) = poner { SetMonitorBrightness(p.hPhysicalMonitor, a + ((c - a) as f32 * x) as u32); }
            o = Some(poner.unwrap_or(b.saturating_sub(a) as f32 / (c - a) as f32));
        }
        let _ = DestroyPhysicalMonitors(&v);
        o
    }
}
/// Consulta o cambia el brillo sin detener la ventana: algunos monitores tardan en contestar.
pub fn poner_brillo(x: Option<f32>) {
    if let Some(x) = x { *PENDIENTE.lock().unwrap() = Some(x); *BRILLO.lock().unwrap() = Some(x); }
    if OCUPADO.swap(true, Relaxed) { return; }
    std::thread::spawn(|| {
        loop {
            let x = PENDIENTE.lock().unwrap().take();
            let r = panel_interno(x).or_else(|| externo(x));
            if x.is_none() { *BRILLO.lock().unwrap() = r; }
            if PENDIENTE.lock().unwrap().is_none() { break; }
        }
        OCUPADO.store(false, Relaxed);
    });
}
