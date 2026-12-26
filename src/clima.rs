//! Clima de Open-Meteo (gratis para uso personal, sin cuenta). Solo se envía la ciudad escrita.
use crate::{gfx::*, red, sistema::*};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::Duration;

#[derive(Clone, Default, Debug)]
pub struct Tiempo { pub ciudad: String, pub t: f64, pub max: f64, pub min: f64, pub codigo: i64, pub dia: bool }
#[derive(Clone, Debug)]
pub enum Estado { SinCiudad, Buscando, Listo(Tiempo), Error(String) }
static ESTADO: Mutex<Estado> = Mutex::new(Estado::SinCiudad);
static YA: AtomicBool = AtomicBool::new(false);
static PEDIDA: Mutex<Option<String>> = Mutex::new(None);

pub fn estado() -> Estado { ESTADO.lock().unwrap().clone() }
pub fn ciudad(n: &str) { *PEDIDA.lock().unwrap() = Some(n.trim().into()); *ESTADO.lock().unwrap() = Estado::Buscando; YA.store(true, Relaxed); }

fn ubicar(n: &str) -> std::result::Result<(), String> {
    let v = red::json("geocoding-api.open-meteo.com", &format!("/v1/search?name={}&count=1&language=es&format=json", red::cod(n)))?;
    let r = v["results"].get(0).ok_or_else(|| format!("No encuentro «{n}»"))?;
    let (la, lo) = (r["latitude"].as_f64().ok_or("Respuesta rara")?, r["longitude"].as_f64().ok_or("Respuesta rara")?);
    guardar("clima.json", &serde_json::json!({ "n": r["name"].as_str().unwrap_or(n), "la": la, "lo": lo }).to_string());
    Ok(())
}
fn consultar() -> std::result::Result<Option<Tiempo>, String> {
    let Some(c) = leer("clima.json").and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return Ok(None) };
    let v = red::json("api.open-meteo.com", &format!("/v1/forecast?latitude={}&longitude={}&current=temperature_2m,weather_code,is_day&daily=temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=1", c["la"], c["lo"]))?;
    let t = v["current"]["temperature_2m"].as_f64().ok_or("Sin datos")?;
    let d = |k: &str| v["daily"][k][0].as_f64().unwrap_or(t);
    Ok(Some(Tiempo { ciudad: c["n"].as_str().unwrap_or("").into(), t, max: d("temperature_2m_max"), min: d("temperature_2m_min"), codigo: v["current"]["weather_code"].as_i64().unwrap_or(0), dia: v["current"]["is_day"].as_i64() != Some(0) }))
}
pub fn iniciar() {
    std::thread::spawn(|| loop {
        let p = PEDIDA.lock().unwrap().take();
        let r = match p { Some(n) if !n.is_empty() => ubicar(&n).and_then(|_| consultar()), _ => consultar() };
        let fallo = r.is_err();
        *ESTADO.lock().unwrap() = match r { Ok(None) => Estado::SinCiudad, Ok(Some(t)) => Estado::Listo(t), Err(e) => Estado::Error(e) };
        // cada media hora; si falló, se reintenta antes
        for _ in 0..(if fallo { 240 } else { 3600 }) { std::thread::sleep(Duration::from_millis(500)); if YA.swap(false, Relaxed) { break; } }
    });
}
pub fn texto(c: i64) -> &'static str {
    match c { 0 => "Despejado", 1 => "Casi despejado", 2 => "Algo nublado", 3 => "Nublado", 45 | 48 => "Niebla", 51..=57 => "Llovizna", 61..=67 => "Lluvia", 71..=77 | 85 | 86 => "Nieve", 80..=82 => "Chubascos", 95..=99 => "Tormenta", _ => "" }
}
pub fn icono(g: &G, c: i64, dia: bool, x: f32, y: f32, d: f32) {
    let k = d / 40.0;
    let e = |a: f32, b: f32, w: f32, h: f32| r(x + a * k, y + b * k, w * k, h * k);
    let nube = |a: f32, b: f32, c1: u32, c2: u32| { g.elipse(e(a, b + 8.0, 16.0, 15.0), c1, c2); g.elipse(e(a + 8.0, b, 19.0, 19.0), c1, c2); g.elipse(e(a + 19.0, b + 8.0, 15.0, 14.0), c1, c2); g.redondo(e(a + 6.0, b + 11.0, 22.0, 12.0), 5.0 * k, c1, c2); };
    if c <= 2 {
        let (cx, cy, rad) = if c == 0 { (20.0, 20.0, 9.0) } else { (14.0, 14.0, 8.0) };
        if dia {
            g.halo(e(cx - 20.0, cy - 20.0, 40.0, 40.0), 0x90FFC860);
            for i in 0..8 { let a = i as f32 * 0.785; g.linea(x + (cx + a.cos() * (rad + 3.5)) * k, y + (cy + a.sin() * (rad + 3.5)) * k, x + (cx + a.cos() * (rad + 7.0)) * k, y + (cy + a.sin() * (rad + 7.0)) * k, 0xFFFFD060, 2.0 * k); }
            g.elipse(e(cx - rad, cy - rad, rad * 2.0, rad * 2.0), 0xFFFFE9A0, 0xFFFFB030);
        } else {
            let p: Vec<(f32, f32)> = (0..=20).map(|i| { let a = -1.9 + i as f32 / 20.0 * 4.2; (x + (cx - 2.0 + a.cos() * 11.0) * k, y + (cy + a.sin() * 11.0) * k) }).chain((0..=20).rev().map(|i| { let a = -1.5 + i as f32 / 20.0 * 3.4; (x + (cx - 7.0 + a.cos() * 10.0) * k, y + (cy + a.sin() * 10.0) * k) })).collect();
            g.poligono(&p, 0xFFFFF2C8);
        }
    }
    if c >= 1 { nube(if c <= 2 { 5.0 } else { 2.0 }, if c <= 2 { 14.0 } else { 6.0 }, 0xFFFFFFFF, if c >= 51 { 0xFF8FA6BC } else { 0xFFBFD6EA }); }
    match c {
        45 | 48 => for i in 0..2 { g.linea(x + 8.0 * k, y + (33.0 + i as f32 * 4.0) * k, x + 32.0 * k, y + (33.0 + i as f32 * 4.0) * k, 0xFFD6E6F2, 2.0 * k); },
        51..=67 | 80..=82 => for i in 0..3 { let a = 11.0 + i as f32 * 8.0; g.linea(x + a * k, y + 31.0 * k, x + (a - 2.5) * k, y + 37.0 * k, 0xFF7FD0FF, 2.4 * k); },
        71..=77 | 85 | 86 => for i in 0..3 { g.elipse(e(9.0 + i as f32 * 8.0, 32.0 + (i % 2) as f32 * 3.0, 4.0, 4.0), 0xFFFFFFFF, 0xFFFFFFFF); },
        95..=99 => g.poligono(&[(x + 21.0 * k, y + 26.0 * k), (x + 14.0 * k, y + 34.0 * k), (x + 19.0 * k, y + 34.0 * k), (x + 16.0 * k, y + 40.0 * k), (x + 26.0 * k, y + 31.0 * k), (x + 21.0 * k, y + 31.0 * k)], 0xFFFFD23C),
        _ => {}
    }
}
