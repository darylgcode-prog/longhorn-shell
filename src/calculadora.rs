//! Calculadora: la de siempre, con el estilo de Longhorn. Se maneja con el mouse o con el teclado numérico.
use crate::{diseno, gfx::*, marco::{self, Boton}, portapapeles, sistema::*, tema};
use std::cell::RefCell;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const W: f32 = 304.0;
const H: f32 = 438.0;
#[derive(Clone, Copy, PartialEq, Debug)]
enum Z { Marco(Boton), T(char) }
/// Las teclas, por filas. Letras: C borra todo, E la entrada, B el último dígito, N cambia el signo, R raíz, Q cuadrado, I inverso.
const TECLAS: [[(char, &str); 4]; 6] = [
    [('%', "%"), ('E', "CE"), ('C', "C"), ('B', "⌫")], [('I', "1/x"), ('Q', "x²"), ('R', "√x"), ('/', "÷")], [('7', "7"), ('8', "8"), ('9', "9"), ('*', "×")],
    [('4', "4"), ('5', "5"), ('6', "6"), ('-', "−")], [('1', "1"), ('2', "2"), ('3', "3"), ('+', "+")], [('N', "±"), ('0', "0"), (',', ","), ('=', "=")],
];
const MEMORIA: [(char, &str); 4] = [('m', "MC"), ('r', "MR"), ('p', "M+"), ('s', "M−")];

#[derive(Default)]
struct E { h: HWND, /** lo que se está escribiendo: dígitos con punto decimal */ vis: String, acc: f64, op: Option<char>, /** el próximo dígito empieza un número nuevo */ nueva: bool, /** para repetir con «=» */ ult: Option<(char, f64)>, arriba: String, mem: Option<f64>, error: String, z: Vec<(R, Z)>, sobre: Option<Z>, pulsada: Option<char> }
thread_local! { static ES: RefCell<E> = RefCell::new(E { vis: "0".into(), nueva: true, ..Default::default() }); }

