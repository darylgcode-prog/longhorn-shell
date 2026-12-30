//! Panorama: las fotos y videos de la carpeta en una pared curva con línea de tiempo,
//! y la franja superior con tareas y filtros. Dibujo propio, inspirado en las ideas de Longhorn.
use super::*;
use crate::{reproductor as rep, visor};

pub(super) const BANDA: f32 = 88.0;
const PIE: f32 = 74.0; // línea de tiempo
const LEJOS: f32 = 30.0; // columnas que se dibujan a cada lado

struct Grupo { nombre: String, corto: String, ini: usize, n: usize }
pub(super) struct Pano {
    /// posiciones en `ents`, de lo más antiguo a lo más nuevo
    orden: Vec<usize>, grupos: Vec<Grupo>, pub sucio: bool, pub pos: f32, pub meta: f32, quads: Vec<(usize, [(f32, f32); 4])>, filas: usize, ancho: f32, visto: bool,
}
impl Default for Pano { fn default() -> Self { Pano { orden: vec![], grupos: vec![], sucio: true, pos: 0.0, meta: 0.0, quads: vec![], filas: 3, ancho: 160.0, visto: false } } }

pub(super) fn clase_de(e: &Entrada) -> u8 {
    if e.dir { return 0; }
    let p = Path::new(&e.nombre);
    if visor::es_foto(p) { 1 } else if rep::es_video(p) { 2 } else if rep::es_audio(p) { 3 }
    else if matches!(imagenes::ext(p).as_str(), "pdf" | "doc" | "docx" | "xls" | "xlsx" | "xlsm" | "csv" | "ppt" | "pptx" | "txt" | "md" | "rtf" | "odt" | "ods" | "odp" | "dwg" | "dxf" | "epub") { 4 } else { 0 }
}
const FILTROS: [&str; 5] = ["Todo", "Fotos", "Videos", "Música", "Documentos"];
pub(super) const MESES: [&str; 12] = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];

