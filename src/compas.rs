//! La música en movimiento: la onda del avance, el disco que asoma tras la carátula y las barritas que bailan.
use crate::{efectos::{self, K}, gfx::*, medios::{self, Musica}};
use std::cell::Cell;
use std::time::Instant;

/// El pulso de la música en este instante: cuánto suena (0 en pausa, 1 sonando; cambia de a poco), el giro del disco
/// en grados, la fase de la onda, el volumen de verdad (0 a 1) y los segundos que lleva moviéndose.
#[derive(Clone, Copy, Default, Debug)]
pub struct Pulso { pub suena: f32, pub giro: f32, pub fase: f32, pub nivel: f32, pub t: f32 }
thread_local! {
    static P: Cell<(Pulso, Option<Instant>)> = const { Cell::new((Pulso { suena: 0.0, giro: 0.0, fase: 0.0, nivel: 0.0, t: 0.0 }, None)) };
    /// en las pruebas: un pulso puesto a mano, para dibujar un instante exacto
    static FIJO: Cell<Option<Pulso>> = const { Cell::new(None) };
}
/// Ancho que ocupa la música en la barra.
pub const FICHA: f32 = 50.0;

/// El efecto está elegido: cambia cómo se ve la música aunque no se mueva.
pub fn puesto() -> bool { efectos::on(K::Compas) }
/// Además hay ánimo de moverse: Windows con sus animaciones encendidas, sin un juego a pantalla completa y con el
/// equipo enchufado (con batería se queda quieta, igual que el fondo Aurora).
pub fn vivo() -> bool { puesto() && efectos::anima() && enchufado() }
fn enchufado() -> bool {
    thread_local! { static VISTO: Cell<Option<(Instant, bool)>> = const { Cell::new(None) }; }
    if let Some((t, si)) = VISTO.get() { if t.elapsed().as_secs() < 5 { return si; } }
    let mut p = windows::Win32::System::Power::SYSTEM_POWER_STATUS::default();
    let si = !(unsafe { windows::Win32::System::Power::GetSystemPowerStatus(&mut p).is_ok() } && p.ACLineStatus == 0);
    VISTO.set(Some((Instant::now(), si)));
    si
}
/// ¿Hay que seguir redibujando? Mientras suene, o mientras termina de detenerse.
pub fn sigue() -> bool { vivo() && (medios::sonando() || P.get().0.suena > 0.0) }
fn suave(x: f32) -> f32 { let x = x.clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) }

/// Lo piden todos los que dibujan música. Avanza con el reloj y no con cada pedido: da igual cuántos lo consulten.
pub fn pulso() -> Pulso {
    if let Some(p) = FIJO.get() { return p; }
    let (mut p, antes) = P.get();
    let dt = antes.map_or(0.0, |t| t.elapsed().as_secs_f32()).min(0.1);
    let meta = if medios::sonando() && vivo() { 1.0 } else { 0.0 };
    p.suena += (meta - p.suena) * (1.0 - (-dt / 0.3).exp());
    if (meta - p.suena).abs() < 0.004 { p.suena = meta; }
    p.t += dt;
    // el disco frena de a poco, como uno de verdad
    p.giro = (p.giro + dt * 170.0 * p.suena) % 360.0;
    p.fase = (p.fase + dt * 5.0 * p.suena) % (std::f32::consts::TAU * 64.0);
    let n = if meta == 0.0 { 0.0 } else if medios::falsa() { 0.3 + 0.35 * (p.t * 3.1).sin().abs() } else { medios::pico().map_or(0.0, |(a, b)| a.max(b)).clamp(0.0, 1.0) };
    // sube de golpe y baja de a poco, como las agujas de un equipo de música
    p.nivel = if n > p.nivel { n } else { p.nivel + (n - p.nivel) * (1.0 - (-dt / 0.22).exp()) };
    P.set((p, Some(Instant::now())));
    p
}

