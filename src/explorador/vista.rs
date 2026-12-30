//! Dibujo de la ventana y sus mensajes.
use super::*;

const CIAN: u32 = 0xFF8FD8FF;
use crate::tema::{con_piel, piel, Piel};
/// En el diseño claro, los iconos y las fotos se dibujan con sus colores de siempre.
fn clara() -> bool { piel() == Piel::Clara }

pub(crate) fn boton_nav(g: &G, cx: f32, cy: f32, d: f32, der: bool, sobre: bool, vivo: bool) {
    if clara() { return con_piel(Piel::Vidrio, || boton_nav(g, cx, cy, d, der, sobre, vivo)); }
    let a = r(cx - d / 2.0, cy - d / 2.0, d, d);
    if sobre && vivo { g.halo(r(a.x - 11.0, a.y - 11.0, d + 22.0, d + 22.0), 0xC04FC3FF); }
    let (c1, c2) = if crate::diseno::colina() { if !vivo { (0x80A9BCD2, 0x807C93B0) } else if sobre { (0xFFA0EA78, 0xFF2F9A2A) } else { (0xFF7FD45C, 0xFF237F22) } } else if !vivo { (0x406F94B5, 0x40304A63) } else if sobre { (0xF0B9ECFF, 0xF01C86CC) } else { (0xD07FC4EE, 0xD0145A92) };
    g.elipse(a, c1, c2);
    g.elipse(r(a.x + d * 0.14, a.y + d * 0.05, d * 0.72, d * 0.42), if vivo { 0xB8FFFFFF } else { 0x28FFFFFF }, 0x08FFFFFF);
    g.aro(a, if vivo { 0xB0D6F3FF } else { 0x40D6F3FF }, 1.0);
    let q = d / 30.0;
    let k = q * if der { 1.0 } else { -1.0 };
    let c = if vivo { 0xFFFFFFFF } else { 0x70FFFFFF };
    g.linea(cx - 6.0 * k, cy, cx + 5.0 * k, cy, c, 2.6 * q);
    g.linea(cx + 6.0 * k, cy, cx + 0.8 * k, cy - 5.2 * q, c, 2.6 * q);
    g.linea(cx + 6.0 * k, cy, cx + 0.8 * k, cy + 5.2 * q, c, 2.6 * q);
}
fn vidrio(g: &G, a: R, rad: f32) {
    if clara() { con_piel(Piel::Vidrio, || { g.redondo(a, rad, 0xFFFFFFFF, 0xFFFBFDFF); g.borde(a, rad, 0xFF9DBDEA); }); return; }
    g.redondo(a, rad, vid(0x7C081A30), vid(0x86050F1E));
    g.borde(a, rad, 0x3CC4E8FF);
}
pub(crate) fn pildora(g: &G, a: R, rad: f32, viva: bool) {
    g.redondo(a, rad, if viva { 0x706CC6FF } else { 0x34FFFFFF }, if viva { 0x48237CB8 } else { 0x14FFFFFF });
    g.borde(a, rad, if viva { 0x90A6E0FF } else { 0x38DDF2FF });
}
pub(crate) fn equis(g: &G, cx: f32, cy: f32, d: f32, c: u32, gr: f32) { g.linea(cx - d, cy - d, cx + d, cy + d, c, gr); g.linea(cx + d, cy - d, cx - d, cy + d, c, gr); }

/// Dibujo de la ventana que se conserva entre cuadros, y lo que hay detrás de cada pared de fotos.
pub(super) struct Lienzo { dc: HDC, bmp: HBITMAP, viejo: HGDIOBJ, bits: *mut u32, w: i32, h: i32, sello: String, detras: Vec<([i32; 4], Vec<u32>)> }
impl Lienzo {
    fn nuevo(w: i32, h: i32) -> Option<Lienzo> { unsafe { let (dc, bmp, bits) = dib(w, h)?; let viejo = SelectObject(dc, bmp.into()); Some(Lienzo { dc, bmp, viejo, bits, w, h, sello: String::new(), detras: vec![] }) } }
}
impl Drop for Lienzo { fn drop(&mut self) { unsafe { SelectObject(self.dc, self.viejo); let _ = DeleteObject(self.bmp.into()); let _ = DeleteDC(self.dc); } } }

impl E {
    /// Atiende WM_PAINT. Con Panorama solo se redibuja la pared mientras lo demás no cambie.
    fn mostrar_todo(&mut self, h: HWND, s: f32) {
        let pano = self.previa.is_none() && !self.modal() && self.t().p.iter().any(|p| self.pano_en(p));
        if !pano {
            (self.lienzo, self.aparte) = (None, false);
            self.todo.set(false);
            pintar(h, s, |g, a, b| self.dibujar(g, a, b));
            return;
        }
        #[cfg(feature = "volcar")]
        let (t0, mut lleno) = (std::time::Instant::now(), false);
        unsafe {
            let mut c = RECT::default();
            let _ = GetClientRect(h, &mut c);
            let (w, a) = (c.right, c.bottom);
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(h, &mut ps);
            if w > 0 && a > 0 {
                let sello = format!("{} {} {s}", crate::tema::vuelta(), nivel());
                let mut l = self.lienzo.take().filter(|l| l.w == w && l.h == a).or_else(|| { self.todo.set(true); Lienzo::nuevo(w, a) });
                if let Some(l) = &mut l {
                    let px = std::slice::from_raw_parts_mut(l.bits, (w * a) as usize);
                    let entero = self.todo.replace(false) || l.sello != sello;
                    #[cfg(feature = "volcar")]
                    { lleno = entero; }
                    if entero {
                        px.fill(0);
                        l.sello = sello;
                        self.aparte = true;
                        let g = G::en_memoria(l.bits, w, a, s);
                        crate::partes::vestir(h, || self.dibujar(&g, w as f32 / s, a as f32 / s));
                        g.lienzo();
                        l.detras = self.paredes.iter().map(|k| {
                            let q = self.t().p[*k].area;
                            let f = |v: f32, m: i32| ((v * s) as i32).clamp(0, m);
                            let q = [f(q.x, w), f(q.y, a), f(q.x + q.w + 1.0, w), f(q.y + q.h + 1.0, a)];
                            (q, (q[1]..q[3]).flat_map(|y| px[(y * w + q[0]) as usize..(y * w + q[2]) as usize].iter().copied()).collect())
                        }).collect();
                    } else {
                        for (q, d) in &l.detras { let n = (q[2] - q[0]) as usize; for (i, y) in (q[1]..q[3]).enumerate() { let o = (y * w + q[0]) as usize; px[o..o + n].copy_from_slice(&d[i * n..(i + 1) * n]); } }
                    }
                    { let g = G::en_memoria(l.bits, w, a, s); crate::partes::con_parte(crate::partes::parte_de(h), || for k in self.paredes.clone() { self.pared(&g, k); }); }
                    // si el repintado lo pidió Windows y no nosotros, se entrega la ventana completa
                    if !self.mio.replace(false) || entero || l.detras.is_empty() { let _ = BitBlt(hdc, 0, 0, w, a, Some(l.dc), 0, 0, SRCCOPY); }
                    else { for (q, _) in &l.detras { let _ = BitBlt(hdc, q[0], q[1], q[2] - q[0], q[3] - q[1], Some(l.dc), q[0], q[1], SRCCOPY); } }
                }
                self.lienzo = l;
            }
            let _ = EndPaint(h, &ps);
        }
        #[cfg(feature = "volcar")]
        crate::transicion::traza(&format!("cuadro {} {}", if lleno { "entero" } else { "pared" }, t0.elapsed().as_micros()));
    }
    fn imagen(&self, e: &Entrada, px: f32, mini: bool) -> Option<Arc<Pix>> {
        let p = (px * self.s).round() as i32;
        let x = imagenes::ext(Path::new(&e.nombre));
        if mini && !e.zip && !e.dir && !e.nube && imagenes::con_miniatura(&e.ruta) {
            // la fecha en la clave hace que una foto editada se vuelva a leer
            if let Some(i) = imagenes::pedir(self.h, format!("m:{p}:{}:{}", e.fecha, e.ruta.display()), e.ruta.clone(), p, Tipo::Miniatura) { return Some(i); }
        }
        if e.zip || e.nube { return imagenes::pedir(self.h, format!("n:{p}:{}:{x}", e.dir), PathBuf::from(if e.dir { "carpeta".into() } else { format!("a.{x}") }), p, Tipo::Nombre(e.dir)); }
        // estos llevan su propio icono; el resto lo comparte con los de su tipo
        let propio = matches!(x.as_str(), "exe" | "lnk" | "ico" | "url" | "scr" | "msi" | "cur") && !e.dir;
        let clave = if propio { format!("i:{p}:{}", e.ruta.display()) } else { format!("i:{p}:{}:{x}", e.dir) };
        imagenes::pedir(self.h, clave, e.ruta.clone(), p, Tipo::Icono)
    }
    /// Dice qué carpeta o .zip tiene el mouse encima, para que se abra. Devuelve si hay que echar a andar el reloj.
    pub(super) fn asomar(&mut self) -> bool {
        let p = self.sobre_i.filter(|_| self.cuad).and_then(|(k, i)| self.t().p.get(k).and_then(|p| p.ents.get(i))).filter(|e| !e.zip && (e.dir || crate::comprimidos::es(Path::new(&e.nombre)))).map(|e| e.ruta.clone());
        self.asomo.sobre(p.as_deref())
    }
    pub(super) fn dibujar_icono(&self, g: &G, e: &Entrada, a: R, mini: bool) {
        // los sitios de la red llevan dibujo propio: para pintarlos no se le pregunta nada a la red
        if e.red > 0 { sitio_red(g, e.red, a); return; }
        // las carpetas son nuestras: vidrio ámbar que se ve nítido a cualquier tamaño
        if e.dir { carpeta_viva(g, &e.ruta, a, self.h, if e.zip { 0.0 } else { self.asomo.valor(&e.ruta) }); return; }
        if let Some(c) = crate::comprimidos::clase(Path::new(&e.nombre)) { zip_vivo(g, Some(e.ruta.as_path()).filter(|_| !e.zip && !e.nube), a, self.h, self.asomo.valor(&e.ruta)); etiqueta(g, a, c); return; }
        match self.imagen(e, a.w, mini) { Some(i) => { g.encajar(&i, a); } None => hoja(g, a) }
    }

