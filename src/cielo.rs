//! El cielo del fondo Aurora: cintas de luz, estrellas y lomas, según la hora. Solo cálculo.
//! Las cintas son suaves, así que se calculan en pequeño y se agrandan; lomas y estrellas van nítidas.
type C = [f32; 3];
fn c(h: u32) -> C { [(h >> 16 & 255) as f32, (h >> 8 & 255) as f32, (h & 255) as f32] }
fn mez(a: C, b: C, t: f32) -> C { [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t] }
/// hora, cielo arriba, al medio y en el horizonte, tres cintas, fuerza de las cintas, estrellas, lomas
type Hora = (f32, u32, u32, u32, [u32; 3], f32, f32, u32);
const HORAS: [Hora; 9] = [
    (0.0, 0x030A1E, 0x0A2347, 0x174A66, [0x2FE6B4, 0x3E9CFF, 0x8A6BFF], 0.95, 1.0, 0x0B2A30),
    (5.0, 0x07112C, 0x1B3563, 0x4C6C92, [0x36DDC0, 0x5B93FF, 0xB07CF0], 0.85, 0.7, 0x12353A),
    (6.8, 0x1D3E78, 0x8C7FB5, 0xFFC39A, [0xFFE3C0, 0xFF9FC0, 0x9FD0FF], 0.55, 0.05, 0x2B5550),
    (9.0, 0x1B56A0, 0x5FA3D8, 0xC9E8F5, [0xFFFFFF, 0xBFF3FF, 0xA8D8FF], 0.50, 0.0, 0x3D8A66),
    (13.0, 0x17509C, 0x559FDA, 0xBFE4F4, [0xFFFFFF, 0xC4FFF2, 0x9FD4FF], 0.50, 0.0, 0x449468),
    (18.0, 0x1C4C92, 0x6A9FD0, 0xF3E3C4, [0xFFF4DA, 0xC9F0FF, 0xFFD2A8], 0.50, 0.0, 0x3F8259),
    (20.3, 0x1C2C62, 0x9A5F92, 0xFFA063, [0xFFD08A, 0xFF7FA6, 0x9C86FF], 0.65, 0.08, 0x274A48),
    (21.6, 0x0A1638, 0x28376F, 0x74588C, [0x58E0D0, 0x6C93FF, 0xE07CC8], 0.85, 0.6, 0x14323A),
    (24.0, 0x030A1E, 0x0A2347, 0x174A66, [0x2FE6B4, 0x3E9CFF, 0x8A6BFF], 0.95, 1.0, 0x0B2A30),
];
#[derive(Clone, Copy)]
struct Tono { cielo: [C; 3], cinta: [C; 3], fuerza: f32, estrellas: f32, loma: C }
fn tono(h: f32, rosa: bool) -> Tono {
    let h = h.rem_euclid(24.0);
    let i = HORAS.iter().rposition(|x| x.0 <= h).unwrap_or(0).min(HORAS.len() - 2);
    let (a, b) = (&HORAS[i], &HORAS[i + 1]);
    let t = (h - a.0) / (b.0 - a.0);
    let m = |x: u32, y: u32| mez(c(x), c(y), t);
    let f = |x: f32, y: f32| x + (y - x) * t;
    let mut o = Tono { cielo: [m(a.1, b.1), m(a.2, b.2), m(a.3, b.3)], cinta: [m(a.4[0], b.4[0]), m(a.4[1], b.4[1]), m(a.4[2], b.4[2])], fuerza: f(a.5, b.5), estrellas: f(a.6, b.6), loma: m(a.7, b.7) };
    if rosa { for (k, x) in [0xFF9CCB, 0xC79BFF, 0xFFD3E6].into_iter().enumerate() { o.cinta[k] = mez(o.cinta[k], c(x), 0.75); } }
    o
}
struct Estrella { x: i32, y: i32, luz: f32, fase: f32 }
pub struct Cielo {
    w: usize, a: usize, lw: usize, la: usize, bajo: Vec<[u16; 3]>, /** cuánta loma hay en cada píxel, y de qué claridad */ loma: Vec<(u8, u8)>, desde: Vec<usize>, estrellas: Vec<Estrella>, pub latido: f32, /** las lomas casi no cambian: se repintan de vez en cuando */ cuadro: u32, lleno: usize,
}
const ESC: usize = 4;
impl Cielo {
    pub fn nuevo(w: usize, a: usize) -> Cielo {
        let (lw, la) = (w.div_ceil(ESC) + 2, a.div_ceil(ESC) + 2);
        let (fw, fa) = (w as f32, a as f32);
        let mut loma = vec![(0u8, 0u8); w * a];
        let mut desde = vec![a; w];
        for x in 0..w {
            let u = x as f32 / fw;
            for (k, luz) in [(0.0f32, 1.0f32), (1.0, 0.72), (2.0, 0.46)] {
                let y0 = fa * (0.80 + k * 0.062 + (u * (3.1 + k * 1.1) + k * 1.9 + 0.4).sin() * (0.045 - k * 0.006));
                desde[x] = desde[x].min(y0 as usize);
                for y in (y0 as usize)..a {
                    let cob = (y as f32 + 1.0 - y0).clamp(0.0, 1.0);
                    // la luz roza la cima y se apaga hacia abajo
                    let l = luz * (1.0 + 0.55 * (-(y as f32 - y0) / (fa * 0.012)).exp()) * (1.0 - 0.35 * ((y as f32 - y0) / (fa * 0.2)).min(1.0));
                    let p = &mut loma[y * w + x];
                    let l = (l * 110.0).min(255.0);
                    *p = (p.0.max((cob * 255.0) as u8), if p.0 == 0 { l as u8 } else { (p.1 as f32 * (1.0 - cob) + l * cob) as u8 });
                }
            }
        }
        let lleno = (0..a).rev().take_while(|y| loma[y * w..(y + 1) * w].iter().all(|p| p.0 == 255)).last().unwrap_or(a);
        let mut z = 0x1234_5679u32;
        let mut az = || { z ^= z << 13; z ^= z >> 17; z ^= z << 5; z as f32 / u32::MAX as f32 };
        let estrellas = (0..260).map(|_| Estrella { x: (az() * fw) as i32, y: (az().powf(1.4) * fa * 0.7) as i32, luz: 0.25 + az().powi(4) * 0.9, fase: az() * 6.28 }).collect();
        Cielo { w, a, lw, la, bajo: vec![[0; 3]; lw * la], loma, desde, estrellas, latido: 0.0, cuadro: 0, lleno }
    }
    /// Pinta un instante: `t` en segundos, `hora` de 0 a 24.
    pub fn pintar(&mut self, o: &mut [u32], t: f32, hora: f32, rosa: bool, hilos: usize) {
        let q = tono(hora, rosa);
        let (lw, la) = (self.lw, self.la);
        let pulso = self.latido;
        // cada cinta, columna por columna: altura, largo del velo, brillo
        let cintas: Vec<[(f32, f32, f32); 4]> = (0..lw).map(|x| {
            let u = x as f32 / lw as f32;
            std::array::from_fn(|k| {
                let f = k as f32;
                let v = t * (0.045 + f * 0.013);
                let y = 0.50 - f * 0.075 + 0.10 * (u * (2.3 + f * 0.7) + v + f * 1.7).sin() + 0.045 * (u * (5.1 - f * 0.6) - v * 1.6 + f).sin() + 0.012 * (u * 13.0 + v * 3.0 + f * 2.0).sin();
                let largo = (0.16 + 0.07 * (u * 3.7 - v * 1.3 + f * 2.2).sin()) * (1.0 + pulso * 0.35);
                // pliegues de la cortina
                let pliegue = 0.72 + 0.28 * (u * 31.0 + 4.0 * (u * 4.0 + v * 2.0).sin() + f * 1.3 + v * 5.0).sin() * (u * 9.0 - v * 2.0 + f).cos();
                let brillo = pliegue * (0.55 + 0.45 * (u * 2.9 - v * 1.1 + f * 2.4).sin()).max(0.0) * q.fuerza * [1.0, 0.8, 0.65, 0.45][k] * (1.0 + pulso * 0.55);
                (y, largo, brillo)
            })
        }).collect();
        let col = [q.cinta[0], q.cinta[1], q.cinta[2], mez(q.cinta[0], q.cinta[1], 0.5)];
        let por = la.div_ceil(hilos.max(1));
        std::thread::scope(|e| for (n, tr) in self.bajo.chunks_mut(por * lw).enumerate() {
            let cintas = &cintas;
            e.spawn(move || for (j, fila) in tr.chunks_mut(lw).enumerate() {
                let v = (n * por + j) as f32 / la as f32;
                let s = (v / 0.82).min(1.0);
                let base = if s < 0.55 { mez(q.cielo[0], q.cielo[1], s / 0.55) } else { mez(q.cielo[1], q.cielo[2], ((s - 0.55) / 0.45).powf(1.3)) };
                for (x, p) in fila.iter_mut().enumerate() {
                    let mut l = base;
                    for (k, (y, largo, b)) in cintas[x].iter().enumerate() {
                        let d = (*y - v) / largo;
                        // borde inferior definido; hacia arriba el velo se desvanece
                        let i = if d < 0.0 { let e = 1.0 + d * largo * 26.0; if e <= 0.0 { continue; } e * e } else { let e = 1.0 - d * 0.42; if e <= 0.0 { continue; } e * e * e };
                        let i = (i * b).min(1.0);
                        for m in 0..3 { l[m] += (255.0 - l[m]) * i * col[k][m] / 255.0 * 0.85; }
                    }
                    *p = [(l[0] * 128.0) as u16, (l[1] * 128.0) as u16, (l[2] * 128.0) as u16];
                }
            });
        });
        // agrandado suave con una trama mínima que evita las franjas en los degradados
        const TRAMA: [[u32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
        let (w, a) = (self.w, self.a);
        let por = a.div_ceil(hilos.max(1));
        let (bajo, loma, cintas) = (&self.bajo, &self.loma, &cintas);
        let lomas = self.cuadro % 12 == 0;
        self.cuadro = self.cuadro.wrapping_add(1);
        let lleno = self.lleno;
        let piso = *self.desde.iter().min().unwrap_or(&a);
        std::thread::scope(|e| for (n, tr) in o[..w * a].chunks_mut(por * w).enumerate() {
            e.spawn(move || {
                let mut f0 = vec![[0u32; 3]; w];
                for (j, fila) in tr.chunks_mut(w).enumerate() {
                    let y = n * por + j;
                    if !lomas && y >= lleno { break; }
                    let (ly, fy) = (y / ESC, (y % ESC) as u32);
                    let (r0, r1) = (&bajo[ly * lw..(ly + 1) * lw], &bajo[(ly + 1) * lw..(ly + 2) * lw]);
                    // primero las columnas pequeñas de esta fila, después se estiran
                    let m: Vec<[u32; 3]> = r0.iter().zip(r1).map(|(p, q)| std::array::from_fn(|k| p[k] as u32 * (4 - fy) + q[k] as u32 * fy)).collect();
                    for (x, d) in f0.iter_mut().enumerate() { let (lx, fx) = (x / ESC, (x % ESC) as u32); let (p, q) = (&m[lx], &m[lx + 1]); for k in 0..3 { d[k] = p[k] * (4 - fx) + q[k] * fx; } }
                    let tr = TRAMA[y & 3];
                    for (x, (d, s)) in fila.iter_mut().zip(&f0).enumerate() {
                        if !lomas && y >= piso && loma[y * w + x].0 == 255 { continue; }
                        let z = tr[x & 3] * 128;
                        *d = 0xFF00_0000 | (((s[0] + z) >> 11).min(255) << 16) | (((s[1] + z) >> 11).min(255) << 8) | ((s[2] + z) >> 11).min(255);
                    }
                    if y < piso { continue; }
                    for (x, d) in fila.iter_mut().enumerate() {
                        let (cob, l) = loma[y * w + x];
                        if cob == 0 || (cob == 255 && !lomas) { continue; }
                        // la loma recibe un poco del color de la cinta que tiene encima
                        let c0 = &cintas[(x / ESC).min(lw - 1)];
                        let r = (c0[0].2 + c0[1].2) * 0.10;
                        let lf = l as f32 / 110.0;
                        let mut v = 0xFF00_0000u32;
                        for (k, sh) in [(0, 16), (1, 8), (2, 0)] {
                            let q = (q.loma[k] * lf + col[0][k] * r * lf).min(255.0) as u32;
                            v |= ((*d >> sh & 255) * (255 - cob as u32) + q * cob as u32) / 255 << sh;
                        }
                        *d = v;
                    }
                }
            });
        });
        if q.estrellas > 0.01 {
            for s in &self.estrellas {
                let b = s.luz * q.estrellas * (0.7 + 0.3 * (t * 1.3 + s.fase).sin());
                for (dx, dy, k) in [(0, 0, 1.0f32), (1, 0, 0.35), (-1, 0, 0.35), (0, 1, 0.35), (0, -1, 0.35)] {
                    let (x, y) = (s.x + dx, s.y + dy);
                    if x < 0 || y < 0 || x >= w as i32 || y as usize >= self.desde[x as usize] { continue; }
                    let d = &mut o[y as usize * w + x as usize];
                    let f = (b * k * 230.0) as u32;
                    let m = |c: u32| c + (255 - c) * f.min(255) / 255;
                    *d = 0xFF00_0000 | m(*d >> 16 & 255) << 16 | m(*d >> 8 & 255) << 8 | m(*d & 255);
                }
            }
        }
    }
}
