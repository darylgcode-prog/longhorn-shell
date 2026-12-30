//! El carácter de Tsuno: energía, ánimo, cariño, recuerdos y lo que nota a su alrededor.
//! Todo queda en este computador (`alma.json`). De las carpetas solo mira cuántas cosas hay y sus nombres.
use crate::{anime, clima, lateral, medios, sistema::*};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows::Win32::System::Power::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Downloads};

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Alma {
    pub energia: f32, pub animo: f32, pub carino: f32, pub nombre: String, pub desde: String, pub ultimo_dia: String, pub dias: u32, pub visto: u64,
    pub caricias: u32, pub comidas: u32, pub juegos: u32, pub charlas: u32, pub regalos: Vec<usize>, pub regalo_dia: String, pub recuerdos: Vec<String>, pub artistas: BTreeMap<String, u32>,
}
impl Default for Alma { fn default() -> Self { Alma { energia: 0.8, animo: 0.7, carino: 0.15, nombre: String::new(), desde: String::new(), ultimo_dia: String::new(), dias: 0, visto: 0, caricias: 0, comidas: 0, juegos: 0, charlas: 0, regalos: vec![], regalo_dia: String::new(), recuerdos: vec![], artistas: BTreeMap::new() } } }
/// Cosas que encuentra por ahí. Se guardan en su colección.
pub const REGALOS: [&str; 12] = ["Concha rosada", "Pétalo que no se marchita", "Estrella de papel", "Piedrita del desierto", "Pluma azul", "Bolita de vidrio", "Hoja dorada", "Caracol en espiral", "Botón de nácar", "Copihue de papel", "Gota de ámbar", "Trocito de aurora"];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gesto { Ninguno, Feliz, Asombro, Triste, Saluda, Piensa, Come, Lee, Estornuda, Regalo, Carino, Bosteza, Poder }
#[derive(Clone, PartialEq, Debug)]
pub enum Hacer { Nada, Carpeta(PathBuf), Regalo, Avisado, Actualizar }
#[derive(Clone, Debug)]
pub struct Novedad { pub texto: String, pub gesto: Gesto, pub hacer: Hacer, /** no espera su turno */ pub ya: bool }
fn nov(t: impl Into<String>, g: Gesto) -> Novedad { Novedad { texto: t.into(), gesto: g, hacer: Hacer::Nada, ya: false } }

static COLA: Mutex<VecDeque<Novedad>> = Mutex::new(VecDeque::new());
thread_local! {
    static A: RefCell<Alma> = RefCell::new(leer("alma.json").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default());
    static SUCIO: Cell<bool> = const { Cell::new(false) };
    static ACTIVO: Cell<u32> = const { Cell::new(0) }; // segundos seguidos usando el equipo
    static HABLO: Cell<u64> = const { Cell::new(0) };
    static CANCION: RefCell<String> = const { RefCell::new(String::new()) };
    static CARGA: Cell<(u8, u8)> = const { Cell::new((255, 255)) };
    static AVISADO: RefCell<HashSet<&'static str>> = RefCell::default();
    static APURO: Cell<u32> = const { Cell::new(0) };
    static ULTIMA: Cell<usize> = const { Cell::new(99) };
}
pub fn ver() -> Alma { A.with_borrow(|a| a.clone()) }
pub fn con<T>(f: impl FnOnce(&mut Alma) -> T) -> T { SUCIO.set(true); A.with_borrow_mut(|a| { let r = f(a); for v in [&mut a.energia, &mut a.animo, &mut a.carino] { *v = v.clamp(0.0, 1.0); } r }) }
pub fn guardar_alma() { if SUCIO.replace(false) { guardar("alma.json", &serde_json::to_string(&ver()).unwrap_or_default()); } }
/// Empieza de cero: borra recuerdos, colección y todo lo demás.
pub fn olvidar_todo() { A.set(Alma::default()); SUCIO.set(true); hoy_llego(); guardar_alma(); }
/// Desde cualquier hilo: lo dice apenas pueda.
pub fn anunciar(t: &str, h: Hacer) { let h = if h == Hacer::Nada { Hacer::Avisado } else { h }; COLA.lock().unwrap().push_back(Novedad { texto: t.into(), gesto: if h == Hacer::Actualizar { Gesto::Regalo } else { Gesto::Asombro }, hacer: h, ya: true }); }
fn hoy() -> (String, SYSTEMTIME) { let t = unsafe { GetLocalTime() }; (format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay), t) }
pub fn segundos() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
fn elegir(v: &[&str]) -> String {
    let mut i = (anime::azar() * v.len() as f32) as usize % v.len();
    // no repite la misma dos veces seguidas
    if i == ULTIMA.get() && v.len() > 1 { i = (i + 1) % v.len(); }
    ULTIMA.set(i);
    v[i].into()
}
/// «, Daryl» si sabe cómo se llama.
fn tu(a: &Alma) -> String { if a.nombre.is_empty() { String::new() } else { format!(", {}", a.nombre) } }

