//! Animación al iniciar: unas cintas de luz se juntan en el emblema y aparece el nombre.
use crate::{gfx::*, sistema::*, sonidos, tema};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const W: f32 = 820.0;
const H: f32 = 380.0;
const DURA: f32 = 2.7;

pub fn mostrar() {
    if juego() { return; }
    clase(w!("LonghornArranque"), Some(wp));
    std::thread::spawn(|| unsafe { let _ = correr(); });
}
unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // un clic la salta
    if m == WM_LBUTTONDOWN { let _ = DestroyWindow(h); return LRESULT(0); }
    if m == WM_MOUSEACTIVATE { return LRESULT(MA_NOACTIVATE as isize); }
    DefWindowProcW(h, m, w, l)
}
fn suave(t: f32) -> f32 { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
/// Llega pasándose un poco y se acomoda.
fn rebote(t: f32) -> f32 { let t = t.clamp(0.0, 1.0) - 1.0; 1.0 + 2.2 * t * t * t + 1.2 * t * t }
fn alfa(c: u32, k: f32) -> u32 { ((c >> 24) as f32 * k.clamp(0.0, 1.0)) as u32 * 0x0100_0000 | c & 0xFF_FFFF }

fn cuadro(g: &G, t: f32) {
    let (cx, cy) = (W / 2.0, 150.0);
    let entra = suave(t / 0.5);
    let sale = 1.0 - suave((t - 2.15) / 0.55);
    let k = entra * sale;
    // placa de sombra para que se lea sobre cualquier fondo
    g.halo(r(cx - 400.0, cy - 175.0, 800.0, 400.0), alfa(0xC0031226, k));
    g.halo(r(cx - 230.0, cy - 150.0, 460.0, 300.0), alfa(0x702FA6F0, k * (0.6 + 0.4 * (t * 3.0).sin())));
    // cintas: entran desde los lados y se enrollan hacia el centro
    let a = suave(t / 1.15);
    for i in 0..22 {
        let f = i as f32;
        let fase = t * 1.5 + f * 0.13;
        let abre = 1.0 - a;
        let m = |s: f32| [cx + s * (390.0 * (1.0 - a * 0.35)), cy + 70.0 * (fase + s).sin() * (0.35 + abre), cx + s * 230.0, cy - 110.0 * (fase * 0.8 + s * 1.4).cos() * (0.3 + abre), cx + s * 110.0, cy + (90.0 - f * 5.0) * (fase * 1.1).sin() * (0.4 + abre * 0.6), cx, cy + (f - 11.0) * 3.4 * abre];
        let c = if i % 3 == 0 { 0x3030E0C8 } else if i % 3 == 1 { 0x305CC2FF } else { 0x26FFFFFF };
        let br = k * (1.0 - suave((t - 1.2) / 0.9) * 0.75);
        g.curva(m(-1.0), alfa(c, br), 7.0 - f * 0.22);
        g.curva(m(1.0), alfa(c, br), 7.0 - f * 0.22);
    }
    // las puntas de las cintas se disuelven
    let (b, w, a) = g.lienzo();
    for x in 0..w {
        let d = (x as f32 / g.s - cx).abs() / (W / 2.0);
        let q = ((1.0 - suave((d - 0.42) / 0.5)) * 256.0) as u32;
        if q >= 256 { continue; }
        for y in 0..a { let p = unsafe { &mut *b.add((y * w + x) as usize) }; *p = ((*p >> 8 & 0xFF00FF) * q & 0xFF00FF00) | ((*p & 0xFF00FF) * q >> 8 & 0xFF00FF); }
    }
    // emblema
    let e = rebote((t - 0.45) / 0.65);
    if t > 0.45 {
        let d = (104.0 * e * (1.0 + 0.10 * (1.0 - sale))).max(1.0);
        let br = suave((t - 0.45) / 0.25) * sale;
        let on = suave((t - 0.95) / 0.7);
        // onda que se abre al formarse
        if on > 0.0 && on < 1.0 { let q = 104.0 + on * 330.0; g.aro(r(cx - q / 2.0, cy - q / 2.0, q, q), alfa(0xB0BFEFFF, (1.0 - on) * k), 3.0 * (1.0 - on) + 0.6); }
        g.halo(r(cx - d, cy - d, d * 2.0, d * 2.0), alfa(0x90A8E4FF, br));
        g.emblema(cx, cy, d, true);
    }
    // nombre, con las letras juntándose
    let n = "Longhorn";
    let l = suave((t - 0.95) / 0.8);
    if l > 0.0 {
        let aire = 3.0 + (1.0 - l) * 12.0;
        let an: Vec<f32> = n.chars().map(|c| g.ancho(&c.to_string(), 40.0, false) * 0.74).collect();
        let tot: f32 = an.iter().sum::<f32>() + aire * 7.0;
        let mut x = cx - tot / 2.0;
        for (i, c) in n.chars().enumerate() {
            let br = suave((t - 0.95 - i as f32 * 0.05) / 0.5) * sale;
            // un destello recorre las letras
            let luz = (-(((t - 1.35) * 9.0 - i as f32) / 1.3).powi(2)).exp();
            let q = r(x - 20.0, 228.0, an[i] + 40.0, 60.0);
            if luz > 0.05 { g.halo(r(q.x, q.y - 4.0, q.w, q.h + 8.0), alfa(0xA0DFF6FF, luz * br)); }
            g.texto(&c.to_string(), r(q.x, q.y + 1.5, q.w, q.h), 40.0, alfa(0x90000814, br), false, Al::Cen);
            g.texto(&c.to_string(), q, 40.0, alfa(0xFFFFFFFF, br), false, Al::Cen);
            x += an[i] + aire;
        }
        let li = suave((t - 1.2) / 0.7);
        g.grad_h(r(cx - 170.0 * li, 294.0, 170.0 * li, 1.5), 0x00BFEFFF, alfa(0xC0BFEFFF, sale));
        g.grad_h(r(cx, 294.0, 170.0 * li, 1.5), alfa(0xC0BFEFFF, sale), 0x00BFEFFF);
    }
}
unsafe fn correr() -> Option<()> {
    let s = escala();
    let (w, a) = ((W * s) as i32, (H * s) as i32);
    let (sw, sa) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
    let (dc, bmp, bits) = dib(w, a)?;
    let v = SelectObject(dc, bmp.into());
    let h = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, w!("LonghornArranque"), None, WS_POPUP, (sw - w) / 2, (sa - a) / 2 - sa / 20, w, a, None, None, None, None).ok()?;
    let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
    sonidos::tocar(sonidos::S::Arranque);
    let ini = Instant::now();
    let _ = tema::version();
    loop {
        let mut m = MSG::default();
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); }
        let t = ini.elapsed().as_secs_f32();
        if t > DURA || !IsWindow(Some(h)).as_bool() { break; }
        let q = Instant::now();
        std::slice::from_raw_parts_mut(bits, (w * a) as usize).fill(0);
        { let g = G::en_memoria(bits, w, a, s); cuadro(&g, t); }
        let _ = GdiFlush();
        let bf = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 1 };
        let _ = UpdateLayeredWindow(h, None, None, Some(&SIZE { cx: w, cy: a }), Some(dc), Some(&POINT::default()), COLORREF(0), Some(&bf), ULW_ALPHA);
        #[cfg(feature = "volcar")]
        crate::transicion::traza(&format!("arranque {:.2} {}", t, q.elapsed().as_millis()));
        std::thread::sleep(Duration::from_millis(16).saturating_sub(q.elapsed()).max(Duration::from_millis(2)));
    }
    if IsWindow(Some(h)).as_bool() { let _ = DestroyWindow(h); }
    SelectObject(dc, v);
    let _ = DeleteObject(bmp.into());
    let _ = DeleteDC(dc);
    Some(())
}
/// Para revisar el dibujo sin esperar la animación.
#[cfg(feature = "volcar")]
pub fn volcar() {
    for (i, t) in [0.3f32, 0.7, 1.05, 1.5, 2.0, 2.4].iter().enumerate() {
        let (w, a) = (W as i32, H as i32);
        let mut p = vec![0xFF1A4A78u32; (w * a) as usize];
        { let g = G::en_memoria(p.as_mut_ptr(), w, a, 1.0); cuadro(&g, *t); }
        let b: Vec<u8> = p.iter().flat_map(|c| c.to_le_bytes()).collect();
        let _ = std::fs::write(format!("Z:\\tmp\\arr{i}.bgra"), b);
    }
}
