//! Letras sincronizadas de lrclib.net (gratis, sin cuenta). Solo se consulta si el usuario encendió
//! ese widget; se envían el título y el artista de la canción. No se guardan en disco.
use crate::{medios::Musica, red};
use serde_json::Value;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub enum Letra { Buscando, Nada, Hay(Arc<Vec<(f32, String)>>) }
static ULTIMA: Mutex<Option<(String, Letra)>> = Mutex::new(None);

pub fn para(m: &Musica) -> Letra {
    let k = format!("{}|{}", m.titulo, m.artista);
    let mut u = ULTIMA.lock().unwrap();
    if let Some((q, l)) = &*u { if *q == k { return l.clone(); } }
    *u = Some((k.clone(), Letra::Buscando));
    drop(u);
    let (t, a, d) = (limpio(&m.titulo), limpio(&m.artista), m.dura);
    std::thread::spawn(move || {
        let l = buscar(&t, &a, d).map_or(Letra::Nada, |v| Letra::Hay(Arc::new(v)));
        let mut u = ULTIMA.lock().unwrap();
        // si ya cambió la canción, esta respuesta no sirve
        if let Some(q) = u.as_mut().filter(|q| q.0 == k) { q.1 = l; }
    });
    Letra::Buscando
}
/// Los reproductores web agregan «(Official Video)», «- Topic» y cosas así.
fn limpio(t: &str) -> String {
    let mut o = String::new();
    let mut n = 0;
    for c in t.chars() { match c { '(' | '[' => n += 1, ')' | ']' => n = (n - 1).max(0), c if n == 0 => o.push(c), _ => {} } }
    let o = o.trim().trim_end_matches("- Topic").trim().to_string();
    if o.is_empty() { t.trim().into() } else { o }
}
fn buscar(t: &str, a: &str, d: f32) -> Option<Vec<(f32, String)>> {
    if t.is_empty() { return None; }
    let v = red::json("lrclib.net", &format!("/api/search?track_name={}&artist_name={}", red::cod(t), red::cod(a))).ok()?;
    let lejos = |x: &Value| if d > 0.0 { (x["duration"].as_f64().unwrap_or(0.0) as f32 - d).abs() } else { 0.0 };
    let q = v.as_array()?.iter().filter(|x| x["syncedLyrics"].as_str().is_some_and(|s| !s.is_empty())).min_by(|x, y| lejos(x).total_cmp(&lejos(y)))?;
    // otra versión de la canción iría a destiempo
    if lejos(q) > 6.0 { return None; }
    let l = leer(q["syncedLyrics"].as_str()?);
    (!l.is_empty()).then_some(l)
}
fn leer(t: &str) -> Vec<(f32, String)> {
    let mut o = vec![];
    for l in t.lines() {
        let (mut l, mut marcas) = (l.trim(), vec![]);
        while let Some((m, q)) = l.strip_prefix('[').and_then(|r| r.split_once(']')) {
            let Some(s) = m.split_once(':').and_then(|(a, b)| Some(a.parse::<f32>().ok()? * 60.0 + b.parse::<f32>().ok()?)) else { break };
            marcas.push(s);
            l = q.trim();
        }
        for s in marcas { o.push((s, l.to_string())); }
    }
    o.sort_by(|a, b| a.0.total_cmp(&b.0));
    o
}
#[cfg(test)]
mod tests {
    #[test]
    fn marcas() {
        assert_eq!(super::leer("[ar:x]\n[00:12.50] hola\n[01:00.00][00:05.00] coro\nsin marca"), vec![(5.0, "coro".into()), (12.5, "hola".into()), (60.0, "coro".into())]);
        assert_eq!(super::limpio("Tema (Official Video) [HD]"), "Tema");
        assert_eq!(super::limpio("(todo)"), "(todo)");
    }
}