fn hoy_llego() -> bool { let (d, _) = hoy(); con(|a| { if a.desde.is_empty() { a.desde = d.clone(); } if a.ultimo_dia != d { a.ultimo_dia = d; a.dias += 1; true } else { false } }) }
pub fn iniciar() {
    let antes = ver();
    let nuevo = hoy_llego();
    let lejos = segundos().saturating_sub(antes.visto) / 86400;
    // descansó mientras el equipo estaba apagado; el cariño baja muy poquito y nunca se pierde del todo
    con(|a| { let h = segundos().saturating_sub(a.visto) as f32 / 3600.0; if a.visto > 0 { a.energia += h * 0.12; a.carino = (a.carino - h / 24.0 * 0.004).max(a.carino.min(0.15)); } a.visto = segundos(); });
    let a = ver();
    let t = hoy().1;
    let texto = if antes.visto == 0 { format!("{}. Hazme clic derecho y conversamos", anime::esta().hola) }
        else if lejos >= 3 { format!("¡Qué bueno verte{}!", tu(&a)) }
        else if nuevo && [7, 30, 50, 100, 200, 365].contains(&a.dias) { format!("¡Hoy cumplimos {} días juntos!", a.dias) }
        else { format!("{}{}", match t.wHour { 0..=5 => "¡Qué tarde es", 6..=11 => "¡Buenos días", 12..=19 => "¡Buenas tardes", _ => "¡Buenas noches" }, format!("{}!", tu(&a))) };
    COLA.lock().unwrap().push_back(Novedad { texto, gesto: Gesto::Saluda, hacer: Hacer::Nada, ya: true });
    static YA: std::sync::Once = std::sync::Once::new();
    YA.call_once(|| { std::thread::spawn(vigilar); });
}
/// Mira las descargas, el orden y los pendrives sin detener nada.
fn vigilar() {
    let dir = |id| crate::explorador::conocida(id);
    let nombres = |d: &PathBuf| -> HashSet<String> { std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect() };
    let a_medias = |n: &str| { let n = n.to_lowercase(); [".crdownload", ".part", ".partial", ".tmp", ".download", ".opdownload"].iter().any(|x| n.ends_with(x)) || n == "desktop.ini" };
    let des = dir(&FOLDERID_Downloads);
    let mut antes = des.as_ref().map(|d| nombres(d)).unwrap_or_default();
    let mut discos = unsafe { windows::Win32::Storage::FileSystem::GetLogicalDrives() };
    let mut n = 0u32;
    let manda = |x: Novedad| { let mut c = COLA.lock().unwrap(); if c.len() < 6 { c.push_back(x); } };
    loop {
        std::thread::sleep(Duration::from_secs(4));
        if juego() { continue; }
        n += 1;
        if let Some(d) = &des {
            let v = nombres(d);
            let mut nuevos: Vec<&String> = v.iter().filter(|x| !antes.contains(*x) && !a_medias(x)).collect();
            nuevos.sort();
            if !nuevos.is_empty() {
                let corto = |t: &str| if t.chars().count() > 26 { t.chars().take(24).collect::<String>() + "…" } else { t.to_string() };
                manda(Novedad { texto: if nuevos.len() == 1 { format!("Llegó «{}». Clic para verlo", corto(nuevos[0])) } else { format!("Llegaron {} descargas. Clic para verlas", nuevos.len()) }, gesto: Gesto::Asombro, hacer: Hacer::Carpeta(d.clone()), ya: true });
            }
            antes = v;
        }
        let m = unsafe { windows::Win32::Storage::FileSystem::GetLogicalDrives() };
        if m & !discos != 0 { let l = (m & !discos).trailing_zeros() as u8; let r = format!("{}:\\", (b'A' + l) as char); manda(Novedad { texto: format!("¿Un disco nuevo? Es el {}. Clic para abrirlo", &r[..2]), gesto: Gesto::Asombro, hacer: Hacer::Carpeta(r.into()), ya: true }); }
        discos = m;
        // a los diez minutos, y después cada tres horas
        if n == 150 || n % 2700 == 0 {
            for (id, t) in [(&FOLDERID_Downloads, "Descargas"), (&FOLDERID_Desktop, "el escritorio")] {
                if let Some(d) = dir(id) { let c = nombres(&d).len(); if c > 60 { manda(Novedad { texto: format!("Hay {c} cosas en {t}. ¿Las vemos en Pilas?"), gesto: Gesto::Piensa, hacer: Hacer::Carpeta(d), ya: false }); break; } }
            }
        }
    }
}

