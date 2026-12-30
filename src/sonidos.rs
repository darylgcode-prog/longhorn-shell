//! Sonidos originales de vidrio y agua, calculados por el programa (no hay archivos de audio).
use crate::{efectos, sistema::*};
use std::f32::consts::TAU;
use std::sync::OnceLock;
use windows::core::PCWSTR;
use windows::Win32::Media::Audio::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum S { Arranque, Inicio, Abrir, Cerrar, Aviso, Ancla, Cascada }
const F: f32 = 44100.0;

struct Pista { d: Vec<[f32; 2]> }
impl Pista {
    fn nueva(s: f32) -> Pista { Pista { d: vec![[0.0; 2]; (s * F) as usize] } }
    fn sumar(&mut self, t0: f32, dura: f32, pan: f32, f: impl Fn(f32) -> f32) {
        let i0 = (t0 * F) as usize;
        for i in 0..(dura * F) as usize {
            let Some(o) = self.d.get_mut(i0 + i) else { break };
            // los últimos 10 ms bajan a cero: sin «clic» al terminar
            let v = f(i as f32 / F) * ((dura - i as f32 / F) / 0.01).min(1.0);
            o[0] += v * (1.0 - pan).min(1.0);
            o[1] += v * (1.0 + pan).min(1.0);
        }
    }
    /// Copa de vidrio: armónicos que no son enteros y los agudos se apagan antes.
    fn vidrio(&mut self, t0: f32, f: f32, v: f32, cola: f32, pan: f32) {
        self.sumar(t0, cola * 5.0, pan, |t| {
            let a = (t / 0.004).min(1.0);
            [(1.0, 1.0, 1.0), (2.76, 0.38, 0.45), (5.40, 0.16, 0.22), (8.93, 0.06, 0.12)].iter().filter(|p| f * p.0 < 15000.0).map(|p| (TAU * f * p.0 * t).sin() * p.1 * (-t / (cola * p.2)).exp()).sum::<f32>() * a * v
        });
    }
    /// Gota: el tono sube rápido mientras se cierra la burbuja.
    fn gota(&mut self, t0: f32, f: f32, v: f32, pan: f32) {
        self.sumar(t0, 0.22, pan, |t| (TAU * f * (t + 3.2 * t * t)).sin() * (t / 0.003).min(1.0) * (-t / 0.045).exp() * v);
    }
    /// Colchón suave de varias voces apenas desafinadas.
    fn aire(&mut self, t0: f32, dura: f32, f: f32, v: f32, pan: f32) {
        self.sumar(t0, dura, pan, |t| {
            let e = (t / (dura * 0.45)).min(1.0).powi(2) * ((dura - t) / (dura * 0.5)).clamp(0.0, 1.0).powi(2);
            [0.997, 1.0, 1.004].iter().map(|d| { let p = TAU * f * d * t; p.sin() + 0.25 * (2.0 * p).sin() }).sum::<f32>() * e * v
        });
    }
    /// Sala: ecos cruzados que se van apagando.
    fn sala(&mut self, mezcla: f32) {
        let seco = self.d.clone();
        for (ms, k) in [(29.7, 0.72f32), (37.1, 0.70), (41.1, 0.68), (53.3, 0.64)] {
            let n = (ms / 1000.0 * F) as usize;
            let mut b = vec![[0.0f32; 2]; seco.len()];
            for i in 0..seco.len() {
                let p = if i >= n { b[i - n] } else { [0.0; 2] };
                b[i] = [seco[i][0] + p[1] * k, seco[i][1] + p[0] * k];
                self.d[i][0] += p[1] * mezcla;
                self.d[i][1] += p[0] * mezcla;
            }
        }
        let n = self.d.len();
        let c = (0.08 * F) as usize;
        for i in 0..c.min(n) { let k = i as f32 / c as f32; self.d[n - 1 - i][0] *= k; self.d[n - 1 - i][1] *= k; }
    }
    fn wav(self, pico: f32) -> Vec<u8> {
        let m = self.d.iter().flat_map(|v| v.iter()).fold(1e-6f32, |a, v| a.max(v.abs()));
        let n = self.d.len() * 4;
        let mut o = Vec::with_capacity(44 + n);
        o.extend(b"RIFF"); o.extend((36 + n as u32).to_le_bytes()); o.extend(b"WAVEfmt ");
        o.extend(16u32.to_le_bytes()); o.extend(1u16.to_le_bytes()); o.extend(2u16.to_le_bytes());
        o.extend(44100u32.to_le_bytes()); o.extend((44100u32 * 4).to_le_bytes()); o.extend(4u16.to_le_bytes()); o.extend(16u16.to_le_bytes());
        o.extend(b"data"); o.extend((n as u32).to_le_bytes());
        for v in &self.d { for c in v { o.extend(((c / m * pico * 32767.0) as i16).to_le_bytes()); } }
        o
    }
}
pub fn hacer(s: S) -> Vec<u8> {
    match s {
        S::Arranque => {
            let mut p = Pista::nueva(3.6);
            for (f, a) in [(146.83, -0.4), (220.0, 0.4), (329.63, 0.0)] { p.aire(0.0, 3.0, f, 0.10, a); }
            for (i, f) in [587.33, 880.0, 987.77, 1318.51, 1760.0].into_iter().enumerate() { let k = i as f32; p.vidrio(0.35 + k * 0.17, f, 0.5 - k * 0.05, 0.55, k * 0.3 - 0.6); }
            p.gota(0.18, 520.0, 0.35, -0.3);
            p.vidrio(1.45, 1174.66, 0.4, 0.9, 0.0);
            p.sala(0.16);
            p.wav(0.42)
        }
        S::Inicio => { let mut p = Pista::nueva(0.7); p.gota(0.0, 640.0, 0.5, 0.0); p.vidrio(0.03, 1174.66, 0.35, 0.12, 0.1); p.sala(0.08); p.wav(0.13) }
        S::Abrir => { let mut p = Pista::nueva(0.9); p.vidrio(0.0, 880.0, 0.4, 0.13, -0.3); p.vidrio(0.07, 1318.51, 0.4, 0.16, 0.3); p.sala(0.1); p.wav(0.15) }
        S::Cerrar => { let mut p = Pista::nueva(0.9); p.vidrio(0.0, 1318.51, 0.4, 0.11, 0.3); p.vidrio(0.07, 880.0, 0.4, 0.15, -0.3); p.sala(0.1); p.wav(0.13) }
        S::Aviso => { let mut p = Pista::nueva(1.6); p.vidrio(0.0, 987.77, 0.5, 0.3, -0.2); p.vidrio(0.16, 1479.98, 0.45, 0.35, 0.2); p.sala(0.12); p.wav(0.28) }
        S::Ancla => { let mut p = Pista::nueva(0.6); p.gota(0.0, 420.0, 0.5, 0.0); p.gota(0.08, 700.0, 0.4, 0.2); p.sala(0.08); p.wav(0.18) }
        S::Cascada => { let mut p = Pista::nueva(1.0); for (i, f) in [659.25, 880.0, 1174.66, 1567.98].into_iter().enumerate() { let k = i as f32; p.vidrio(k * 0.045, f, 0.35, 0.12, k * 0.4 - 0.6); } p.sala(0.1); p.wav(0.15) }
    }
}
/// Suena sin detener nada. En modo juego o con los sonidos apagados no hace nada.
pub fn tocar(s: S) {
    if !efectos::on(efectos::K::Sonidos) || juego() { return; }
    std::thread::spawn(move || {
        static B: [OnceLock<Vec<u8>>; 7] = [const { OnceLock::new() }; 7];
        let b = B[s as usize].get_or_init(|| hacer(s));
        // si el equipo ya está tocando otro sonido, este se salta en vez de cortarlo
        unsafe { let _ = PlaySoundW(PCWSTR(b.as_ptr() as *const u16), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT | SND_NOSTOP); }
    });
}