struct Medidas { an: f32, fh: f32, y0: f32, total: f32, fuga: f32, medio: f32, cx: f32 }
impl Panel {
    fn medidas(&self) -> Medidas {
        let (a, filas) = (self.area, self.pano.filas as f32);
        // el alto disponible incluye el reflejo
        let alto = (a.h - PIE - 44.0).max(60.0);
        let fh = (alto * 0.86 / filas).min(a.w * 0.15);
        let total = fh * filas;
        let y0 = 42.0 + (alto * 0.86 - total).max(0.0) / 2.0;
        Medidas { an: fh * 4.0 / 3.0 + 6.0, fh, y0, total, fuga: y0 + total * 0.34, medio: a.w / 2.0 - 22.0, cx: a.w / 2.0 }
    }
    /// Guarda la lista completa, cuenta por clase y deja pasar solo lo que pide el filtro.
    pub(super) fn filtrar(&mut self, v: Vec<Entrada>) -> Vec<Entrada> {
        let v = match &self.grupo {
            Some((m, n)) => { let g = pilas::agrupar(&v, *m); let q: std::collections::HashSet<usize> = g.into_iter().find(|g| g.0 == *n).map(|g| g.1.into_iter().collect()).unwrap_or_default(); v.into_iter().enumerate().filter(|e| q.contains(&e.0)).map(|e| e.1).collect() }
            None => v,
        };
        self.cuenta = [0; 5];
        for e in &v { self.cuenta[clase_de(e) as usize] += 1; }
        self.pano.sucio = true;
        if self.filtro == 0 { self.todas = vec![]; return v; }
        self.todas = v.clone();
        let f = self.filtro;
        v.into_iter().filter(|e| clase_de(e) == f).collect()
    }
    pub(super) fn poner_filtro(&mut self, f: u8) {
        if f == self.filtro { return; }
        let v = if self.filtro == 0 { std::mem::take(&mut self.ents) } else { std::mem::take(&mut self.todas) };
        self.filtro = f;
        let v = self.filtrar(v);
        self.ents = v;
        (self.cur, self.ancla, self.desp, self.meta) = (None, 0, 0.0, 0.0);
    }
    pub(super) fn hay_pano(&self) -> bool { self.cuenta[1] + self.cuenta[2] > 0 && !matches!(self.lugar, Lugar::Zip(..)) && self.filtro < 3 }
    fn cols_pano(&self) -> usize { self.pano.orden.len().div_ceil(self.pano.filas.max(1)) }
    fn arreglar(&mut self) {
        let filas = (((self.area.h - PIE - 50.0) / 122.0).round() as usize).clamp(2, 4);
        let n = self.ents.iter().filter(|e| matches!(clase_de(e), 1 | 2)).count();
        // con pocas fotos, menos filas para que la pared no quede vacía
        let filas = filas.min(n.div_ceil(4).max(1));
        let o = &mut self.pano;
        if o.sucio {
            o.sucio = false;
            o.orden = (0..self.ents.len()).filter(|i| matches!(clase_de(&self.ents[*i]), 1 | 2)).collect();
            o.orden.sort_by_key(|i| (self.ents[*i].fecha & !LOCAL, *i));
            // «dd/mm/aaaa hh:mm»
            let f: Vec<(u32, u32, u32)> = o.orden.iter().map(|i| { let t = fecha(self.ents[*i].fecha); let k = |a: usize, b: usize| t.get(a..b).and_then(|x| x.parse().ok()).unwrap_or(0); (k(6, 10), k(3, 5), k(0, 2)) }).collect();
            let agrupar = |k: &dyn Fn(&(u32, u32, u32)) -> (u32, u32, u32)| {
                let mut v: Vec<(usize, usize)> = vec![];
                for i in 0..f.len() { if i > 0 && k(&f[i]) == k(&f[i - 1]) { v.last_mut().unwrap().1 += 1 } else { v.push((i, 1)) } }
                v
            };
            // por mes; si todo es del mismo mes, por día; si son muchísimos, por año
            let m = agrupar(&|x| (x.0, x.1, 0));
            let (v, modo) = if m.len() < 2 { (agrupar(&|x| *x), 0) } else if m.len() > 30 { (agrupar(&|x| (x.0, 0, 0)), 2) } else { (m, 1) };
            o.grupos = v.into_iter().map(|(ini, n)| {
                let (a, m, d) = f[ini];
                let mes = MESES[(m.clamp(1, 12) - 1) as usize];
                let (nombre, corto) = if a == 0 { ("sin fecha".into(), "—".into()) } else { match modo { 0 => (format!("{d} de {mes}"), format!("{d} {}", &mes[..3])), 1 => (format!("{mes} {a}"), if m == 1 || ini == 0 { format!("{} {a}", &mes[..3]) } else { mes[..3].into() }), _ => (a.to_string(), a.to_string()) } };
                Grupo { nombre, corto, ini, n }
            }).collect();
        }
        let cambio = o.filas != filas;
        o.filas = filas;
        let m = (o.orden.len().div_ceil(filas).max(1) - 1) as f32;
        if !o.visto || cambio {
            // se parte en lo elegido o, si no, cerca de lo más reciente
            let c = self.cur.and_then(|c| o.orden.iter().position(|i| *i == c));
            o.meta = c.map_or(if m < 7.0 { m / 2.0 } else { m - 3.0 }, |c| (c / filas) as f32);
            o.pos = if o.visto { o.meta } else { o.meta - 5.0 };
            o.visto = true;
        }
        o.meta = o.meta.clamp(0.0, m);
    }
    pub(super) fn en_pano(&self, x: f32, y: f32) -> Option<usize> {
        self.pano.quads.iter().rev().find(|(_, q)| {
            if x < q[0].0 || x > q[1].0 { return false; }
            let t = (x - q[0].0) / (q[1].0 - q[0].0).max(0.1);
            y >= q[0].1 + (q[1].1 - q[0].1) * t && y <= q[3].1 + (q[2].1 - q[3].1) * t
        }).map(|q| q.0)
    }
    pub(super) fn mover_pano(&mut self, k: VIRTUAL_KEY) {
        let n = self.pano.orden.len();
        if n == 0 { return; }
        let f = self.pano.filas;
        let a = self.cur.and_then(|c| self.pano.orden.iter().position(|i| *i == c));
        let j = match (a, k) {
            (_, VK_HOME) => 0, (_, VK_END) => n - 1,
            (None, _) => ((self.pano.meta.round() as usize) * f).min(n - 1),
            (Some(a), VK_LEFT) => if a >= f { a - f } else { a }, (Some(a), VK_RIGHT) => (a + f).min(n - 1),
            (Some(a), VK_UP) => a.saturating_sub(1), (Some(a), VK_DOWN) => (a + 1).min(n - 1),
            (Some(a), VK_PRIOR) => a.saturating_sub(f * 6), (Some(a), _) => (a + f * 6).min(n - 1),
        };
        let i = self.pano.orden[j];
        self.elegir(i, false, false);
        self.pano.meta = (j / f) as f32;
    }
    pub(super) fn centrar(&mut self, i: usize) { if let Some(j) = self.pano.orden.iter().position(|k| *k == i) { self.pano.meta = (j / self.pano.filas) as f32; } }
    pub(super) fn rodar(&mut self, d: f32) { let m = (self.cols_pano().max(1) - 1) as f32; self.pano.meta = (self.pano.meta + d).clamp(0.0, m); }
    /// Cuántas columnas se mueven al arrastrar un píxel.
    pub(super) fn paso_pano(&self) -> f32 { 1.0 / self.pano.ancho }
    fn linea(&self) -> R { r(self.area.x + 34.0, self.area.y + self.area.h - PIE + 8.0, self.area.w - 68.0, 32.0) }
    pub(super) fn ir_linea(&mut self, x: f32) {
        let l = self.linea();
        let g = &self.pano.grupos;
        if g.is_empty() { return; }
        let t = ((x - l.x) / l.w).clamp(0.0, 0.9999) * g.len() as f32;
        let q = &g[t as usize];
        self.pano.meta = (q.ini as f32 + t.fract() * q.n as f32) / self.pano.filas as f32;
        self.rodar(0.0);
    }
}

