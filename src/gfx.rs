//! Dibujo con GDI+: degradados, texto suavizado e iconos, con doble búfer.
use crate::tema::color;
use std::ptr::{null, null_mut};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::GdiPlus::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn iniciar() {
    unsafe {
        let mut t = 0usize;
        let e = GdiplusStartupInput { GdiplusVersion: 1, ..Default::default() };
        GdiplusStartup(&mut t, &e, null_mut());
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct R { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
pub fn r(x: f32, y: f32, w: f32, h: f32) -> R { R { x, y, w, h } }
impl R {
    pub fn contiene(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
    pub fn meter(&self, d: f32) -> R { r(self.x + d, self.y + d, self.w - 2.0 * d, self.h - 2.0 * d) }
}

/// Imagen BGRA premultiplicada: se puede pasar entre hilos.
pub struct Pix { pub w: i32, pub h: i32, pub d: Vec<u32> }

pub unsafe fn dib(w: i32, h: i32) -> Option<(HDC, HBITMAP, *mut u32)> {
    let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let mut bits = null_mut();
    let m = CreateCompatibleDC(None);
    match CreateDIBSection(Some(m), &bi, DIB_RGB_COLORS, &mut bits, None, 0) {
        std::result::Result::Ok(b) if !bits.is_null() => Some((m, b, bits as *mut u32)),
        _ => { let _ = DeleteDC(m); None }
    }
}

impl Pix {
    /// Decodifica una imagen que está en memoria (PNG, JPG…).
    pub fn de_bytes(b: &[u8]) -> Option<Pix> {
        unsafe {
            let s = SHCreateMemStream(Some(b))?;
            let mut img = null_mut();
            if GdipLoadImageFromStream(&s, &mut img) != Status(0) { return None; }
            let (mut w, mut h) = (0u32, 0u32);
            GdipGetImageWidth(img, &mut w);
            GdipGetImageHeight(img, &mut h);
            let mut o = None;
            if w > 0 && h > 0 && w < 9000 && h < 9000 {
                let mut p = Pix { w: w as i32, h: h as i32, d: vec![0; (w * h) as usize] };
                { let g = G::en_memoria(p.d.as_mut_ptr(), p.w, p.h, 1.0); GdipDrawImageRectI(g.gp, img, 0, 0, p.w, p.h); }
                o = Some(p);
            }
            GdipDisposeImage(img);
            o
        }
    }
    /// Como `de_bytes`, pero con los colores exactos y sin multiplicar por la transparencia (AARRGGBB): para las
    /// pieles de otros reproductores, que marcan lo transparente con un color preciso.
    pub fn cruda(b: &[u8]) -> Option<Pix> {
        unsafe {
            let s = SHCreateMemStream(Some(b))?;
            let mut img = null_mut();
            if GdipLoadImageFromStream(&s, &mut img) != Status(0) { return None; }
            let (mut w, mut h, mut tipo) = (0u32, 0u32, ImageType(0));
            GdipGetImageWidth(img, &mut w);
            GdipGetImageHeight(img, &mut h);
            GdipGetImageType(img, &mut tipo);
            let mut o = None;
            // solo mapas de bits: un dibujo vectorial no tiene píxeles que leer
            if tipo == ImageType(1) && w > 0 && h > 0 && w < 9000 && h < 9000 {
                let mut d = vec![0u32; (w * h) as usize];
                let mut bd = BitmapData { Width: w, Height: h, Stride: w as i32 * 4, PixelFormat: 0x26200A, Scan0: d.as_mut_ptr() as *mut _, Reserved: 0 };
                let rc = Rect { X: 0, Y: 0, Width: w as i32, Height: h as i32 };
                // leer (1) a un búfer nuestro (4), en 32 bits con transparencia sin multiplicar
                if GdipBitmapLockBits(img as *mut GpBitmap, &rc, 1 | 4, 0x26200A, &mut bd) == Status(0) {
                    GdipBitmapUnlockBits(img as *mut GpBitmap, &mut bd);
                    o = Some(Pix { w: w as i32, h: h as i32, d });
                }
            }
            GdipDisposeImage(img);
            o
        }
    }
    pub fn reducir(&self, w: i32, h: i32) -> Pix {
        let (w, h) = (w.max(1), h.max(1));
        let mut p = Pix { w, h, d: vec![0; (w * h) as usize] };
        { let g = G::en_memoria(p.d.as_mut_ptr(), w, h, 1.0); g.imagen(self, r(0.0, 0.0, w as f32, h as f32)); }
        p
    }
    pub fn de_hbitmap(b: HBITMAP) -> Option<Pix> {
        unsafe {
            let mut bm = BITMAP::default();
            GetObjectW(b.into(), size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut _));
            let (w, h) = (bm.bmWidth, bm.bmHeight.abs());
            if w <= 0 || h <= 0 { return None; }
            let mut bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut d = vec![0u32; (w * h) as usize];
            let dc = GetDC(None);
            GetDIBits(dc, b, 0, h as u32, Some(d.as_mut_ptr() as *mut _), &mut bi, DIB_RGB_COLORS);
            ReleaseDC(None, dc);
            if d.iter().all(|p| *p == 0) { return None; }
            // fotos sin canal alfa: opacas
            if d.iter().all(|p| p >> 24 == 0) { d.iter_mut().for_each(|p| *p |= 0xFF00_0000); }
            Some(Pix { w, h, d })
        }
    }
    /// Deja el color multiplicado por la transparencia, que es como se dibuja aquí. Windows entrega los iconos
    /// sin multiplicar, y así el borde suavizado salía con puntos de colores que no eran del icono.
    /// `siempre`: se sabe que viene sin multiplicar; si no, solo se hace cuando algún píxel lo delata.
    pub fn multiplicada(mut self, siempre: bool) -> Pix {
        let suelto = |q: &u32| (q >> 16 & 255).max(q >> 8 & 255).max(q & 255) > q >> 24;
        if siempre || self.d.iter().any(suelto) {
            for q in &mut self.d {
                let (v, a) = (*q, *q >> 24);
                if a < 255 { let k = |s: u32| ((v >> s & 255) * a + 127) / 255 << s; *q = a << 24 | k(16) | k(8) | k(0); }
            }
        }
        self
    }
    /// Se dibuja sobre negro y sobre blanco para deducir la transparencia de cualquier icono.
    pub fn de_hicon(i: HICON, px: i32) -> Option<Pix> {
        unsafe {
            let n = (px * px) as usize;
            let (m, b, bits) = dib(px, px)?;
            let v = SelectObject(m, b.into());
            let capa = |f: u32| {
                std::slice::from_raw_parts_mut(bits, n).fill(f);
                let _ = DrawIconEx(m, 0, 0, i, px, px, 0, None, DI_NORMAL);
                let _ = GdiFlush();
                std::slice::from_raw_parts(bits, n).to_vec()
            };
            let (ne, bl) = (capa(0), capa(0x00FF_FFFF));
            SelectObject(m, v);
            let _ = DeleteObject(b.into());
            let _ = DeleteDC(m);
            let d: Vec<u32> = ne.iter().zip(&bl).map(|(n, b)| {
                let a = 255u32.saturating_sub((b >> 8 & 255).saturating_sub(n >> 8 & 255));
                let k = |s: u32| (n >> s & 255).min(a) << s;
                a << 24 | k(16) | k(8) | k(0)
            }).collect();
            if d.iter().all(|p| p >> 24 == 0) { None } else { Some(Pix { w: px, h: px, d }) }
        }
    }
    /// Decodifica un archivo de imagen, reducido para que quepa en `max`.
    pub fn de_archivo(ruta: &std::path::Path, max: i32) -> Option<Pix> {
        use std::os::windows::ffi::OsStrExt;
        let u: Vec<u16> = ruta.as_os_str().encode_wide().chain([0]).collect();
        unsafe {
            let mut img = null_mut();
            if GdipLoadImageFromFile(PCWSTR(u.as_ptr()), &mut img) != Status(0) { return None; }
            let (mut w, mut h) = (0u32, 0u32);
            GdipGetImageWidth(img, &mut w);
            GdipGetImageHeight(img, &mut h);
            let mut o = None;
            if w > 0 && h > 0 {
                let k = (max as f32 / w as f32).min(max as f32 / h as f32).min(1.0);
                let (nw, nh) = (((w as f32 * k) as i32).max(1), ((h as f32 * k) as i32).max(1));
                let mut p = Pix { w: nw, h: nh, d: vec![0; (nw * nh) as usize] };
                {
                    let g = G::en_memoria(p.d.as_mut_ptr(), nw, nh, 1.0);
                    GdipSetInterpolationMode(g.gp, InterpolationModeHighQualityBicubic);
                    GdipDrawImageRectI(g.gp, img, 0, 0, nw, nh);
                }
                o = Some(p);
            }
            GdipDisposeImage(img);
            o
        }
    }
}

pub fn icono_de(item: &IShellItem, px: i32) -> Option<Pix> { imagen_de(item, px, SIIGBF_ICONONLY) }
pub fn imagen_de(item: &IShellItem, px: i32, modo: SIIGBF) -> Option<Pix> {
    unsafe {
        if let std::result::Result::Ok(f) = item.cast::<IShellItemImageFactory>() {
            if let std::result::Result::Ok(b) = f.GetImage(SIZE { cx: px, cy: px }, modo) {
                let p = if b.is_invalid() { None } else { Pix::de_hbitmap(b) }.map(|p| p.multiplicada(modo == SIIGBF_ICONONLY));
                let _ = DeleteObject(b.into());
                if p.is_some() { return p; }
            }
        }
        if modo == SIIGBF_THUMBNAILONLY { return None; }
        let pidl = SHGetIDListFromObject(item).ok()?;
        let mut fi = SHFILEINFOW::default();
        let grande = if px > 20 { SHGFI_LARGEICON } else { SHGFI_SMALLICON };
        SHGetFileInfoW(PCWSTR(pidl as *const u16), Default::default(), Some(&mut fi), size_of::<SHFILEINFOW>() as u32, SHGFI_PIDL | SHGFI_ICON | grande);
        windows::Win32::System::Com::CoTaskMemFree(Some(pidl as *const _));
        if fi.hIcon.is_invalid() { return None; }
        let p = Pix::de_hicon(fi.hIcon, if px > 20 { 32 } else { 16 });
        let _ = DestroyIcon(fi.hIcon);
        p
    }
}

const PARGB: i32 = 0x000E200B;

#[derive(Clone, Copy, PartialEq)]
pub enum Al { Izq, Cen, Der }

pub struct G { gp: *mut GpGraphics, bmp: *mut GpBitmap, pub s: f32, bits: *mut u32, tam: (i32, i32) }

thread_local! {
    // crear una fuente cuesta más que dibujar con ella
    static FUENTES: std::cell::RefCell<std::collections::HashMap<(u32, bool, u8), usize>> = Default::default();
}

impl G {
    /// Dibuja sobre píxeles premultiplicados conservando la transparencia.
    pub fn en_memoria(bits: *mut u32, w: i32, h: i32, s: f32) -> G {
        unsafe {
            let mut bmp = null_mut();
            GdipCreateBitmapFromScan0(w, h, w * 4, PARGB, Some(bits as *const u8), &mut bmp);
            let mut gp = null_mut();
            GdipGetImageGraphicsContext(bmp as *mut GpImage, &mut gp);
            GdipSetSmoothingMode(gp, SmoothingModeAntiAlias);
            GdipSetTextRenderingHint(gp, TextRenderingHintAntiAliasGridFit);
            GdipSetPixelOffsetMode(gp, PixelOffsetModeHalf);
            GdipScaleWorldTransform(gp, s, s, MatrixOrderPrepend);
            G { gp, bmp, s, bits, tam: (w, h) }
        }
    }
    /// Los píxeles de destino, para lo que se dibuja a mano: (puntero, ancho, alto).
    pub fn lienzo(&self) -> (*mut u32, i32, i32) { unsafe { GdipFlush(self.gp, FlushIntentionSync); } (self.bits, self.tam.0, self.tam.1) }
    fn solido(&self, c: u32, f: impl FnOnce(*mut GpBrush)) {
        unsafe {
            let mut b: *mut GpSolidFill = null_mut();
            GdipCreateSolidFill(color(c), &mut b);
            f(b as *mut GpBrush);
            GdipDeleteBrush(b as *mut GpBrush);
        }
    }
    fn lineal(&self, a: R, c1: u32, c2: u32, vertical: bool, f: impl FnOnce(*mut GpBrush)) {
        unsafe {
            // un píxel de margen evita la costura del degradado en los bordes
            let p1 = PointF { X: a.x - 1.0, Y: a.y - 1.0 };
            let p2 = if vertical { PointF { X: a.x - 1.0, Y: a.y + a.h + 1.0 } } else { PointF { X: a.x + a.w + 1.0, Y: a.y - 1.0 } };
            let mut b: *mut GpLineGradient = null_mut();
            let q = |c: u32| crate::tema::relleno(c).unwrap_or_else(|| color(c));
            GdipCreateLineBrush(&p1, &p2, q(c1), q(c2), WrapModeTileFlipXY, &mut b);
            f(b as *mut GpBrush);
            GdipDeleteBrush(b as *mut GpBrush);
        }
    }
    fn ruta(&self, a: R, rad: f32, f: impl FnOnce(*mut GpPath)) {
        unsafe {
            let mut p = null_mut();
            GdipCreatePath(FillModeAlternate, &mut p);
            let d = (rad * 2.0 * crate::partes::rige().esquinas).min(a.w).min(a.h).max(0.1);
            GdipAddPathArc(p, a.x, a.y, d, d, 180.0, 90.0);
            GdipAddPathArc(p, a.x + a.w - d, a.y, d, d, 270.0, 90.0);
            GdipAddPathArc(p, a.x + a.w - d, a.y + a.h - d, d, d, 0.0, 90.0);
            GdipAddPathArc(p, a.x, a.y + a.h - d, d, d, 90.0, 90.0);
            GdipClosePathFigure(p);
            f(p);
            GdipDeletePath(p);
        }
    }
    fn pluma(&self, c: u32, g: f32, f: impl FnOnce(*mut GpPen)) {
        unsafe {
            let mut p = null_mut();
            GdipCreatePen1(color(c), g, UnitWorld, &mut p);
            GdipSetPenStartCap(p, LineCapRound);
            GdipSetPenEndCap(p, LineCapRound);
            f(p);
            GdipDeletePen(p);
        }
    }
    pub fn rect(&self, a: R, c: u32) {
        self.solido(c, |b| unsafe { GdipFillRectangle(self.gp, b, a.x, a.y, a.w, a.h); });
    }
    pub fn grad(&self, a: R, c1: u32, c2: u32) {
        self.lineal(a, c1, c2, true, |b| unsafe { GdipFillRectangle(self.gp, b, a.x, a.y, a.w, a.h); });
    }
    pub fn grad_h(&self, a: R, c1: u32, c2: u32) {
        self.lineal(a, c1, c2, false, |b| unsafe { GdipFillRectangle(self.gp, b, a.x, a.y, a.w, a.h); });
    }
    pub fn redondo(&self, a: R, rad: f32, c1: u32, c2: u32) {
        self.lineal(a, c1, c2, true, |b| self.ruta(a, rad, |p| unsafe { GdipFillPath(self.gp, b, p); }));
    }
    pub fn borde(&self, a: R, rad: f32, c: u32) {
        let a = r(a.x + 0.5, a.y + 0.5, a.w - 1.0, a.h - 1.0);
        self.pluma(c, 1.0, |pl| self.ruta(a, rad, |p| unsafe { GdipDrawPath(self.gp, pl, p); }));
    }
    pub fn elipse(&self, a: R, c1: u32, c2: u32) {
        self.lineal(a, c1, c2, true, |b| unsafe { GdipFillEllipse(self.gp, b, a.x, a.y, a.w, a.h); });
    }
    pub fn aro(&self, a: R, c: u32, g: f32) {
        self.pluma(c, g, |p| unsafe { GdipDrawEllipse(self.gp, p, a.x, a.y, a.w, a.h); });
    }
    pub fn linea(&self, x1: f32, y1: f32, x2: f32, y2: f32, c: u32, g: f32) {
        self.pluma(c, g, |p| unsafe { GdipDrawLine(self.gp, p, x1, y1, x2, y2); });
    }
    pub fn curva(&self, p: [f32; 8], c: u32, g: f32) {
        self.pluma(c, g, |pl| unsafe { GdipDrawBezier(self.gp, pl, p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7]); });
    }
    /// Una línea continua por varios puntos, con las esquinas redondeadas.
    pub fn trazo(&self, pts: &[(f32, f32)], c: u32, g: f32) {
        let v: Vec<PointF> = pts.iter().map(|p| PointF { X: p.0, Y: p.1 }).collect();
        self.pluma(c, g, |p| unsafe { GdipSetPenLineJoin(p, LineJoinRound); GdipDrawLines(self.gp, p, v.as_ptr(), v.len() as i32); });
    }
    pub fn poligono(&self, pts: &[(f32, f32)], c: u32) {
        let v: Vec<PointF> = pts.iter().map(|p| PointF { X: p.0, Y: p.1 }).collect();
        self.solido(c, |b| unsafe { GdipFillPolygon(self.gp, b, v.as_ptr(), v.len() as i32, FillModeAlternate); });
    }
    pub fn recorte(&self, a: Option<R>) {
        unsafe {
            match a {
                Some(a) => { GdipSetClipRect(self.gp, a.x, a.y, a.w, a.h, CombineModeReplace); }
                None => { GdipResetClip(self.gp); }
            }
        }
    }
    fn fuente(&self, tam: f32, negrita: bool, f: impl FnOnce(*mut GpFont)) {
        let q = crate::partes::rige();
        let tam = tam * q.tam;
        let p = FUENTES.with(|m| *m.borrow_mut().entry((tam.to_bits(), negrita, q.letra)).or_insert_with(|| unsafe {
            let mut fam = null_mut();
            let n = crate::sistema::ws(crate::partes::LETRAS[q.letra as usize % crate::partes::LETRAS.len()]);
            if GdipCreateFontFamilyFromName(PCWSTR(n.as_ptr()), null_mut(), &mut fam) != Status(0) { GdipGetGenericFontFamilySansSerif(&mut fam); }
            let mut fu = null_mut();
            GdipCreateFont(fam, tam, if negrita { 1 } else { 0 }, UnitWorld, &mut fu);
            GdipDeleteFontFamily(fam);
            fu as usize
        }));
        f(p as *mut GpFont);
    }
    /// Letra de ancho fijo, para el bloc de notas: no depende de la letra elegida para la parte.
    fn fuente_fija(&self, tam: f32, f: impl FnOnce(*mut GpFont, *mut GpStringFormat)) {
        thread_local! { static FORMATO: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }
        let p = FUENTES.with(|m| *m.borrow_mut().entry((tam.to_bits(), false, 255)).or_insert_with(|| unsafe {
            let mut fam = null_mut();
            let n = crate::sistema::ws("Consolas");
            if GdipCreateFontFamilyFromName(PCWSTR(n.as_ptr()), null_mut(), &mut fam) != Status(0) { GdipGetGenericFontFamilyMonospace(&mut fam); }
            let mut fu = null_mut();
            GdipCreateFont(fam, tam, 0, UnitWorld, &mut fu);
            GdipDeleteFontFamily(fam);
            fu as usize
        }));
        if FORMATO.get() == 0 {
            unsafe {
                // el formato tipográfico no agrega márgenes: cada letra avanza lo mismo
                let (mut base, mut f) = (null_mut(), null_mut());
                GdipStringFormatGetGenericTypographic(&mut base);
                GdipCloneStringFormat(base, &mut f);
                GdipSetStringFormatFlags(f, 0x4 | 0x800 | 0x1000 | 0x4000);
                FORMATO.set(f as usize);
            }
        }
        f(p as *mut GpFont, FORMATO.get() as *mut GpStringFormat);
    }
    /// Escribe desde la esquina `x`, `y`, sin recortar ni ajustar.
    pub fn texto_fijo(&self, t: &str, x: f32, y: f32, tam: f32, c: u32) {
        let u: Vec<u16> = t.encode_utf16().collect();
        self.fuente_fija(tam, |fu, f| self.solido(c, |b| unsafe {
            let q = RectF { X: x, Y: y, Width: 0.0, Height: 0.0 };
            GdipDrawString(self.gp, PCWSTR(u.as_ptr()), u.len() as i32, fu, &q, f, b);
        }));
    }
    /// Lo que avanza cada letra de ancho fijo.
    pub fn paso_fijo(&self, tam: f32) -> f32 {
        let u: Vec<u16> = "0000000000000000".encode_utf16().collect();
        let mut q = RectF::default();
        self.fuente_fija(tam, |fu, f| unsafe {
            let z = RectF { X: 0.0, Y: 0.0, Width: 0.0, Height: 0.0 };
            GdipMeasureString(self.gp, PCWSTR(u.as_ptr()), u.len() as i32, fu, &z, f, &mut q, null_mut(), null_mut());
        });
        q.Width / 16.0
    }
    /// Letra pedida por su nombre: las pieles de otros reproductores traen la suya. `estilo`: 1 negrita, 2 cursiva,
    /// 4 subrayada. Si la letra no está en el equipo, sale una sin adornos.
    fn fuente_de(&self, letra: &str, tam: f32, estilo: i32, f: impl FnOnce(*mut GpFont, *mut GpStringFormat)) {
        thread_local! {
            static LETRAS: std::cell::RefCell<std::collections::HashMap<(String, u32, i32), usize>> = Default::default();
            static FORMATO: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
        }
        let p = LETRAS.with(|m| *m.borrow_mut().entry((letra.to_lowercase(), tam.to_bits(), estilo)).or_insert_with(|| unsafe {
            let mut fam = null_mut();
            let n = crate::sistema::ws(letra);
            if GdipCreateFontFamilyFromName(PCWSTR(n.as_ptr()), null_mut(), &mut fam) != Status(0) { GdipGetGenericFontFamilySansSerif(&mut fam); }
            let mut fu = null_mut();
            // no todas las letras traen negrita o cursiva
            if GdipCreateFont(fam, tam, estilo, UnitWorld, &mut fu) != Status(0) { GdipCreateFont(fam, tam, 0, UnitWorld, &mut fu); }
            GdipDeleteFontFamily(fam);
            fu as usize
        }));
        if FORMATO.get() == 0 {
            unsafe {
                let (mut base, mut f) = (null_mut(), null_mut());
                GdipStringFormatGetGenericTypographic(&mut base);
                GdipCloneStringFormat(base, &mut f);
                GdipSetStringFormatFlags(f, 0x800 | 0x1000 | 0x4000);
                FORMATO.set(f as usize);
            }
        }
        if p != 0 { f(p as *mut GpFont, FORMATO.get() as *mut GpStringFormat); }
    }
    /// Escribe con esa letra desde la esquina `x`, `y`, sin recortar ni ajustar.
    pub fn texto_de(&self, t: &str, x: f32, y: f32, letra: &str, tam: f32, estilo: i32, c: u32) {
        let u: Vec<u16> = t.encode_utf16().collect();
        self.fuente_de(letra, tam, estilo, |fu, f| self.solido(c, |b| unsafe {
            let q = RectF { X: x, Y: y, Width: 0.0, Height: 0.0 };
            GdipDrawString(self.gp, PCWSTR(u.as_ptr()), u.len() as i32, fu, &q, f, b);
        }));
    }
    /// Cuánto mide de ancho un texto con esa letra.
    pub fn ancho_de(&self, t: &str, letra: &str, tam: f32, estilo: i32) -> f32 {
        let u: Vec<u16> = t.encode_utf16().collect();
        let mut q = RectF::default();
        self.fuente_de(letra, tam, estilo, |fu, f| unsafe {
            let z = RectF { X: 0.0, Y: 0.0, Width: 0.0, Height: 0.0 };
            GdipMeasureString(self.gp, PCWSTR(u.as_ptr()), u.len() as i32, fu, &z, f, &mut q, null_mut(), null_mut());
        });
        q.Width
    }
    /// Texto con sombra suave: se lee sobre cualquier fondo transparente.
    pub fn texto_v(&self, t: &str, a: R, tam: f32, c: u32, negrita: bool, al: Al) {
        if crate::tema::piel() == crate::tema::Piel::Vidrio { self.texto(t, r(a.x, a.y + 1.0, a.w, a.h), tam, 0x8C000814, negrita, al); }
        self.texto(t, a, tam, c, negrita, al);
    }
    /// Halo de luz que se apaga hacia los bordes.
    pub fn halo(&self, a: R, c: u32) {
        unsafe {
            let c = color(c);
            let mut p = null_mut();
            GdipCreatePath(FillModeAlternate, &mut p);
            GdipAddPathEllipse(p, a.x, a.y, a.w, a.h);
            let mut b = null_mut();
            GdipCreatePathGradientFromPath(p, &mut b);
            GdipSetPathGradientCenterColor(b, c);
            let (z, mut n) = (c & 0x00FF_FFFF, 1);
            GdipSetPathGradientSurroundColorsWithCount(b, &z, &mut n);
            GdipFillPath(self.gp, b as *mut GpBrush, p);
            GdipDeleteBrush(b as *mut GpBrush);
            GdipDeletePath(p);
        }
    }
    /// Texto de una línea, centrado en vertical y con puntos suspensivos.
    pub fn texto(&self, t: &str, a: R, tam: f32, c: u32, negrita: bool, al: Al) {
        let u: Vec<u16> = t.encode_utf16().chain([0]).collect();
        let tenue = crate::tema::tinta(c);
        if tenue != c { return crate::tema::con_piel(crate::tema::Piel::Vidrio, || self.texto(t, a, tam, tenue, negrita, al)); }
        self.fuente(tam, negrita, |fu| self.solido(c, |b| unsafe {
            let mut f = null_mut();
            GdipCreateStringFormat(0x1000, 0, &mut f); // sin salto de línea
            GdipSetStringFormatAlign(f, match al { Al::Izq => StringAlignmentNear, Al::Cen => StringAlignmentCenter, Al::Der => StringAlignmentFar });
            GdipSetStringFormatLineAlign(f, StringAlignmentCenter);
            GdipSetStringFormatTrimming(f, StringTrimmingEllipsisCharacter);
            let q = RectF { X: a.x, Y: a.y, Width: a.w, Height: a.h };
            GdipDrawString(self.gp, PCWSTR(u.as_ptr()), u.len() as i32 - 1, fu, &q, f, b);
            GdipDeleteStringFormat(f);
        }));
    }
    /// Reparte un texto en líneas que quepan en `w`.
    pub fn lineas(&self, t: &str, w: f32, tam: f32, max: usize) -> Vec<String> {
        let mut v: Vec<String> = vec![String::new()];
        for p in t.split_whitespace() {
            let u = v.last().unwrap();
            let j = if u.is_empty() { p.to_string() } else { format!("{u} {p}") };
            if u.is_empty() || self.ancho(&j, tam, false) <= w { *v.last_mut().unwrap() = j; } else if v.len() < max { v.push(p.into()); } else { v.last_mut().unwrap().push('…'); break; }
        }
        v
    }
    pub fn ancho(&self, t: &str, tam: f32, negrita: bool) -> f32 {
        let u: Vec<u16> = t.encode_utf16().chain([0]).collect();
        let mut q = RectF::default();
        self.fuente(tam, negrita, |fu| unsafe {
            let z = RectF { X: 0.0, Y: 0.0, Width: 4000.0, Height: 200.0 };
            GdipMeasureString(self.gp, PCWSTR(u.as_ptr()), u.len() as i32 - 1, fu, &z, null(), &mut q, null_mut(), null_mut());
        });
        q.Width
    }
    pub fn imagen(&self, i: &Pix, a: R) {
        unsafe {
            let mut b = null_mut();
            GdipCreateBitmapFromScan0(i.w, i.h, i.w * 4, PARGB, Some(i.d.as_ptr() as *const u8), &mut b);
            let igual = ((a.w * self.s) - i.w as f32).abs() < 1.0;
            GdipSetInterpolationMode(self.gp, if igual { InterpolationModeNearestNeighbor } else { InterpolationModeHighQualityBicubic });
            // alineado al píxel para que no salga borroso
            let q = |v: f32| (v * self.s).round() / self.s;
            GdipDrawImageRect(self.gp, b as *mut GpImage, q(a.x), q(a.y), a.w, a.h);
            GdipDisposeImage(b as *mut GpImage);
        }
    }
    /// Dibuja `f` sin salirse de `a`, ni del recorte que ya hubiera.
    pub fn recortado(&self, a: R, f: impl FnOnce(&G)) {
        unsafe { let mut e = 0u32; GdipSaveGraphics(self.gp, &mut e); GdipSetClipRect(self.gp, a.x, a.y, a.w, a.h, CombineModeIntersect); f(self); GdipRestoreGraphics(self.gp, e); }
    }
    /// Dibuja `f` girado `grados` en torno a un punto.
    pub fn girar(&self, cx: f32, cy: f32, grados: f32, f: impl FnOnce(&G)) {
        unsafe {
            let mut e = 0u32;
            GdipSaveGraphics(self.gp, &mut e);
            GdipTranslateWorldTransform(self.gp, cx, cy, MatrixOrderPrepend);
            GdipRotateWorldTransform(self.gp, grados, MatrixOrderPrepend);
            GdipTranslateWorldTransform(self.gp, -cx, -cy, MatrixOrderPrepend);
            f(self);
            GdipRestoreGraphics(self.gp, e);
        }
    }
    /// Dibuja `f` corrido de lugar.
    #[cfg(feature = "volcar")]
    pub fn mover(&self, dx: f32, dy: f32, f: impl FnOnce(&G)) {
        unsafe { let mut e = 0u32; GdipSaveGraphics(self.gp, &mut e); GdipTranslateWorldTransform(self.gp, dx, dy, MatrixOrderPrepend); f(self); GdipRestoreGraphics(self.gp, e); }
    }
    /// Reflejo de vidrio que sigue al mouse dentro de `a`.
    pub fn reflejo(&self, a: R, x: f32, y: f32, d: f32) {
        self.recorte(Some(a));
        self.halo(r(x - d, y - d * 0.7, d * 2.0, d * 1.4), 0x30FFFFFF);
        self.halo(r(x - d * 0.45, y - d * 0.3, d * 0.9, d * 0.6), 0x34DFF4FF);
        self.recorte(None);
    }
    /// Destello que cruza `a`; `t` va de 0 a 1.
    pub fn destello(&self, a: R, t: f32) {
        self.recorte(Some(a));
        let x = a.x - 60.0 + (a.w + 120.0) * t;
        let k = (1.0 - t).min(0.35) / 0.35;
        self.halo(r(x - 55.0, a.y - a.h * 0.8, 110.0, a.h * 2.6), ((0xD0 as f32 * k) as u32) << 24 | 0xFFFFFF);
        self.recorte(None);
    }
    /// Sin alinear al píxel: para cosas en movimiento o tamaños libres.
    pub fn imagen_libre(&self, i: &Pix, a: R) {
        unsafe {
            let mut b = null_mut();
            GdipCreateBitmapFromScan0(i.w, i.h, i.w * 4, PARGB, Some(i.d.as_ptr() as *const u8), &mut b);
            let igual = (a.w - i.w as f32).abs() < 0.5;
            GdipSetInterpolationMode(self.gp, if igual { InterpolationModeBilinear } else { InterpolationModeHighQualityBicubic });
            GdipDrawImageRect(self.gp, b as *mut GpImage, a.x, a.y, a.w, a.h);
            GdipDisposeImage(b as *mut GpImage);
        }
    }
    /// Dibuja un trozo de la imagen (en sus píxeles). `duro` muestra cada píxel como un cuadro.
    pub fn parte(&self, i: &Pix, o: R, a: R, duro: bool) {
        unsafe {
            let mut b = null_mut();
            GdipCreateBitmapFromScan0(i.w, i.h, i.w * 4, PARGB, Some(i.d.as_ptr() as *const u8), &mut b);
            let igual = (a.w * self.s - o.w).abs() < 1.0;
            GdipSetInterpolationMode(self.gp, if igual || duro { InterpolationModeNearestNeighbor } else { InterpolationModeHighQualityBilinear });
            GdipDrawImageRectRect(self.gp, b as *mut GpImage, a.x, a.y, a.w, a.h, o.x, o.y, o.w, o.h, UnitPixel, null(), 0, null_mut());
            GdipDisposeImage(b as *mut GpImage);
        }
    }
    /// Encaja la imagen dentro de `a` sin deformarla; nunca la agranda.
    /// Dónde queda una imagen al encajarla en `a`: centrada, entera y sin agrandarla.
    pub fn encaje(&self, i: &Pix, a: R) -> R {
        let (w, h) = (i.w as f32 / self.s, i.h as f32 / self.s);
        let k = (a.w / w).min(a.h / h).min(1.0);
        r(a.x + (a.w - w * k) / 2.0, a.y + (a.h - h * k) / 2.0, w * k, h * k)
    }
    pub fn encajar(&self, i: &Pix, a: R) -> R { let d = self.encaje(i, a); self.imagen(i, d); d }
    /// Emblema propio de Inicio: una esfera con unos cuernos largos.
    pub fn emblema(&self, cx: f32, cy: f32, d: f32, activo: bool) {
        if crate::diseno::colina() { crate::tema::crudo(|| crate::diseno::emblema(self, cx, cy, d)); return; }
        let a = r(cx - d / 2.0, cy - d / 2.0, d, d);
        let (c1, c2) = if activo { (0xFFB6DDF5, 0xFF2F7FB5) } else { (0xFF8DBBDD, 0xFF23557F) };
        self.elipse(a, c1, c2);
        self.elipse(r(a.x + d * 0.14, a.y + d * 0.04, d * 0.72, d * 0.42), 0xB0FFFFFF, 0x10FFFFFF);
        self.aro(a, 0xC0102A44, 1.0);
        let k = d / 24.0;
        for l in [-1.0f32, 1.0] {
            let x = |v: f32| cx + l * v * k;
            let y = |v: f32| cy + v * k;
            self.curva([x(1.2), y(1.0), x(6.0), y(2.0), x(8.6), y(-1.0), x(8.2), y(-5.0)], 0xFFFFFFFF, 1.9 * k);
        }
        self.poligono(&[(cx - 3.0 * k, cy), (cx + 3.0 * k, cy), (cx + 1.5 * k, cy + 7.0 * k), (cx - 1.5 * k, cy + 7.0 * k)], 0xFFFFFFFF);
    }
}
/// Dibujo guardado para no repetirlo: halos y degradados grandes son lo más lento de cada cuadro.
#[derive(Default)]
pub struct Guardado { clave: String, tam: (i32, i32), d: Vec<u32> }
impl G {
    /// Pone lo guardado en todo el lienzo; si `clave` o el tamaño cambiaron, antes lo dibuja con `f`.
    pub fn guardado(&self, c: &std::cell::RefCell<Guardado>, clave: String, f: impl FnOnce(&G)) {
        let (bits, w, h) = self.lienzo();
        let mut c = c.borrow_mut();
        if c.clave != clave || c.tam != (w, h) {
            c.tam = (w, h);
            c.clave = clave;
            c.d.clear();
            c.d.resize((w * h) as usize, 0);
            f(&G::en_memoria(c.d.as_mut_ptr(), w, h, self.s));
        }
        unsafe { std::slice::from_raw_parts_mut(bits, c.d.len()).copy_from_slice(&c.d); }
    }
}
pub fn clave_fondo() -> String { format!("{}|{}", crate::tema::version(), crate::sistema::nivel()) }
impl Drop for G { fn drop(&mut self) { unsafe { GdipDeleteGraphics(self.gp); GdipDisposeImage(self.bmp as *mut GpImage); } } }

/// Atiende WM_PAINT con doble búfer y transparencia. `f` recibe el tamaño en unidades lógicas.
pub fn pintar(hwnd: HWND, s: f32, f: impl FnOnce(&G, f32, f32)) {
    unsafe {
        #[cfg(feature = "volcar")]
        let reloj = std::time::Instant::now();
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        let (w, h) = (rc.right, rc.bottom);
        if w > 0 && h > 0 {
            if let Some((m, b, bits)) = dib(w, h) {
                let v = SelectObject(m, b.into());
                crate::partes::vestir(hwnd, || { let g = G::en_memoria(bits, w, h, s); f(&g, w as f32 / s, h as f32 / s); });
                #[cfg(feature = "volcar")]
                {
                    let mut c = [0u16; 64];
                    let n = GetClassNameW(hwnd, &mut c) as usize;
                    let d = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
                    let _ = std::fs::write(format!("Z:\\tmp\\volcado\\{}_{w}x{h}.bgra", String::from_utf16_lossy(&c[..n])), d);
                }
                let _ = BitBlt(hdc, 0, 0, w, h, Some(m), 0, 0, SRCCOPY);
                SelectObject(m, v);
                let _ = DeleteObject(b.into());
                let _ = DeleteDC(m);
            }
        }
        let _ = EndPaint(hwnd, &ps);
        #[cfg(feature = "volcar")]
        { let mut c = [0u16; 64]; let n = GetClassNameW(hwnd, &mut c) as usize; crate::transicion::traza(&format!("P {} {}", String::from_utf16_lossy(&c[..n]), reloj.elapsed().as_micros())); }
    }
}

/// Guarda una imagen opaca como JPEG de buena calidad.
pub fn guardar_jpg(i: &Pix, ruta: &std::path::Path) -> bool {
    unsafe {
        let mut b = null_mut();
        // 32 bits sin transparencia
        GdipCreateBitmapFromScan0(i.w, i.h, i.w * 4, 0x0002_2009, Some(i.d.as_ptr() as *const u8), &mut b);
        if b.is_null() { return false; }
        let jpeg = GUID::from_u128(0x557cf401_1a04_11d3_9a73_0000f81ef32e);
        let calidad = 93u32;
        let p = EncoderParameters { Count: 1, Parameter: [EncoderParameter { Guid: GUID::from_u128(0x1d5be4b5_fa4a_452d_9cdd_5db35105e7eb), NumberOfValues: 1, Type: 4, Value: &calidad as *const _ as *mut _ }] };
        let r = crate::sistema::ws(&ruta.to_string_lossy());
        let ok = GdipSaveImageToFile(b as *mut GpImage, PCWSTR(r.as_ptr()), &jpeg, &p).0 == 0;
        GdipDisposeImage(b as *mut GpImage);
        ok
    }
}

/// El paisaje Longhorn, dibujado al tamaño pedido.
pub fn pix_fondo(w: i32, h: i32) -> Pix {
    let mut px = vec![0xFF00_0000u32; (w * h) as usize];
    {
        let g = G::en_memoria(px.as_mut_ptr(), w, h, h as f32 / 900.0);
        let an = w as f32 / g.s;
        g.grad(r(0.0, 0.0, an, 560.0), 0xFF16335A, 0xFF9CC7E0);
        g.grad(r(0.0, 559.0, an, 342.0), 0xFF9CC7E0, 0xFF2C5F72);
        // cintas de luz
        for i in 0..26 {
            let t = i as f32;
            g.curva([-60.0, 640.0 - t * 9.0, an * 0.3, 380.0 + t * 13.0, an * 0.62, 760.0 - t * 15.0, an + 60.0, 330.0 + t * 7.0], 0x12FFFFFF, 26.0 - t * 0.8);
        }
        // lomas
        for (k, c) in [(0.0f32, 0xFF4E8A78u32), (1.0, 0xFF356E5C), (2.0, 0xFF1F4F46)] {
            let mut p = vec![(0.0, 900.0)];
            for i in 0..=80 {
                let x = i as f32 / 80.0;
                let y = 690.0 + k * 62.0 + (x * (3.1 + k) + k * 1.9).sin() * (46.0 - k * 6.0);
                p.push((x * an, y));
            }
            p.push((an, 900.0));
            g.poligono(&p, c);
        }
    }

    Pix { w, h, d: px }
}
/// Fondo de escritorio original, generado por código, guardado como BMP.
pub fn fondo(ruta: &std::path::Path, w: i32, h: i32) -> std::io::Result<()> {
    unsafe {
        let bi = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: h, biPlanes: 1, biBitCount: 32, ..Default::default() };
        let px = pix_fondo(w, h).d;
        let n = (w * h * 4) as usize;
        let mut o = Vec::with_capacity(54 + n);
        o.extend_from_slice(b"BM");
        o.extend_from_slice(&((54 + n) as u32).to_le_bytes());
        o.extend_from_slice(&[0; 4]);
        o.extend_from_slice(&54u32.to_le_bytes());
        o.extend_from_slice(std::slice::from_raw_parts(&bi as *const _ as *const u8, 40));
        // el formato BMP guarda las filas de abajo hacia arriba
        for f in px.chunks((w as usize).max(1)).rev() { o.extend_from_slice(std::slice::from_raw_parts(f.as_ptr() as *const u8, f.len() * 4)); }
        std::fs::write(ruta, o)
    }
}
