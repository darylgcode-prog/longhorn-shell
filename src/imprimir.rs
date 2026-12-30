//! Imprimir texto simple: hojas con margen, el nombre del documento arriba y el número de página abajo.
//! La impresora, el papel, las copias y las páginas se eligen en la ventana de Windows.
use crate::{bloc::{ancho_c, renglones}, sistema::*};
use std::sync::Mutex;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::Xps::*;
use windows::Win32::UI::Controls::Dialogs::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Terminó: cuántas páginas salieron, o 0 si la impresora falló.
pub const WM_IMPRESO: u32 = WM_USER + 52;
const MARGEN_MM: f32 = 18.0;
pub enum Salio { /** sigue aparte; al terminar llega `WM_IMPRESO` */ Va, Cancelado, Fallo(&'static str) }
type Lineas = Vec<Vec<char>>;

static HILO: Mutex<Option<std::thread::JoinHandle<()>>> = Mutex::new(None);
/// La impresora y el papel que se eligieron la última vez, mientras el programa siga abierto.
static ELEGIDA: Mutex<(isize, isize)> = Mutex::new((0, 0));

/// Las medidas de una hoja, en puntos de la impresora.
struct Hoja { x: i32, y: i32, w: i32, h: i32, /** alto de la cabecera y del pie */ franja: i32, cw: i32, ch: i32, letra: HFONT, chica: HFONT }
impl Hoja {
    unsafe fn de(dc: HDC, pt: f32) -> Option<Hoja> {
        let d = |i| GetDeviceCaps(Some(dc), i);
        let (px, py) = (d(LOGPIXELSX), d(LOGPIXELSY));
        // el margen se cuenta desde el borde del papel, y hay una orilla donde la impresora no llega
        let m = |ppp: i32, orilla: i32| ((MARGEN_MM / 25.4 * ppp as f32) as i32 - orilla).max(0);
        let (x, y) = (m(px, d(PHYSICALOFFSETX)), m(py, d(PHYSICALOFFSETY)));
        let der = m(px, d(PHYSICALWIDTH) - d(PHYSICALOFFSETX) - d(HORZRES));
        let aba = m(py, d(PHYSICALHEIGHT) - d(PHYSICALOFFSETY) - d(VERTRES));
        let f = |pt: f32, n: PCWSTR| CreateFontW(-(pt * py as f32 / 72.0).round() as i32, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, DEFAULT_QUALITY, 0, n);
        let (letra, chica) = (f(pt, w!("Consolas")), f(9.0, w!("Segoe UI")));
        let antes = SelectObject(dc, letra.into());
        let mut t = TEXTMETRICW::default();
        let bien = GetTextMetricsW(dc, &mut t).as_bool();
        SelectObject(dc, antes);
        let franja = (py as f32 * 0.32) as i32;
        let o = Hoja { x, y, w: d(HORZRES) - x - der, h: d(VERTRES) - y - aba, franja, cw: t.tmAveCharWidth, ch: t.tmHeight + t.tmExternalLeading, letra, chica };
        (bien && o.cw > 0 && o.ch > 0 && o.w > o.cw * 8 && o.h > o.franja * 2 + o.ch).then_some(o)
    }
    fn columnas(&self) -> usize { (self.w / self.cw).max(8) as usize }
    fn por_hoja(&self) -> usize { ((self.h - self.franja * 2) / self.ch).max(1) as usize }
}
impl Drop for Hoja { fn drop(&mut self) { unsafe { let _ = DeleteObject(self.letra.into()); let _ = DeleteObject(self.chica.into()); } } }

/// Un renglón listo para mandarlo: sus letras y cuánto avanza cada una, en casillas.
fn renglon(l: &[char]) -> (Vec<u16>, Vec<i32>) {
    let (mut t, mut a, mut v) = (vec![], vec![], 0);
    for &c in l {
        let n = ancho_c(c, v);
        v += n;
        let mut b = [0u16; 2];
        let u = (if c.is_control() { ' ' } else { c }).encode_utf16(&mut b);
        t.extend_from_slice(u);
        a.push(n as i32);
        // un emoji son dos unidades: la segunda no avanza
        a.resize(t.len(), 0);
    }
    (t, a)
}
/// Las hojas que hay que imprimir de `total`: todas, o de la `de` a la `a` contando desde 1.
fn tramo(total: usize, pedidas: Option<(u16, u16)>) -> std::ops::Range<usize> {
    let Some((de, a)) = pedidas else { return 0..total };
    let (de, a) = (de.min(a).max(1) as usize, de.max(a) as usize);
    (de - 1).min(total)..a.min(total)
}

/// Pregunta en qué impresora y manda el texto. `elegido`: lo que esté marcado, si hay algo.
pub fn texto(h: HWND, nombre: &str, todo: Lineas, elegido: Option<Lineas>, pt: f32) -> Salio {
    if HILO.lock().unwrap().as_ref().is_some_and(|x| !x.is_finished()) { return Salio::Fallo("Espera a que termine la impresión anterior."); }
    unsafe {
        #[allow(unused_mut)]
        let mut salida: Option<Vec<u16>> = None;
        // en las pruebas va a un archivo PDF y no a una impresora de verdad
        #[cfg(feature = "volcar")]
        if let Ok(p) = std::env::var("LH_IMPRIME_EN") { salida = Some(ws(&p)); }
        let (dc, paginas, solo_elegido) = if salida.is_some() { (CreateDCW(w!("WINSPOOL"), w!("Microsoft Print to PDF"), None, None), None, false) } else {
            let ya = *ELEGIDA.lock().unwrap();
            let mut d = PRINTDLGW {
                lStructSize: size_of::<PRINTDLGW>() as u32, hwndOwner: h, hDevMode: HGLOBAL(ya.0 as *mut _), hDevNames: HGLOBAL(ya.1 as *mut _),
                Flags: PD_RETURNDC | PD_USEDEVMODECOPIESANDCOLLATE | PD_HIDEPRINTTOFILE | if elegido.is_none() { PD_NOSELECTION } else { PD_ALLPAGES },
                nFromPage: 1, nToPage: 1, nMinPage: 1, nMaxPage: 9999, nCopies: 1, ..Default::default()
            };
            let si = PrintDlgW(&mut d).as_bool();
            *ELEGIDA.lock().unwrap() = (d.hDevMode.0 as isize, d.hDevNames.0 as isize);
            if !si { return if CommDlgExtendedError().0 == 0 { Salio::Cancelado } else { Salio::Fallo("No encontré una impresora lista para usar.") }; }
            (d.hDC, (d.Flags & PD_PAGENUMS != PRINTDLGEX_FLAGS(0)).then_some((d.nFromPage, d.nToPage)), d.Flags & PD_SELECTION != PRINTDLGEX_FLAGS(0))
        };
        if dc.is_invalid() { return Salio::Fallo("No pude hablar con la impresora."); }
        let Some(hoja) = Hoja::de(dc, pt) else { let _ = DeleteDC(dc); return Salio::Fallo("El papel elegido es muy chico para el texto."); };
        let l = if solo_elegido { elegido.unwrap_or(todo) } else { todo };
        let filas = renglones(&l, hoja.columnas());
        let total = filas.len().div_ceil(hoja.por_hoja());
        let cuales = tramo(total, paginas);
        if cuales.is_empty() { let _ = DeleteDC(dc); return Salio::Fallo("El documento no tiene esas páginas."); }
        let titulo = ws(nombre);
        let i = DOCINFOW { cbSize: size_of::<DOCINFOW>() as i32, lpszDocName: PCWSTR(titulo.as_ptr()), lpszOutput: salida.as_ref().map_or(PCWSTR::null(), |s| PCWSTR(s.as_ptr())), ..Default::default() };
        // empezar se hace aquí: la impresora a PDF pregunta dónde guardar, y esa ventana debe salir delante de esta
        if StartDocW(dc, &i) <= 0 {
            let e = GetLastError();
            let _ = DeleteDC(dc);
            return if e == ERROR_CANCELLED || e == ERROR_PRINT_CANCELLED { Salio::Cancelado } else { Salio::Fallo("La impresora no aceptó el documento.") };
        }
        let (hh, dd, nombre) = (h.0 as isize, dc.0 as isize, nombre.to_string());
        // `Hoja` lleva letras de Windows, que se pueden usar desde cualquier hilo
        let hoja = Enviable(hoja);
        *HILO.lock().unwrap() = Some(std::thread::spawn(move || {
            let hoja = hoja;
            let dc = HDC(dd as *mut _);
            let n = cuales.len();
            let bien = cuales.into_iter().all(|k| pagina(dc, &hoja.0, &l, &filas, &nombre, k, total));
            let bien = if bien { EndDoc(dc) > 0 } else { AbortDoc(dc); false };
            let _ = DeleteDC(dc);
            let _ = PostMessageW(Some(HWND(hh as *mut _)), WM_IMPRESO, WPARAM(if bien { n } else { 0 }), LPARAM(0));
        }));
        Salio::Va
    }
}
struct Enviable(Hoja);
unsafe impl Send for Enviable {}
/// Espera a que salga lo que se mandó: cerrar el programa antes lo dejaría por la mitad.
pub fn esperar() { let x = HILO.lock().unwrap().take(); if let Some(x) = x { let _ = x.join(); } }

unsafe fn pagina(dc: HDC, o: &Hoja, l: &Lineas, filas: &[(usize, usize, usize)], nombre: &str, k: usize, total: usize) -> bool {
    if StartPage(dc) <= 0 { return false; }
    // cada página empieza con las letras y colores de fábrica
    SetBkMode(dc, TRANSPARENT);
    SetTextColor(dc, COLORREF(0));
    let antes = SelectObject(dc, o.chica.into());
    let franja = |t: &str, y: i32, donde: DRAW_TEXT_FORMAT| {
        let mut u: Vec<u16> = t.encode_utf16().collect();
        let mut q = RECT { left: o.x, top: y, right: o.x + o.w, bottom: y + o.franja };
        DrawTextW(dc, &mut u, &mut q, DT_CENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS | donde);
    };
    franja(nombre, o.y, DT_TOP);
    franja(&format!("Página {} de {total}", k + 1), o.y + o.h - o.franja, DT_BOTTOM);
    SelectObject(dc, o.letra.into());
    let n = o.por_hoja();
    for (i, &(li, a, b)) in filas.iter().skip(k * n).take(n).enumerate() {
        let (t, casillas) = renglon(&l[li][a..b]);
        if t.is_empty() { continue; }
        let dx: Vec<i32> = casillas.iter().map(|c| c * o.cw).collect();
        let _ = ExtTextOutW(dc, o.x, o.y + o.franja + i as i32 * o.ch, ETO_OPTIONS(0), None, PCWSTR(t.as_ptr()), t.len() as u32, Some(dx.as_ptr()));
    }
    SelectObject(dc, antes);
    EndPage(dc) > 0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cada_letra_en_su_casilla() {
        let f = |t: &str| renglon(&t.chars().collect::<Vec<_>>());
        assert_eq!(f("año"), ("año".encode_utf16().collect(), vec![1, 1, 1]));
        // la tabulación llega hasta la próxima columna de cuatro, como en la pantalla
        assert_eq!(f("a\tb"), ("a b".encode_utf16().collect(), vec![1, 3, 1]));
        let (t, a) = f("x😀y");
        assert_eq!((t.len(), a), (4, vec![1, 2, 0, 1]));
        assert_eq!(f(""), (vec![], vec![]));
    }
    #[test]
    fn que_paginas_salen() {
        assert_eq!(tramo(5, None), 0..5);
        assert_eq!(tramo(5, Some((2, 3))), 1..3);
        assert_eq!(tramo(5, Some((3, 2))), 1..3);
        assert_eq!(tramo(5, Some((4, 99))), 3..5);
        assert!(tramo(5, Some((8, 9))).is_empty());
    }
}
