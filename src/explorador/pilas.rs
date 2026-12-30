//! Pilas: los archivos se juntan solos en montones por tipo, fecha o proyecto, y se abren en abanico.
//! Era una de las grandes ideas de Longhorn. Nada se mueve en el disco: es solo una forma de verlos.
use super::*;
use std::collections::HashMap;
use std::time::Instant;
use windows::Win32::System::SystemInformation::GetLocalTime;

const PW: f32 = 164.0;
const PH: f32 = 172.0;
const CABEZA: f32 = 48.0;
const ABRE: f32 = 0.34;
#[derive(Default)]
pub(super) struct Pilas { huella: u64, modo: u8, v: Vec<(String, Vec<usize>)>, /** alto total; 0 si no se está viendo así */ pub alto: f32 }
/// Montón desplegado: panel, cuál, cuándo se abrió y desde dónde.
pub(super) struct Abanico { panel: usize, pila: usize, desde: Instant, centro: (f32, f32) }
pub(super) const MODOS: [(&str, &str); 3] = [("Por tipo", "tipo"), ("Por fecha", "fecha"), ("Por proyecto", "proyecto")];

fn dia(a: i64, m: i64, d: i64) -> i64 { let (a, m) = if m <= 2 { (a - 1, m + 9) } else { (a, m - 3) }; a * 365 + a / 4 - a / 100 + a / 400 + (m * 153 + 2) / 5 + d }
fn por_tipo(e: &Entrada) -> (i64, String) {
    if e.dir { return (0, "Carpetas".into()); }
    let x = imagenes::ext(Path::new(&e.nombre));
    let (o, n) = match x.as_str() {
        "pdf" => (4, "PDF"), "doc" | "docx" | "odt" | "rtf" => (5, "Word"), "xls" | "xlsx" | "xlsm" | "csv" | "ods" => (6, "Planillas"), "ppt" | "pptx" | "odp" => (7, "Presentaciones"),
        "dwg" | "dxf" | "skp" | "rvt" | "ifc" | "stl" | "step" | "blend" => (8, "Planos y 3D"), "txt" | "md" | "log" => (9, "Textos"),
        "zip" | "rar" | "7z" | "gz" | "tar" | "tgz" | "xz" | "txz" | "bz2" | "tbz2" | "zst" | "tzst" | "iso" => (11, "Comprimidos"), "exe" | "msi" | "lnk" | "bat" | "appx" | "msix" => (12, "Programas"),
        _ => match panorama::clase_de(e) { 1 => (1, "Fotos"), 2 => (2, "Videos"), 3 => (3, "Música"), 4 => (10, "Documentos"), _ => (13, "Otros") },
    };
    (o, n.into())
}
fn por_fecha(e: &Entrada, hoy: (i64, i64, i64)) -> (i64, String) {
    let t = fecha(e.fecha);
    let k = |a: usize, b: usize| t.get(a..b).and_then(|x| x.parse::<i64>().ok()).unwrap_or(0);
    let (a, m, d) = (k(6, 10), k(3, 5), k(0, 2));
    if a == 0 { return (99_999, "Sin fecha".into()); }
    let n = dia(hoy.0, hoy.1, hoy.2) - dia(a, m, d);
    let meses = (hoy.0 * 12 + hoy.1) - (a * 12 + m);
    match n {
        i64::MIN..=0 => (0, "Hoy".into()), 1 => (1, "Ayer".into()), 2..=6 => (2, "Esta semana".into()),
        _ if meses == 0 => (3, "Este mes".into()),
        _ if meses < 14 => { let mes = panorama::MESES[(m.clamp(1, 12) - 1) as usize]; (10 + meses, format!("{}{} {a}", mes[..1].to_uppercase(), &mes[1..])) }
        _ => (1000 + hoy.0 - a, a.to_string()),
    }
}
/// La primera palabra del nombre: «presupuesto_hormigon_v3» y «Presupuesto final» van juntos.
fn proyecto(n: &str) -> Option<String> {
    let t: String = n.trim_start_matches(|c: char| !c.is_alphabetic()).chars().take_while(|c| c.is_alphabetic()).collect();
    (t.chars().count() >= 3).then_some(t)
}
pub(super) fn agrupar(v: &[Entrada], modo: u8) -> Vec<(String, Vec<usize>)> {
    let t = unsafe { GetLocalTime() };
    let hoy = (t.wYear as i64, t.wMonth as i64, t.wDay as i64);
    let mut m: HashMap<String, (i64, String, Vec<usize>)> = HashMap::new();
    if modo == 2 {
        for (i, e) in v.iter().enumerate() { if let Some(p) = proyecto(&e.nombre) { m.entry(p.to_lowercase()).or_insert((0, p, vec![])).2.push(i); } }
        // un archivo solo no hace un proyecto
        m.retain(|_, g| g.2.len() > 1);
        for g in m.values_mut() { g.0 = -(g.2.len() as i64); let c = g.1.remove(0); g.1.insert_str(0, &c.to_uppercase().to_string()); }
        let ya: std::collections::HashSet<usize> = m.values().flat_map(|g| g.2.iter().copied()).collect();
        let s: Vec<usize> = (0..v.len()).filter(|i| !ya.contains(i)).collect();
        if !s.is_empty() { m.insert("\u{1}".into(), (1, "Sueltos".into(), s)); }
    } else { for (i, e) in v.iter().enumerate() { let (o, n) = if modo == 0 { por_tipo(e) } else { por_fecha(e, hoy) }; m.entry(n.clone()).or_insert((o, n, vec![])).2.push(i); } }
    let mut g: Vec<_> = m.into_values().collect();
    g.sort_by(|a, b| (a.0, a.1.to_lowercase()).cmp(&(b.0, b.1.to_lowercase())));
    g.into_iter().map(|g| (g.1, g.2)).collect()
}