/// Cada segundo. `quieto`: milisegundos sin tocar nada; `ocupado`: está trabajando en algo.
/// Devuelve algo que decir, si corresponde.
pub fn pulso(quieto: u64, ocupado: bool, duerme: bool) -> Option<Novedad> {
    let musica = medios::musica().filter(|m| m.sonando);
    con(|a| {
        if duerme { a.energia += 1.0 / 2400.0; } else { a.energia -= 1.0 / 25_000.0; }
        // vuelve de a poco a su ánimo de siempre, que mejora con el cariño
        let base = 0.5 + a.carino * 0.3 + if musica.is_some() { 0.1 } else { 0.0 } - if a.energia < 0.2 { 0.2 } else { 0.0 };
        a.animo += (base - a.animo) / 1800.0;
        a.visto = segundos();
    });
    let s = segundos();
    if s % 60 == 0 { guardar_alma(); }
    if quieto > 300_000 { ACTIVO.set(0); } else if quieto < 60_000 { ACTIVO.set(ACTIVO.get() + 1); }
    if s % 60 == 0 { hoy_llego(); }
    if duerme { return None; }
    if let Some(n) = recordatorio(s) { return Some(n); }
    let mut c = COLA.lock().unwrap();
    if let Some(i) = c.iter().position(|n| n.ya) { HABLO.set(s); return c.remove(i); }
    // cuánto espera entre comentario y comentario
    let pausa = if ocupado { 720 } else { 140 };
    if s < HABLO.get() + 8 { return None; }
    let turno = s > HABLO.get() + pausa;
    if turno { if let Some(n) = c.pop_front() { HABLO.set(s); return Some(n); } }
    drop(c);
    let n = notar(&musica, ocupado, turno)?;
    HABLO.set(s);
    Some(n)
}
/// Lo que no puede esperar a que Tsuno vuelva a verse: recordatorios y respuestas a lo que se pidió.
pub fn sin_mostrar() -> Option<Novedad> {
    // en medio de un juego no se pone nada encima: se guarda para el final
    if juego_solo() { return None; }
    if let Some(n) = recordatorio(segundos()) { return Some(n); }
    if juego() { return None; }
    let mut c = COLA.lock().unwrap();
    let i = c.iter().position(|n| matches!(n.hacer, Hacer::Actualizar | Hacer::Avisado))?;
    c.remove(i)
}
fn una_vez(k: &'static str) -> bool { AVISADO.with_borrow_mut(|a| a.insert(k)) }
fn rearmar(k: &'static str) { AVISADO.with_borrow_mut(|a| { a.remove(k); }); }
fn notar(musica: &Option<medios::Musica>, ocupado: bool, turno: bool) -> Option<Novedad> {
    use Gesto::*;
    let a = ver();
    let t = hoy().1;
    // batería
    let mut p = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut p).is_ok() } && p.BatteryFlag & 128 == 0 && p.BatteryLifePercent <= 100 {
        let (en, _) = CARGA.replace((p.ACLineStatus, p.BatteryLifePercent));
        if p.ACLineStatus == 1 { rearmar("bateria"); rearmar("critica"); if en == 0 { return Some(nov("¡Ñam, electricidad!", Feliz)); } }
        else if p.BatteryLifePercent <= 8 && una_vez("critica") { return Some(nov(format!("¡Queda {}% de batería! Enchúfanos", p.BatteryLifePercent), Asombro)); }
        else if p.BatteryLifePercent <= 20 && una_vez("bateria") { return Some(nov(format!("Nos queda {}% de batería", p.BatteryLifePercent), Triste)); }
    }
    // el procesador a tope por un buen rato
    if lateral::uso_cpu() > 0.92 { APURO.set(APURO.get() + 1); } else { APURO.set(0); rearmar("cpu"); }
    if APURO.get() > 25 && una_vez("cpu") { return Some(nov("El computador está sudando la gota gorda", Asombro)); }
    // descansos
    let act = ACTIVO.get();
    if act < 60 { rearmar("pausa1"); rearmar("pausa2"); }
    if act > 95 * 60 && una_vez("pausa1") { return Some(nov(format!("Llevas hora y media sin parar{}. ¿Estiramos las piernas?", tu(&a)), Bosteza)); }
    if act > 165 * 60 && una_vez("pausa2") { return Some(nov("Ya van casi tres horas. ¿Agua y un descansito?", Piensa)); }
    if t.wHour < 5 && t.wHour >= 1 && act > 600 && una_vez("tarde") { return Some(nov("Es tardísimo. Mañana seguimos, ¿ya?", Bosteza)); }
    if t.wHour == 12 { rearmar("tarde"); }
    // canción nueva
    if let Some(m) = musica {
        let k = format!("{}|{}", m.titulo, m.artista);
        if CANCION.with_borrow(|c| *c != k) {
            let primera = CANCION.replace(k).is_empty();
            let ar = m.artista.trim().to_string();
            let veces = if ar.is_empty() { 0 } else { con(|a| { if a.artistas.len() > 300 { a.artistas.retain(|_, n| *n > 2); } let n = a.artistas.entry(ar.clone()).or_insert(0); *n += 1; *n }) };
            // no comenta todas: aburriría
            if !ocupado || primera || veces == 10 || veces == 50 {
                if veces == 10 || veces == 50 { return Some(nov(format!("Van {veces} canciones de {ar}. ¡Te encanta!"), Feliz)); }
                if turno || primera { return Some(nov(if veces > 4 && anime::azar() < 0.6 { format!("¡{ar} otra vez! Me la estoy aprendiendo") } else if anime::azar() < 0.5 { format!("♪ {} ♪", m.titulo) } else { elegir(&["Esta me gusta", "¡Sube el volumen!", "Se me van los pies solos", "Buena elección"]) }, Feliz)); }
            }
        }
    }
    if !turno { return None; }
    // regalo del día, cuando hay calma
    if !ocupado && a.carino > 0.17 && a.regalo_dia != a.ultimo_dia && a.regalos.len() < REGALOS.len() && act > 300 && anime::azar() < 0.35 {
        return Some(Novedad { texto: "¡Encontré algo para ti! Hazme clic".into(), gesto: Regalo, hacer: Hacer::Regalo, ya: false });
    }
    if ocupado { return Some(if anime::azar() < 0.5 { nov(elegir(&["Vas muy bien", anime::g("Yo te acompaño calladita", "Yo te acompaño calladito"), "Un paso a la vez", "¿Guardaste los cambios?", "Hombros abajo, respira"]), Lee) } else { nov(elegir(&["¿Tomaste agua?", "Aquí sigo", "Mmm… interesante"]), Piensa) }); }
    if a.energia < 0.25 { return Some(nov(elegir(&["Me dio sueñito…", "Una siestecita y vuelvo", "Con una empanada revivo"]), Bosteza)); }
    if anime::azar() < 0.25 { if let clima::Estado::Listo(c) = clima::estado() { return Some(match c.codigo { 51..=67 | 80..=82 => nov("Está lloviendo. ¡Sopaipillas!", Feliz), 95..=99 => nov("¡Hay tormenta! Me quedo aquí adentro", Asombro), _ if c.t >= 29.0 => nov(format!("{:.0} grados… me derrito", c.t), Triste), _ if c.t <= 6.0 => nov(format!("¡Brrr! Hacen {:.0} grados", c.t), Estornuda), _ => nov(format!("Afuera hay {:.0} grados", c.t), Piensa) }); } }
    if !a.recuerdos.is_empty() && anime::azar() < 0.18 { let i = (anime::azar() * a.recuerdos.len() as f32) as usize % a.recuerdos.len(); let r = &a.recuerdos[i]; if r.chars().count() < 60 { return Some(nov(format!("Me acordé de algo que me contaste: {r}"), Piensa)); } }
    Some(match (anime::azar() * 5.0) as u32 {
        0 => nov(elegir(&["¿Jugamos a la pelota?", "¡Lánzame la pelota!", "¿Qué hacemos?"]), Feliz),
        1 => nov(elegir(&anime::esta().cuenta), Feliz),
        2 => nov(elegir(&["Estoy en la mejor parte del libro", "Shh, el dragón está por hablar"]), Lee),
        3 => nov("¡Achú!", Estornuda),
        _ => nov(elegir(&["¿Conversamos un rato?", "¿Una empanadita?", "Me gusta este fondo", "¡Qué rico no hacer nada!"]), Feliz),
    })
}

