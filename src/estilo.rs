//! Carpetas personalizadas: color, diseño, emblema y fotos en la portada.
//! El aspecto se guarda en los datos del programa. Solo si se pide, también se escribe el
//! desktop.ini de la carpeta para que Windows muestre el mismo icono en el escritorio.
use crate::{gfx::*, imagenes::{self, Tipo}, ops::ancha, sistema::*, tema};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use windows::core::*;
use windows::Win32::Foundation::HWND;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::WindowsProgramming::*;
use windows::Win32::UI::Shell::*;

pub const COLORES: [u32; 14] = [0xF0B43C, 0xF2803A, 0xE5484D, 0xF27BB0, 0xB46BE0, 0x7A6CF0, 0x3F8CF0, 0x35B8E0, 0x2FBFA5, 0x4FB84A, 0xA5C63B, 0x9A6B45, 0xAEBBC6, 0x3C4654];
pub const FORMAS: [&str; 4] = ["Vidrio", "Clásica", "Cristal", "Anime"];
pub const EMBLEMAS: [&str; 14] = ["Ninguno", "Estrella", "Corazón", "Música", "Fotos", "Video", "Trabajo", "Obra", "Libro", "Juegos", "Código", "Flor", "Listo", "Casa"];

#[derive(Clone, PartialEq, Default)]
pub struct Estilo { pub color: Option<u32>, pub forma: u8, pub emblema: u8, pub fotos: Vec<PathBuf>, pub win: bool, /** icono que tenía antes en Windows */ pub previo: Option<String> }
impl Estilo { pub fn normal(&self) -> bool { self.color.is_none() && self.forma == 0 && self.emblema == 0 && self.fotos.is_empty() } }

type Mapa = HashMap<String, (PathBuf, Arc<Estilo>)>;
static M: LazyLock<Mutex<Mapa>> = LazyLock::new(|| Mutex::new(leer_todo()));
fn clave(p: &Path) -> String { p.to_string_lossy().trim_end_matches('\\').to_lowercase() }
fn leer_todo() -> Mapa {
    let v: Value = leer("carpetas_estilo.json").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    v.as_object().into_iter().flatten().map(|(k, e)| {
        let n = |c: &str, max: u64| e[c].as_u64().unwrap_or(0).min(max) as u8;
        let s = Estilo {
            color: e["color"].as_u64().map(|c| c as u32 & 0xFF_FFFF), forma: n("forma", 3), emblema: n("emblema", EMBLEMAS.len() as u64 - 1), win: e["windows"].as_bool().unwrap_or(false),
            fotos: e["fotos"].as_array().into_iter().flatten().filter_map(|f| f.as_str().map(PathBuf::from)).take(4).collect(), previo: e["previo"].as_str().map(String::from),
        };
        (clave(Path::new(k)), (PathBuf::from(k), Arc::new(s)))
    }).collect()
}
fn escribir(m: &Mapa) {
    let v: serde_json::Map<String, Value> = m.values().map(|(p, e)| (p.to_string_lossy().into_owned(), json!({
        "color": e.color, "forma": e.forma, "emblema": e.emblema, "windows": e.win, "previo": e.previo, "fotos": e.fotos.iter().map(|f| f.to_string_lossy()).collect::<Vec<_>>(),
    }))).collect();
    // primero a un archivo aparte: un corte a mitad de camino no puede dejarlo en blanco
    guardar("carpetas_estilo.tmp", &Value::Object(v).to_string());
    let _ = std::fs::rename(carpeta().join("carpetas_estilo.tmp"), carpeta().join("carpetas_estilo.json"));
}
/// Otra ventana del explorador puede ser otro proceso: se vuelve a leer al abrir una carpeta.
pub fn releer() { if let Ok(mut m) = M.lock() { *m = leer_todo(); } }
pub fn de(p: &Path) -> Option<Arc<Estilo>> { let m = M.lock().unwrap(); if m.is_empty() { return None; } m.get(&clave(p)).map(|e| e.1.clone()) }
pub fn tiene(p: &Path) -> bool { let k = clave(p); let s = format!("{k}\\"); M.lock().unwrap().keys().any(|q| *q == k || q.starts_with(&s)) }

