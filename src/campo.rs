//! Campo de texto propio: los de Windows no se llevan bien con la transparencia.
use crate::{gfx::*, portapapeles};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

#[derive(Default, Clone)]
pub struct Campo { t: Vec<char>, cur: usize, anc: usize }

impl Campo {
    pub fn texto(&self) -> String { self.t.iter().collect() }
    pub fn vacio(&self) -> bool { self.t.is_empty() }
    pub fn poner(&mut self, s: &str) { self.t = s.chars().collect(); self.cur = self.t.len(); self.anc = self.cur; }
    pub fn elegir(&mut self, a: usize, b: usize) { self.anc = a.min(self.t.len()); self.cur = b.min(self.t.len()); }
    pub fn todo(&mut self) { self.elegir(0, usize::MAX); }
    fn sel(&self) -> (usize, usize) { (self.cur.min(self.anc), self.cur.max(self.anc)) }
    fn quitar_sel(&mut self) -> bool {
        let (a, b) = self.sel();
        self.t.drain(a..b);
        self.elegir(a, a);
        a != b
    }
    fn meter(&mut self, s: &str) {
        self.quitar_sel();
        for c in s.chars().filter(|c| !c.is_control()) { self.t.insert(self.cur, c); self.cur += 1; }
        self.anc = self.cur;
    }
    pub fn caracter(&mut self, c: char) -> bool {
        if c.is_control() { return false; }
        self.meter(&c.to_string());
        true
    }
    /// true si la tecla era de edición.
    pub fn tecla(&mut self, k: VIRTUAL_KEY, ctrl: bool, may: bool) -> bool {
        let n = self.t.len();
        let palabra = |t: &[char], mut i: usize, atras: bool| {
            if atras { while i > 0 && t[i - 1] == ' ' { i -= 1 } while i > 0 && t[i - 1] != ' ' { i -= 1 } }
            else { while i < t.len() && t[i] != ' ' { i += 1 } while i < t.len() && t[i] == ' ' { i += 1 } }
            i
        };
        let (a, b) = self.sel();
        let ir = match k {
            VK_LEFT => if ctrl { palabra(&self.t, self.cur, true) } else if a != b && !may { a } else { self.cur.saturating_sub(1) },
            VK_RIGHT => if ctrl { palabra(&self.t, self.cur, false) } else if a != b && !may { b } else { (self.cur + 1).min(n) },
            VK_HOME => 0,
            VK_END => n,
            VK_BACK | VK_DELETE => {
                if !self.quitar_sel() {
                    if k == VK_BACK {
                        let i = if ctrl { palabra(&self.t, self.cur, true) } else { self.cur.saturating_sub(1) };
                        self.t.drain(i..self.cur);
                        self.elegir(i, i);
                    } else if self.cur < n { self.t.remove(self.cur); }
                }
                return true;
            }
            VK_A if ctrl => { self.todo(); return true; }
            VK_C | VK_X if ctrl => {
                if a != b { portapapeles::poner_texto(&self.t[a..b].iter().collect::<String>()); if k == VK_X { self.quitar_sel(); } }
                return true;
            }
            VK_V if ctrl => { if let Some(s) = portapapeles::leer_texto() { self.meter(&s); } return true; }
            _ => return false,
        };
        self.cur = ir;
        if !may { self.anc = ir; }
        true
    }
    fn x(&self, g: &G, i: usize, tam: f32) -> f32 {
        if i == 0 { return 0.0; }
        // se mide con un tope para que los espacios finales también cuenten
        let s: String = self.t[..i].iter().chain(['|'].iter()).collect();
        g.ancho(&s, tam, false) - g.ancho("|", tam, false)
    }
    pub fn dibujar(&self, g: &G, a: R, tam: f32, foco: bool, pista: &str) {
        g.recorte(Some(a));
        if self.t.is_empty() { g.texto(pista, a, tam, 0x90D8ECFA, false, Al::Izq); }
        let xc = self.x(g, self.cur, tam);
        let d = (xc - a.w + 12.0).max(0.0);
        let (i, f) = self.sel();
        if foco && i != f {
            let (p, q) = (self.x(g, i, tam), self.x(g, f, tam));
            g.redondo(r(a.x + 2.0 + p - d, a.y + 4.0, q - p, a.h - 8.0), 2.0, 0xB04FA8E0, 0xB02F7FB8);
        }
        g.texto(&self.texto(), r(a.x - d, a.y, 4000.0, a.h), tam, 0xFFFFFFFF, false, Al::Izq);
        if foco { g.rect(r(a.x + 2.0 + xc - d, a.y + 5.0, 1.4, a.h - 10.0), 0xFFBFE6FF); }
        g.recorte(None);
    }
    pub fn clic(&mut self, g_ancho: impl Fn(&str) -> f32, x: f32, may: bool) {
        let mut mejor = (f32::MAX, 0);
        for i in 0..=self.t.len() {
            let s: String = self.t[..i].iter().collect();
            let d = (g_ancho(&s) - x).abs();
            if d < mejor.0 { mejor = (d, i); }
        }
        self.cur = mejor.1;
        if !may { self.anc = self.cur; }
    }
}