    pub(super) fn dibujar(&mut self, g: &G, w: f32, h: f32) {
        let mut z: Vec<(R, Z)> = vec![];
        self.paredes.clear();
        self.fondo(g, w, h);
        con_piel(Piel::Vidrio, || self.titulo(g, w, &mut z));
        self.navegacion(g, w, &mut z);
        self.herramientas(g, w, &mut z);
        con_piel(Piel::Vidrio, || self.banda(g, w, &mut z));
        self.lateral(g, h, &mut z);
        for k in 0..self.t().p.len() { self.panel(g, k, &mut z); }
        self.detalles(g, w, h);
        self.extrayendo(g, w, h, &mut z);
        if clara() && unsafe { !IsZoomed(self.h).as_bool() } { con_piel(Piel::Vidrio, || for i in 0..3 { let d = i as f32; g.borde(r(d, d, w - 2.0 * d, h - 2.0 * d), 8.0 - d, 0xFF2466DC); }); }
        if self.previa.is_some() { con_piel(Piel::Vidrio, || self.vista_previa(g, w, h, &mut z)); }
        if self.dlg.is_some() { self.dialogo(g, w, h, &mut z); }
        if self.asp.is_some() { self.aspecto(g, w, h, &mut z); }
        self.zonas = z;
        if self.meta_cine() != self.puesto { unsafe { let _ = PostMessageW(Some(self.h), WM_CINE, WPARAM(0), LPARAM(0)); } }
    }
    fn fondo(&self, g: &G, w: f32, h: f32) {
        if clara() {
            con_piel(Piel::Vidrio, || {
                g.grad(r(0.0, 0.0, w, h), cuerpo(0xFFF1F6FE), cuerpo(0xFFDCE8FA));
                crate::diseno::titulo(g, r(0.0, 0.0, w, TIT));
                g.grad(r(0.0, TIT, w, NAV), cuerpo(0xFFE3EEFD), cuerpo(0xFFF1F6FE));
                // panel de tareas celeste, con sus tarjetas
                let y = TIT + NAV - 4.0;
                let a = r(0.0, y, LAT - 8.0, (h - DET - y).max(0.0));
                g.grad(a, 0xFF9CBFF6, 0xFF6F92E2);
                g.rect(r(a.w - 1.0, a.y, 1.0, a.h), 0x60305CB0);
                g.redondo(r(5.0, y + 4.0, a.w - 11.0, a.h - 10.0), 10.0, 0xF4F6FAFF, 0xE8DCE8FC);
                g.borde(r(5.0, y + 4.0, a.w - 11.0, a.h - 10.0), 10.0, 0xC0FFFFFF);
            });
            return;
        }
        g.grad(r(0.0, 0.0, w, h), vid(0x74143A66), vid(0x86061426));
        // aurora
        g.halo(r(-w * 0.25, -260.0, w * 0.8, 520.0), 0x6A2FA6F0);
        g.halo(r(w * 0.42, -300.0, w * 0.8, 560.0), 0x5030D8C0);
        g.halo(r(-260.0, h - 260.0, 620.0, 480.0), 0x40406CF0);
        for i in 0..9 {
            let t = i as f32;
            g.curva([-20.0, 96.0 - t * 5.0, w * 0.3, 10.0 + t * 9.0, w * 0.62, 150.0 - t * 12.0, w + 20.0, 24.0 + t * 5.0], 0x0DDFF6FF, 13.0 - t);
        }
        g.grad(r(0.0, 0.0, w, 22.0), 0x40FFFFFF, 0x00FFFFFF);
        g.rect(r(0.0, 0.0, w, 1.0), 0x70E8F8FF);
    }
    fn titulo(&self, g: &G, w: f32, z: &mut Vec<(R, Z)>) {
        g.emblema(22.0, 21.0, 24.0, true);
        let libre = w - 44.0 - BOT * 3.0 - 60.0;
        let an = (libre / self.pest.len() as f32).min(196.0);
        for (i, t) in self.pest.iter().enumerate() {
            let a = r(44.0 + i as f32 * an, 7.0, an - 4.0, TIT - 9.0);
            let act = i == self.act;
            let sob = matches!(self.sobre, Some(Z::Pest(k) | Z::CerrarPest(k)) if k == i);
            if act { pildora(g, a, 9.0, true); g.redondo(r(a.x + 14.0, a.y + a.h - 3.0, a.w - 28.0, 2.0), 1.0, CIAN, CIAN); } else if sob { pildora(g, a, 9.0, false); }
            z.push((a, Z::Pest(i)));
            let l = &t.p[t.foco].lugar;
            icono_lugar(g, l, self.h, a.x + 10.0, a.y + 7.5, 16.0);
            let ver_x = act || sob;
            let n = if t.p.len() == 2 { format!("{} | {}", t.p[0].lugar.nombre(), t.p[1].lugar.nombre()) } else { l.nombre() };
            g.texto_v(&n, r(a.x + 30.0, a.y, a.w - if ver_x { 54.0 } else { 34.0 }, a.h), 12.5, if act { 0xFFFFFFFF } else { 0xFFC9E2F4 }, act, Al::Izq);
            if ver_x && a.w > 60.0 {
                let c = r(a.x + a.w - 25.0, a.y + 5.5, 20.0, 20.0);
                if self.sobre == Some(Z::CerrarPest(i)) { g.redondo(c, 10.0, 0x70FFFFFF, 0x40FFFFFF); }
                equis(g, c.x + 10.0, c.y + 10.0, 3.6, 0xFFFFFFFF, 1.4);
                z.push((c, Z::CerrarPest(i)));
            }
        }
        let m = r(44.0 + self.pest.len() as f32 * an + 2.0, 9.0, 28.0, 26.0);
        if self.sobre == Some(Z::MasPest) { pildora(g, m, 8.0, true); }
        g.linea(m.x + 9.0, m.y + 13.0, m.x + 19.0, m.y + 13.0, 0xFFFFFFFF, 1.6);
        g.linea(m.x + 14.0, m.y + 8.0, m.x + 14.0, m.y + 18.0, 0xFFFFFFFF, 1.6);
        z.push((m, Z::MasPest));
        // botones de la ventana
        for (i, q) in [Z::Min, Z::Max, Z::Cerrar].into_iter().enumerate() {
            let a = r(w - BOT * (3 - i) as f32, 0.0, BOT, 32.0);
            if crate::diseno::colina() { crate::diseno::boton_ventana(g, a, q == Z::Cerrar, self.sobre == Some(q)); } else if self.sobre == Some(q) { if q == Z::Cerrar { g.grad(a, 0xF0F08A6A, 0xF0B8321A) } else { g.grad(a, 0x70FFFFFF, 0x30A9D6F2) } }
            let (cx, cy) = (a.x + BOT / 2.0, if crate::diseno::colina() { 18.0 } else { 16.0 });
            match q {
                Z::Min => g.linea(cx - 5.0, cy, cx + 5.0, cy, 0xFFFFFFFF, 1.3),
                Z::Max if unsafe { IsZoomed(self.h).as_bool() } => { g.borde(r(cx - 5.0, cy - 2.5, 8.0, 8.0), 1.5, 0xFFFFFFFF); g.linea(cx - 2.0, cy - 5.0, cx + 5.0, cy - 5.0, 0xFFFFFFFF, 1.2); g.linea(cx + 5.0, cy - 5.0, cx + 5.0, cy + 2.0, 0xFFFFFFFF, 1.2); }
                Z::Max => g.borde(r(cx - 5.0, cy - 5.0, 10.0, 10.0), 1.5, 0xFFFFFFFF),
                _ => equis(g, cx, cy, 4.8, 0xFFFFFFFF, 1.3),
            }
            z.push((a, q));
        }
    }
    fn cajas(&self, w: f32) -> (R, R) { (r(92.0, TIT + 8.0, (w - 92.0 - 262.0).max(80.0), 34.0), r(w - 254.0, TIT + 8.0, 240.0, 34.0)) }
    fn navegacion(&self, g: &G, w: f32, z: &mut Vec<(R, Z)>) {
        let y = TIT + 25.0;
        let p = self.p();
        boton_nav(g, 28.0, y, 34.0, false, self.sobre == Some(Z::Atras), p.pos > 0);
        boton_nav(g, 66.0, y, 27.0, true, self.sobre == Some(Z::Adelante), p.pos + 1 < p.hist.len());
        z.push((r(10.0, y - 18.0, 36.0, 36.0), Z::Atras));
        z.push((r(51.0, y - 15.0, 30.0, 30.0), Z::Adelante));
        let (d, b) = self.cajas(w);
        for (a, f) in [(d, self.foco == Foco::Dir), (b, self.foco == Foco::Buscar)] {
            g.redondo(a, 17.0, vid(0x96040E1C), vid(0x78102C48));
            g.borde(a, 17.0, if f { 0xE08FD8FF } else { 0x50CBEBFF });
            g.redondo(r(a.x + 12.0, a.y + 2.0, a.w - 24.0, 9.0), 4.5, 0x26FFFFFF, 0x04FFFFFF);
        }
        z.push((d, Z::Barra));
        icono_lugar(g, &p.lugar, self.h, d.x + 13.0, d.y + 8.5, 17.0);
        if self.foco == Foco::Dir { self.dir.dibujar(g, r(d.x + 38.0, d.y + 2.0, d.w - 54.0, d.h - 4.0), 13.5, true, "Escribe una ruta"); }
        else {
            // si no cabe la ruta entera, se ocultan los primeros tramos
            let m = self.migas();
            let n: Vec<String> = m.iter().map(|l| l.nombre()).collect();
            let an: Vec<f32> = n.iter().map(|t| (g.ancho(t, 13.5, false) + 12.0).min(230.0)).collect();
            let mut ini = 0;
            while ini + 1 < m.len() && an[ini..].iter().map(|a| a + 13.0).sum::<f32>() > d.w - 60.0 { ini += 1; }
            let mut x = d.x + 36.0;
            for i in ini..m.len() {
                let a = r(x, d.y + 4.0, an[i].min(d.x + d.w - x - 12.0), d.h - 8.0);
                if self.sobre == Some(Z::Miga(i)) { pildora(g, a, 8.0, true); }
                g.texto_v(&n[i], r(a.x + 4.0, a.y, a.w, a.h), 13.5, if i + 1 == m.len() { 0xFFFFFFFF } else { 0xFFC9E6F8 }, i + 1 == m.len(), Al::Izq);
                z.push((a, Z::Miga(i)));
                x += an[i];
                if i + 1 < m.len() { let c = d.y + d.h / 2.0; g.linea(x + 3.0, c - 3.5, x + 6.5, c, 0xB08FD8FF, 1.5); g.linea(x + 6.5, c, x + 3.0, c + 3.5, 0xB08FD8FF, 1.5); x += 13.0; }
            }
        }
        g.aro(r(b.x + 14.0, b.y + 10.5, 9.5, 9.5), CIAN, 1.7);
        g.linea(b.x + 22.5, b.y + 19.0, b.x + 26.5, b.y + 23.0, CIAN, 2.2);
        z.push((b, Z::Buscar));
        let zip = matches!(p.lugar, Lugar::Zip(..));
        let pista = if zip { "No disponible en comprimidos".into() } else if matches!(p.lugar, Lugar::Red(_)) { "No disponible en la red".into() } else { format!("Buscar en {}", p.lugar.nombre()) };
        p.busq.dibujar(g, r(b.x + 34.0, b.y + 2.0, b.w - 62.0, b.h - 4.0), 13.0, self.foco == Foco::Buscar, &pista);
        if !p.busq.vacio() { let a = r(b.x + b.w - 28.0, b.y + 7.0, 20.0, 20.0); if self.sobre == Some(Z::BorrarBusq) { g.redondo(a, 10.0, 0x70FFFFFF, 0x40FFFFFF); } equis(g, a.x + 10.0, a.y + 10.0, 3.6, 0xFFFFFFFF, 1.4); z.push((a, Z::BorrarBusq)); }
    }
    /// Los botones de la barra según lo que se está viendo.
    fn botones(&self) -> Vec<super::Boton> {
        let p = self.p();
        let n = p.ents.iter().filter(|e| e.sel).count();
        let mut v: Vec<super::Boton> = vec![];
        if p.grupo.is_some() { v.extend([("‹ Volver a las pilas", Z::PVolver, true, true), ("", Z::Tapa, false, false)]); }
        let en_red = matches!(p.lugar, Lugar::Red(_));
        if matches!(p.lugar, Lugar::Zip(..)) { v.push(("Extraer todo", Z::Extraer, true, false)); } else if en_red { v.push(("Conectar unidad de red…", Z::UnidadRed, true, false)); } else {
            v.extend([("Nueva carpeta", Z::Nueva, p.lugar.dir().is_some() && p.busq.vacio(), false), ("Renombrar", Z::Renombrar, n > 0, false), ("Eliminar", Z::Eliminar, n > 0, false)]);
        }
        v.extend([("", Z::Tapa, false, false), ("Cuadrícula", Z::Cuad, true, self.cuad && !self.pano_en(p) && !self.pilas_en(p)), ("Detalles", Z::Lista, true, !self.cuad && !self.pano_en(p)), ("Pilas", Z::Pilas, p.lugar != Lugar::Equipo && !en_red, self.pilas_en(p)), ("Panorama", Z::Pano, p.hay_pano(), self.pano_en(p)), ("Ordenar", Z::Orden, !p.ents.is_empty() && !self.pilas_en(p), false),
            ("", Z::Tapa, false, false), ("Dos paneles", Z::Dos, true, self.t().p.len() == 2), ("Vista previa", Z::Previa, p.cur.is_some(), self.previa.is_some()), ("Terminal", Z::Terminal, true, false)]);
        v
    }
    fn herramientas(&self, g: &G, w: f32, z: &mut Vec<(R, Z)>) {
        let y = TIT + NAV;
        let mut x = LAT;
        let v = self.botones();
        let an: Vec<f32> = v.iter().map(|b| if b.0.is_empty() { 10.0 } else { g.ancho(b.0, 12.5, false) + 20.0 }).collect();
        let n = caben(&an, w - if self.banda_si { 88.0 } else { 118.0 } - LAT);
        for (&(t, q, vivo, marcado), an) in v[..n].iter().zip(&an) {
            if t.is_empty() { g.rect(r(x + 4.0, y + 8.0, 1.0, HER - 18.0), 0x50CBEBFF); x += an; continue; }
            let a = r(x, y + 2.0, an - 2.0, HER - 8.0);
            if vivo && self.sobre == Some(q) { pildora(g, a, 8.0, true); } else if marcado { pildora(g, a, 8.0, false); }
            g.texto_v(t, a, 12.5, if vivo { 0xFFF2FAFF } else { 0x60E4F2FC }, false, Al::Cen);
            if vivo { z.push((a, q)); }
            x += an;
        }
        // los que no caben no desaparecen: quedan en este menú
        let resto: Vec<super::Boton> = v[n..].iter().skip_while(|b| b.0.is_empty()).copied().collect();
        if !resto.is_empty() {
            let a = r(x, y + 2.0, MAS - 2.0, HER - 8.0);
            if self.sobre == Some(Z::Mas) { pildora(g, a, 8.0, true); }
            for i in 0..3 { g.elipse(r(a.x + a.w / 2.0 - 8.5 + i as f32 * 7.0, a.y + a.h / 2.0 - 1.5, 3.0, 3.0), 0xFFF2FAFF, 0xFFF2FAFF); }
            z.push((a, Z::Mas));
        }
        *self.resto.borrow_mut() = resto;
        // con la franja escondida queda esta flecha para traerla de vuelta
        if !self.banda_si {
            let a = r(w - 116.0, y + 2.0, 28.0, HER - 8.0);
            pildora(g, a, 8.0, self.sobre == Some(Z::Franja));
            let (cx, cy) = (a.x + 14.0, a.y + a.h / 2.0);
            g.linea(cx - 4.0, cy - 2.0, cx, cy + 2.0, 0xFFFFFFFF, 1.6);
            g.linea(cx, cy + 2.0, cx + 4.0, cy - 2.0, 0xFFFFFFFF, 1.6);
            z.push((a, Z::Franja));
        }
        let a = r(w - 84.0, y + 2.0, 74.0, HER - 8.0);
        if self.sobre == Some(Z::Vidrio) { pildora(g, a, 8.0, true); }
        g.texto_v("Vidrio", r(a.x + 6.0, a.y, 40.0, a.h), 12.5, 0xFFC9E6F8, false, Al::Izq);
        for i in 0..3u8 { g.elipse(r(a.x + 46.0 + i as f32 * 8.0, a.y + a.h / 2.0 - 2.5, 5.5, 5.5), if i <= nivel() { CIAN } else { 0x508FD8FF }, if i <= nivel() { CIAN } else { 0x508FD8FF }); }
        z.push((a, Z::Vidrio));
    }
    fn lateral(&self, g: &G, h: f32, z: &mut Vec<(R, Z)>) {
        let y0 = TIT + NAV + 2.0;
        let fin = h - DET - 4.0;
        let act = self.p().lugar.dir().cloned();
        let mut y = y0;
        let sec = |t: &str, y: f32| g.texto_v(t, r(16.0, y, 150.0, 22.0), 11.5, 0xFF9CCDEB, true, Al::Izq);
        let mut fila = |q: Z, t: &str, viva: bool, y: f32, alto: f32| -> Option<R> {
            let a = r(8.0, y, LAT - 18.0, alto);
            if a.y + a.h > fin { return None; }
            if viva || self.sobre == Some(q) { pildora(g, a, 9.0, self.sobre == Some(q)); }
            if viva { g.redondo(r(a.x + 2.0, a.y + 7.0, 3.0, a.h - 14.0), 1.5, CIAN, CIAN); }
            g.texto_v(t, r(a.x + 36.0, a.y, a.w - 40.0, 29.0), 13.0, 0xFFF2FAFF, viva, Al::Izq);
            z.push((a, q));
            Some(a)
        };
        if let Some(a) = fila(Z::Equipo, "Este equipo", self.p().lugar == Lugar::Equipo, y, 29.0) { icono_lugar(g, &Lugar::Equipo, self.h, a.x + 11.0, a.y + 6.0, 17.0); }
        y += 30.0;
        if let Some(a) = fila(Z::Red, "Red", matches!(self.p().lugar, Lugar::Red(_)), y, 29.0) { icono_lugar(g, &Lugar::Red(String::new()), self.h, a.x + 11.0, a.y + 6.0, 17.0); }
        y += 36.0;
        sec("LUGARES", y);
        y += 22.0;
        // la fila que se lleva el mouse: las demás le abren su puesto y ella lo sigue, por encima
        let mov = self.mueve.as_ref().filter(|m| m.va);
        let flota = |g: &G, a: R| g.borde(a, 9.0, 0xE0FFC36B);
        let (y_lug, mut suelta) = (y, None);
        let tomado = mov.and_then(|m| match m.z { Z::Lugar(i) => Some((i as u8, m.a)), Z::Papelera => Some((6, m.a)), _ => None });
        let orden = match tomado { Some((k, a)) => super::con_movida(&self.orden_lug, &k, a), None => self.orden_lug.clone() };
        let mut lugar = |k: u8, y: f32| {
            let i = k as usize;
            let (q, t, viva) = if i < LUGARES.len() { (Z::Lugar(i), LUGARES[i].0, act.is_some() && act == self.lugares[i]) } else { (Z::Papelera, "Papelera", false) };
            let a = fila(q, t, viva, y, 29.0);
            if let Some(a) = a { glifo(g, i, a.x + 11.0, a.y + 6.0); }
            a
        };
        for k in orden {
            if tomado.is_some_and(|t| t.0 == k) { suelta = Some(k); } else { lugar(k, y); }
            y += 30.0;
        }
        if let Some(k) = suelta { if let Some(a) = lugar(k, (self.raton.1 - 14.5).clamp(y_lug, y_lug + 180.0)) { flota(g, a); } }
        y += 7.0;
        if y + 60.0 < fin { sec("UNIDADES", y); }
        y += 22.0;
        // con muchas unidades se aprietan un poco; si aun así no caben, queda el acceso a todas
        let n = self.unidades.len();
        let alto = ((fin - y) / n.max(1) as f32).clamp(27.0, 42.0);
        let caben = ((fin - y) / alto).max(0.0) as usize;
        let ver = if n > caben { caben.saturating_sub(1) } else { n };
        self.lat.set((y_lug, y, alto, ver));
        let y_uni = y;
        let tomada = mov.and_then(|m| if let Z::Unidad(i) = m.z { Some((i, m.a)) } else { None }).filter(|t| t.0 < ver);
        let puestos: Vec<usize> = match tomada { Some((i, a)) => super::con_movida(&(0..ver).collect::<Vec<_>>(), &i, a), None => (0..ver).collect() };
        let mut una = |i: usize, y: f32| -> Option<R> {
            let u = &self.unidades[i];
            let viva = act.as_ref() == Some(&u.ruta);
            let a = fila(Z::Unidad(i), "", viva, y, alto - 2.0)?;
            let junto = alto < 40.0;
            g.texto_v(&u.texto, r(a.x + 36.0, a.y, a.w - 40.0, if junto { alto - 9.0 } else { 29.0 }), 13.0, 0xFFF2FAFF, viva, Al::Izq);
            unidad(g, u.red, a.x + 11.0, a.y + (a.h - 17.0) / 2.0, 17.0);
            if u.total > 0 { medir_uso(g, r(a.x + 38.0, if junto { a.y + a.h - 6.5 } else { a.y + 28.0 }, a.w - 52.0, if junto { 3.5 } else { 5.0 }), 1.0 - u.libre as f32 / u.total as f32); }
            Some(a)
        };
        for i in puestos {
            if tomada.is_some_and(|t| t.0 == i) { y += alto; continue; }
            if una(i, y).is_none() { break; }
            y += alto;
        }
        if let Some((i, _)) = tomada { if let Some(a) = una(i, (self.raton.1 - alto / 2.0).clamp(y_uni, y_uni + alto * ver.saturating_sub(1) as f32)) { flota(g, a); } }
        if n > ver { fila(Z::Equipo, &format!("Ver {} más…", n - ver), false, y_uni + alto * ver as f32, 25.0); }
    }
    fn panel(&mut self, g: &G, k: usize, z: &mut Vec<(R, Z)>) {
        if !self.pilas_en(&self.pest[self.act].p[k]) { let a = self.act; self.pest[a].p[k].pilas.alto = 0.0; }
        let cuad = self.cuad;
        let t = &self.pest[self.act];
        let (p, foco, dos) = (&t.p[k], t.foco == k, t.p.len() == 2);
        let a = p.area;
        if dos {
            let c = r(a.x, a.y - 27.0, a.w, 24.0);
            if foco { pildora(g, c, 8.0, true); }
            g.texto_v(&p.lugar.texto(), r(c.x + 10.0, c.y, c.w - 16.0, c.h), 12.0, if foco { 0xFFFFFFFF } else { 0xFFA9CBE2 }, foco, Al::Izq);
        }
        if self.pano_en(p) && clara() { con_piel(Piel::Vidrio, || { g.redondo(a, 12.0, 0xFF24477C, 0xFF0C1D3C); }); } else { vidrio(g, a, 12.0); }
        if dos && foco { g.borde(a, 12.0, 0xA08FD8FF); }
        if self.soltar.is_some_and(|s| s.0 == k && s.1.is_none()) { g.borde(a.meter(2.0), 10.0, 0xFFFFC36B); }
        if p.lugar == Lugar::Equipo && p.busq.vacio() { self.equipo(g, a, z); return; }
        if let Some(f) = &p.fallo {
            g.texto_v(f, r(a.x + 20.0, a.y + 30.0, a.w - 40.0, 40.0), 14.0, 0xFFFFD9C4, false, Al::Cen);
            // falta identificarse: Windows pide el usuario y la contraseña en su propia ventana
            if p.llave {
                let t = if matches!(p.lugar, Lugar::Zip(..)) { "Escribir la contraseña…" } else { "Conectar con usuario y contraseña…" };
                let b = r(a.x + (a.w - g.ancho(t, 13.0, false) - 30.0) / 2.0, a.y + 80.0, g.ancho(t, 13.0, false) + 30.0, 30.0);
                pildora(g, b, 10.0, self.sobre == Some(Z::Llave(k)));
                g.texto_v(t, b, 13.0, 0xFFF2FAFF, false, Al::Cen);
                z.push((b, Z::Llave(k)));
            }
            return;
        }
        if p.ents.is_empty() {
            let red = if let Lugar::Red(s) = &p.lugar { Some(s.is_empty()) } else { None };
            let t = if p.cargando { if red.is_some() { "Buscando en la red…".into() } else if p.busq.vacio() { "Abriendo…".into() } else { format!("Buscando… {} revisados", miles(p.revisados)) } }
                else if red == Some(true) { "No se ve ningún equipo en la red".into() }
                else if red == Some(false) { "Este equipo no tiene carpetas compartidas a la vista".into() }
                else if p.busq.vacio() { "Esta carpeta está vacía".into() } else { "Sin resultados".to_string() };
            g.texto_v(&t, r(a.x + 20.0, a.y + 30.0, a.w - 40.0, 40.0), 14.0, 0xFFA9CBE2, false, Al::Cen);
            // con la red marcada como pública, o por una VPN, Windows no busca equipos: se explica cómo entrar igual
            if red == Some(true) && !p.cargando {
                for (i, l) in ["Windows no los busca si la red está marcada como pública o si se llega por una VPN.", "Para entrar a uno, escribe \\\\su-nombre en la barra de dirección: quedará anotado aquí.", "Con «Conectar unidad de red…» queda además como una unidad en «Este equipo»."].iter().enumerate() {
                    g.texto_v(l, r(a.x + 20.0, a.y + 66.0 + i as f32 * 22.0, a.w - 40.0, 22.0), 12.5, 0xFF8FB4CE, false, Al::Cen);
                }
                return;
            }
            if crate::anime::activo() && !p.cargando && a.h > 280.0 {
                if let Some(i) = crate::anime::imagen(crate::anime::Pose::Sueno, (150.0 * g.s) as i32) { g.encajar(&i, r(a.x + a.w / 2.0 - 75.0, a.y + 76.0, 150.0, 172.0)); }
            }
            return;
        }
        if self.pano_en(p) { con_piel(Piel::Vidrio, || self.base_pano(g, k, z)); self.paredes.push(k); if !self.aparte { con_piel(Piel::Vidrio, || self.pared(g, k)); } return; }
        if self.pilas_en(p) { self.pilas(g, k, z); return; }
        let l = p.lista(cuad);
        // columnas: nombre, fecha, tipo, tamaño (las últimas se ocultan si no caben)
        let cw = l.w - 20.0;
        let (cf, ct, cs) = (if cw > 380.0 { 132.0 } else { 0.0 }, if cw > 560.0 { 118.0 } else { 0.0 }, if cw > 280.0 { 84.0 } else { 0.0 });
        let cn = cw - cf - ct - cs - 12.0;
        if !cuad {
            let mut x = a.x + 6.0;
            for (n, q, w) in [("Nombre", Col::Nombre, cn), ("Fecha", Col::Fecha, cf), ("Tipo", Col::Tipo, ct), ("Tamaño", Col::Tam, cs)] {
                if w == 0.0 { continue; }
                let c = r(x, a.y + 3.0, w, CAB - 5.0);
                if self.sobre == Some(Z::Col(q)) { pildora(g, c, 6.0, false); }
                g.texto_v(n, r(c.x + if q == Col::Nombre { 34.0 } else { 6.0 }, c.y, c.w - 10.0, c.h), 11.5, 0xFF9CCDEB, self.col == q, Al::Izq);
                if self.col == q { let (cx, cy, d) = (c.x + c.w - 12.0, c.y + c.h / 2.0, if self.asc { -1.0 } else { 1.0 }); g.poligono(&[(cx - 3.5, cy - 2.0 * d), (cx + 3.5, cy - 2.0 * d), (cx, cy + 2.5 * d)], CIAN); }
                z.push((c, Z::Col(q)));
                x += w;
            }
            g.rect(r(a.x + 8.0, a.y + CAB - 1.0, a.w - 16.0, 1.0), 0x30BFE4FF);
        }
        g.recorte(Some(r(l.x + 1.0, l.y + 1.0, l.w - 2.0, l.h - 2.0)));
        let buscando = !p.busq.vacio();
        for i in p.visibles(cuad) {
            let (e, q) = (&p.ents[i], p.rect(i, cuad));
            let sob = self.sobre_i == Some((k, i));
            let dest = self.soltar == Some((k, Some(i)));
            let c = if cuad { q.meter(2.0) } else { r(q.x, q.y + 1.0, q.w, q.h - 2.0) };
            let rad = if cuad { 10.0 } else { 7.0 };
            if e.sel {
                g.redondo(c, rad, if foco { 0x8C5CC2FF } else { 0x50A9CBE2 }, if foco { 0x681B6FAE } else { 0x3080A0B8 });
                if cuad { g.redondo(r(c.x + 4.0, c.y + 2.0, c.w - 8.0, 20.0), 8.0, 0x40FFFFFF, 0x02FFFFFF); }
                g.borde(c, rad, if foco { 0xC0B5E6FF } else { 0x60B5E6FF });
            } else if sob { g.redondo(c, rad, 0x3CFFFFFF, 0x146CC6FF); g.borde(c, rad, 0x60B5E6FF); }
            else if p.cur == Some(i) && foco { g.borde(c, rad, 0x5090D0F0); }
            if dest { g.borde(c, rad, 0xFFFFC36B); }
            if cuad {
                self.dibujar_icono(g, e, r(q.x + 22.0, q.y + 9.0, 72.0, 64.0), true);
                let (l1, l2) = partir(g, &e.nombre, CW - 14.0);
                let y = q.y + 77.0;
                g.texto_v(&l1, r(q.x + 5.0, y, CW - 10.0, 17.0), 12.0, 0xFFFFFFFF, false, Al::Cen);
                if !l2.is_empty() { g.texto_v(&l2, r(q.x + 5.0, y + 15.0, CW - 10.0, 17.0), 12.0, 0xFFFFFFFF, false, Al::Cen); }
            } else {
                self.dibujar_icono(g, e, r(q.x + 9.0, q.y + 5.0, 18.0, 18.0), false);
                let mut x = q.x + 34.0;
                if buscando {
                    let an = g.ancho(&e.nombre, 13.0, false).min(cn * 0.6);
                    g.texto_v(&e.nombre, r(x, q.y, an + 4.0, q.h), 13.0, 0xFFFFFFFF, false, Al::Izq);
                    if let Some(d) = e.ruta.parent() { g.texto_v(&d.to_string_lossy(), r(x + an + 10.0, q.y, (cn - an - 50.0).max(0.0), q.h), 11.5, 0xFF8DB6D0, false, Al::Izq); }
                } else { g.texto_v(&e.nombre, r(x, q.y, cn - 38.0, q.h), 13.0, 0xFFFFFFFF, false, Al::Izq); }
                x = q.x + cn;
                if cf > 0.0 { g.texto_v(&fecha(e.fecha), r(x + 6.0, q.y, cf - 8.0, q.h), 12.0, 0xFFBAD9EC, false, Al::Izq); x += cf; }
                if ct > 0.0 { g.texto_v(&tipo(e), r(x + 6.0, q.y, ct - 8.0, q.h), 12.0, 0xFFBAD9EC, false, Al::Izq); x += ct; }
                if cs > 0.0 && !e.dir { g.texto_v(&tam(e.tam), r(x, q.y, cs - 6.0, q.h), 12.0, 0xFFBAD9EC, false, Al::Der); }
            }
        }
        if let (Some((o, _)), true) = (&self.banda, foco) {
            let b = r(o.0.min(self.raton.0), o.1.min(self.raton.1), (o.0 - self.raton.0).abs(), (o.1 - self.raton.1).abs());
            g.rect(b, 0x405CC2FF);
            g.borde(b, 1.0, 0xC08FD8FF);
        }
        g.recorte(None);
        self.riel(g, k, z);
    }
    pub(super) fn riel(&self, g: &G, k: usize, z: &mut Vec<(R, Z)>) {
        let Some((via, b)) = self.t().p[k].riel(self.cuad) else { return };
        // se ensancha al acercarse, para tomarla con facilidad
        if self.sobre == Some(Z::Riel(k)) || self.riel.is_some_and(|q| q.0 == k) {
            g.redondo(r(b.x - 2.0, via.y + 3.0, 9.0, via.h - 6.0), 4.5, 0x28BFE4FF, 0x28BFE4FF);
            g.redondo(r(b.x - 2.0, b.y, 9.0, b.h), 4.5, 0xE8B5E6FF, 0xD05CC2FF);
        } else { g.redondo(b, 2.5, 0xA08FD8FF, 0x80519BC8); }
        z.push((via, Z::Riel(k)));
    }
    fn equipo(&self, g: &G, a: R, z: &mut Vec<(R, Z)>) {
        g.texto_v("Unidades", r(a.x + 20.0, a.y + 12.0, 200.0, 26.0), 17.0, 0xFFFFFFFF, false, Al::Izq);
        let c = ((a.w - 24.0) / 260.0).floor().max(1.0);
        let an = ((a.w - 24.0) / c).min(340.0);
        for (i, u) in self.unidades.iter().enumerate() {
            let q = r(a.x + 14.0 + (i as f32 % c) * an, a.y + 46.0 + (i as f32 / c).floor() * 98.0, an - 10.0, 88.0);
            if q.y + q.h > a.y + a.h { break; }
            let s = self.sobre == Some(Z::Tarjeta(i));
            g.redondo(q, 12.0, if s { 0x606CC6FF } else { 0x38FFFFFF }, if s { 0x38237CB8 } else { 0x0CFFFFFF });
            g.redondo(r(q.x + 6.0, q.y + 2.0, q.w - 12.0, 22.0), 9.0, 0x30FFFFFF, 0x02FFFFFF);
            g.borde(q, 12.0, if s { 0xC0B5E6FF } else { 0x48CBEBFF });
            unidad(g, u.red, q.x + 16.0, q.y + 24.0, 40.0);
            g.texto_v(&u.texto, r(q.x + 70.0, q.y + 12.0, q.w - 80.0, 22.0), 14.0, 0xFFFFFFFF, true, Al::Izq);
            if u.total > 0 {
                medir_uso(g, r(q.x + 72.0, q.y + 40.0, q.w - 88.0, 9.0), 1.0 - u.libre as f32 / u.total as f32);
                g.texto_v(&format!("{} libres de {}", tam(u.libre), tam(u.total)), r(q.x + 70.0, q.y + 54.0, q.w - 80.0, 20.0), 12.0, 0xFFBAD9EC, false, Al::Izq);
            } else if u.red > 0 {
                use crate::vecindad as red;
                let t = match u.red { red::SUELTA => "Sin conectar · se conecta al abrirla", red::UBICACION => "Ubicación de red", _ => "Unidad de red" };
                g.texto_v(t, r(q.x + 70.0, q.y + 38.0, q.w - 80.0, 20.0), 12.0, 0xFFBAD9EC, false, Al::Izq);
            }
            z.push((q, Z::Tarjeta(i)));
        }
    }
    fn detalles(&self, g: &G, w: f32, h: f32) {
        let a = r(8.0, h - DET + 6.0, w - 16.0, DET - 14.0);
        g.redondo(a, 12.0, 0x44FFFFFF, 0x10FFFFFF);
        g.borde(a, 12.0, 0x48CBEBFF);
        g.redondo(r(a.x + 8.0, a.y + 2.0, a.w - 16.0, 16.0), 7.0, 0x2CFFFFFF, 0x02FFFFFF);
        let p = self.p();
        let (mut n, mut b, mut uno) = (0, 0, None);
        for e in p.ents.iter().filter(|e| e.sel) { n += 1; b += e.tam; uno = Some(e); }
        let i = r(a.x + 14.0, a.y + 9.0, 42.0, 42.0);
        let (t, l) = match (n, uno) {
            (1, Some(e)) => {
                self.dibujar_icono(g, e, i, true);
                let mut l = tipo(e);
                if !e.dir { l += &format!("   ·   {}", tam(e.tam)); }
                let f = fecha(e.fecha);
                if !f.is_empty() { l += &format!("   ·   Modificado {f}"); }
                if e.nube { l += "   ·   Solo en la nube"; }
                (e.nombre.clone(), l)
            }
            (0, _) => {
                icono_lugar(g, &p.lugar, self.h, i.x, i.y, 42.0);
                let c = p.ents.iter().filter(|e| e.dir).count();
                let f = p.ents.len() - c;
                let s = |n: usize, u: &str, v: &str| format!("{} {}", miles(n), if n == 1 { u } else { v });
                let l = if p.lugar == Lugar::Equipo && p.busq.vacio() { s(self.unidades.len(), "unidad", "unidades") }
                    else if let Lugar::Red(q) = &p.lugar { if p.cargando { "Buscando en la red…".into() } else if p.fallo.is_some() { "No se pudo entrar".into() } else if q.is_empty() { s(p.ents.len(), "sitio de la red", "sitios de la red") } else { s(p.ents.len(), "carpeta compartida", "carpetas compartidas") } }
                    else if !p.busq.vacio() { format!("{}{}", s(p.ents.len(), "resultado", "resultados"), if p.cargando { "   ·   buscando…" } else if p.ents.len() >= 5000 { "   ·   hay más: afina la búsqueda" } else { "" }) }
                    else { format!("{}   ·   {}   ·   {}", s(c, "carpeta", "carpetas"), s(f, "archivo", "archivos"), tam(p.ents.iter().map(|e| e.tam).sum())) };
                (p.lugar.nombre(), l)
            }
            _ => { g.redondo(r(i.x + 8.0, i.y + 2.0, 28.0, 34.0), 4.0, 0x90FFFFFF, 0x60BFE4FF); g.redondo(r(i.x + 2.0, i.y + 8.0, 28.0, 34.0), 4.0, 0xE0FFFFFF, 0xC0BFE4FF); (format!("{} elementos elegidos", miles(n)), format!("{} en archivos", tam(b))) }
        };
        g.texto_v(&t, r(a.x + 68.0, a.y + 9.0, a.w - 84.0, 22.0), 15.5, 0xFFFFFFFF, true, Al::Izq);
        g.texto_v(&l, r(a.x + 68.0, a.y + 31.0, a.w - 84.0, 18.0), 12.5, 0xFFC9E6F8, false, Al::Izq);
    }
    /// La extracción en curso: cuánto lleva y una equis para detenerla. Va a la derecha de la franja de detalles.
    fn extrayendo(&self, g: &G, w: f32, h: f32, z: &mut Vec<(R, Z)>) {
        let Some(x) = &self.extrae else { return };
        use std::sync::atomic::Ordering::Relaxed;
        let (hecho, total) = (x.a.hecho.load(Relaxed), x.a.total.load(Relaxed));
        let ancho = 300.0f32.min(w * 0.45);
        let a = r(w - 20.0 - ancho, h - DET + 15.0, ancho, DET - 32.0);
        g.redondo(a, 10.0, 0xE00A2238, 0xE0061424);
        g.borde(a, 10.0, 0x80CBEBFF);
        let nombre: String = x.z.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let parando = x.a.parar.load(Relaxed);
        let t = if parando { "Deteniendo…".to_string() } else if total > 0 { format!("{} %   ·   Extrayendo {nombre}", (hecho.min(total) * 100 / total)) } else { format!("Extrayendo {nombre}…") };
        g.texto_v(&t, r(a.x + 12.0, a.y + 5.0, a.w - 48.0, 18.0), 12.5, 0xFFF2FAFF, false, Al::Izq);
        let b = r(a.x + 12.0, a.y + a.h - 12.0, a.w - 48.0, 5.0);
        g.redondo(b, 2.5, 0xA0020812, 0x60305878);
        if total > 0 { g.redondo(r(b.x, b.y, (b.w * (hecho.min(total) as f32 / total as f32)).max(b.h), b.h), 2.5, 0xFFB5F0FF, 0xFF2C9AE0); }
        let c = r(a.x + a.w - 31.0, a.y + (a.h - 24.0) / 2.0, 24.0, 24.0);
        if self.sobre == Some(Z::NoExtraer) { pildora(g, c, 8.0, true); }
        g.texto_v("✕", c, 12.0, 0xFFF2FAFF, false, Al::Cen);
        z.push((c, Z::NoExtraer));
    }
    fn vista_previa(&self, g: &G, w: f32, h: f32, z: &mut Vec<(R, Z)>) {
        g.rect(r(0.0, 0.0, w, h), 0x9803080F);
        z.push((r(0.0, 0.0, w, h), Z::Fondo));
        let a = r(w * 0.12, h * 0.07, w * 0.76, h * 0.84);
        g.redondo(a, 16.0, 0xF0102A44, 0xF0061220);
        g.borde(a, 16.0, 0xA08FD8FF);
        g.redondo(r(a.x + 12.0, a.y + 2.0, a.w - 24.0, 20.0), 9.0, 0x34FFFFFF, 0x02FFFFFF);
        z.push((a, Z::Tapa));
        let p = self.p();
        let Some((ruta, lin)) = &self.previa else { return };
        let Some(e) = p.ents.iter().find(|e| e.ruta == *ruta) else { return };
        g.texto_v(&e.nombre, r(a.x + 22.0, a.y + 12.0, a.w - 44.0, 26.0), 16.0, 0xFFFFFFFF, true, Al::Izq);
        g.texto_v("Espacio para cerrar   ·   Flechas para pasar   ·   Enter para abrir", r(a.x + 22.0, a.y + a.h - 32.0, a.w - 44.0, 22.0), 11.5, 0xFF9CCDEB, false, Al::Cen);
        let c = hueco_previa(w, h);
        if let Some(l) = lin {
            g.redondo(c, 8.0, 0x80000611, 0x80000611);
            g.recorte(Some(c.meter(4.0)));
            for (i, t) in l.iter().take((c.h / 17.0) as usize).enumerate() { g.texto(t, r(c.x + 12.0, c.y + 8.0 + i as f32 * 17.0, 3000.0, 17.0), 12.5, 0xFFD6ECFA, false, Al::Izq); }
            g.recorte(None);
        } else {
            let px = (c.w.min(c.h) * self.s) as i32 / 100 * 100 + 100;
            let i = if !e.dir && !e.nube && imagenes::con_miniatura(&e.ruta) { imagenes::pedir(self.h, format!("m:p{px}:{}:{}", e.fecha, e.ruta.display()), e.ruta.clone(), px, Tipo::Miniatura) } else { None };
            match i {
                Some(i) if i.w > 60 => { let d = g.encajar(&i, r(c.x, c.y, c.w, c.h - 22.0)); g.borde(r(d.x - 1.0, d.y - 1.0, d.w + 2.0, d.h + 2.0), 1.0, 0x60CBEBFF); }
                _ => self.dibujar_icono(g, e, r(c.x + c.w / 2.0 - 48.0, c.y + c.h / 2.0 - 80.0, 96.0, 96.0), false),
            }
            g.texto_v(&format!("{}{}   ·   {}", tipo(e), if e.dir { String::new() } else { format!("   ·   {}", tam(e.tam)) }, fecha(e.fecha)), r(c.x, c.y + c.h - 20.0, c.w, 20.0), 12.5, 0xFFC9E6F8, false, Al::Cen);
        }
    }
    /// «Personalizar carpeta»: a la izquierda cómo queda, a la derecha las opciones.
    fn aspecto(&self, g: &G, w: f32, h: f32, z: &mut Vec<(R, Z)>) {
        let Some(d) = &self.asp else { return };
        g.rect(r(0.0, 0.0, w, h), 0x9003080F);
        z.push((r(0.0, 0.0, w, h), Z::Tapa));
        let a = r((w - 720.0) / 2.0, ((h - 452.0) / 2.0).max(4.0), 720.0, 452.0);
        g.redondo(a, 16.0, 0xF6153654, 0xF6071524);
        g.borde(a, 16.0, 0xA08FD8FF);
        g.redondo(r(a.x + 12.0, a.y + 2.0, a.w - 24.0, 20.0), 9.0, 0x34FFFFFF, 0x02FFFFFF);
        let n = d.rutas.len();
        g.texto_v(&if n == 1 { "Personalizar carpeta".into() } else { format!("Personalizar {n} carpetas") }, r(a.x + 22.0, a.y + 14.0, 500.0, 26.0), 16.0, 0xFFFFFFFF, true, Al::Izq);
        // muestra
        let m = r(a.x + 22.0, a.y + 52.0, 196.0, 290.0);
        g.redondo(m, 12.0, 0xA0020812, 0x900A2038);
        g.borde(m, 12.0, 0x40BFE4FF);
        g.halo(r(m.x - 20.0, m.y + 10.0, m.w + 40.0, 200.0), 0x504FC3FF);
        estilo::pintar_carpeta(g, r(m.x + 28.0, m.y + 22.0, 140.0, 140.0), &d.e, self.h);
        estilo::pintar_carpeta(g, r(m.x + 58.0, m.y + 196.0, 48.0, 48.0), &d.e, self.h);
        estilo::pintar_carpeta(g, r(m.x + 122.0, m.y + 212.0, 18.0, 18.0), &d.e, self.h);
        g.texto_v(&if n == 1 { d.rutas[0].file_name().unwrap_or_default().to_string_lossy().into_owned() } else { format!("{n} carpetas") }, r(m.x + 8.0, m.y + 256.0, m.w - 16.0, 22.0), 13.0, 0xFFFFFFFF, false, Al::Cen);
        let x = m.x + m.w + 24.0;
        let titulo = |t: &str, y: f32| g.texto_v(t, r(x, y, 300.0, 18.0), 12.0, 0xFF9CCDEB, true, Al::Izq);
        let sobre = |q: Z| self.sobre == Some(q);
        // color
        titulo("Color", a.y + 50.0);
        let actual = d.e.color.unwrap_or(estilo::COLORES[0]);
        let propio = !estilo::COLORES.contains(&actual);
        for i in 0..15usize {
            let b = r(x + i as f32 * 30.0, a.y + 72.0, 25.0, 25.0);
            let q = if i < 14 { Z::EColor(i as u8) } else { Z::EPropio };
            let e = if i < 14 { estilo::COLORES[i] == actual } else { propio };
            if e || sobre(q) { g.aro(b.meter(-2.5), if e { 0xFFFFFFFF } else { 0x90FFFFFF }, 2.0); }
            if i < 14 || propio { let c = if i < 14 { estilo::COLORES[i] } else { actual }; crate::tema::crudo(|| g.elipse(b, 0xFF000000 | c, 0xFF000000 | c)); }
            else { crate::tema::crudo(|| for (k, c) in [0xFFE5484Du32, 0xFFF0B43C, 0xFF4FB84A, 0xFF3F8CF0].into_iter().enumerate() { g.elipse(r(b.x + 1.0 + (k % 2) as f32 * 11.0, b.y + 1.0 + (k / 2) as f32 * 11.0, 12.0, 12.0), c, c); }); }
            g.elipse(r(b.x + 4.0, b.y + 2.0, 17.0, 9.0), 0x70FFFFFF, 0x08FFFFFF);
            z.push((b.meter(-2.0), q));
        }
        // diseño
        titulo("Diseño", a.y + 108.0);
        for (i, t) in estilo::FORMAS.iter().enumerate() {
            let b = r(x + i as f32 * 113.0, a.y + 129.0, 106.0, 84.0);
            let q = Z::EForma(i as u8);
            pildora(g, b, 10.0, d.e.forma == i as u8 || sobre(q));
            if d.e.forma == i as u8 { g.borde(b, 10.0, 0xFFB5E6FF); }
            estilo::dibujar(g, r(b.x + 27.0, b.y + 5.0, 52.0, 52.0), &Estilo { color: d.e.color, forma: i as u8, ..Default::default() }, &[]);
            g.texto_v(t, r(b.x, b.y + 60.0, b.w, 20.0), 12.0, 0xFFFFFFFF, false, Al::Cen);
            z.push((b, q));
        }
        // emblema
        titulo("Emblema", a.y + 223.0);
        for i in 0..estilo::EMBLEMAS.len() {
            let b = r(x + i as f32 * 32.2, a.y + 244.0, 29.0, 29.0);
            let q = Z::EEmb(i as u8);
            let e = d.e.emblema == i as u8;
            if e || sobre(q) { pildora(g, b, 7.0, true); if e { g.borde(b, 7.0, 0xFFB5E6FF); } }
            if i == 0 { g.aro(b.meter(7.0), 0xC0FFFFFF, 1.5); g.linea(b.x + 9.5, b.y + 19.5, b.x + 19.5, b.y + 9.5, 0xC0FFFFFF, 1.5); }
            else { estilo::emblema(g, i as u8, b.meter(2.5), true, 0x2C6FA0); }
            z.push((b, q));
        }
        let mira = match self.sobre { Some(Z::EEmb(i)) => i, _ => d.e.emblema };
        g.texto_v(estilo::EMBLEMAS[mira as usize], r(x + 150.0, a.y + 223.0, 300.0, 18.0), 12.0, 0xFFE4F2FC, false, Al::Der);
        // foto
        titulo("Foto en la portada", a.y + 284.0);
        let mut bx = x;
        for (i, t) in ["Sin foto", "Las de adentro", "Elegir una…"].into_iter().enumerate() {
            let b = r(bx, a.y + 306.0, g.ancho(t, 12.5, false) + 30.0, 28.0);
            let q = Z::EFoto(i as u8);
            pildora(g, b, 14.0, sobre(q) || (i == 0 && d.e.fotos.is_empty()));
            g.texto_v(t, b, 12.5, 0xFFFFFFFF, false, Al::Cen);
            z.push((b, q));
            bx += b.w + 8.0;
        }
        // en Windows
        let b = r(a.x + 22.0, a.y + 354.0, 440.0, 24.0);
        let c = r(b.x, b.y + 3.0, 18.0, 18.0);
        g.redondo(c, 4.0, if d.e.win { 0xFF9FE0FF } else { 0xA0020812 }, if d.e.win { 0xFF2C86C0 } else { 0x900A2038 });
        g.borde(c, 4.0, 0xE08FD8FF);
        if d.e.win { g.linea(c.x + 4.0, c.y + 9.5, c.x + 7.5, c.y + 13.0, 0xFFFFFFFF, 2.0); g.linea(c.x + 7.5, c.y + 13.0, c.x + 14.0, c.y + 5.5, 0xFFFFFFFF, 2.0); }
        g.texto_v("Mostrarla así también en el escritorio de Windows", r(b.x + 27.0, b.y, b.w - 27.0, b.h), 13.0, 0xFFF4FBFF, false, Al::Izq);
        z.push((b, Z::EWin));
        match &d.error {
            Some(e) => g.texto_v(e, r(b.x, b.y + 24.0, 660.0, 18.0), 12.0, 0xFFFFB59A, false, Al::Izq),
            None if d.e.win => g.texto_v("Agrega un archivo oculto (desktop.ini) dentro de la carpeta. Al desmarcar, se quita.", r(b.x + 27.0, b.y + 22.0, 640.0, 18.0), 11.5, 0xFF9CCDEB, false, Al::Izq),
            _ => {}
        }
        for (t, q, bx, an) in [("Volver a la original", Z::EQuitar, a.x + 22.0, 150.0), ("Cancelar", Z::Cancelar, a.x + a.w - 232.0, 100.0), ("Guardar", Z::EGuardar, a.x + a.w - 126.0, 104.0)] {
            let b = r(bx, a.y + a.h - 42.0, an, 28.0);
            let (s, p) = (sobre(q), q == Z::EGuardar);
            g.redondo(b, 14.0, if p { if s { 0xFFB9ECFF } else { 0xF07FC4EE } } else if s { 0x70FFFFFF } else { 0x38FFFFFF }, if p { 0xF0145A92 } else { 0x14FFFFFF });
            g.borde(b, 14.0, 0x90CBEBFF);
            g.texto_v(t, b, 12.5, 0xFFFFFFFF, p, Al::Cen);
            z.push((b, q));
        }
    }
    fn dialogo(&self, g: &G, w: f32, h: f32, z: &mut Vec<(R, Z)>) {
        let Some(d) = &self.dlg else { return };
        g.rect(r(0.0, 0.0, w, h), 0x8803080F);
        z.push((r(0.0, 0.0, w, h), Z::Tapa));
        let n = d.v.len();
        let alto = if n == 1 { 176.0 } else { 346.0 };
        let a = r((w - 520.0) / 2.0, (h - alto) / 2.0, 520.0, alto);
        g.redondo(a, 16.0, 0xF4153654, 0xF4071524);
        g.borde(a, 16.0, 0xA08FD8FF);
        g.redondo(r(a.x + 12.0, a.y + 2.0, a.w - 24.0, 20.0), 9.0, 0x34FFFFFF, 0x02FFFFFF);
        g.texto_v(&if n == 1 { "Renombrar".into() } else { format!("Renombrar {n} elementos") }, r(a.x + 22.0, a.y + 14.0, 400.0, 26.0), 16.0, 0xFFFFFFFF, true, Al::Izq);
        let c = r(a.x + 22.0, a.y + 50.0, a.w - 44.0, 34.0);
        g.redondo(c, 8.0, 0xB0020812, 0x900A2038);
        g.borde(c, 8.0, 0xE08FD8FF);
        d.campo.dibujar(g, r(c.x + 8.0, c.y + 2.0, c.w - 16.0, c.h - 4.0), 14.0, true, "Nombre nuevo");
        z.push((c, Z::Entrada));
        let mut y = c.y + 42.0;
        if n > 1 {
            g.texto_v("{n} es el número y {nombre} el nombre actual. La extensión se conserva.", r(c.x, y, c.w, 18.0), 11.5, 0xFF9CCDEB, false, Al::Izq);
            y += 24.0;
            for (x, q) in pares(d).iter().take(6) {
                let f = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
                g.texto_v(&f(x), r(c.x, y, c.w * 0.46, 20.0), 12.0, 0xFFA9CBE2, false, Al::Izq);
                g.linea(c.x + c.w * 0.48, y + 10.0, c.x + c.w * 0.51, y + 10.0, CIAN, 1.4);
                g.texto_v(&f(q), r(c.x + c.w * 0.53, y, c.w * 0.47, 20.0), 12.0, 0xFFFFFFFF, false, Al::Izq);
                y += 20.0;
            }
        }
        if let Some(e) = &d.error { g.texto_v(e, r(c.x, a.y + a.h - 66.0, c.w, 18.0), 12.0, 0xFFFFB59A, false, Al::Izq); }
        for (i, (t, q)) in [("Cancelar", Z::Cancelar), ("Renombrar", Z::Aceptar)].into_iter().enumerate() {
            let b = r(a.x + a.w - 232.0 + i as f32 * 106.0, a.y + a.h - 42.0, 100.0, 28.0);
            let s = self.sobre == Some(q);
            g.redondo(b, 14.0, if i == 1 { if s { 0xFFB9ECFF } else { 0xF07FC4EE } } else if s { 0x70FFFFFF } else { 0x38FFFFFF }, if i == 1 { 0xF0145A92 } else { 0x14FFFFFF });
            g.borde(b, 14.0, 0x90CBEBFF);
            g.texto_v(t, b, 12.5, 0xFFFFFFFF, true, Al::Cen);
            z.push((b, q));
        }
    }
}
pub(super) fn hueco_previa(w: f32, h: f32) -> R { let a = r(w * 0.12, h * 0.07, w * 0.76, h * 0.84); r(a.x + 22.0, a.y + 46.0, a.w - 44.0, a.h - 84.0) }
pub(super) fn icono_grande(g: &G, l: &Lugar, h: HWND, x: f32, y: f32, d: f32) { icono_lugar(g, l, h, x, y, d) }
pub fn carpeta_de(g: &G, p: &Path, a: R, h: HWND) { carpeta_viva(g, p, a, h, 0.0) }
/// La carpeta abierta `v` (0 cerrada, 1 del todo), asomando lo que guarda.
pub fn carpeta_viva(g: &G, p: &Path, a: R, h: HWND, v: f32) { if clara() { return con_piel(Piel::Vidrio, || carpeta_viva(g, p, a, h, v)); } crate::asoma::carpeta(g, p, a, h, v) }
/// La marquita que distingue a los comprimidos que no son .zip: «7Z», «RAR», «TAR», «ISO»… Solo en los iconos grandes.
pub fn etiqueta(g: &G, a: R, c: &str) {
    let d = a.w.min(a.h);
    if d <= 30.0 || c == "ZIP" { return; }
    let k = d / 48.0;
    let (c1, c2) = match c { "7Z" => (0xFF3FC7B0, 0xFF12806E), "RAR" => (0xFF9A7CF2, 0xFF5A3CC0), "ISO" => (0xFF9FB4C8, 0xFF5C7288), "TAR" => (0xFFF0A040, 0xFFB86A10), _ => (0xFF5AB0F0, 0xFF1E6CC0) };
    let an = (g.ancho(c, 8.5 * k, true) + 9.0 * k).max(18.0 * k);
    let b = r(a.x + (a.w + d) / 2.0 - an - 1.0 * k, a.y + (a.h + d) / 2.0 - 14.5 * k, an, 12.5 * k);
    crate::tema::crudo(|| { g.redondo(b, 3.5 * k, c1, c2); g.borde(b, 3.5 * k, 0xD0FFFFFF); g.texto(c, b, 8.5 * k, 0xFFFFFFFF, true, Al::Cen); });
}
/// Un .zip, con su cierre corrido `v`. Sin `p` es solo el dibujo.
pub fn zip_vivo(g: &G, p: Option<&Path>, a: R, h: HWND, v: f32) { if clara() { return con_piel(Piel::Vidrio, || zip_vivo(g, p, a, h, v)); } crate::asoma::zip(g, p, a, h, v) }
pub(super) fn miles(n: usize) -> String {
    let s = n.to_string();
    s.chars().enumerate().flat_map(|(i, c)| (i > 0 && (s.len() - i) % 3 == 0).then_some('.').into_iter().chain([c])).collect()
}
/// Reparte un nombre en dos líneas.
fn partir(g: &G, t: &str, w: f32) -> (String, String) {
    if g.ancho(t, 12.0, false) <= w { return (t.into(), String::new()); }
    let c: Vec<char> = t.chars().collect();
    let mut n = c.len();
    // aproximación proporcional y luego ajuste fino: medir es lo caro
    n = n.min(((w / g.ancho(t, 12.0, false)) * n as f32) as usize + 2);
    while n > 1 && g.ancho(&c[..n].iter().collect::<String>(), 12.0, false) > w { n -= 1; }
    let k = c[..n].iter().rposition(|x| matches!(x, ' ' | '-' | '_')).filter(|k| *k > n / 3).map(|k| k + 1).unwrap_or(n);
    (c[..k].iter().collect::<String>().trim_end().into(), c[k..].iter().collect())
}
fn medir_uso(g: &G, a: R, p: f32) {
    let rad = a.h / 2.0;
    if clara() { con_piel(Piel::Vidrio, || { g.redondo(a, rad, 0xFFC6D6EE, 0xFFE2ECFA); g.borde(a, rad, 0xFFA9C2E6); }); } else { g.redondo(a, rad, 0xA0020812, 0x60305878); }
    let l = (a.w * p.clamp(0.0, 1.0)).max(a.h);
    let (c1, c2) = if p > 0.9 { (0xFFFFC0A0, 0xFFD8482A) } else { (0xFFB5F0FF, 0xFF2C9AE0) };
    g.redondo(r(a.x, a.y, l, a.h), rad, c1, c2);
}
/// La carpeta sin aspecto propio: del color del tema si así se pidió, o el ámbar de siempre.
fn carpeta_vidrio(g: &G, a: R) {
    if clara() { return con_piel(Piel::Vidrio, || carpeta_vidrio(g, a)); }
    crate::asoma::lisa(g, a);
}
fn hoja(g: &G, a: R) {
    if clara() { return con_piel(Piel::Vidrio, || hoja(g, a)); }
    let d = a.w.min(a.h);
    let q = r(a.x + (a.w - d * 0.72) / 2.0, a.y + (a.h - d) / 2.0 + d * 0.04, d * 0.72, d * 0.92);
    g.redondo(q, d * 0.08, 0xE0FFFFFF, 0xC0BFDDF0);
    for i in 0..3 { g.rect(r(q.x + q.w * 0.2, q.y + q.h * (0.36 + i as f32 * 0.16), q.w * 0.6, (d * 0.035).max(1.0)), 0x705F8FB0); }
}
fn disco(g: &G, x: f32, y: f32, d: f32) {
    if clara() { return con_piel(Piel::Vidrio, || disco(g, x, y, d)); }
    let k = d / 40.0;
    g.redondo(r(x, y + 8.0 * k, 40.0 * k, 24.0 * k), 5.0 * k, 0xF0F0F7FC, 0xF07F9DB6);
    g.redondo(r(x + 2.0 * k, y + 9.0 * k, 36.0 * k, 9.0 * k), 4.0 * k, 0xA0FFFFFF, 0x10FFFFFF);
    g.elipse(r(x + 31.0 * k, y + 23.0 * k, 5.0 * k, 5.0 * k), 0xFFB0FFD8, 0xFF20C080);
    g.redondo(r(x + 5.0 * k, y + 24.0 * k, 18.0 * k, 3.0 * k), 1.5 * k, 0x90304A60, 0x90304A60);
}
/// El cable de la red: un tendido, la caja donde se enchufa y la bajada de `sube` de alto.
fn cable(g: &G, x: f32, y: f32, w: f32, sube: f32, k: f32) {
    let m = x + w / 2.0;
    g.redondo(r(m - 1.5 * k, y - sube, 3.0 * k, sube + 1.5 * k), 1.0 * k, 0xFF9BEBC0, 0xFF1F9D62);
    g.redondo(r(x, y, w, 3.6 * k), 1.8 * k, 0xFF9BEBC0, 0xFF1F9D62);
    g.redondo(r(m - 4.0 * k, y - 1.4 * k, 8.0 * k, 6.4 * k), 1.6 * k, 0xFFF4F9FD, 0xFF8FB0C8);
}
/// Una unidad de red: el disco, colgado del cable. Sin conectar lleva una equis.
fn disco_red(g: &G, x: f32, y: f32, d: f32, conectada: bool) {
    if clara() { return con_piel(Piel::Vidrio, || disco_red(g, x, y, d, conectada)); }
    let k = d / 40.0;
    disco(g, x, y - 7.0 * k, d);
    cable(g, x + 3.0 * k, y + 31.0 * k, 34.0 * k, 6.0 * k, k);
    if !conectada {
        let (cx, cy) = (x + 31.0 * k, y + 8.0 * k);
        g.elipse(r(cx - 8.0 * k, cy - 8.0 * k, 16.0 * k, 16.0 * k), 0xFFFF9A8A, 0xFFD23B2E);
        equis(g, cx, cy, 3.4 * k, 0xFFFFFFFF, (1.8 * k).max(1.0));
    }
}
/// Un equipo de la red: su pantalla, enchufada al cable.
fn equipo_red(g: &G, x: f32, y: f32, d: f32) {
    let k = d / 18.0;
    g.redondo(r(x + 1.5 * k, y, 15.0 * k, 10.2 * k), 1.8 * k, 0xF0EAF5FC, 0xF08FB0C8);
    g.redondo(r(x + 2.9 * k, y + 1.4 * k, 12.2 * k, 7.4 * k), 0.9 * k, 0xFF5CC2FF, 0xFF0F4C80);
    cable(g, x + 1.0 * k, y + 13.6 * k, 16.0 * k, 3.4 * k, k * 0.42);
}
/// «Red»: dos equipos unidos por el mismo cable.
fn icono_red(g: &G, x: f32, y: f32, d: f32) {
    let k = d / 18.0;
    g.redondo(r(x + 1.0 * k, y + 13.6 * k, 16.0 * k, 2.4 * k), 1.2 * k, 0xFF9BEBC0, 0xFF1F9D62);
    for (px, py) in [(x + 0.4 * k, y + 0.8 * k), (x + 9.0 * k, y + 4.4 * k)] {
        g.redondo(r(px + 3.5 * k, py + 6.0 * k, 1.6 * k, y + 14.4 * k - py - 6.0 * k), 0.6 * k, 0xFF9BEBC0, 0xFF1F9D62);
        g.redondo(r(px, py, 8.6 * k, 6.6 * k), 1.2 * k, 0xF0EAF5FC, 0xF08FB0C8);
        g.redondo(r(px + 1.1 * k, py + 1.1 * k, 6.4 * k, 4.4 * k), 0.6 * k, 0xFF5CC2FF, 0xFF0F4C80);
    }
}
/// El dibujo de una unidad según su clase: disco local, unidad de red (conectada o no) o ubicación de red.
fn unidad(g: &G, clase: u8, x: f32, y: f32, d: f32) {
    use crate::vecindad as red;
    match clase { 0 => disco(g, x, y, d), red::UNIDAD => disco_red(g, x, y, d, true), red::SUELTA => disco_red(g, x, y, d, false), c => sitio_red(g, c, r(x, y, d, d)) }
}
/// Un sitio de la red por su clase: unidad, equipo, o una carpeta (compartida o guardada) sobre el cable.
pub(super) fn sitio_red(g: &G, clase: u8, a: R) {
    use crate::vecindad as red;
    if clara() { return con_piel(Piel::Vidrio, || sitio_red(g, clase, a)); }
    match clase {
        red::UNIDAD => disco_red(g, a.x, a.y, a.w, true),
        red::SUELTA => disco_red(g, a.x, a.y, a.w, false),
        red::EQUIPO => equipo_red(g, a.x, a.y, a.w),
        _ => {
            let k = a.w / 40.0;
            if a.w > 30.0 { crate::asoma::lisa(g, r(a.x + a.w * 0.08, a.y - a.h * 0.07, a.w * 0.84, a.h * 0.84)); } else { carpeta_icono(g, a.x + a.w * 0.06, a.y - a.h * 0.04, a.w * 0.88); }
            cable(g, a.x + 3.0 * k, a.y + 31.0 * k, 34.0 * k, 3.0 * k, k);
        }
    }
}
fn icono_lugar(g: &G, l: &Lugar, h: HWND, x: f32, y: f32, d: f32) {
    if clara() { return con_piel(Piel::Vidrio, || icono_lugar(g, l, h, x, y, d)); }
    match l {
        Lugar::Red(s) => if s.is_empty() { icono_red(g, x, y, d) } else { equipo_red(g, x, y, d) },
        // una carpeta compartida o una unidad de red, vista desde su raíz
        Lugar::Dir(p) if p.parent().is_none() && crate::vecindad::es_red(p) => disco_red(g, x, y, d, true),
        Lugar::Equipo => {
            let k = d / 18.0;
            g.redondo(r(x, y + 1.0 * k, 18.0 * k, 12.0 * k), 2.0 * k, 0xF0EAF5FC, 0xF08FB0C8);
            g.redondo(r(x + 1.6 * k, y + 2.6 * k, 14.8 * k, 8.8 * k), 1.0 * k, 0xFF5CC2FF, 0xFF0F4C80);
            g.redondo(r(x + 5.0 * k, y + 14.0 * k, 8.0 * k, 2.4 * k), 1.0 * k, 0xF0EAF5FC, 0xF08FB0C8);
        }
        Lugar::Zip(..) => crate::asoma::zip(g, None, r(x, y, d, d), h, 0.0),
        Lugar::Dir(p) if p.parent().is_none() => disco(g, x, y, d),
        Lugar::Dir(p) if estilo::de(p).is_some() => carpeta_de(g, p, r(x, y, d, d), h),
        _ => if d > 30.0 { carpeta_vidrio(g, r(x, y, d, d)) } else { carpeta_icono(g, x, y + d * 0.06, d) },
    }
}
/// Glifos de línea para la barra lateral.
fn glifo(g: &G, i: usize, x: f32, y: f32) {
    let c = CIAN;
    let l = |a: f32, b: f32, d: f32, e: f32| g.linea(x + a, y + b, x + d, y + e, c, 1.5);
    match i {
        0 => { g.borde(r(x, y + 2.0, 17.0, 11.0), 2.0, c); l(5.0, 15.5, 12.0, 15.5); }
        1 => { g.borde(r(x + 2.0, y, 13.0, 17.0), 2.0, c); l(5.5, 6.0, 11.5, 6.0); l(5.5, 9.0, 11.5, 9.0); l(5.5, 12.0, 9.5, 12.0); }
        2 => { l(8.5, 1.0, 8.5, 11.0); l(4.5, 7.5, 8.5, 11.5); l(12.5, 7.5, 8.5, 11.5); l(2.0, 15.5, 15.0, 15.5); }
        3 => { g.borde(r(x, y + 1.0, 17.0, 14.0), 2.0, c); g.aro(r(x + 3.5, y + 4.0, 3.0, 3.0), c, 1.3); l(2.0, 13.0, 7.5, 8.5); l(7.5, 8.5, 10.5, 11.0); l(10.5, 11.0, 13.0, 9.0); l(13.0, 9.0, 15.5, 11.5); }
        4 => { l(6.0, 13.0, 6.0, 3.0); l(6.0, 3.0, 14.0, 1.5); l(14.0, 1.5, 14.0, 11.5); g.elipse(r(x + 2.0, y + 11.0, 5.0, 4.5), c, c); g.elipse(r(x + 10.0, y + 9.5, 5.0, 4.5), c, c); }
        5 => { g.borde(r(x, y + 2.0, 17.0, 13.0), 2.5, c); g.poligono(&[(x + 6.5, y + 5.0), (x + 6.5, y + 12.0), (x + 12.0, y + 8.5)], c); }
        _ => { l(2.5, 4.0, 14.5, 4.0); l(6.0, 4.0, 7.0, 1.5); l(7.0, 1.5, 10.0, 1.5); l(10.0, 1.5, 11.0, 4.0); l(4.0, 4.0, 5.0, 15.5); l(5.0, 15.5, 12.0, 15.5); l(12.0, 15.5, 13.0, 4.0); l(8.5, 7.0, 8.5, 12.5); }
    }
}