fn valor(e: &E) -> f64 { e.vis.parse().unwrap_or(0.0) }
/// Número a texto interno: hasta 12 cifras significativas, sin ceros de más.
fn texto(v: f64) -> String {
    if v == 0.0 || !v.is_finite() { return "0".into(); }
    if v.abs() >= 1e15 || v.abs() < 1e-9 { return format!("{:.6e}", v); }
    let enteros = (v.abs().log10().floor() as i32 + 1).max(1);
    let s = format!("{:.*}", (12 - enteros).clamp(0, 11) as usize, v);
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
}
/// Como se muestra: coma decimal y puntos de miles.
fn bonito(s: &str) -> String {
    if s.contains('e') { return s.replace('.', ","); }
    let (signo, s) = match s.strip_prefix('-') { Some(r) => ("−", r), None => ("", s) };
    let (e, d) = match s.split_once('.') { Some((e, d)) => (e, Some(d)), None => (s, None) };
    let mut o = String::new();
    for (i, c) in e.chars().enumerate() { if i > 0 && (e.len() - i) % 3 == 0 { o.push('.'); } o.push(c); }
    format!("{signo}{o}{}", d.map_or(String::new(), |d| format!(",{d}")))
}
fn simbolo(o: char) -> char { match o { '*' => '×', '/' => '÷', '-' => '−', c => c } }
fn aplicar(e: &mut E, a: f64, o: char, b: f64) -> f64 {
    let r = match o { '+' => a + b, '-' => a - b, '*' => a * b, _ => { if b == 0.0 { e.error = "No se puede dividir por cero".into(); return 0.0; } a / b } };
    if !r.is_finite() { e.error = "El resultado es demasiado grande".into(); return 0.0; }
    r
}
fn mostrar(e: &mut E, v: f64) { e.vis = texto(v); e.nueva = true; }
fn tecla(c: char) {
    ES.with_borrow_mut(|e| {
        e.pulsada = Some(c);
        if !e.error.is_empty() { let m = e.mem; let (h, z) = (e.h, std::mem::take(&mut e.z)); *e = E { h, z, vis: "0".into(), nueva: true, mem: m, pulsada: Some(c), ..Default::default() }; if !c.is_ascii_digit() { return; } }
        match c {
            '0'..='9' => { if e.nueva { e.vis.clear(); e.nueva = false; if e.op.is_none() { e.arriba.clear(); e.ult = None; } } if e.vis == "0" { e.vis.clear(); } if e.vis.chars().filter(char::is_ascii_digit).count() < 15 { e.vis.push(c); } }
            ',' => { if e.nueva { e.vis = "0".into(); e.nueva = false; if e.op.is_none() { e.arriba.clear(); e.ult = None; } } if !e.vis.contains('.') { e.vis.push('.'); } }
            '+' | '-' | '*' | '/' => {
                // dos operadores seguidos: vale el último
                if let (Some(o), false) = (e.op, e.nueva) { let (a, b) = (e.acc, valor(e)); e.acc = aplicar(e, a, o, b); } else if e.op.is_none() { e.acc = valor(e); }
                e.op = Some(c);
                e.ult = None;
                e.arriba = format!("{} {}", bonito(&texto(e.acc)), simbolo(c));
                let v = e.acc;
                mostrar(e, v);
            }
            '=' => {
                let (a, o, b) = match (e.op, e.ult) { (Some(o), _) => (e.acc, o, valor(e)), (None, Some((o, b))) => (valor(e), o, b), _ => { e.nueva = true; return; } };
                e.arriba = format!("{} {} {} =", bonito(&texto(a)), simbolo(o), bonito(&texto(b)));
                let v = aplicar(e, a, o, b);
                e.acc = v;
                e.op = None;
                e.ult = Some((o, b));
                mostrar(e, v);
            }
            // con una cuenta en curso, el porcentaje es de lo acumulado: 200 + 10 % suma 20
            '%' => { let v = match e.op { Some('+' | '-') => e.acc * valor(e) / 100.0, _ => valor(e) / 100.0 }; e.vis = texto(v); e.nueva = false; }
            'N' => { if e.vis != "0" { e.vis = match e.vis.strip_prefix('-') { Some(r) => r.to_string(), None => format!("-{}", e.vis) }; } }
            'R' | 'Q' | 'I' => {
                let x = valor(e);
                let (v, t) = match c { 'R' => (x.sqrt(), format!("√({})", bonito(&texto(x)))), 'Q' => (x * x, format!("({})²", bonito(&texto(x)))), _ => (1.0 / x, format!("1/({})", bonito(&texto(x)))) };
                if !v.is_finite() { e.error = if c == 'I' { "No se puede dividir por cero".into() } else { "Esa cuenta no tiene resultado".into() }; return; }
                if e.op.is_none() { e.arriba = t; }
                mostrar(e, v);
            }
            'E' => { e.vis = "0".into(); e.nueva = true; }
            'C' => { let (h, z, m) = (e.h, std::mem::take(&mut e.z), e.mem); *e = E { h, z, vis: "0".into(), nueva: true, mem: m, pulsada: Some(c), ..Default::default() }; }
            'B' => if !e.nueva { e.vis.pop(); if e.vis.is_empty() || e.vis == "-" { e.vis = "0".into(); } },
            'm' => e.mem = None,
            'r' => if let Some(m) = e.mem { mostrar(e, m); },
            'p' | 's' => { let x = valor(e); e.mem = Some(e.mem.unwrap_or(0.0) + if c == 'p' { x } else { -x }); e.nueva = true; }
            _ => {}
        }
    });
    ES.with_borrow(|e| unsafe { SetTimer(Some(e.h), 1, 130, None); let _ = InvalidateRect(Some(e.h), None, false); });
}
pub fn icono(g: &G, x: f32, y: f32) {
    g.redondo(r(x + 3.0, y + 1.0, 16.0, 20.0), 3.0, 0xFFF4F8FE, 0xFFB9CBE4);
    g.borde(r(x + 3.0, y + 1.0, 16.0, 20.0), 3.0, 0xFF5F7EA8);
    g.redondo(r(x + 5.5, y + 3.5, 11.0, 5.0), 1.0, 0xFF9FE3B0, 0xFF3FA868);
    for i in 0..9 { g.redondo(r(x + 5.5 + (i % 3) as f32 * 4.0, y + 10.5 + (i / 3) as f32 * 3.2, 3.0, 2.2), 0.6, if i % 3 == 2 { 0xFFF0A02A } else { 0xFF3F7FD8 }, if i % 3 == 2 { 0xFFD07A10 } else { 0xFF1D55B0 }); }
}
fn dibujar(e: &mut E, g: &G, w: f32, a: f32) {
    let colina = diseno::colina();
    let mut zm = vec![];
    marco::dibujar(g, e.h, w, a, "Calculadora", icono, match e.sobre { Some(Z::Marco(b)) => Some(b), _ => None }, &mut zm);
    let mut z: Vec<(R, Z)> = zm.into_iter().map(|(a, b)| (a, Z::Marco(b))).collect();
    // visor
    let v = r(12.0, marco::TIT + 10.0, w - 24.0, 86.0);
    marco::caja(g, v, false);
    if e.mem.is_some() { g.texto_v("M", r(v.x + 8.0, v.y + 4.0, 20.0, 20.0), 12.0, 0xFF9CCDEB, true, Al::Izq); }
    g.texto_v(&e.arriba, r(v.x + 28.0, v.y + 5.0, v.w - 38.0, 22.0), 12.5, 0xFFC9E6F8, false, Al::Der);
    let t = if e.error.is_empty() { bonito(&e.vis) } else { e.error.clone() };
    // se achica hasta caber
    let tam = if e.error.is_empty() { (36.0 * (v.w - 24.0) / g.ancho(&t, 36.0, true).max(1.0)).clamp(14.0, 36.0) } else { 15.0 };
    g.texto_v(&t, r(v.x + 8.0, v.y + 28.0, v.w - 18.0, 52.0), tam, 0xFFFFFFFF, true, Al::Der);
    // teclas
    let an = (w - 24.0 - 18.0) / 4.0;
    let pinta = |z: &mut Vec<(R, Z)>, q: R, c: char, t: &str, tam: f32| {
        let (s, p) = (e.sobre == Some(Z::T(c)), e.pulsada == Some(c));
        let cifra = c.is_ascii_digit() || c == ',';
        if colina {
            tema::con_piel(tema::Piel::Vidrio, || {
                let (c1, c2, b) = if c == '=' { (if s { 0xFF6AB0FF } else { 0xFF4C9BFA }, 0xFF1B59D2, 0xFF12409C) } else if cifra { (0xFFFFFFFF, if s { 0xFFD9E8FF } else { 0xFFEEF3FB }, 0xFFAFC4E4) } else { (if s { 0xFFEAF2FF } else { 0xFFDCE8FA }, if s { 0xFFBBD4FA } else { 0xFFC2D6F3 }, 0xFF94B0DC) };
                g.redondo(q, 5.0, if p { c2 } else { c1 }, c2);
                g.borde(q, 5.0, b);
                g.texto(t, q, tam, if c == '=' { 0xFFFFFFFF } else if cifra { 0xFF10264A } else { 0xFF1B4FB0 }, cifra || c == '=', Al::Cen);
            });
        } else {
            let (c1, c2) = if c == '=' { (0xA06CC6FF, 0x80237CB8) } else if cifra { (0x44FFFFFF, 0x1CFFFFFF) } else { (0x285CC2FF, 0x181B6FAE) };
            g.redondo(q, 7.0, if p { 0xB08FD8FF } else if s { c1 | 0x30000000 } else { c1 }, c2);
            g.borde(q, 7.0, if s { 0x90A6E0FF } else { 0x38DDF2FF });
            g.texto(t, q, tam, if cifra || c == '=' { 0xFFFFFFFF } else { 0xFFBFE6FF }, cifra || c == '=', Al::Cen);
        }
        z.push((q, Z::T(c)));
    };
    let y0 = v.y + v.h + 8.0;
    for (i, (c, t)) in MEMORIA.iter().enumerate() { pinta(&mut z, r(12.0 + i as f32 * (an + 6.0), y0, an, 24.0), *c, t, 11.5); }
    for (f, fila) in TECLAS.iter().enumerate() { for (i, (c, t)) in fila.iter().enumerate() { pinta(&mut z, r(12.0 + i as f32 * (an + 6.0), y0 + 32.0 + f as f32 * 42.0, an, 36.0), *c, t, if c.is_ascii_digit() { 17.0 } else { 15.0 }); } }
    e.z = z;
}
unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if let Some(r) = marco::atender(h, m, w, l, (W, H)) { return r; }
    let zona = || { let (x, y) = raton(l, escala()); ES.with_borrow(|e| e.z.iter().rev().find(|z| z.0.contiene(x, y)).map(|z| z.1)) };
    let rep = || { let _ = InvalidateRect(Some(h), None, false); };
    match m {
        WM_PAINT => pintar(h, escala(), |g, w, a| ES.with_borrow_mut(|e| dibujar(e, g, w, a))),
        WM_MOUSEMOVE => { let z = zona(); if ES.with_borrow_mut(|e| std::mem::replace(&mut e.sobre, z)) != z { seguir_raton(h); rep(); } }
        WM_MOUSELEAVE => { ES.with_borrow_mut(|e| e.sobre = None); rep(); }
        WM_LBUTTONDOWN => if let Some(Z::T(c)) = zona() { tecla(c); },
        WM_LBUTTONUP => if let Some(Z::Marco(b)) = zona() { marco::pulsar(h, b); },
        WM_TIMER => { let _ = KillTimer(Some(h), 1); ES.with_borrow_mut(|e| e.pulsada = None); rep(); }
        WM_CHAR => match char::from_u32(w.0 as u32) {
            Some(c @ ('0'..='9' | '+' | '-' | '*' | '/' | '%' | '=')) => tecla(c),
            Some(',' | '.') => tecla(','),
            Some('x' | 'X') => tecla('*'),
            _ => {}
        },
        WM_KEYDOWN => {
            let ctrl = GetKeyState(VK_CONTROL.0 as i32) < 0;
            match VIRTUAL_KEY(w.0 as u16) {
                VK_RETURN => tecla('='),
                VK_BACK => tecla('B'),
                VK_DELETE => tecla('E'),
                VK_ESCAPE => tecla('C'),
                VK_F9 => tecla('N'),
                VK_C if ctrl => portapapeles::poner_texto(&ES.with_borrow(|e| bonito(&e.vis)).replace('.', "").replace('−', "-")),
                // se acepta pegado con coma o con punto decimal
                VK_V if ctrl => if let Some(t) = portapapeles::leer_texto() {
                    let t: String = t.trim().chars().filter(|c| !c.is_whitespace()).collect();
                    let t = if t.contains(',') { t.replace('.', "").replace(',', ".") } else { t };
                    if let Ok(v) = t.replace('−', "-").parse::<f64>() { ES.with_borrow_mut(|e| { e.vis = texto(v); e.nueva = false; }); rep(); }
                },
                _ => {}
            }
        }
        WM_CLOSE => { let _ = DestroyWindow(h); }
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
pub fn abrir() {
    unsafe {
        let Some(h) = marco::crear(w!("LonghornCalc"), Some(wp), "Calculadora", W, H, true) else { return };
        ES.with_borrow_mut(|e| e.h = h);
        marco::poner_icono(h, |g| icono(g, 0.0, 0.0));
        marco::mostrar(h);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn cuenta(t: &str) -> String { ES.with_borrow_mut(|e| *e = E { vis: "0".into(), nueva: true, ..Default::default() }); for c in t.chars() { tecla(c); } ES.with_borrow(|e| if e.error.is_empty() { bonito(&e.vis) } else { "error".into() }) }
    #[test]
    fn cuentas() {
        for (t, r) in [("2+3=", "5"), ("2+3*4=", "20"), ("10/4=", "2,5"), ("200+10%=", "220"), ("50%", "0,5"), ("9R", "3"), ("5Q", "25"), ("4I", "0,25"), ("7-=", "0"), ("2+3==", "8"), ("1,5+1,5=", "3"), ("12N+2=", "−10"),
            ("1234567*1000=", "1.234.567.000"), ("5/0=", "error"), ("5/0=7", "7"), ("12B", "1"), ("12E3", "3"), ("2+3C4", "4"), ("0,1+0,2=", "0,3"), ("3+-2=", "1"), ("2*3=4", "4"), ("1/3=", "0,33333333333")] {
            assert_eq!(cuenta(t), r, "{t}");
        }
    }
}