fn cambiar(pares: &[(PathBuf, PathBuf)], quitar: bool) {
    if pares.is_empty() { return; }
    let mut m = M.lock().unwrap();
    let mut nuevos = vec![];
    for (a, b) in pares {
        let (k, s) = (clave(a), format!("{}\\", clave(a)));
        for q in m.keys().filter(|q| **q == k || q.starts_with(&s)).cloned().collect::<Vec<_>>() {
            let (p, e) = if quitar { m.remove(&q).unwrap() } else { m[&q].clone() };
            let Ok(r) = p.strip_prefix(a) else { continue };
            nuevos.push((if r.as_os_str().is_empty() { b.clone() } else { b.join(r) }, e));
        }
    }
    if nuevos.is_empty() { return; }
    for (p, e) in nuevos { m.insert(clave(&p), (p, e)); }
    escribir(&m);
}
pub fn mover(pares: &[(PathBuf, PathBuf)]) { cambiar(pares, true) }
pub fn copiar(pares: &[(PathBuf, PathBuf)]) { cambiar(pares, false) }

/// Guarda el aspecto. Devuelve un aviso si no se pudo poner en Windows.
pub fn poner(rutas: &[PathBuf], e: &Estilo) -> Option<String> {
    let mut falla = None;
    let icono = if e.win && !e.normal() { crear_icono(e) } else { None };
    for p in rutas {
        let antes = de(p);
        let mut e = e.clone();
        e.previo = antes.as_ref().and_then(|a| a.previo.clone());
        if let Some(i) = &icono {
            if !antes.as_ref().is_some_and(|a| a.win) { e.previo = icono_windows(p); }
            if let Err(x) = poner_en_windows(p, Some(&format!("{},0", i.display()))) { falla = Some(x); e.win = false; }
        } else if antes.is_some_and(|a| a.win) {
            let _ = poner_en_windows(p, e.previo.take().as_deref());
            e.win = false;
        }
        let mut m = M.lock().unwrap();
        if e.normal() { m.remove(&clave(p)); } else { m.insert(clave(p), (p.clone(), Arc::new(e))); }
        escribir(&m);
    }
    crate::escritorio::refrescar();
    falla.map(|f| format!("El aspecto quedó guardado, pero no se pudo mostrar en Windows:\n{f}"))
}

/// Las primeras fotos que hay dentro, para la portada.
pub fn fotos_de(p: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(p).into_iter().flatten().flatten().take(4000).map(|e| e.path()).filter(|p| crate::visor::es_foto(p)).collect();
    v.sort();
    v.truncate(4);
    v
}