pub(crate) unsafe fn punto(h: HWND, l: LPARAM) -> (i32, i32) {
    let mut p = POINT { x: l.0 as i16 as i32, y: (l.0 >> 16) as i16 as i32 };
    let _ = ScreenToClient(h, &mut p);
    (p.x, p.y)
}
pub(crate) unsafe fn borde_max(h: HWND) -> (i32, i32) {
    let d = windows::Win32::UI::HiDpi::GetDpiForWindow(h);
    let m = |i| windows::Win32::UI::HiDpi::GetSystemMetricsForDpi(i, d);
    (m(SM_CXSIZEFRAME) + m(SM_CXPADDEDBORDER), m(SM_CYSIZEFRAME) + m(SM_CXPADDEDBORDER))
}

pub(super) unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // sin marco de Windows: el título lo dibujamos nosotros
    match m {
        WM_NCCALCSIZE if w.0 != 0 => {
            let p = &mut *(l.0 as *mut NCCALCSIZE_PARAMS);
            let (x, y) = borde_max(h);
            let q = &mut p.rgrc[0];
            q.left += x; q.right -= x; q.bottom -= y;
            if IsZoomed(h).as_bool() { q.top += y; }
            return LRESULT(0);
        }
        // mantiene el desenfoque aunque la ventana pierda el foco
        WM_NCACTIVATE => return DefWindowProcW(h, m, WPARAM(1), LPARAM(-1)),
        WM_ERASEBKGND => return LRESULT(1),
        _ => {}
    }
    if ops::mensaje_menu(m, w, l) { return LRESULT(0); }
    let Some(rc) = de(h) else { return DefWindowProcW(h, m, w, l) };
    let tomar = || rc.try_borrow_mut().ok();
    let teclas = (GetKeyState(VK_CONTROL.0 as i32) < 0, GetKeyState(VK_SHIFT.0 as i32) < 0);
    match m {
        WM_PAINT => { let s = escala(); match tomar() { Some(mut e) => e.mostrar_todo(h, s), None => { let _ = ValidateRect(Some(h), None); } } }
        WM_SIZE => if w.0 as u32 != SIZE_MINIMIZED { medir(h) },
        WM_GETMINMAXINFO => { let s = escala(); (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: (720.0 * s) as i32, y: (460.0 * s) as i32 }; }
        WM_NCHITTEST => {
            let d = DefWindowProcW(h, m, w, l);
            if d.0 as u32 != HTCLIENT { return d; }
            let Some(e) = tomar() else { return d };
            let (px, py) = punto(h, l);
            let (x, y) = (px as f32 / e.s, py as f32 / e.s);
            if y < 5.0 && !IsZoomed(h).as_bool() && x < e.w - BOT * 3.0 { return LRESULT(HTTOP as isize); }
            let z = e.zona(x, y);
            return LRESULT(match z { Some(Z::Min) => HTMINBUTTON, Some(Z::Max) => HTMAXBUTTON, Some(Z::Cerrar) => HTCLOSE, None if y < TIT => HTCAPTION, _ => HTCLIENT } as isize);
        }
        WM_NCMOUSEMOVE | WM_NCMOUSELEAVE | WM_NCLBUTTONDOWN | WM_NCLBUTTONUP | WM_NCLBUTTONDBLCLK => {
            // devolver HTMAXBUTTON hace que Windows 11 ofrezca sus diseños al pasar el mouse
            let z = if m == WM_NCMOUSELEAVE { None } else { match w.0 as u32 { HTMINBUTTON => Some(Z::Min), HTMAXBUTTON => Some(Z::Max), HTCLOSE => Some(Z::Cerrar), _ => None } };
            let mut hacer = None;
            if let Some(mut e) = tomar() {
                // (en las pruebas el mouse es simulado y el aviso de que «salió» no cuenta)
                if e.sobre != z && !(crate::marco::quieta() && m == WM_NCMOUSELEAVE) { e.sobre = z; e.sobre_i = None; if e.asomar() { SetTimer(Some(h), 6, 30, None); } e.pintar(); }
                if m == WM_NCMOUSEMOVE && z.is_some() { let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: h, dwHoverTime: 0 }; let _ = TrackMouseEvent(&mut t); }
                if m == WM_NCLBUTTONDOWN { e.nc = z; }
                if m == WM_NCLBUTTONUP && z.is_some() && e.nc.take() == z { hacer = z; }
            }
            match hacer {
                Some(Z::Min) => { let _ = ShowWindow(h, SW_MINIMIZE); }
                Some(Z::Max) => { let _ = ShowWindow(h, if IsZoomed(h).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }); }
                Some(Z::Cerrar) => { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); }
                _ => {}
            }
            if z.is_none() { return DefWindowProcW(h, m, w, l); }
        }
        WM_MOUSEMOVE => {
            let Some(mut e) = tomar() else { return LRESULT(0) };
            let (x, y) = raton(l, e.s);
            e.raton = (x, y);
            if e.mueve.is_some() {
                // si el botón ya no está apretado, el aviso de soltarlo se perdió: se deja como estaba
                if w.0 & 1 == 0 { e.mueve = None; e.pintar(); drop(e); let _ = ReleaseCapture(); } else { e.mover_fila(y); }
                return LRESULT(0);
            }
            if let (Some((x0, y0, i, _)), true) = (e.baja, w.0 & 1 != 0) {
                if (x - x0).abs() + (y - y0).abs() > 7.0 {
                    e.baja = None;
                    let v = e.p().rutas_sel();
                    let _ = i;
                    if !v.is_empty() { e.ef.push(Ef::Arrastrar(v)); }
                }
            }
            if let Some((k, agarre)) = e.riel {
                let (a, c) = (e.act, e.cuad);
                if let Some(p) = e.pest[a].p.get_mut(k) { p.llevar_riel(y - agarre, c); }
                e.pintar();
                return LRESULT(0);
            }
            if let Some((x0, m0, linea)) = e.tirar {
                let p = e.pm();
                if linea { p.ir_linea(x); } else { p.pano.meta = m0; let d = (x0 - x) * p.paso_pano(); p.rodar(d); }
                e.animar();
                return LRESULT(0);
            }
            if let Some((o, antes)) = e.banda.take() {
                let c = e.cuad;
                let b = r(o.0.min(x), o.1.min(y), (o.0 - x).abs(), (o.1 - y).abs());
                let p = e.pm();
                for i in 0..p.ents.len() {
                    let q = p.rect(i, c);
                    let toca = q.x < b.x + b.w && q.x + q.w > b.x && q.y < b.y + b.h && q.y + q.h > b.y;
                    p.ents[i].sel = toca || antes.get(i).copied().unwrap_or(false);
                }
                e.banda = Some((o, antes));
                e.pintar();
            } else {
                let (z, i) = (e.zona(x, y), e.item(x, y));
                if e.sobre != z || e.sobre_i != i {
                    let solo = e.sobre == z && e.lienzo.is_some();
                    e.sobre = z; e.sobre_i = i; seguir_raton(h);
                    if e.asomar() { SetTimer(Some(h), 6, 30, None); }
                    if solo { e.pintar_pared() } else { e.pintar() }
                }
            }
            drop(e);
            ejecutar(h);
        }
        // en las pruebas el mouse es simulado: Windows avisa de inmediato que «salió», y ese aviso no cuenta
        WM_MOUSELEAVE if !(crate::marco::quieta() && w.0 == 0) => if let Some(mut e) = tomar() { e.sobre = None; e.sobre_i = None; if e.asomar() { SetTimer(Some(h), 6, 30, None); } e.pintar(); },
        WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
            let Some(mut e) = tomar() else { return LRESULT(0) };
            let (x, y) = raton(l, e.s);
            e.raton = (x, y);
            e.baja = None;
            let z = e.zona(x, y);
            if let (Some(q @ (Z::Lugar(_) | Z::Papelera | Z::Unidad(_))), true) = (z, m == WM_LBUTTONDOWN && !e.modal() && e.previa.is_none()) {
                // puede ser un clic o el comienzo de un arrastre para cambiarla de puesto: se sabe al mover o al soltar
                e.mueve = Some(Mueve { z: q, y0: y, va: false, a: 0 });
                e.pintar();
                drop(e);
                SetCapture(h);
                return LRESULT(0);
            }
            if let (Some(Z::Riel(k)), true) = (z, m == WM_LBUTTONDOWN) {
                let (a, c) = (e.act, e.cuad);
                e.pest[a].foco = k;
                let Some((_, b)) = e.t().p[k].riel(c) else { return LRESULT(0) };
                // pulsar fuera de la barra la trae hasta ahí, y se sigue arrastrando desde su mitad
                let agarre = if y >= b.y && y <= b.y + b.h { y - b.y } else { b.h / 2.0 };
                e.pm().llevar_riel(y - agarre, c);
                e.riel = Some((k, agarre));
                e.titular();
                e.pintar();
                drop(e);
                SetCapture(h);
                return LRESULT(0);
            }
            if z == Some(Z::Linea) && m == WM_LBUTTONDOWN && !e.modal() {
                if let Some(k) = e.t().p.iter().position(|p| p.area.contiene(x, y)) { let a = e.act; e.pest[a].foco = k; }
                e.pm().ir_linea(x);
                e.tirar = Some((x, 0.0, true));
                e.animar();
                drop(e);
                SetCapture(h);
                return LRESULT(0);
            }
            if e.previa.is_none() && !e.modal() {
                if let Some(k) = e.t().p.iter().position(|p| p.area.contiene(x, y)) { let a = e.act; if e.pest[a].foco != k { e.pest[a].foco = k; e.titular(); } if z.is_none() { e.foco = Foco::Archivos; } }
                if let Some((_, i)) = e.item(x, y) {
                    let p = e.pm();
                    let ya = p.ents[i].sel;
                    // pulsar sobre algo ya elegido no deshace la selección: puede empezar un arrastre
                    if !(ya && !teclas.0 && !teclas.1) && !(m == WM_RBUTTONDOWN && ya) { p.elegir(i, teclas.0 && m == WM_LBUTTONDOWN, teclas.1 && m == WM_LBUTTONDOWN); }
                    p.cur = Some(i);
                    if !teclas.0 && !teclas.1 && m == WM_LBUTTONDOWN { p.centrar(i); e.animar(); }
                    if m == WM_LBUTTONDOWN { e.baja = Some((x, y, i, ya && !teclas.0 && !teclas.1)); }
                } else if z.is_none() && e.t().p.iter().any(|p| p.area.contiene(x, y)) {
                    let p = e.pm();
                    let antes: Vec<bool> = p.ents.iter().map(|q| q.sel && teclas.0).collect();
                    for (q, a) in p.ents.iter_mut().zip(&antes) { q.sel = *a; }
                    if m == WM_LBUTTONDOWN && !e.pilas_en(e.p()) { if e.pano_en(e.p()) { let m0 = e.p().pano.meta; e.tirar = Some((x, m0, false)); } else { e.banda = Some(((x, y), antes)); } SetCapture(h); }
                }
            }
            if m == WM_LBUTTONDOWN && (z == Some(Z::Buscar) || z == Some(Z::Entrada) || (z == Some(Z::Barra) && e.foco == Foco::Dir)) {
                // colocar el cursor donde se pulsó
                let mut tmp = [0u32; 1];
                let g = G::en_memoria(tmp.as_mut_ptr(), 1, 1, 1.0);
                let (a, t) = match z { Some(Z::Buscar) => (e.w - 254.0 + 36.0, 13.0), Some(Z::Barra) => (92.0 + 40.0, 13.5), _ => ((e.w - 520.0) / 2.0 + 32.0, 14.0) };
                let f = |s: &str| if s.is_empty() { 0.0 } else { g.ancho(&format!("{s}|"), t, false) - g.ancho("|", t, false) };
                match z { Some(Z::Buscar) => { e.foco = Foco::Buscar; e.pm().busq.clic(f, x - a, teclas.1) } Some(Z::Barra) => e.dir.clic(f, x - a, teclas.1), _ => if let Some(d) = &mut e.dlg { d.campo.clic(f, x - a, teclas.1) } }
            }
            e.pintar();
        }
        WM_LBUTTONUP => {
            let Some(mut e) = tomar() else { return LRESULT(0) };
            let (x, y) = raton(l, e.s);
            if let Some(mv) = e.mueve.take() {
                let fue = mv.va;
                if fue { e.dejar_fila(mv); e.pintar(); }
                drop(e);
                let _ = ReleaseCapture();
                if fue { return LRESULT(0); }
                // no se movió: fue un clic, y sigue como siempre
                let Some(otra) = tomar() else { return LRESULT(0) };
                e = otra;
            }
            if e.banda.take().is_some() | e.tirar.take().is_some() | e.riel.take().is_some() { drop(e); let _ = ReleaseCapture(); if let Some(e) = tomar() { e.pintar(); } return LRESULT(0); }
            if let Some((_, _, i, true)) = e.baja.take() { e.pm().elegir(i, false, false); }
            else if let Some(z) = e.zona(x, y) { if !(z == Z::Buscar || (z == Z::Barra && e.foco == Foco::Dir)) { e.accion(z); } }
            e.pintar();
            drop(e);
            ejecutar(h);
        }
        WM_LBUTTONDBLCLK => {
            let Some(mut e) = tomar() else { return LRESULT(0) };
            let (x, y) = raton(l, e.s);
            if e.item(x, y).is_some() { e.baja = None; e.abrir_sel(); e.pintar(); drop(e); ejecutar(h); }
            else { drop(e); return wp(h, WM_LBUTTONDOWN, w, l); }
        }
        WM_MBUTTONUP => {
            let Some(mut e) = tomar() else { return LRESULT(0) };
            let (x, y) = raton(l, e.s);
            match e.zona(x, y) {
                Some(Z::Pest(i) | Z::CerrarPest(i)) => e.cerrar_pest(i),
                Some(Z::Lugar(i)) => if let Some(p) = e.lugares[i].clone() { e.pestana(Lugar::Dir(p), false) },
                Some(Z::Red) => { e.pestana(Lugar::Red(String::new()), false); }
                Some(Z::Unidad(i) | Z::Tarjeta(i)) => { let u = e.unidades[i].ruta.clone(); e.pestana(Lugar::Dir(u), false) }
                _ => if let Some((k, i)) = e.item(x, y) { let n = e.t().p[k].ents[i].clone(); if n.dir { let a = e.act; e.pest[a].foco = k; e.abrir(n, true); } },
            }
            e.pintar();
            drop(e);
            ejecutar(h);
        }
        WM_RBUTTONUP => {
            let Some(mut e) = tomar() else { return LRESULT(0) };
            let (x, y) = raton(l, e.s);
            if e.item(x, y).is_some() {
                let v: Vec<Entrada> = e.p().sel().into_iter().filter(|q| !q.zip).collect();
                let b = !e.p().busq.vacio();
                let red: Vec<Entrada> = e.p().sel().into_iter().filter(|q| q.red > 0).collect();
                if red.len() == 1 { e.ef.push(Ef::MenuRed(red.into_iter().next().unwrap())) } else if v.is_empty() { e.ef.push(Ef::MenuFondo) } else { e.ef.push(Ef::Menu(v, b)) }
            } else if e.zona(x, y).is_none() && e.t().p.iter().any(|p| p.area.contiene(x, y)) { e.ef.push(Ef::MenuFondo); }
            drop(e);
            ejecutar(h);
        }
        WM_XBUTTONUP => { if let Some(mut e) = tomar() { e.historia(if (w.0 >> 16) & 1 != 0 { -1 } else { 1 }); e.pintar(); } return LRESULT(1); }
        // dos dedos hacia los lados en el trackpad, o rueda inclinable
        WM_MOUSEHWHEEL => if let Some(mut e) = tomar() {
            let (px, py) = punto(h, l);
            let (x, y) = (px as f32 / e.s, py as f32 / e.s);
            let (pano, a) = (e.pano && !e.pilas && e.previa.is_none() && !e.modal(), e.act);
            if let Some(p) = e.pest[a].p.iter_mut().find(|p| pano && p.hay_pano() && p.area.contiene(x, y)) { p.rodar((w.0 >> 16) as i16 as f32 / 120.0); e.animar(); }
        },
        WM_MOUSEWHEEL => if let Some(mut e) = tomar() {
            let (px, py) = punto(h, l);
            let (x, y) = (px as f32 / e.s, py as f32 / e.s);
            let (c, a) = (e.cuad, e.act);
            let pano = e.pano && !e.pilas;
            if let Some(p) = e.pest[a].p.iter_mut().find(|p| p.area.contiene(x, y)) { if pano && p.hay_pano() { p.rodar(-((w.0 >> 16) as i16 as f32) / 120.0); } else { p.meta -= (w.0 >> 16) as i16 as f32 / 120.0 * if c { CH } else { FILA * 3.0 }; p.limitar(c); } }
            e.animar();
        },
        WM_CHAR => { if let Some(mut e) = tomar() { if let Some(c) = char::from_u32(w.0 as u32) { e.letra(c); e.pintar(); } } ejecutar(h); }
        WM_LATIDO => {
            let l = tomar().and_then(|mut e| { let l = e.latido.clone(); e.paso(); l });
            let _ = UpdateWindow(h);
            if let Some(l) = l { l.espera.store(false, std::sync::atomic::Ordering::Relaxed); }
        }
        WM_TIMER => match w.0 {
            // una carpeta se está abriendo o cerrando
            6 => if let Some(mut e) = tomar() { if !e.asomo.paso() { let _ = KillTimer(Some(h), 6); } if e.lienzo.is_none() { e.pintar(); } else if !e.animando { e.pintar_pared(); } },
            5 => { let _ = KillTimer(Some(h), 5); if let Some(e) = tomar() { e.pintar(); } }
            // quedó algo de un comprimido por atender
            9 => { let _ = KillTimer(Some(h), 9); super::atender_comp(h); } _ => { let _ = KillTimer(Some(h), w.0); let _ = PostMessageW(Some(h), WM_CARGA, WPARAM(0), LPARAM(0)); } },
        WM_CARGA => {
            let ms: Vec<Mensaje> = { let mut b = BUZON.lock().unwrap(); let (a, o) = std::mem::take(&mut *b).into_iter().partition(|x| x.0 == h.0 as isize); *b = o; a.into_iter().map(|x: (isize, Mensaje)| x.1).collect() };
            match tomar() {
                Some(mut e) => { for x in ms { e.recibir(x); } e.pintar(); }
                None => { BUZON.lock().unwrap().extend(ms.into_iter().map(|x| (h.0 as isize, x))); SetTimer(Some(h), 3, 50, None); }
            }
        }
        WM_CINE => {
            let (meta, puesto, cine) = { let Some(e) = tomar() else { return LRESULT(0) }; (e.meta_cine(), e.puesto.clone(), e.cine) };
            if meta == puesto { return LRESULT(0); }
            if let Some(mut e) = tomar() { e.puesto = meta.clone(); }
            match (meta, cine) {
                (Some((p, q)), c) => {
                    let nuevo = c.is_none();
                    let Some(c) = c.or_else(|| rep::crear(h, false)) else { return LRESULT(0) };
                    if nuevo { if let Some(mut e) = tomar() { e.cine = Some(c); } }
                    rep::colocar(c, q[0], q[1], q[2], q[3], false);
                    if puesto.is_none_or(|x| x.0 != p) { rep::abrir(c, &p); }
                }
                (None, Some(c)) => { if let Some(mut e) = tomar() { e.cine = None; } rep::cerrar(c); }
                _ => {}
            }
        }
        rep::WM_PIDE => {
            let ruta = tomar().and_then(|e| e.previa.as_ref().map(|p| p.0.clone()));
            match (w.0, ruta) {
                // sigue a pantalla grande en el visor
                (rep::PIDE_COMPLETA, Some(_)) => { if let Some(mut e) = tomar() { e.previa = None; e.abrir_sel(); e.pintar(); } ejecutar(h); }
                (rep::PIDE_OTRO, Some(p)) => ops::elegir_programa(h, &p),
                _ => {}
            }
        }
        // las miniaturas llegan de a decenas: la pared se refresca al tiro y el resto cuando paran
        imagenes::WM_IMAGEN => { if let Some(e) = tomar() { if e.lienzo.is_none() { e.pintar(); } else { if !e.animando { e.pintar_pared(); } SetTimer(Some(h), 5, 140, None); } } }
        // se conectó o quitó un disco
        WM_DEVICECHANGE => if let Some(mut e) = tomar() { e.leer_unidades(); e.pintar(); },
        crate::vecindad::WM_RED => if let Some(mut e) = tomar() { e.leer_unidades(); e.pintar(); },
        super::WM_EXTRAE => super::atender_comp(h),
        // solo para pruebas: qué haría la ventana si se soltara un archivo en ese punto (1: carpeta, 2: Papelera)
        #[cfg(feature = "volcar")]
        super::WM_PRUEBA_SOLTAR => { let s = tomar().map_or(1.0, |e| e.s); let (x, y) = raton(l, s); let mut p = POINT { x: (x * s) as i32, y: (y * s) as i32 }; let _ = windows::Win32::Graphics::Gdi::ClientToScreen(h, &mut p); return LRESULT(match super::soltar_en(h, p, false) { Some(d) if ops::es_papelera(&d) => 2, Some(_) => 1, None => 0 }); }
        // otra ventana se quedó con el mouse a medio arrastre: la fila vuelve a su puesto
        WM_CAPTURECHANGED => if let Some(mut e) = tomar() { if e.mueve.take().is_some() | e.riel.take().is_some() { e.pintar(); } },
        WM_CLOSE => {
            // cerrar a media extracción la dejaría por la mitad
            let extrae = tomar().is_some_and(|e| e.extrae.is_some());
            if extrae { let u = ws("Se está extrayendo un comprimido.\nEspera a que termine, o detenlo con la equis de abajo a la derecha."); MessageBoxW(Some(h), PCWSTR(u.as_ptr()), w!("Explorador"), MB_ICONINFORMATION); return LRESULT(0); }
            let _ = DestroyWindow(h);
        }
        WM_DESTROY => {
            guardar_sesion(h);
            let _ = RevokeDragDrop(h);
            VS.with(|v| v.borrow_mut().retain(|x| x.0 != h.0 as isize));
            cerrar_si_solo();
        }
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