/// La línea de avance: lo ya oído ondula mientras suena y se aplana en pausa; lo que falta es un hilo tenue.
/// `avance` va de 0 a 1; sin él (el programa no dice por dónde va) ondula entera.
pub fn onda(g: &G, a: R, avance: Option<f32>, p: &Pulso) {
    let cy = a.y + a.h / 2.0;
    let largo = a.w * avance.unwrap_or(1.0).clamp(0.0, 1.0);
    if avance.is_some() && largo < a.w - 1.0 { g.linea(a.x + largo, cy, a.x + a.w, cy, 0x48CBEBFF, 1.5); }
    let amp = (a.h / 2.0 - 1.5).clamp(0.0, 3.4) * p.suena;
    if largo >= 1.0 {
        let n = (largo / 2.0).ceil() as usize;
        let cola = if avance.is_some() { 7.0 } else { 12.0 };
        let pts: Vec<(f32, f32)> = (0..=n).map(|i| {
            let d = largo * i as f32 / n as f32;
            // nace plana en la punta y llega plana a la cabeza, para no cortarse en seco
            let e = (d / 12.0).min(1.0) * ((largo - d) / cola).min(1.0);
            (a.x + d, cy + amp * e * (d / 22.0 * std::f32::consts::TAU - p.fase).sin())
        }).collect();
        g.trazo(&pts, 0xFF8FD8FF, 2.0);
    }
    if avance.is_some() {
        g.halo(r(a.x + largo - 9.0, cy - 9.0, 18.0, 18.0), 0x804FC3FF);
        g.elipse(r(a.x + largo - 3.5, cy - 3.5, 7.0, 7.0), 0xFFFFFFFF, 0xFFBFE4F8);
    }
}

/// Un disco compacto que asoma por la derecha de la carátula `e`: sale y gira mientras suena, y se guarda en pausa.
/// Se dibuja antes que la carátula. Devuelve cuánto asoma.
pub fn disco(g: &G, e: R, p: &Pulso) -> f32 {
    let k = suave(p.suena);
    if k < 0.01 { return 0.0; }
    let rad = e.w.min(e.h) * 0.46;
    let sale = rad * 0.66 * k;
    let (cx, cy) = (e.x + e.w - rad + sale, e.y + e.h / 2.0);
    let c = |k: f32| r(cx - rad * k, cy - rad * k, rad * 2.0 * k, rad * 2.0 * k);
    g.elipse(r(cx - rad + 0.5, cy - rad + 1.5, rad * 2.0, rad * 2.0), 0x48000814, 0x48000814);
    g.elipse(c(1.0), 0xFFEAF2F8, 0xFF9FB1C2);
    // los reflejos giran con el disco: dos abanicos claros y, entre ellos, los de color
    g.girar(cx, cy, p.giro, |g| {
        let q = rad * 0.97;
        for (medio, abre, color) in [(0.0f32, 17.0f32, 0x9CFFFFFFu32), (180.0, 17.0, 0x9CFFFFFF), (62.0, 12.0, 0x5078E8FF), (242.0, 12.0, 0x50FF9AD8), (118.0, 9.0, 0x40FFE28A), (298.0, 9.0, 0x4090FFC0)] {
            let pt = |g0: f32| { let a = g0.to_radians(); (cx + q * a.cos(), cy + q * a.sin()) };
            g.poligono(&[(cx, cy), pt(medio - abre), pt(medio), pt(medio + abre)], color);
        }
    });
    g.aro(c(1.0), 0xA0FFFFFF, 1.0);
    g.elipse(c(0.36), 0xFFD7E1EA, 0xFFA3B3C3);
    g.aro(c(0.36), 0x70FFFFFF, 1.0);
    g.elipse(c(0.13), 0xF0061220, 0xF0061220);
    sale
}