/// La vocecita de Tsuno: una sílaba de vidrio por cada par de letras, con la entonación de la frase.
/// No dice palabras; el tono sube en las preguntas.
pub fn hacer_voz(t: &str) -> Vec<u8> {
    let letras: Vec<char> = t.chars().filter(|c| c.is_alphabetic()).collect();
    let n = letras.len().div_ceil(2).clamp(2, 13);
    let paso = 0.082;
    let mut p = Pista::nueva(n as f32 * paso + 0.35);
    let pregunta = t.contains('?');
    let grito = t.contains('!');
    for i in 0..n {
        let c = letras.get(i * 2).copied().unwrap_or('a').to_ascii_lowercase() as u32;
        let u = i as f32 / n as f32;
        let nota = 610.0 * 2f32.powf(((c * 7 % 9) as f32 - 4.0) / 16.0) * if pregunta { 1.0 + 0.38 * u * u } else if grito { 1.12 - 0.10 * u } else { 1.0 - 0.13 * u };
        // dos resonancias que cambian con la letra: suena a vocal
        let (f1, f2) = [(850.0, 1610.0), (560.0, 2300.0), (330.0, 2750.0), (520.0, 1050.0), (380.0, 920.0)][(c % 5) as usize];
        let dura = paso * 0.92;
        p.sumar(i as f32 * paso, dura, 0.0, move |t| {
            let e = (t / 0.010).min(1.0) * ((dura - t) / 0.030).clamp(0.0, 1.0);
            let f = nota * (1.0 + 0.05 * (1.0 - (t / 0.03).min(1.0)) + 0.012 * (TAU * 24.0 * t).sin());
            (1..=7).map(|k| { let h = f * k as f32; let r = |c: f32, a: f32| (-((h - c) / a).powi(2)).exp(); (TAU * h * t).sin() * (0.16 / k as f32 + r(f1, 210.0) * 0.55 + r(f2, 340.0) * 0.32) }).sum::<f32>() * e
        });
    }
    p.sala(0.045);
    p.wav(0.17)
}
pub fn voz(t: &str) {
    if !efectos::on(efectos::K::Voz) || juego() { return; }
    static HABLA: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    use std::sync::atomic::Ordering::Relaxed;
    if HABLA.swap(true, Relaxed) { return; }
    let t = t.to_string();
    std::thread::spawn(move || {
        let b = hacer_voz(&t);
        // este hilo espera a que termine: la memoria del sonido debe seguir viva mientras suena
        unsafe { let _ = PlaySoundW(PCWSTR(b.as_ptr() as *const u16), None, SND_MEMORY | SND_NODEFAULT | SND_NOSTOP); }
        HABLA.store(false, Relaxed);
    });
}