impl Panel {
    fn apilar(&mut self, modo: u8) {
        let h = self.ents.iter().fold(self.ents.len() as u64 + 7, |h, e| h.wrapping_mul(0x100_0193) ^ e.fecha ^ (e.nombre.len() as u64) << 7 ^ e.nombre.as_bytes().first().copied().unwrap_or(0) as u64);
        if self.pilas.huella != h || self.pilas.modo != modo { self.pilas = Pilas { huella: h, modo, v: agrupar(&self.ents, modo), alto: 0.0 }; }
        // lo más nuevo queda arriba del montón
        for g in &mut self.pilas.v { let e = &self.ents; g.1.sort_by_key(|i| std::cmp::Reverse(e[*i].fecha & !LOCAL)); }
    }
}
impl E {
    pub(super) fn pilas_en(&self, p: &Panel) -> bool { self.pilas && p.grupo.is_none() && p.lugar != Lugar::Equipo && !matches!(p.lugar, Lugar::Red(_)) && p.busq.vacio() && !p.ents.is_empty() }
    fn cartulina(&self, g: &G, e: &Entrada, a: R, arriba: bool) {
        g.redondo(r(a.x + 1.5, a.y + 3.0, a.w, a.h), 4.0, 0x60000610, 0x60000610);
        let foto = matches!(panorama::clase_de(e), 1 | 2) && !e.nube;
        let px = ((100.0 * g.s / 40.0).ceil() * 40.0) as i32;
        let i = if foto { imagenes::pedir(self.h, format!("m:t{px}:{}:{}", e.fecha, e.ruta.display()), e.ruta.clone(), px, Tipo::Miniatura) } else { None };
        if let Some(i) = i {
            // copia de papel: borde blanco y la foto recortada al centro
            crate::tema::crudo(|| g.redondo(a, 3.0, 0xFFFFFFFF, 0xFFE4ECF2));
            let q = a.meter(4.0);
            let prop = q.w / q.h;
            let (iw, ih) = (i.w as f32, i.h as f32);
            let (cw, ch) = if iw / ih > prop { (ih * prop, ih) } else { (iw, iw / prop) };
            g.parte(&i, r((iw - cw) / 2.0, (ih - ch) * 0.35, cw, ch), q, false);
            if rep::es_video(&e.ruta) { let (x, y) = (q.x + q.w / 2.0, q.y + q.h / 2.0); g.elipse(r(x - 13.0, y - 13.0, 26.0, 26.0), 0xB0123A5C, 0xC0061220); g.poligono(&[(x - 4.0, y - 6.5), (x - 4.0, y + 6.5), (x + 7.0, y)], 0xFFFFFFFF); }
        } else {
            // hoja de vidrio
            g.redondo(a, 6.0, 0xF0355F86, 0xF0142F4C);
            g.redondo(r(a.x + 3.0, a.y + 2.0, a.w - 6.0, a.h * 0.34), 5.0, 0x50FFFFFF, 0x08FFFFFF);
            g.borde(a, 6.0, 0x90CBEBFF);
            if arriba { let d = (a.h - 22.0).min(56.0); self.dibujar_icono(g, e, r(a.x + (a.w - d * 1.15) / 2.0, a.y + (a.h - d) / 2.0, d * 1.15, d), false); }
        }
    }
    pub(super) fn pilas(&mut self, g: &G, k: usize, z: &mut Vec<(R, Z)>) {
        let act = self.act;
        let (modo, cual) = (self.modo_pilas, self.abanico.as_ref().filter(|a| a.panel == k).map(|a| (a.pila, a.desde, a.centro)));
        self.pest[act].p[k].apilar(modo);
        let a = self.pest[act].p[k].area;
        let c = (((a.w - 16.0) / PW) as usize).max(1);
        {
            let p = &mut self.pest[act].p[k];
            p.pilas.alto = CABEZA + p.pilas.v.len().div_ceil(c) as f32 * PH + 12.0;
            p.limitar(true);
        }
        let p = &self.pest[act].p[k];
        let paso = (a.w - 16.0) / c as f32;
        g.recorte(Some(a.meter(1.0)));
        for (n, (nombre, v)) in p.pilas.v.iter().enumerate() {
            let q = r(a.x + 8.0 + (n % c) as f32 * paso + (paso - PW) / 2.0, a.y + CABEZA + (n / c) as f32 * PH - p.desp, PW, PH - 6.0);
            if q.y > a.y + a.h || q.y + q.h < a.y { continue; }
            if cual.is_some_and(|c| c.0 == n) { continue; }
            let sob = self.sobre == Some(Z::Pila(k, n));
            if sob { g.redondo(q, 12.0, 0x34FFFFFF, 0x106CC6FF); g.borde(q, 12.0, 0x58B5E6FF); }
            g.halo(r(q.x + 14.0, q.y + 92.0, PW - 28.0, 34.0), 0x70000610);
            // el montón se abre un poco al pasar el mouse
            let f = if sob { 1.7 } else { 1.0 };
            for (j, giro, dx, dy) in [(3usize, -9.0f32, -5.0f32, 1.0f32), (2, 7.0, 6.0, -1.0), (1, -3.5, -2.0, -2.0), (0, 0.0, 0.0, 0.0)] {
                let Some(i) = v.get(j) else { continue };
                let e = &p.ents[*i];
                let h = r(q.x + (PW - 100.0) / 2.0 + dx * f, q.y + 18.0 + dy, 100.0, 80.0);
                if j == 0 { self.cartulina(g, e, h, true); } else { g.girar(h.x + 50.0, h.y + 60.0, giro * f, |g| self.cartulina(g, e, h, false)); }
            }
            let t = g.ancho(nombre, 13.0, true).min(PW - 14.0);
            g.texto_v(nombre, r(q.x + 6.0, q.y + 115.0, PW - 12.0, 20.0), 13.0, 0xFFFFFFFF, true, Al::Cen);
            let _ = t;
            let cu = vista::miles(v.len());
            let an = g.ancho(&cu, 11.0, true) + 16.0;
            let m = r(q.x + (PW - an) / 2.0, q.y + 137.0, an, 18.0);
            g.redondo(m, 9.0, 0x806CC6FF, 0x58237CB8);
            g.borde(m, 9.0, 0x80B5E6FF);
            g.texto_v(&cu, m, 11.0, 0xFFFFFFFF, true, Al::Cen);
            let y0 = q.y.max(a.y + CABEZA - 6.0);
            if q.y + q.h > y0 { z.push((r(q.x, y0, q.w, q.y + q.h - y0), Z::Pila(k, n))); }
        }
        // cabecera fija: cómo agrupar
        g.grad(r(a.x + 1.0, a.y + 1.0, a.w - 2.0, CABEZA - 8.0), if p.desp > 1.0 { 0xF0082038 } else { 0x00082038 }, if p.desp > 1.0 { 0xC0082038 } else { 0x00082038 });
        let mut x = a.x + 14.0;
        for (i, (t, _)) in MODOS.iter().enumerate() {
            let q = r(x, a.y + 9.0, g.ancho(t, 12.5, false) + 24.0, 26.0);
            let m = modo as usize == i;
            if m || self.sobre == Some(Z::PModo(i as u8)) { vista::pildora(g, q, 13.0, m); }
            g.texto_v(t, q, 12.5, if m { 0xFFFFFFFF } else { 0xFFD6ECFA }, m, Al::Cen);
            z.push((q, Z::PModo(i as u8)));
            x += q.w + 4.0;
        }
        let al = p.pilas.alto;
        if al > a.h { let t = (a.h * a.h / al).max(30.0); g.redondo(r(a.x + a.w - 9.0, a.y + 4.0 + (a.h - t - 8.0) * p.desp / (al - a.h), 5.0, t), 2.5, 0xA08FD8FF, 0x80519BC8); }
        if let Some((n, desde, centro)) = cual { self.abanico(g, k, n, desde.elapsed().as_secs_f32() / ABRE, centro, z); }
        g.recorte(None);
    }
    fn abanico(&self, g: &G, k: usize, n: usize, t: f32, centro: (f32, f32), z: &mut Vec<(R, Z)>) {
        let p = &self.pest[self.act].p[k];
        let Some((nombre, v)) = p.pilas.v.get(n) else { return };
        let a = p.area;
        let t = (1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)).clamp(0.0, 1.0);
        g.rect(a.meter(1.0), ((0xC4 as f32 * t) as u32) << 24 | 0x020A16);
        g.halo(r(a.x + a.w * 0.12, a.y + a.h * 0.15, a.w * 0.76, a.h * 0.8), ((0x50 as f32 * t) as u32) << 24 | 0x2FA6F0);
        z.push((a, Z::PCerrar));
        let m = v.len().min(9);
        // las cartas giran en torno a un punto bajo el panel, como en la mano
        let radio = (a.h * 0.72).min(a.w * 0.62).max(150.0);
        let (cw, ch) = { let c = (a.h * 0.32).clamp(70.0, 150.0); (c * 1.25, c) };
        let eje = (a.x + a.w / 2.0, a.y + a.h * 0.50 + radio * 0.86);
        let abre = ((m as f32 - 1.0) * 14.0).min(96.0);
        let mut sobre = None;
        let mut zs = vec![];
        for j in 0..m {
            let f = if m > 1 { j as f32 / (m as f32 - 1.0) - 0.5 } else { 0.0 };
            let ang = f * abre * t;
            let ra = ang.to_radians();
            let sob = self.sobre == Some(Z::Abanico(k, v[j]));
            let rr = radio + if sob { 16.0 } else { 0.0 };
            let fin = (eje.0 + ra.sin() * rr, eje.1 - ra.cos() * rr);
            let c = (centro.0 + (fin.0 - centro.0) * t, centro.1 + (fin.1 - centro.1) * t);
            let s = 0.75 + 0.25 * t;
            let h = r(c.0 - cw * s / 2.0, c.1 - ch * s / 2.0, cw * s, ch * s);
            if sob { sobre = Some((j, h, ang, c)); }
            // de cada carta se ve sobre todo su lado izquierdo; la última, entera
            zs.push((r(h.x + 4.0, h.y - 4.0, h.w - 8.0, h.h + 8.0), Z::Abanico(k, v[j])));
            if !sob { g.girar(c.0, c.1, ang, |g| self.cartulina(g, &p.ents[v[j]], h, true)); }
        }
        if let Some((j, h, ang, c)) = sobre { g.halo(r(c.0 - cw, c.1 - ch, cw * 2.0, ch * 2.0), 0x606CC6FF); g.girar(c.0, c.1, ang, |g| { self.cartulina(g, &p.ents[v[j]], h, true); g.borde(h.meter(-1.0), 5.0, 0xFFE6F7FF); }); }
        z.extend(zs);
        if t < 0.9 { return; }
        // nombre del que está bajo el mouse, o el del montón
        let rot = sobre.map_or(nombre.clone(), |s| p.ents[v[s.0]].nombre.clone());
        let an = (g.ancho(&rot, 14.0, true) + 34.0).min(a.w - 30.0);
        let q = r(a.x + (a.w - an) / 2.0, a.y + a.h - 84.0, an, 30.0);
        g.redondo(q, 15.0, 0xD0245080, 0xE0071628);
        g.borde(q, 15.0, 0x90CBEBFF);
        g.texto_v(&rot, q, 14.0, 0xFFFFFFFF, true, Al::Cen);
        let t = if v.len() > m { format!("Ver los {}", vista::miles(v.len())) } else { "Ver en la lista".into() };
        let an = g.ancho(&t, 13.0, true) + 34.0;
        let q = r(a.x + (a.w - an) / 2.0, a.y + a.h - 44.0, an, 30.0);
        g.redondo(q, 15.0, if self.sobre == Some(Z::PTodos) { 0xF08FD8FF } else { 0xC05CC2FF }, 0xD01B6FAE);
        g.borde(q, 15.0, 0xC0DDF2FF);
        g.texto_v(&t, q, 13.0, 0xFFFFFFFF, true, Al::Cen);
        z.push((q, Z::PTodos));
    }
    pub(super) fn abriendo(&self) -> bool { self.abanico.as_ref().is_some_and(|a| a.desde.elapsed().as_secs_f32() < ABRE + 0.05) }
    pub(super) fn accion_pilas(&mut self, z: Z) {
        match z {
            Z::Pilas => {
                self.pilas ^= true;
                self.pano = false;
                self.cuad = true;
                guardar("vista.txt", if self.pilas { "pilas" } else { "cuad" });
                self.volver_pilas();
                self.repartir();
            }
            Z::PModo(m) => { self.modo_pilas = m; self.abanico = None; guardar("pilas.txt", MODOS[m as usize].1); }
            Z::Pila(k, n) => {
                let c = self.zonas.iter().find(|q| q.1 == z).map_or(self.raton, |q| (q.0.x + q.0.w / 2.0, q.0.y + 58.0));
                // con uno solo no hay nada que desplegar
                let p = &self.pest[self.act].p[k];
                let Some(g) = p.pilas.v.get(n) else { return };
                if g.1.len() == 1 { let e = p.ents[g.1[0]].clone(); return self.abrir(e, false); }
                self.abanico = Some(Abanico { panel: k, pila: n, desde: if crate::efectos::mueve() { Instant::now() } else { Instant::now().checked_sub(std::time::Duration::from_secs(1)).unwrap_or_else(Instant::now) }, centro: c });
                self.animar();
            }
            Z::Abanico(k, i) => {
                let Some(e) = self.pest[self.act].p[k].ents.get(i).cloned() else { return };
                self.abanico = None;
                self.abrir(e, false);
            }
            Z::PCerrar => self.abanico = None,
            Z::PTodos => if let Some(a) = self.abanico.take() {
                let m = self.modo_pilas;
                let p = &mut self.pest[self.act].p[a.panel];
                let Some(g) = p.pilas.v.get(a.pila).map(|g| g.0.clone()) else { return };
                p.grupo = Some((m, g));
                p.pilas.alto = 0.0;
                (p.meta, p.desp, p.cur) = (0.0, 0.0, None);
                let v = std::mem::take(&mut p.ents);
                p.ents = p.filtrar(v);
            },
            Z::PVolver => { self.pilas = true; self.pano = false; self.cuad = true; self.volver_pilas(); }
            _ => {}
        }
    }
    /// Olvida el montón que se estaba viendo por dentro y vuelve a leer la carpeta completa.
    pub(super) fn volver_pilas(&mut self) {
        self.abanico = None;
        let (h, o) = (self.h, self.ocultos);
        for t in &mut self.pest { for p in &mut t.p {
            p.pilas = Pilas::default();
            (p.meta, p.desp, p.cur) = (0.0, 0.0, None);
            for e in &mut p.ents { e.sel = false; }
            if p.grupo.take().is_some() { p.cargar(h, o); }
        } }
    }
}