/// La carátula en `q` con su disco detrás (o la nota musical, si no hay carátula). Devuelve hasta dónde llega por la
/// derecha, contando lo que asoma el disco.
pub fn caratula(g: &G, m: &Musica, q: R, p: &Pulso, borde: bool) -> f32 {
    let e = m.tapa.as_ref().map_or(q, |t| g.encaje(t, q));
    let sale = if puesto() { disco(g, e, p) } else { 0.0 };
    match &m.tapa { Some(t) => { g.imagen(t, e); if borde { g.borde(e, 3.0, 0x80CBEBFF); } } None => crate::panel::nota(g, q) }
    e.x + e.w + sale
}

/// Barritas que bailan con el volumen de verdad; en pausa quedan como puntos.
pub fn barritas(g: &G, a: R, n: usize, p: &Pulso, c: u32) {
    let an = (a.w - (n as f32 - 1.0) * 1.5) / n as f32;
    for i in 0..n {
        let k = i as f32;
        // cada una lleva su propio vaivén, y todas obedecen al volumen
        let v = 0.5 + 0.5 * (p.t * (6.3 + k * 1.7) + k * 2.1).sin() * (0.6 + 0.4 * (p.t * (2.3 + k)).cos());
        let h = (2.0 + (a.h - 2.0) * (0.3 + 0.7 * p.nivel.sqrt()) * v * p.suena).clamp(2.0, a.h);
        g.redondo(r(a.x + k * (an + 1.5), a.y + a.h - h, an, h), (an / 2.0).min(h / 2.0), c, c);
    }
}

/// La música en la barra: la carátula chica con un resplandor que late y cuatro barritas. Un clic la pausa.
pub fn ficha(g: &G, a: R, m: &Musica, p: &Pulso, sobre: bool) {
    if sobre { g.redondo(a, 6.0, 0x60FFFFFF, 0x286CC6FF); g.borde(a, 6.0, 0x70B5E6FF); }
    let q = r(a.x + 4.0, a.y + (a.h - 22.0) / 2.0, 22.0, 22.0);
    if p.suena > 0.02 { let d = 30.0 + 26.0 * p.nivel.sqrt(); g.halo(r(q.x + 11.0 - d / 2.0, q.y + 11.0 - d / 2.0, d, d), ((120.0 * p.suena) as u32) << 24 | 0x4FC3FF); }
    match &m.tapa { Some(t) => { let e = g.encajar(t, q); g.borde(e, 3.0, 0x90CBEBFF); } None => crate::panel::nota(g, q) }
    barritas(g, r(q.x + 27.0, a.y + (a.h - 16.0) / 2.0, 14.5, 16.0), 4, p, 0xFFFFFFFF);
}