// ---------- los sonidos de Windows ----------
/// Evento de Windows y qué sonido nuestro le toca. Lo que no está aquí queda como lo tenga el usuario.
const EVENTOS: [(&str, usize); 19] = [
    (".Default\\.Default", 0), (".Default\\SystemAsterisk", 0), (".Default\\SystemExclamation", 1), (".Default\\SystemHand", 2), (".Default\\SystemNotification", 3), (".Default\\Notification.Default", 3),
    (".Default\\WindowsUAC", 4), (".Default\\DeviceConnect", 5), (".Default\\DeviceDisconnect", 6), (".Default\\DeviceFail", 7), (".Default\\MailBeep", 8), (".Default\\Notification.Mail", 8),
    (".Default\\Notification.IM", 8), (".Default\\Notification.SMS", 8), (".Default\\Notification.Reminder", 9), (".Default\\LowBatteryAlarm", 10), (".Default\\CriticalBatteryAlarm", 11),
    (".Default\\SystemQuestion", 0), ("Explorer\\EmptyRecycleBin", 12),
];
const ARCHIVOS: [&str; 13] = ["informacion", "atencion", "error", "aviso", "permiso", "conectar", "desconectar", "falla", "mensaje", "recordatorio", "bateria", "bateria_critica", "papelera"];
const ANTES: &str = "sonidos_antes.json";
fn hacer_windows(k: usize) -> Vec<u8> {
    let notas = |dura: f32, v: &[(f32, f32, f32, f32)], pico: f32| { let mut p = Pista::nueva(dura); for (i, n) in v.iter().enumerate() { p.vidrio(n.0, n.1, n.2, n.3, i as f32 * 0.3 - 0.3); } p.sala(0.1); p.wav(pico) };
    match k {
        0 => notas(1.3, &[(0.0, 1046.5, 0.45, 0.22), (0.11, 1567.98, 0.4, 0.28)], 0.22),
        1 => { let mut p = Pista::nueva(1.3); p.gota(0.0, 520.0, 0.3, 0.0); p.vidrio(0.0, 880.0, 0.5, 0.2, -0.2); p.vidrio(0.15, 880.0, 0.45, 0.24, 0.2); p.sala(0.1); p.wav(0.24) }
        2 => { let mut p = Pista::nueva(1.5); p.sumar(0.0, 0.3, 0.0, |t| (TAU * (150.0 - 190.0 * t) * t).sin() * (-t / 0.07).exp() * 0.7); p.vidrio(0.0, 440.0, 0.5, 0.25, -0.2); p.vidrio(0.13, 349.23, 0.5, 0.36, 0.2); p.sala(0.1); p.wav(0.27) }
        3 => hacer(S::Aviso),
        4 => { let mut p = Pista::nueva(1.6); p.aire(0.0, 1.0, 220.0, 0.07, 0.0); for (i, f) in [659.25, 880.0, 987.77].into_iter().enumerate() { p.vidrio(i as f32 * 0.12, f, 0.42, 0.24, i as f32 * 0.3 - 0.3); } p.sala(0.12); p.wav(0.24) }
        5 => { let mut p = Pista::nueva(1.1); p.gota(0.0, 480.0, 0.45, -0.2); p.vidrio(0.08, 783.99, 0.4, 0.16, 0.0); p.vidrio(0.17, 1174.66, 0.4, 0.2, 0.2); p.sala(0.1); p.wav(0.2) }
        6 => { let mut p = Pista::nueva(1.1); p.vidrio(0.0, 1174.66, 0.4, 0.16, 0.2); p.vidrio(0.09, 783.99, 0.4, 0.2, 0.0); p.gota(0.2, 400.0, 0.42, -0.2); p.sala(0.1); p.wav(0.2) }
        7 => notas(1.5, &[(0.0, 392.0, 0.5, 0.2), (0.13, 392.0, 0.5, 0.2), (0.27, 311.13, 0.5, 0.32)], 0.25),
        8 => { let mut p = Pista::nueva(1.4); p.gota(0.0, 700.0, 0.45, 0.0); p.vidrio(0.06, 1396.91, 0.36, 0.25, 0.15); p.vidrio(0.19, 1760.0, 0.3, 0.3, -0.15); p.sala(0.12); p.wav(0.2) }
        9 => notas(1.9, &[(0.0, 783.99, 0.45, 0.22), (0.17, 987.77, 0.45, 0.22), (0.34, 1174.66, 0.45, 0.24), (0.51, 987.77, 0.4, 0.4)], 0.24),
        10 => notas(1.4, &[(0.0, 523.25, 0.5, 0.25), (0.22, 392.0, 0.5, 0.34)], 0.25),
        11 => notas(1.7, &[(0.0, 523.25, 0.5, 0.18), (0.16, 392.0, 0.5, 0.18), (0.32, 523.25, 0.5, 0.18), (0.48, 392.0, 0.5, 0.32)], 0.3),
        _ => { let mut p = Pista::nueva(1.2); for i in 0..7 { let k = i as f32; p.gota(k * 0.055, 920.0 - k * 80.0, 0.42 - k * 0.03, if i % 2 == 0 { -0.35 } else { 0.35 }); } p.sala(0.14); p.wav(0.2) }
    }
}
fn clave_windows(e: &str) -> String { format!("AppEvents\\Schemes\\Apps\\{e}\\.Current") }
/// ¿Los avisos, errores y dispositivos de Windows suenan con nuestros sonidos?
pub fn en_windows() -> bool { leer("sonidos_windows.txt").as_deref() == Some("1") }
pub fn poner_en_windows(si: bool) {
    if !si { return devolver_windows(); }
    let dir = carpeta().join("sonidos");
    if std::fs::create_dir_all(&dir).is_err() { return; }
    for (i, n) in ARCHIVOS.iter().enumerate() { if std::fs::write(dir.join(format!("{n}.wav")), hacer_windows(i)).is_err() { return; } }
    reg_recordar(ANTES, &EVENTOS.iter().map(|e| (clave_windows(e.0), String::new())).collect::<Vec<_>>());
    for (e, k) in EVENTOS { reg_poner(&clave_windows(e), "", &dir.join(format!("{}.wav", ARCHIVOS[k])).to_string_lossy(), false); }
    guardar("sonidos_windows.txt", "1");
}
/// Vuelven los sonidos que tenía Windows. No hace nada si nunca se cambiaron.
pub fn devolver_windows() { borrar("sonidos_windows.txt"); reg_devolver(ANTES); }
/// Solo para pruebas: los sonidos de Windows, escritos en una carpeta.
#[cfg(feature = "volcar")]
pub fn volcar_windows(dir: &str) { let _ = std::fs::create_dir_all(dir); for (i, n) in ARCHIVOS.iter().enumerate() { let _ = std::fs::write(std::path::Path::new(dir).join(format!("{n}.wav")), hacer_windows(i)); } }