// ---------- interacciones ----------
pub fn tocada() { con(|a| { a.animo += 0.03; a.carino += 0.004; }); HABLO.set(segundos()); }
pub fn respuesta_toque() -> String {
    let a = ver();
    if a.energia < 0.2 { return elegir(&["Mmm… cinco minutitos más", anime::g("Estoy hecha polvo", "Estoy hecho polvo"), "¿Una empanada para la energía?"]); }
    if a.carino > 0.5 && anime::azar() < 0.4 { return format!("{}{}!", elegir(&["¡Me alegras el día", "¡Aquí estoy", "¡Qué bueno que estás"]), tu(&a)); }
    elegir(&["¡Je, je!", "¡Tú puedes!", "¿Un cafecito?", "¡Me haces cosquillas!", "¡Vamos con todo!", "¿Tomaste agua?", anime::esta().suyo])
}
pub fn acariciada() -> String { con(|a| { a.caricias += 1; a.animo += 0.08; a.carino += 0.012; }); HABLO.set(segundos()); elegir(&["¡Qué rico!", "Ji, ji, ji", "Otra vez, otra vez", anime::g("Casi me quedo dormida", "Casi me quedo dormido")]) }
pub fn comer() -> String {
    let llena = ver().energia > 0.95;
    con(|a| { a.comidas += 1; a.energia += 0.22; a.animo += 0.05; a.carino += 0.008; });
    HABLO.set(segundos());
    if llena { elegir(&["¡No me cabe más! Bueno, una…", "Voy a rodar en vez de caminar"]) } else { elegir(&["¡Empanada! ¿Es de pino?", "¡Ñam, ñam!", "Estaba soñando con esto", "¡Con harta aceituna!"]) }
}
pub fn jugar() { con(|a| { a.juegos += 1; a.animo += 0.05; a.energia -= 0.015; a.carino += 0.004; }); HABLO.set(segundos()); }
pub fn abrir_regalo() -> String {
    let a = ver();
    let faltan: Vec<usize> = (0..REGALOS.len()).filter(|i| !a.regalos.contains(i)).collect();
    if faltan.is_empty() || a.regalo_dia == a.ultimo_dia { return "¡Ya te lo di!".into(); }
    let i = faltan[(anime::azar() * faltan.len() as f32) as usize % faltan.len()];
    con(|a| { a.regalos.push(i); a.regalo_dia = a.ultimo_dia.clone(); a.animo += 0.1; a.carino += 0.02; });
    guardar_alma();
    format!("¡Es para ti! {}", REGALOS[i])
}
pub fn como_esta() -> String {
    let a = ver();
    let e = if a.energia < 0.2 { anime::g("muerta de sueño", "muerto de sueño") } else if a.energia < 0.5 { anime::g("un poquito cansada", "un poquito cansado") } else { "con hartas pilas" };
    let m = if a.animo > 0.75 { anime::g("muy contenta", "muy contento") } else if a.animo > 0.5 { anime::g("tranquila", "tranquilo") } else { anime::g("medio bajoneada", "medio bajoneado") };
    format!("Estoy {m} y {e}{}.", if a.energia < 0.4 { ". Una empanada me vendría bien" } else { "" })
}