// ---------- en Windows ----------
fn ini(p: &Path) -> PathBuf { p.join("desktop.ini") }
const SECCION: PCWSTR = w!(".ShellClassInfo");
fn icono_windows(p: &Path) -> Option<String> {
    let mut b = [0u16; 1024];
    let n = unsafe { GetPrivateProfileStringW(SECCION, w!("IconResource"), None, Some(&mut b), PCWSTR(ancha(&ini(p)).as_ptr())) } as usize;
    (n > 0).then(|| String::from_utf16_lossy(&b[..n]))
}
/// Carpetas que se ven en el escritorio, incluido el de OneDrive y el común a todos los usuarios.
pub fn en_escritorio(p: &Path) -> bool {
    let Some(d) = p.parent().map(clave) else { return false };
    [FOLDERID_Desktop, FOLDERID_PublicDesktop].iter().any(|i| unsafe {
        SHGetKnownFolderPath(i, KF_FLAG_DEFAULT, None).is_ok_and(|q| { let s = q.to_string().unwrap_or_default(); windows::Win32::System::Com::CoTaskMemFree(Some(q.0 as *const _)); clave(Path::new(&s)) == d })
    })
}
/// Una sola vez: las carpetas del escritorio ya personalizadas pasan a verse así también en Windows.
pub fn poner_al_dia() {
    if leer("escritorio.txt").is_some() { return; }
    std::thread::spawn(|| {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let v: Vec<_> = M.lock().unwrap().values().cloned().collect();
        for (p, e) in v { if p.is_dir() && (e.win || en_escritorio(&p)) { let mut e = (*e).clone(); e.win = true; poner(&[p], &e); } }
        guardar("escritorio.txt", "1");
    });
}
/// Icono que Windows muestra ahora: archivo y número.
unsafe fn icono_actual(d: &[u16]) -> Option<([u16; 260], i32)> {
    let mut i = SHFILEINFOW::default();
    (SHGetFileInfoW(PCWSTR(d.as_ptr()), Default::default(), Some(&mut i), size_of::<SHFILEINFOW>() as u32, SHGFI_ICONLOCATION) != 0 && i.szDisplayName[0] != 0).then_some((i.szDisplayName, i.iIcon))
}
fn poner_en_windows(p: &Path, icono: Option<&str>) -> std::result::Result<(), String> {
    let f = ini(p);
    let (u, d) = (ancha(&f), ancha(p));
    unsafe {
        let antes = icono_actual(&d);
        if !f.exists() {
            if icono.is_none() { return Ok(()); }
            // con esta marca Windows lo escribe en Unicode y sirven las rutas con tildes
            std::fs::write(&f, [0xFF, 0xFE]).map_err(|e| e.to_string())?;
        }
        let v = icono.map(ws);
        WritePrivateProfileStringW(SECCION, w!("IconResource"), v.as_ref().map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr())), PCWSTR(u.as_ptr())).map_err(|e| e.message())?;
        // forma antigua de anotar el icono: si quedara, podría ganarle a la nueva
        for k in [w!("IconFile"), w!("IconIndex")] { let _ = WritePrivateProfileStringW(SECCION, k, None, PCWSTR(u.as_ptr())); }
        let _ = WritePrivateProfileStringW(None, None, None, PCWSTR(u.as_ptr()));
        // sin icono y sin nada más adentro, el archivo sobra
        let vacio = icono.is_none() && std::fs::read(&f).is_ok_and(|b| String::from_utf8_lossy(&b).replace(['\0', '\u{FFFD}', '\r', '\n', ' '], "").replace("[.ShellClassInfo]", "").is_empty());
        if vacio { let _ = SetFileAttributesW(PCWSTR(u.as_ptr()), FILE_ATTRIBUTE_NORMAL); let _ = std::fs::remove_file(&f); }
        else { let _ = SetFileAttributesW(PCWSTR(u.as_ptr()), FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM); }
        // Windows solo mira el desktop.ini de las carpetas marcadas
        let a = GetFileAttributesW(PCWSTR(d.as_ptr()));
        if a != u32::MAX { let a = FILE_FLAGS_AND_ATTRIBUTES(a); let _ = SetFileAttributesW(PCWSTR(d.as_ptr()), if vacio { a & !FILE_ATTRIBUTE_READONLY } else { a | FILE_ATTRIBUTE_READONLY }); }
        // la función oficial vuelve a escribir lo mismo y además hace que Windows relea la carpeta
        if let Some((a, n)) = icono.and_then(|i| i.rsplit_once(',')) {
            let mut a = ws(a);
            let mut c = SHFOLDERCUSTOMSETTINGS { dwSize: size_of::<SHFOLDERCUSTOMSETTINGS>() as u32, dwMask: FCSM_ICONFILE, pszIconFile: PWSTR(a.as_mut_ptr()), iIconIndex: n.trim().parse().unwrap_or(0), ..Default::default() };
            let _ = SHGetSetFolderCustomSettings(&mut c, PCWSTR(d.as_ptr()), FCS_FORCEWRITE);
        }
        // el escritorio guarda en memoria el dibujo anterior: se le pide cambiarlo
        if let Some((a, i)) = antes { let n = Shell_GetCachedImageIndexW(PCWSTR(a.as_ptr()), i, 0); if n >= 0 { SHUpdateImageW(PCWSTR(a.as_ptr()), i, 0, n); } }
        SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW | SHCNF_FLUSH, Some(d.as_ptr() as *const _), None);
        if let Some(q) = p.parent() { SHChangeNotify(SHCNE_UPDATEDIR, SHCNF_PATHW | SHCNF_FLUSH, Some(ancha(q).as_ptr() as *const _), None); }
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
    Ok(())
}
fn pix(e: &Estilo, px: i32) -> Option<Pix> {
    let mut d = vec![0u32; (px * px) as usize];
    let s = px as f32 / 64.0;
    let fotos: Vec<Arc<Pix>> = e.fotos.iter().filter_map(|f| Pix::de_archivo(f, px.max(64))).map(Arc::new).collect();
    { let g = G::en_memoria(d.as_mut_ptr(), px, px, s); dibujar(&g, r(0.0, 0.0, 64.0, 64.0), e, &fotos); g.lienzo(); }
    Some(Pix { w: px, h: px, d })
}
/// Arma un .ico con varios tamaños. Cada combinación tiene su propio archivo, así Windows no muestra uno viejo.
fn crear_icono(e: &Estilo) -> Option<PathBuf> {
    use std::hash::{Hash, Hasher};
    let mut k = std::collections::hash_map::DefaultHasher::new();
    (e.color, e.forma, e.emblema, &e.fotos).hash(&mut k);
    let dir = carpeta().join("iconos");
    let _ = std::fs::create_dir_all(&dir);
    let f = dir.join(format!("{:016x}.ico", k.finish()));
    let tam = [256, 96, 64, 48, 32, 24, 16];
    let (mut cab, mut cuerpo) = (vec![0u8, 0, 1, 0, tam.len() as u8, 0], vec![]);
    for t in tam {
        let i = pix(e, t)?;
        let mascara = ((t + 31) / 32 * 4 * t) as usize;
        let largo = 40 + (t * t * 4) as usize + mascara;
        cab.extend([t as u8, t as u8, 0, 0, 1, 0, 32, 0]);
        cab.extend((largo as u32).to_le_bytes());
        cab.extend(((6 + 16 * tam.len() + cuerpo.len()) as u32).to_le_bytes());
        for v in [40u32, t as u32, t as u32 * 2, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] { cuerpo.extend(v.to_le_bytes()); }
        for y in (0..t).rev() { for x in 0..t {
            let c = i.d[(y * t + x) as usize];
            let a = c >> 24;
            let q = |s: u32| if a == 0 { 0 } else { ((c >> s & 255) * 255 / a).min(255) as u8 };
            cuerpo.extend([q(0), q(8), q(16), a as u8]);
        } }
        cuerpo.resize(cuerpo.len() + mascara, 0);
    }
    cab.extend(cuerpo);
    std::fs::write(&f, cab).ok()?;
    Some(f)
}