/// Lugar de una columna según su distancia al centro: x, medio ancho, escala hacia el centro y hacia afuera, y luz.
fn columna(d: f32, an: f32, medio: f32) -> (f32, f32, f32, f32, f32) {
    let (s, d) = (if d < 0.0 { -1.0 } else { 1.0 }, d.abs());
    let plano = 1.35;
    if d <= plano { return (s * d * an, an / 2.0, 1.0, 1.0, 1.0); }
    // al alejarse, la pared se curva: las columnas se juntan, se achican y se ponen de perfil
    let l = (medio - plano * an).max(an);
    let u = 1.0 - (-(d - plano) * an * 0.62 / l).exp();
    let esc = 1.0 - 0.52 * u;
    let giro = (u * 2.6).min(1.0) * 1.12;
    (s * (plano * an + l * u), an / 2.0 * esc * giro.cos().max(0.2), esc * (1.0 + 0.10 * giro.sin()), esc * (1.0 - 0.10 * giro.sin()), 1.0 - 0.72 * u)
}
struct Cuadro { i: Option<Arc<Pix>>, x: [f32; 2], arriba: [f32; 2], abajo: [f32; 2], esc: [f32; 2], luz: f32, refleja: bool }
struct Tela { d: *mut u32, w: i32 }
unsafe impl Sync for Tela {}
impl Tela {
    /// Dibuja una imagen en un trapecio de lados verticales, sin salirse de `l` (x0, x1, y0, y1).
    /// Con `refleja` la pinta invertida y desvaneciéndose.
    unsafe fn trapecio(&self, q: &Cuadro, l: [i32; 4]) {
        let (x, arriba, abajo, esc) = (q.x, q.arriba, q.abajo, q.esc);
        let i = q.i.as_deref();
        let an = x[1] - x[0];
        if an < 0.5 { return; }
        // recorte central para llenar el cuadro sin deformar
        let prop = 4.0 / 3.0;
        let (iw, ih) = i.map_or((4.0, 3.0), |i| (i.w as f32, i.h as f32));
        let (cw, ch) = if iw / ih > prop { (ih * prop, ih) } else { (iw, iw / prop) };
        let (cx, cy) = ((iw - cw) / 2.0, (ih - ch) * 0.35);
        let alto = (abajo[0] - arriba[0]).max(abajo[1] - arriba[1]).max(1.0);
        let nx = ((cw / an).round() as usize).clamp(1, 4);
        let ny = ((ch / alto).round() as usize).clamp(1, 3);
        let marco = 1.6;
        let fino = nx == 1 && ny == 1;
        for px in (x[0].floor() as i32).max(l[0])..(x[1].ceil() as i32).min(l[1]) {
            let t = ((px as f32 + 0.5 - x[0]) / an).clamp(0.0, 1.0);
            let cob = (px as f32 + 1.0 - x[0]).min(x[1] - px as f32).clamp(0.0, 1.0);
            let u = t * esc[1] / ((1.0 - t) * esc[0] + t * esc[1]);
            let (a, b) = (arriba[0] + (arriba[1] - arriba[0]) * t, abajo[0] + (abajo[1] - abajo[0]) * t);
            let borde_x = (px as f32 + 0.5 - x[0]).min(x[1] - px as f32 - 0.5) < marco;
            let fin = if q.refleja { a + (b - a) * 0.55 } else { b };
            // de dónde sale cada muestra de esta columna
            let sx = cx + u * cw - 0.5;
            let mut xs = [0usize; 4];
            for (k, s) in xs[..nx].iter_mut().enumerate() { *s = ((sx + (k as f32 + 0.5) * cw / an / nx as f32) as i32).clamp(0, iw as i32 - 1) as usize; }
            let inv = 1.0 / (b - a).max(0.01);
            let (lk, lf) = ((cob * 256.0) as u32, (cob * q.luz * 256.0) as u32);
            for py in (a.floor() as i32).max(l[2])..(fin.ceil() as i32).min(l[3]) {
                let v = ((py as f32 + 0.5 - a) * inv).clamp(0.0, 1.0);
                let dist = (py as f32 + 0.5 - a).min(b - py as f32 - 0.5);
                let (k, f) = if q.refleja {
                    let c = 1.0 - v / 0.55;
                    if c <= 0.0 { break; }
                    let c = cob * c * c * 0.34 * (py as f32 + 1.0 - a).clamp(0.0, 1.0);
                    ((c * 256.0) as u32, (c * q.luz * 256.0) as u32)
                } else if dist < 0.5 { let c = cob * (dist + 0.5).clamp(0.0, 1.0); ((c * 256.0) as u32, (c * q.luz * 256.0) as u32) } else { (lk, lf) };
                let vv = if q.refleja { 1.0 - v } else { v };
                let c = if borde_x || dist < marco { [214, 236, 250] } else if let Some(i) = i {
                    let sy = cy + vv * ch - 0.5;
                    if fino { bilineal(i, sx, sy) } else {
                        let mut s = [0u32; 3];
                        for j in 0..ny {
                            let fila = ((sy + (j as f32 + 0.5) * ch / alto / ny as f32) as i32).clamp(0, i.h - 1) as usize * i.w as usize;
                            for x in &xs[..nx] { let c = *i.d.get_unchecked(fila + x); s[0] += c >> 16 & 255; s[1] += c >> 8 & 255; s[2] += c & 255; }
                        }
                        let n = (nx * ny) as u32;
                        [s[0] / n, s[1] / n, s[2] / n]
                    }
                } else { let k = (vv * 40.0) as u32; [70 - k, 102 - k, 136 - k] };
                let o = &mut *self.d.add((py * self.w + px) as usize);
                if k >= 256 { *o = 0xFF00_0000 | (c[0] * f >> 8) << 16 | (c[1] * f >> 8) << 8 | c[2] * f >> 8; continue; }
                let m = |s: u32, d: u32| ((s * f + d * (256 - k)) >> 8).min(255);
                *o = m2(k, *o >> 24) << 24 | m(c[0], *o >> 16 & 255) << 16 | m(c[1], *o >> 8 & 255) << 8 | m(c[2], *o & 255);
            }
        }
    }
}
fn m2(k: u32, d: u32) -> u32 { ((255 * k + d * (256 - k)) >> 8).min(255) }
fn bilineal(i: &Pix, x: f32, y: f32) -> [u32; 3] {
    let (x, y) = (x.clamp(0.0, (i.w - 1) as f32), y.clamp(0.0, (i.h - 1) as f32));
    let (x0, y0) = (x as usize, y as usize);
    let (x1, y1) = ((x0 + 1).min(i.w as usize - 1), (y0 + 1).min(i.h as usize - 1));
    let (fx, fy) = (((x - x0 as f32) * 256.0) as u32, ((y - y0 as f32) * 256.0) as u32);
    let p = |x: usize, y: usize| i.d[y * i.w as usize + x];
    let (a, b, c, d) = (p(x0, y0), p(x1, y0), p(x0, y1), p(x1, y1));
    let k = |s: u32| { let f = |v: u32| v >> s & 255; ((f(a) * (256 - fx) + f(b) * fx) * (256 - fy) + (f(c) * (256 - fx) + f(d) * fx) * fy) >> 16 };
    [k(16), k(8), k(0)]
}