/// Solo para pruebas: una lámina con el widget de música, la ficha de la barra y la onda en tres instantes
/// (en pausa, saliendo y sonando), con una canción inventada.
#[cfg(feature = "volcar")]
pub fn volcar(ruta: &str) {
    let s = 1.25f32;
    let (cw, ch) = (292.0f32, 196.0f32);
    let (pw, ph) = ((cw * s) as i32, (ch * s) as i32);
    let (w, h) = (pw * 3, ph);
    let mut hoja = vec![0xFF0A1C30u32; (w * h) as usize];
    let m = medios::musica().unwrap_or_default();
    for (k, p) in [Pulso::default(), Pulso { suena: 0.5, giro: 40.0, fase: 1.0, nivel: 0.2, t: 3.3 }, Pulso { suena: 1.0, giro: 115.0, fase: 2.4, nivel: 0.6, t: 7.7 }].into_iter().enumerate() {
        FIJO.set(Some(p));
        let mut px = vec![0xFF0A1C30u32; (pw * ph) as usize];
        {
            let g = G::en_memoria(px.as_mut_ptr(), pw, ph, s);
            g.grad(r(0.0, 0.0, cw, ch), 0xFF163A5C, 0xFF07182A);
            g.mover(14.0, 10.0, |g| crate::adornos::probar_musica(g, 264.0, 104.0));
            // la barra, con la ficha en su lugar; la del tercer instante, con el mouse encima
            g.mover(0.0, 124.0, |g| { crate::barra::fondo(g, cw, 40.0); ficha(g, r(120.0, 5.0, FICHA - 3.0, 31.0), &m, &p, k == 2); });
            onda(&g, r(14.0, 174.0, 264.0, 12.0), None, &p);
        }
        for y in 0..ph { for x in 0..pw { hoja[(y * w + k as i32 * pw + x) as usize] = px[(y * pw + x) as usize] | 0xFF00_0000; } }
    }
    // cuánto cuesta dibujar cada cosa (milisegundos por cuadro): la barra entera es lo que se quiere evitar repetir
    {
        let p = Pulso { suena: 1.0, giro: 115.0, fase: 2.4, nivel: 0.6, t: 7.7 };
        FIJO.set(Some(p));
        let mide = |nombre: &str, w: f32, h: f32, f: &dyn Fn(&G)| {
            let (pw, ph) = ((w * s) as i32, (h * s) as i32);
            let mut px = vec![0u32; (pw * ph) as usize];
            let g = G::en_memoria(px.as_mut_ptr(), pw, ph, s);
            let t = Instant::now();
            for _ in 0..100 { f(&g); }
            let _ = g.lienzo();
            eprintln!("{nombre}: {:.2} ms", t.elapsed().as_secs_f32() * 10.0);
        };
        mide("widget de música", 264.0, 104.0, &|g| crate::adornos::probar_musica(g, 264.0, 104.0));
        mide("ficha sola", FICHA, 31.0, &|g| ficha(g, r(0.0, 0.0, FICHA - 3.0, 31.0), &m, &p, false));
        mide("barra parecida a la real (fondo, Inicio, 12 ventanas, reloj, ficha)", 1536.0, 40.0, &|g| {
            crate::barra::fondo(g, 1536.0, 40.0);
            crate::barra::boton_inicio(g, 40.0, false);
            for i in 0..12 { crate::barra::boton_ventana(g, r(142.0 + i as f32 * 100.0, 4.0, 97.0, 33.0), i == 3, false, None, "Una ventana de prueba"); }
            g.texto_v("12:34", r(1464.0, 2.0, 60.0, 38.0), 14.0, 0xFFFFFFFF, true, Al::Cen);
            ficha(g, r(1300.0, 5.0, FICHA - 3.0, 31.0), &m, &p, false);
        });
        mide("barra sin el fondo", 1536.0, 40.0, &|g| {
            crate::barra::boton_inicio(g, 40.0, false);
            for i in 0..12 { crate::barra::boton_ventana(g, r(142.0 + i as f32 * 100.0, 4.0, 97.0, 33.0), i == 3, false, None, "Una ventana de prueba"); }
            g.texto_v("12:34", r(1464.0, 2.0, 60.0, 38.0), 14.0, 0xFFFFFFFF, true, Al::Cen);
        });
    }
    FIJO.set(None);
    // BMP de 32 bits, con las filas de abajo hacia arriba
    let mut b = Vec::with_capacity(54 + hoja.len() * 4);
    b.extend_from_slice(b"BM"); b.extend(((54 + hoja.len() * 4) as u32).to_le_bytes()); b.extend([0; 4]); b.extend(54u32.to_le_bytes());
    b.extend(40u32.to_le_bytes()); b.extend(w.to_le_bytes()); b.extend(h.to_le_bytes()); b.extend(1u16.to_le_bytes()); b.extend(32u16.to_le_bytes()); b.extend([0; 24]);
    for y in (0..h).rev() { for x in 0..w { b.extend(hoja[(y * w + x) as usize].to_le_bytes()); } }
    match std::fs::write(ruta, b) { Ok(_) => eprintln!("lámina de música: {w}x{h} en {ruta}"), Err(e) => eprintln!("no se pudo escribir {ruta}: {e}") }
}