// ---------- dibujo ----------
pub(crate) fn mezcla(a: u32, b: u32, t: f32) -> u32 { let m = |s: u32| { let (x, y) = ((a >> s & 255) as f32, (b >> s & 255) as f32); ((x + (y - x) * t) as u32) << s }; m(16) | m(8) | m(0) }
/// Las fotos llegan de a poco; mientras tanto se dibuja sin ellas.
pub fn pintar_carpeta(g: &G, a: R, e: &Estilo, h: HWND) { pintar_abierta(g, a, e, h, 0.0, &|_| {}) }
/// Lo mismo con la tapa abierta `ab` (0 cerrada, 1 del todo); `dentro` dibuja lo que asoma entre el lomo y la tapa.
pub fn pintar_abierta(g: &G, a: R, e: &Estilo, h: HWND, ab: f32, dentro: &dyn Fn(&G)) {
    let px = ((a.w.min(a.h) * g.s * 0.9 / 32.0).ceil() * 32.0) as i32;
    let fotos: Vec<Arc<Pix>> = if a.w.min(a.h) < 30.0 { vec![] } else { e.fotos.iter().filter_map(|f| imagenes::pedir(h, format!("m:f{px}:{}", f.display()), f.clone(), px, Tipo::Miniatura)).collect() };
    dibujar_abierta(g, a, e, &fotos, ab, dentro);
}
pub fn dibujar(g: &G, a: R, e: &Estilo, fotos: &[Arc<Pix>]) { dibujar_abierta(g, a, e, fotos, 0.0, &|_| {}) }
pub fn dibujar_abierta(g: &G, a: R, e: &Estilo, fotos: &[Arc<Pix>], ab: f32, dentro: &dyn Fn(&G)) {
    // el color lo eligió la persona: el tema de la ventana no lo cambia
    tema::crudo(|| {
        let d = a.w.min(a.h);
        let (x, y, k) = (a.x + (a.w - d) / 2.0, a.y + (a.h - d) / 2.0, d / 64.0);
        let q = |px: f32, py: f32, w: f32, h: f32| r(x + px * k, y + py * k, w * k, h * k);
        let p = |px: f32, py: f32| (x + px * k, y + py * k);
        let c = e.color.unwrap_or(COLORES[0]);
        let (blanco, negro) = (0xFFFFFF, 0x101820);
        let t = |al: u32, m: f32| al << 24 | if m >= 0.0 { mezcla(c, blanco, m) } else { mezcla(c, negro, -m) };
        let grande = d > 30.0;
        // al abrirse, la tapa baja
        let baja = if grande { 7.0 * ab } else { 0.0 };
        // frente de la carpeta, donde van fotos y emblema
        let frente = match e.forma {
            1 => {
                // cartulina: lomo recto, pestaña y dos hojas asomadas
                if grande { g.halo(q(0.0, 48.0, 64.0, 15.0), 0x60000000); }
                g.poligono(&[p(5.0, 14.0), p(8.0, 9.0), p(25.0, 9.0), p(29.0, 14.0), p(29.0, 20.0), p(5.0, 20.0)], t(255, -0.12));
                g.redondo(q(5.0, 13.5, 54.0, 41.0), 2.0 * k, t(255, -0.08), t(255, -0.30));
                if grande { g.redondo(q(9.0, 16.5, 46.0, 30.0), 1.0 * k, 0xFFFFFFFF, 0xFFE4ECF2); g.redondo(q(8.0, 19.0, 48.0, 30.0), 1.0 * k, 0xFFFFFFFF, 0xFFF2F6F9); }
                dentro(g);
                let f = q(3.0, 23.0 + baja, 58.0, 33.0 - baja);
                g.redondo(f, 2.5 * k, t(255, 0.42), t(255, 0.02));
                if grande { g.rect(r(f.x + 2.0 * k, f.y + 0.8 * k, f.w - 4.0 * k, 1.2 * k), t(230, 0.80)); g.borde(f, 2.5 * k, t(200, -0.32)); }
                f
            }
            2 => {
                // cristal translúcido con borde luminoso
                if grande { g.halo(q(-6.0, 26.0, 76.0, 44.0), t(0x70, 0.10)); }
                g.redondo(q(5.0, 8.0, 25.0, 17.0), 6.0 * k, t(0xC0, 0.45), t(0x90, 0.0));
                g.redondo(q(4.0, 13.0, 56.0, 41.0), 7.0 * k, t(0x90, 0.35), t(0xB0, -0.35));
                dentro(g);
                let f = q(2.0, 21.0 + baja, 60.0, 35.0 - baja);
                g.redondo(f, 9.0 * k, t(0x9C, 0.62), t(0xD8, -0.10));
                if grande { g.redondo(q(5.0, 22.0 + baja, 54.0, 14.0), 7.0 * k, 0xB0FFFFFF, 0x0CFFFFFF); g.redondo(q(8.0, 46.0, 48.0, 8.0), 4.0 * k, 0x04FFFFFF, 0x50FFFFFF); }
                g.borde(f, 9.0 * k, t(0xF0, 0.70));
                f
            }
            3 => {
                // orejas, carita y mejillas
                if grande { g.halo(q(0.0, 48.0, 64.0, 16.0), 0x60000000); }
                for (a, b, c) in [((8.0, 24.0), (13.0, 3.0), (28.0, 16.0)), ((56.0, 24.0), (51.0, 3.0), (36.0, 16.0))] {
                    g.poligono(&[p(a.0, a.1), p(b.0, b.1), p(c.0, c.1)], t(255, -0.05));
                    let m = ((a.0 + b.0 + c.0) / 3.0, (a.1 + b.1 + c.1) / 3.0);
                    let i = |q: (f32, f32)| p(m.0 + (q.0 - m.0) * 0.5, m.1 + (q.1 - m.1) * 0.5);
                    g.poligono(&[i(a), i(b), i(c)], 0xFFFFC2D6);
                }
                g.redondo(q(4.0, 14.0, 56.0, 40.0), 10.0 * k, t(255, 0.0), t(255, -0.22));
                dentro(g);
                let f = q(2.0, 20.0 + baja, 60.0, 37.0 - baja);
                g.redondo(f, 13.0 * k, t(255, 0.55), t(255, 0.12));
                if grande { g.redondo(q(8.0, 21.5 + baja, 48.0, 10.0), 5.0 * k, 0x90FFFFFF, 0x08FFFFFF); }
                g.borde(f, 13.0 * k, t(220, 0.75));
                f
            }
            _ => {
                if grande { g.halo(q(-2.0, 46.0, 68.0, 18.0), 0x70000000); }
                // sin color elegido es el ámbar de siempre, afinado a mano
                let v = if e.color.is_none() { [0xF0F2C35C, 0xF0D99A2B, 0xF0E9B44A, 0xF0B97716, 0xD8FFE9A8, 0xE8F0AE38, 0x90FFF6D8] } else { [t(0xF0, 0.10), t(0xF0, -0.18), t(0xF0, 0.0), t(0xF0, -0.34), t(0xD8, 0.55), t(0xE8, 0.0), t(0x90, 0.80)] };
                g.redondo(q(4.0, 8.0, 28.0, 18.0), 5.0 * k, v[0], v[1]);
                g.redondo(q(3.0, 14.0, 58.0, 40.0), 5.0 * k, v[2], v[3]);
                if grande { g.redondo(q(9.0, 18.0, 46.0, 26.0), 2.0 * k, 0xF0FFFFFF, 0xF0DCEBF5); }
                dentro(g);
                let f = q(2.0, 24.0 + baja, 60.0, 32.0 - baja);
                g.redondo(f, 6.0 * k, v[4], v[5]);
                if grande { g.redondo(q(5.0, 25.5 + baja, 54.0, 11.0), 4.5 * k, 0xA0FFFFFF, 0x10FFFFFF); g.borde(f, 6.0 * k, v[6]); }
                f
            }
        };
        let fotos = if grande { fotos } else { &[] };
        if !fotos.is_empty() {
            // como en XP: hasta cuatro fotos pegadas en la tapa
            let m = 3.2 * k;
            let (cx, cy) = match fotos.len() { 1 => (1, 1), 2 => (2, 1), _ => (2, 2) };
            let (w, h) = ((frente.w - m * (cx + 1) as f32) / cx as f32, (frente.h - m * (cy + 1) as f32) / cy as f32);
            for (i, f) in fotos.iter().take(4).enumerate() {
                let b = r(frente.x + m + (i % cx) as f32 * (w + m), frente.y + m + (i / cx) as f32 * (h + m), w, h);
                let (iw, ih) = (f.w as f32, f.h as f32);
                let z = (iw / b.w).min(ih / b.h);
                let (ow, oh) = (b.w * z, b.h * z);
                g.rect(b.meter(-0.9 * k), 0xF0FFFFFF);
                g.parte(f, r((iw - ow) / 2.0, (ih - oh) * 0.35, ow, oh), b, false);
            }
        } else if e.forma == 3 && e.emblema == 0 && grande {
            // la carita baja con la tapa
            let cae = baja * 0.6;
            for (cx, s) in [(22.0, 1.0), (42.0, -1.0)] {
                g.elipse(q(cx - 3.0, 33.0 + cae, 6.0, 8.5), 0xFF3A2A48, 0xFF5B3F74);
                g.elipse(q(cx - 1.8, 34.2 + cae, 2.6, 3.0), 0xFFFFFFFF, 0xFFFFFFFF);
                g.elipse(q(cx - 4.5 - 4.0 * s, 42.0 + cae, 7.0, 4.0), 0x90FF6F9C, 0x90FF6F9C);
            }
            let (a, b, c, d) = (p(29.0, 43.0 + cae), p(30.5, 46.0 + cae), p(33.5, 46.0 + cae), p(35.0, 43.0 + cae));
            g.curva([a.0, a.1, b.0, b.1, c.0, c.1, d.0, d.1], 0xFF3A2A48, 1.4 * k);
        }
        if e.emblema > 0 {
            // con fotos va en la esquina; sin ellas, al centro. En chico se agranda para que se distinga
            let t = if !fotos.is_empty() { q(41.0, 38.0, 23.0, 23.0) } else if grande { let l = frente.h * 0.78; r(frente.x + (frente.w - l) / 2.0, frente.y + (frente.h - l) / 2.0, l, l) } else { q(28.0, 26.0, 36.0, 36.0) };
            emblema(g, e.emblema, t, !fotos.is_empty() || !grande, mezcla(c, negro, 0.45));
        }
    });
}
/// Emblemas de trazo propio en una caja de 24 por 24. `medalla` les pone un fondo redondo.
pub fn emblema(g: &G, i: u8, a: R, medalla: bool, tinta: u32) {
    let c = if medalla { g.elipse(a, 0xFF000000 | mezcla(tinta, 0xFFFFFF, 0.25), 0xFF000000 | tinta); g.aro(a, 0xE0FFFFFF, a.w * 0.05); 0xFFFFFFFF } else { 0xF0000000 | tinta };
    let a = if medalla { a.meter(a.w * 0.16) } else { a };
    let k = a.w / 24.0;
    let p = |x: f32, y: f32| (a.x + x * k, a.y + y * k);
    let q = |x: f32, y: f32, w: f32, h: f32| r(a.x + x * k, a.y + y * k, w * k, h * k);
    let l = |v: &[(f32, f32)], w: f32| for s in v.windows(2) { let (a, b) = (p(s[0].0, s[0].1), p(s[1].0, s[1].1)); g.linea(a.0, a.1, b.0, b.1, c, w * k); };
    let pol = |v: &[(f32, f32)]| g.poligono(&v.iter().map(|v| p(v.0, v.1)).collect::<Vec<_>>(), c);
    let hueco = if medalla { 0xFF000000 | tinta } else { 0xF0FFFFFF };
    match i {
        1 => pol(&(0..10).map(|i| { let (a, r) = (i as f32 * 0.62832 - 1.5708, if i % 2 == 0 { 11.0 } else { 4.6 }); (12.0 + a.cos() * r, 12.8 + a.sin() * r) }).collect::<Vec<_>>()),
        2 => pol(&(0..40).map(|i| { let t = i as f32 * 0.15708; let s = t.sin(); (12.0 + 10.4 * s * s * s, 11.0 - 0.66 * (13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos())) }).collect::<Vec<_>>()),
        3 => { g.elipse(q(3.0, 15.0, 8.0, 6.5), c, c); g.elipse(q(13.5, 13.0, 8.0, 6.5), c, c); l(&[(10.0, 18.0), (10.0, 5.0), (20.5, 3.0), (20.5, 16.0)], 2.0); l(&[(10.0, 7.5), (20.5, 5.5)], 2.4); }
        4 => { g.redondo(q(2.0, 6.0, 20.0, 14.5), 3.0 * k, c, c); g.redondo(q(8.0, 3.0, 8.0, 5.0), 1.5 * k, c, c); g.elipse(q(7.2, 8.4, 9.6, 9.6), hueco, hueco); g.elipse(q(9.2, 10.4, 5.6, 5.6), c, c); }
        5 => { g.redondo(q(2.0, 5.0, 20.0, 15.0), 3.0 * k, c, c); g.poligono(&[p(9.5, 8.5), p(9.5, 16.5), p(16.5, 12.5)], hueco); }
        6 => { l(&[(8.5, 7.0), (8.5, 4.0), (15.5, 4.0), (15.5, 7.0)], 1.8); g.redondo(q(2.0, 7.0, 20.0, 13.5), 2.5 * k, c, c); g.rect(q(2.0, 12.6, 20.0, 1.3), hueco); g.rect(q(10.4, 11.4, 3.2, 3.8), hueco); }
        7 => { let mut v: Vec<(f32, f32)> = (0..=16).map(|i| { let a = std::f32::consts::PI * (1.0 + i as f32 / 16.0); (12.0 + a.cos() * 8.4, 16.0 + a.sin() * 10.5) }).collect(); v.push((3.6, 16.0)); pol(&v); g.redondo(q(1.5, 16.2, 21.0, 3.4), 1.7 * k, c, c); g.rect(q(10.4, 5.2, 0.9, 10.0), hueco); g.rect(q(12.7, 5.2, 0.9, 10.0), hueco); }
        8 => { pol(&[(12.0, 6.0), (8.0, 4.2), (2.0, 4.2), (2.0, 18.2), (8.0, 18.2), (12.0, 20.4), (16.0, 18.2), (22.0, 18.2), (22.0, 4.2), (16.0, 4.2)]); g.rect(q(11.4, 6.4, 1.2, 13.0), hueco); for y in [8.0, 11.0, 14.0] { g.rect(q(4.4, y, 4.8, 1.1), hueco); g.rect(q(14.8, y, 4.8, 1.1), hueco); } }
        9 => { g.redondo(q(1.5, 6.5, 21.0, 12.5), 6.0 * k, c, c); g.rect(q(5.0, 11.8, 6.0, 1.9), hueco); g.rect(q(7.05, 9.75, 1.9, 6.0), hueco); g.elipse(q(14.0, 12.6, 2.9, 2.9), hueco, hueco); g.elipse(q(17.0, 9.6, 2.9, 2.9), hueco, hueco); }
        10 => { l(&[(8.0, 6.0), (2.5, 12.0), (8.0, 18.0)], 2.4); l(&[(16.0, 6.0), (21.5, 12.0), (16.0, 18.0)], 2.4); l(&[(13.8, 4.5), (10.2, 19.5)], 2.0); }
        11 => { for i in 0..5 { let a = i as f32 * 1.25664 - 1.5708; let (x, y) = (12.0 + a.cos() * 6.0, 12.0 + a.sin() * 6.0); g.elipse(q(x - 4.5, y - 4.5, 9.0, 9.0), 0xFFFFE3EE, 0xFFF58CB4); } g.elipse(q(9.4, 9.4, 5.2, 5.2), 0xFFFFF3B8, 0xFFF2B93C); }
        12 => l(&[(3.5, 13.0), (9.5, 19.0), (20.5, 5.5)], 3.6),
        13 => { pol(&[(12.0, 2.8), (1.5, 12.2), (4.6, 12.2), (4.6, 21.0), (19.4, 21.0), (19.4, 12.2), (22.5, 12.2)]); g.rect(q(9.8, 14.2, 4.4, 6.8), hueco); }
        _ => {}
    }
}