impl E {
    pub(super) fn pano_en(&self, p: &Panel) -> bool { self.pano && !self.pilas && p.hay_pano() }
    /// Lo que no cambia al recorrer: luces de fondo y la zona de la línea de tiempo.
    pub(super) fn base_pano(&mut self, g: &G, k: usize, z: &mut Vec<(R, Z)>) {
        let act = self.act;
        let p = &mut self.pest[act].p[k];
        p.arreglar();
        let a = p.area;
        let m = p.medidas();
        g.recorte(Some(a.meter(1.0)));
        g.halo(r(a.x + a.w * 0.1, a.y + m.y0 + m.total - 60.0, a.w * 0.8, 170.0), 0x5A4FC3FF);
        g.halo(r(a.x + a.w * 0.5 - m.an * 2.2, a.y + m.y0 - 50.0, m.an * 4.4, m.total + 120.0), 0x403FA8F0);
        g.recorte(None);
        let l = p.linea();
        let gr = &p.pano.grupos;
        let paso = l.w / gr.len().max(1) as f32;
        let maxi = gr.iter().map(|q| q.n).max().unwrap_or(1) as f32;
        g.rect(r(l.x, l.y + l.h, l.w, 1.0), 0x60BFE4FF);
        let cada = ((46.0 / paso).ceil() as usize).max(1);
        for (i, q) in gr.iter().enumerate() {
            let x = l.x + i as f32 * paso;
            let b = (paso * 0.7).min(26.0);
            let al = 3.0 + (l.h - 6.0) * (q.n as f32 / maxi).sqrt();
            g.redondo(r(x + (paso - b) / 2.0, l.y + l.h - al, b, al), 2.0, 0xA06FBCE8, 0x70285C88);
            if i % cada == 0 { g.texto_v(&q.corto, r(x + paso / 2.0 - 40.0, l.y + l.h + 5.0, 80.0, 18.0), 11.0, 0xFFA9CBE2, false, Al::Cen); }
        }
        z.push((r(l.x - 16.0, l.y - 4.0, l.w + 32.0, l.h + 32.0), Z::Linea));
    }
    pub(super) fn pared(&mut self, g: &G, k: usize) {
        #[cfg(feature = "volcar")]
        let t0 = std::time::Instant::now();
        let (s, h, act, sobre) = (self.s, self.h, self.act, self.sobre_i);
        let t = &mut self.pest[act];
        let foco = t.foco == k;
        let p = &mut t.p[k];
        p.arreglar();
        let a = p.area;
        let Medidas { an, fh, y0, fuga, medio, cx, .. } = p.medidas();
        let (filas, pos) = (p.pano.filas, p.pano.pos);
        p.pano.ancho = an;
        let mut quads = vec![];
        let mut cuadros: Vec<Cuadro> = vec![];
        let n = p.pano.orden.len();
        let cols = p.cols_pano() as i32;
        let mut v: Vec<i32> = ((pos - LEJOS).floor() as i32..=(pos + LEJOS).ceil() as i32).filter(|c| (0..cols).contains(c)).collect();
        v.sort_by(|a, b| (*b as f32 - pos).abs().total_cmp(&(*a as f32 - pos).abs()));
        let px = ((an * s / 40.0).ceil() * 40.0) as i32;
        for c in v {
            let d = c as f32 - pos;
            let (x, hw, dentro, fuera, luz) = columna(d, an, medio);
            if luz < 0.3 && hw * s < 1.5 { continue; }
            let hw = hw - 3.0 * dentro;
            let (ei, ed) = if d < 0.0 { (fuera, dentro) } else { (dentro, fuera) };
            let (xi, xd) = (a.x + cx + x - hw, a.x + cx + x + hw);
            for f in 0..filas {
                let j = c as usize * filas + f;
                if j >= n { break; }
                let i = p.pano.orden[j];
                let e = &p.ents[i];
                let y = |v: f32, e: f32| a.y + fuga + (y0 + v - fuga) * e;
                let (v0, v1) = (f as f32 * fh + 3.0, (f + 1) as f32 * fh - 3.0);
                let q = [(xi, y(v0, ei)), (xd, y(v0, ed)), (xd, y(v1, ed)), (xi, y(v1, ei))];
                let img = if e.nube { None } else { imagenes::pedir(h, format!("m:t{px}:{}:{}", e.fecha, e.ruta.display()), e.ruta.clone(), px, Tipo::Miniatura) };
                let m = |a: f32| a * s;
                if f == filas - 1 || j == n - 1 {
                    let (a0, a1) = (q[3].1 + 5.0 * ei, q[2].1 + 5.0 * ed);
                    cuadros.push(Cuadro { i: img.clone(), x: [m(xi), m(xd)], arriba: [m(a0), m(a1)], abajo: [m(a0 + (q[3].1 - q[0].1)), m(a1 + (q[2].1 - q[1].1))], esc: [ei, ed], luz, refleja: true });
                }
                cuadros.push(Cuadro { i: img, x: [m(xi), m(xd)], arriba: [m(q[0].1), m(q[1].1)], abajo: [m(q[3].1), m(q[2].1)], esc: [ei, ed], luz, refleja: false });
                quads.push((i, q));
            }
        }
        #[cfg(feature = "volcar")]
        let t1 = t0.elapsed().as_micros();
        let (bits, w, _) = g.lienzo();
        let f = |v: f32| (v * s) as i32;
        // se reparte en franjas verticales entre los núcleos; cada una escribe solo sus columnas
        let (x0, x1, ya, yb) = (f(a.x + 1.0), f(a.x + a.w - 1.0), f(a.y + 1.0), f(a.y + a.h - PIE));
        let hilos = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 6) as i32;
        let franjas = hilos * 4;
        let turno = std::sync::atomic::AtomicI32::new(0);
        let tela = Tela { d: bits, w };
        let trabajar = || loop {
            let i = turno.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if i >= franjas { break; }
            let l = [x0 + (x1 - x0) * i / franjas, x0 + (x1 - x0) * (i + 1) / franjas, ya, yb];
            for c in &cuadros { if c.x[1] > l[0] as f32 && c.x[0] < l[1] as f32 { unsafe { tela.trapecio(c, l); } } }
        };
        std::thread::scope(|e| { for _ in 1..hilos { e.spawn(&trabajar); } trabajar(); });
        #[cfg(feature = "volcar")]
        let t2 = t0.elapsed().as_micros();
        #[cfg(feature = "volcar")]
        let t3 = t0.elapsed().as_micros();
        // encima: marca de video, nube y contornos
        for (i, q) in &quads {
            let e = &p.ents[*i];
            let (aw, ah) = (q[1].0 - q[0].0, q[3].1 - q[0].1);
            if aw < 34.0 { continue; }
            let (mx, my) = ((q[0].0 + q[1].0) / 2.0, (q[0].1 + q[2].1) / 2.0);
            if rep::es_video(&e.ruta) {
                let d = (ah * 0.34).min(40.0);
                let fx = (aw / an).min(1.0);
                g.elipse(r(mx - d / 2.0 * fx, my - d / 2.0, d * fx, d), 0xB0123A5C, 0xC0061220);
                g.aro(r(mx - d / 2.0 * fx, my - d / 2.0, d * fx, d), 0xD0E8F8FF, 1.4);
                g.poligono(&[(mx - d * 0.13 * fx, my - d * 0.22), (mx - d * 0.13 * fx, my + d * 0.22), (mx + d * 0.24 * fx, my)], 0xFFFFFFFF);
            }
            if e.nube { g.texto_v("En la nube", r(q[0].0, my - 10.0, aw, 20.0), 11.0, 0xFFC9E6F8, false, Al::Cen); }
        }
        let contorno = |q: &[(f32, f32); 4], c: u32, gr: f32| for a in 0..4 { let (p, r) = (q[a], q[(a + 1) % 4]); g.linea(p.0, p.1, r.0, r.1, c, gr); };
        for (i, q) in &quads {
            let sob = sobre == Some((k, *i));
            if p.ents[*i].sel { contorno(q, 0x504FC3FF, 9.0); contorno(q, if foco { 0xFFB5E6FF } else { 0xC0A9CBE2 }, 3.0); } else if sob { contorno(q, 0xC0B5E6FF, 2.0); }
        }
        #[cfg(feature = "volcar")]
        let t4 = t0.elapsed().as_micros();
        // rótulos de fecha sobre la pared, primero los más cercanos al centro
        g.recorte(Some(a.meter(1.0)));
        let mut ro: Vec<(f32, &Grupo)> = p.pano.grupos.iter().map(|q| {
            let (c0, c1) = ((q.ini / filas) as f32 - pos, ((q.ini + q.n - 1) / filas) as f32 - pos);
            (if c0 < -1.0 && c1 >= -1.0 { -1.0 } else { c0 }, q)
        }).filter(|q| q.0.abs() < 16.0).collect();
        ro.sort_by(|a, b| a.0.abs().total_cmp(&b.0.abs()));
        let mut puestos: Vec<(f32, f32)> = vec![];
        for (n, (d, q)) in ro.into_iter().enumerate() {
            let (x, hw, dentro, fuera, luz) = columna(d, an, medio);
            let esc = if d < 0.0 { fuera } else { dentro };
            let tam = (16.0 * esc).max(9.5);
            let tw = g.ancho(&q.nombre, tam, n == 0) + 16.0;
            let x = (a.x + cx + x - hw).min(a.x + a.w - tw - 8.0).max(a.x + 8.0);
            if puestos.iter().any(|p| x < p.1 + 6.0 && x + tw > p.0 - 6.0) { continue; }
            puestos.push((x, x + tw));
            let y = a.y + fuga + (y0 - fuga) * esc - tam - 14.0;
            let c = r(x, y, tw, tam + 9.0);
            pildora_luz(g, c, n == 0, luz);
            g.texto_v(&q.nombre, c, tam, ((90.0 + 165.0 * luz) as u32) << 24 | 0xFFFFFF, n == 0, Al::Cen);
        }
        g.recorte(None);
        p.pano.quads = quads;
        // línea de tiempo con cuántas hay en cada tramo
        #[cfg(feature = "volcar")]
        let t5 = t0.elapsed().as_micros();
        let l = p.linea();
        let gr = &p.pano.grupos;
        if gr.is_empty() { return; }
        let paso = l.w / gr.len() as f32;
        let maxi = gr.iter().map(|q| q.n).max().unwrap_or(1) as f32;
        let ic = ((pos.max(0.0) * filas as f32) as usize).min(n.max(1) - 1);
        let ia = gr.iter().rposition(|q| q.ini <= ic).unwrap_or(0);
        {
            // el tramo actual se dibuja encima de la línea fija
            let q = &gr[ia];
            let (b, al) = ((paso * 0.7).min(26.0), 3.0 + (l.h - 6.0) * (q.n as f32 / maxi).sqrt());
            let x = l.x + ia as f32 * paso;
            g.redondo(r(x + (paso - b) / 2.0, l.y + l.h - al, b, al), 2.0, 0xFFE0F6FF, 0xFF4FB4F0);
            let tw = g.ancho(&q.corto, 11.0, true) + 14.0;
            let c = r(x + paso / 2.0 - tw / 2.0, l.y + l.h + 6.0, tw, 17.0);
            g.redondo(c, 8.0, 0xF0174A74, 0xF00B2C4A);
            g.texto_v(&q.corto, c, 11.0, 0xFFFFFFFF, true, Al::Cen);
        }
        let q = &gr[ia];
        let x = l.x + (ia as f32 + ((pos * filas as f32 - q.ini as f32) / q.n as f32).clamp(0.0, 1.0)) * paso;
        g.halo(r(x - 26.0, l.y + l.h - 24.0, 52.0, 48.0), 0x904FC3FF);
        g.redondo(r(x - 15.0, l.y + l.h - 5.5, 30.0, 11.0), 5.5, 0xFFF4FCFF, 0xFF6FB6E2);
        g.borde(r(x - 15.0, l.y + l.h - 5.5, 30.0, 11.0), 5.5, 0xC0FFFFFF);
        #[cfg(feature = "volcar")]
        crate::transicion::traza(&format!("pano {} plan {} pared {} total {} marcas {} rotulos {} linea {}", w, t1, t2 - t1, t0.elapsed().as_micros(), t4 - t3, t5 - t4, t0.elapsed().as_micros() - t5));
    }

    // ---------- franja superior ----------
    pub(super) fn alto_banda(&self) -> f32 { if self.banda_si && self.a > 540.0 { BANDA } else { 0.0 } }
    fn tareas(&self) -> Vec<(u8, &'static str)> {
        let p = self.p();
        let c = &p.cuenta;
        let mut v = vec![];
        match &p.lugar {
            Lugar::Equipo => return vec![(10, "Configuración de Windows"), (11, "Desinstalar programas"), (12, "Administrar discos"), (15, "Conectar unidad de red"), (13, "Buscar un archivo")],
            Lugar::Red(_) => return vec![(15, "Conectar unidad de red"), (16, "Desconectar unidad de red"), (17, "Ver la red en el Explorador de Windows"), (6, "Copiar la ruta")],
            Lugar::Zip(..) => return vec![(14, "Extraer todo")],
            _ => {}
        }
        if c[1] + c[2] > 1 { v.push((1, "Ver presentación")); }
        if c[2] > 0 { v.push((2, if c[2] == 1 { "Reproducir el video" } else { "Reproducir los videos" })); }
        if c[3] > 0 { v.push((3, "Reproducir la música")); }
        if c[1] + c[2] > 0 { v.push((4, if self.pano { "Volver a la vista normal" } else { "Ver en panorama" })); }
        if c[1] > 0 && p.sel().iter().any(|e| clase_de(e) == 1) { v.push((5, "Usar de fondo de pantalla")); }
        v.extend([(13, "Buscar en esta carpeta"), (6, "Copiar la ruta"), (7, "Propiedades")]);
        if p.lugar.dir().is_some_and(|d| d.parent().is_some()) { v.insert(v.len().min(5), (8, "Personalizar carpeta")); }
        v.truncate(6);
        v
    }
    pub(super) fn banda(&self, g: &G, w: f32, z: &mut Vec<(R, Z)>) {
        if self.alto_banda() == 0.0 { return; }
        let a = r(LAT, TIT + NAV + HER, w - LAT - 8.0, BANDA - 6.0);
        if crate::diseno::colina() { g.redondo(a, 12.0, 0xFF4F97F0, 0xFF2459B8); } else { g.redondo(a, 12.0, vid(0x9A2C6FA8), vid(0x8A0C2C4C)); }
        g.recorte(Some(a.meter(1.0)));
        // aurora: cruza al entrar a una carpeta y queda quieta
        let t = if self.pano_en(self.p()) { 1.0 } else { (self.llegada.elapsed().as_secs_f32() / 1.5).min(1.0) };
        let e = 1.0 - (1.0 - t).powi(3);
        g.halo(r(a.x + a.w * (0.95 * e - 0.45), a.y - 70.0, a.w * 0.6, 190.0), 0x6430D8C0);
        g.halo(r(a.x + a.w * (0.45 + 0.35 * e), a.y - 40.0, a.w * 0.5, 170.0), 0x6A5CC2FF);
        for i in 0..10 {
            let k = i as f32;
            let f = e * 2.4 + k * 0.16;
            g.curva([a.x - 10.0, a.y + 66.0 - k * 4.0, a.x + a.w * 0.3, a.y + 20.0 + 46.0 * f.sin(), a.x + a.w * 0.62, a.y + 50.0 - 52.0 * (f * 1.2).cos(), a.x + a.w + 10.0, a.y + 14.0 + k * 5.0], 0x14E8FAFF, 12.0 - k);
        }
        g.recorte(None);
        g.redondo(r(a.x + 8.0, a.y + 1.5, a.w - 16.0, 26.0), 10.0, 0x3CFFFFFF, 0x02FFFFFF);
        g.borde(a, 12.0, 0x58CBEBFF);
        // cuántos hay
        let p = self.p();
        let equipo = p.lugar == Lugar::Equipo && p.busq.vacio();
        let n = if equipo { self.unidades.len() } else { p.ents.len() };
        let c = &p.cuenta;
        let que = if equipo { if n == 1 { "unidad" } else { "unidades" } } else if !p.busq.vacio() { "resultados" } else {
            match p.filtro { 1 => "fotos", 2 => "videos", 3 => "canciones", 4 => "documentos", _ if n > 1 && c[1] + c[2] == n && c[1] > 0 && c[2] > 0 => "fotos y videos", _ if n > 1 && c[1] == n => "fotos", _ if n > 1 && c[2] == n => "videos", _ if n > 1 && c[3] == n => "canciones", _ if n == 1 => "elemento", _ => "elementos" }
        };
        vista::icono_grande(g, &p.lugar, self.h, a.x + 12.0, a.y + 14.0, 54.0);
        g.texto_v(&vista::miles(n), r(a.x + 40.0, a.y + 14.0, 96.0, 34.0), if n > 99_999 { 20.0 } else { 27.0 }, 0xFFFFFFFF, false, Al::Der);
        g.texto_v(que, r(a.x + 40.0, a.y + 48.0, 96.0, 18.0), 11.5, 0xFFD6ECFA, false, Al::Der);
        // tareas en columnas de tres
        let v = self.tareas();
        let mut x = a.x + 156.0;
        g.rect(r(x - 9.0, a.y + 14.0, 1.0, a.h - 28.0), 0x50CBEBFF);
        for col in v.chunks(3) {
            let an = col.iter().map(|t| g.ancho(t.1, 12.5, false)).fold(0.0, f32::max) + 34.0;
            if x + an > a.x + a.w - 30.0 { break; }
            for (i, (id, t)) in col.iter().enumerate() {
                let q = r(x, a.y + 8.0 + i as f32 * 22.0, an, 21.0);
                let s = self.sobre == Some(Z::Tarea(*id));
                if s { vista::pildora(g, q, 7.0, true); }
                let (cx, cy) = (q.x + 12.0, q.y + 10.5);
                g.elipse(r(cx - 6.0, cy - 6.0, 12.0, 12.0), 0xF0B9ECFF, 0xF02C86C0);
                g.poligono(&[(cx - 1.8, cy - 3.2), (cx - 1.8, cy + 3.2), (cx + 3.0, cy)], 0xFFFFFFFF);
                g.texto_v(t, r(q.x + 23.0, q.y, q.w - 24.0, q.h), 12.5, 0xFFF4FBFF, false, Al::Izq);
                z.push((q, Z::Tarea(*id)));
            }
            x += an + 8.0;
        }
        // filtros: solo los que tienen algo
        if !equipo && !matches!(p.lugar, Lugar::Zip(..)) {
            let mut fs: Vec<usize> = (1..5).filter(|i| c[*i] > 0 || p.filtro == *i as u8).collect();
            if fs.len() + usize::from(c[0] > 0) > 1 || p.filtro > 0 {
                fs.insert(0, 0);
                let an: Vec<f32> = fs.iter().map(|i| g.ancho(FILTROS[*i], 12.0, false) + 20.0).collect();
                let tot: f32 = an.iter().map(|a| a + 3.0).sum();
                let mut fx = a.x + a.w - tot - 34.0;
                if fx > x + 4.0 {
                    for (i, l) in fs.into_iter().zip(an) {
                        let q = r(fx, a.y + 28.0, l, 26.0);
                        let (m, s) = (p.filtro as usize == i, self.sobre == Some(Z::Filtro(i as u8)));
                        if m || s { vista::pildora(g, q, 13.0, m); }
                        g.texto_v(FILTROS[i], q, 12.0, if m { 0xFFFFFFFF } else { 0xFFD6ECFA }, m, Al::Cen);
                        z.push((q, Z::Filtro(i as u8)));
                        fx += l + 3.0;
                    }
                }
            }
        }
        let q = r(a.x + a.w - 28.0, a.y + 6.0, 22.0, 20.0);
        if self.sobre == Some(Z::Franja) { vista::pildora(g, q, 6.0, true); }
        g.linea(q.x + 7.0, q.y + 12.0, q.x + 11.0, q.y + 8.0, 0xFFFFFFFF, 1.5);
        g.linea(q.x + 11.0, q.y + 8.0, q.x + 15.0, q.y + 12.0, 0xFFFFFFFF, 1.5);
        z.push((q, Z::Franja));
    }
    fn medios(&self, c: &[u8]) -> Vec<(PathBuf, bool)> { self.p().ents.iter().filter(|e| !e.zip && c.contains(&clase_de(e))).map(|e| (e.ruta.clone(), e.nube)).collect() }
    pub(super) fn tarea(&mut self, id: u8) {
        match id {
            1 => {
                // en panorama la presentación sigue el orden de las fechas
                let mut v = self.medios(&[1, 2]);
                let p = self.p();
                if self.pano_en(p) { v = p.pano.orden.iter().map(|i| (p.ents[*i].ruta.clone(), p.ents[*i].nube)).collect(); }
                let i = p.cur.and_then(|i| p.ents.get(i)).and_then(|e| v.iter().position(|q| q.0 == e.ruta)).unwrap_or(0);
                self.ef.push(Ef::Presentar(v, i));
            }
            2 => { let v = self.medios(&[2]); self.ef.push(Ef::Ver(v, 0)); }
            3 => { let v = self.medios(&[3]); self.ef.push(Ef::Ver(v, 0)); }
            4 => self.accion(Z::Pano),
            5 => if let Some(e) = self.p().sel().iter().find(|e| clase_de(e) == 1) { poner_fondo_archivo(&e.ruta); },
            6 => { let t = self.p().lugar.texto(); pp::poner_texto(&t); }
            7 => if let Some(d) = self.p().lugar.dir().cloned() { self.ef.push(Ef::Props(d)); },
            8 => if let Some(d) = self.p().lugar.dir().cloned() { self.personalizar(vec![d]); },
            10 => crate::config::abrir_config(0),
            11 => abrir("explorer.exe", "ms-settings:appsfeatures"),
            12 => abrir("diskmgmt.msc", ""),
            13 => self.foco = Foco::Buscar,
            14 => self.accion(Z::Extraer),
            15 => self.ef.push(Ef::UnidadRed(true)),
            16 => self.ef.push(Ef::UnidadRed(false)),
            17 => abrir("explorer.exe", "shell:NetworkPlacesFolder"),
            _ => self.accion(Z::Terminal),
        }
    }
}
fn pildora_luz(g: &G, a: R, viva: bool, luz: f32) {
    let k = |c: u32| ((c >> 24) as f32 * luz) as u32 * 0x0100_0000 | c & 0xFF_FFFF;
    g.redondo(a, 7.0, k(if viva { 0xA06CC6FF } else { 0x50FFFFFF }), k(if viva { 0x60237CB8 } else { 0x18FFFFFF }));
    g.borde(a, 7.0, k(if viva { 0xB0B5E6FF } else { 0x50DDF2FF }));
}
