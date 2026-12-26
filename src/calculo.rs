//! Cálculos escritos en el buscador de Inicio: «15000+19%», «(3,5+2)*4», «2^10».
/// Valor de un número y si es porcentaje.
struct P<'a> { t: &'a [char], i: usize, operaciones: u32 }
impl P<'_> {
    fn ver(&mut self) -> Option<char> { while self.t.get(self.i) == Some(&' ') { self.i += 1; } self.t.get(self.i).copied() }
    fn suma(&mut self) -> Option<f64> {
        let mut a = self.producto()?.0;
        while let Some(c @ ('+' | '-')) = self.ver() {
            self.i += 1;
            self.operaciones += 1;
            let (mut b, por) = self.producto()?;
            // como en una calculadora: sumar 19% es sumar el 19% de lo que hay
            if por { b *= a; }
            a = if c == '+' { a + b } else { a - b };
        }
        Some(a)
    }
    fn producto(&mut self) -> Option<(f64, bool)> {
        let (mut a, mut por) = self.potencia()?;
        loop {
            match self.ver() {
                Some(c @ ('*' | '/' | 'x' | '×' | '÷' | ':')) => {
                    self.i += 1;
                    self.operaciones += 1;
                    let b = self.potencia()?.0;
                    if matches!(c, '/' | '÷' | ':') { if b == 0.0 { return None; } a /= b; } else { a *= b; }
                    por = false;
                }
                _ => return Some((a, por)),
            }
        }
    }
    fn potencia(&mut self) -> Option<(f64, bool)> {
        let (a, por) = self.unidad()?;
        if self.ver() == Some('^') { self.i += 1; self.operaciones += 1; let b = self.potencia()?.0; return Some((a.powf(b), false)); }
        Some((a, por))
    }
    fn unidad(&mut self) -> Option<(f64, bool)> {
        let v = match self.ver()? {
            '-' => { self.i += 1; return self.potencia().map(|v| (-v.0, v.1)); }
            '+' => { self.i += 1; return self.potencia(); }
            '√' => { self.i += 1; self.operaciones += 1; self.unidad()?.0.sqrt() }
            '(' => { self.i += 1; let v = self.suma()?; if self.ver() != Some(')') { return None; } self.i += 1; v }
            _ => self.numero()?,
        };
        if self.ver() == Some('%') { self.i += 1; self.operaciones += 1; return Some((v / 100.0, true)); }
        Some((v, false))
    }
    fn numero(&mut self) -> Option<f64> {
        let ini = self.i;
        while self.t.get(self.i).is_some_and(|c| c.is_ascii_digit() || matches!(c, '.' | ',')) { self.i += 1; }
        let s: String = self.t[ini..self.i].iter().collect();
        if !s.bytes().any(|b| b.is_ascii_digit()) { return None; }
        // a la chilena: el punto separa miles si le siguen grupos de tres; la coma, decimales
        let miles = |c: char| { let g: Vec<&str> = s.split(',').next().unwrap().split(c).collect(); g.len() > 1 && (1..=3).contains(&g[0].len()) && g[0] != "0" && g[1..].iter().all(|x| x.len() == 3) };
        let n = if s.contains(',') { if s.matches(',').count() > 1 { return None; } s.replace('.', "").replace(',', ".") } else if miles('.') { s.replace('.', "") } else { s };
        n.parse().ok()
    }
}
/// None si no es una cuenta (un número solo tampoco lo es).
pub fn calcular(t: &str) -> Option<f64> {
    let v: Vec<char> = t.trim().trim_start_matches('=').chars().collect();
    let mut p = P { t: &v, i: 0, operaciones: 0 };
    let r = p.suma()?;
    (p.ver().is_none() && p.operaciones > 0 && r.is_finite()).then_some(r)
}
pub fn escribir(v: f64) -> String {
    let s = format!("{:.8}", v.abs());
    let (e, d) = s.split_once('.').unwrap();
    let mut o = String::new();
    for (i, c) in e.chars().enumerate() { if i > 0 && (e.len() - i) % 3 == 0 { o.push('.'); } o.push(c); }
    let d = d.trim_end_matches('0');
    format!("{}{o}{}{d}", if v < 0.0 && (o != "0" || !d.is_empty()) { "-" } else { "" }, if d.is_empty() { "" } else { "," })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cuentas() {
        for (t, r) in [("2+2", "4"), ("15000+19%", "17.850"), ("15.000*19%", "2.850"), ("(3,5+2)*4", "22"), ("2^10", "1.024"), ("1.500.000/12", "125.000"), ("10/4", "2,5"), ("-3+1", "-2"), ("0.5*3", "1,5"), ("√81", "9"), ("0,1+0,2", "0,3"), ("200-10%", "180"), ("3x4", "12"), ("-2^2", "-4")] {
            assert_eq!(calcular(t).map(escribir).as_deref(), Some(r), "{t}");
        }
        for t in ["word", "42", "3+", "5/0", "7-zip", "(2+3", "", "c++", "1,2,3+1"] { assert_eq!(calcular(t), None, "{t}"); }
    }
}