// ---------- recordatorios ----------
fn leer_rec() -> Vec<(u64, String)> { leer("recordatorios.json").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }
thread_local! { static REC: RefCell<Vec<(u64, String)>> = RefCell::new(leer_rec()); }
pub fn recordar_a(cuando: u64, que: &str) { REC.with_borrow_mut(|v| { v.push((cuando, que.into())); v.sort(); guardar("recordatorios.json", &serde_json::to_string(v).unwrap_or_default()); }); }
pub fn pendientes() -> Vec<(u64, String)> { REC.with_borrow(|v| v.clone()) }
pub fn quitar_recordatorio(i: usize) { REC.with_borrow_mut(|v| if i < v.len() { v.remove(i); guardar("recordatorios.json", &serde_json::to_string(v).unwrap_or_default()); }); }
fn recordatorio(s: u64) -> Option<Novedad> {
    let (c, q) = REC.with_borrow(|v| v.first().filter(|r| r.0 <= s).cloned())?;
    quitar_recordatorio(0);
    crate::sonidos::tocar(crate::sonidos::S::Aviso);
    // si el equipo estaba apagado a esa hora, igual lo dice
    let tarde = s > c + 600;
    Some(Novedad { texto: format!("{}{q}", if tarde { "Te lo tenía guardado: " } else { "¡Acuérdate! " }), gesto: Gesto::Asombro, hacer: Hacer::Avisado, ya: true })
}
