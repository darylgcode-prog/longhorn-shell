//! Un intérprete pequeño y encerrado para los programitas (JScript) que traen las pieles de Windows Media Player.
//! No es el motor de Windows ni lo usa: aquí un programa solo puede hacer cuentas, manejar textos y listas, y hablar
//! con el «mundo» que se le presta (las piezas de la piel y el reproductor). No ve archivos, ni la red, ni otros
//! programas. Todo tiene tope: los pasos de cada corrida, la hondura de las llamadas y el tamaño de textos y listas.
//! Es tolerante: lo que no existe vale «nada» en vez de botar el programa, porque a las pieles les faltan aquí
//! cosas que el reproductor original sí tenía.
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

const TOPE_PASOS: u32 = 400_000;
const TOPE_HONDO: u32 = 20;
const TOPE_TEXTO: usize = 1 << 20;
/// Cuánto puede fabricar una corrida entre textos y listas.
const TOPE_BYTES: usize = 24 << 20;
/// Cuán anidado puede venir escrito un programa.
const TOPE_NIDO: u32 = 40;
const TOPE_LISTA: usize = 100_000;

/// Un valor del programa.
#[derive(Clone)]
pub enum V { Nada, Nulo, B(bool), N(f64), S(Rc<str>), O(Rc<RefCell<Obj>>), F(Rc<Fun>), /** una cosa del mundo */ H(u32), /** algo de la casa: Math, parseInt… */ Nat(&'static str) }
#[derive(Default)]
pub struct Obj { p: HashMap<Rc<str>, V>, orden: Vec<Rc<str>>, lista: Option<Vec<V>>, fecha: Option<[f64; 8]>, proto: Option<Rc<RefCell<Obj>>> }
impl Obj { fn pon(&mut self, k: Rc<str>, v: V) { if self.p.insert(k.clone(), v).is_none() { self.orden.push(k); } } }
pub struct Fun { def: Rc<Def>, amb: Amb, proto: Rc<RefCell<Obj>> }
struct Def { nombre: Option<Rc<str>>, par: Vec<Rc<str>>, cuerpo: Vec<St> }

/// Lo único que un programa puede tocar fuera de sí mismo.
pub trait Mundo {
    /// Un nombre que el programa no definió: las piezas de la piel por su id, `player`, `view`, `theme`…
    fn global(&mut self, nombre: &str) -> Option<V>;
    fn leer(&mut self, h: u32, prop: &str) -> V;
    fn poner(&mut self, h: u32, prop: &str, v: &V);
    fn llamar(&mut self, h: u32, metodo: &str, args: &[V]) -> V;
    /// Milisegundos desde 1970 y la fecha de aquí: año, mes desde 0, día, hora, minuto, segundo, día de la semana.
    fn reloj(&mut self) -> [f64; 8];
    /// Se le da valor a un nombre suelto que el programa no declaró: ¿era del mundo? (si no, queda como variable)
    fn poner_global(&mut self, _nombre: &str, _v: &V) -> bool { false }
}

pub fn lista(v: Vec<V>) -> V { V::O(Rc::new(RefCell::new(Obj { lista: Some(v), ..Default::default() }))) }
pub fn num(v: &V) -> f64 {
    match v {
        V::N(n) => *n, V::B(b) => *b as u8 as f64, V::Nulo => 0.0,
        V::S(s) => { let t = s.trim(); if t.is_empty() { 0.0 } else if let Some(h) = t.strip_prefix("0x").or(t.strip_prefix("0X")) { i64::from_str_radix(h, 16).map_or(f64::NAN, |n| n as f64) } else { t.parse().unwrap_or(f64::NAN) } }
        _ => f64::NAN,
    }
}
fn num_txt(n: f64) -> String { if n.is_nan() { "NaN".into() } else if n.is_infinite() { if n > 0.0 { "Infinity" } else { "-Infinity" }.into() } else if n == n.trunc() && n.abs() < 1e15 { format!("{}", n as i64) } else { format!("{n}") } }
pub fn txt(v: &V) -> String { txt_h(v, 0) }
fn txt_h(v: &V, hondo: u32) -> String {
    match v {
        V::S(s) => s.to_string(), V::N(n) => num_txt(*n), V::B(b) => b.to_string(), V::Nulo => "null".into(), V::Nada => "undefined".into(),
        V::O(o) => match o.try_borrow() {
            Ok(o) => match &o.lista { Some(l) if hondo < 6 => l.iter().map(|x| match x { V::Nada | V::Nulo => String::new(), x => txt_h(x, hondo + 1) }).collect::<Vec<_>>().join(","), Some(_) => String::new(), None => "[object Object]".into() },
            Err(_) => String::new(),
        },
        V::F(_) | V::Nat(_) => "function".into(), V::H(_) => "[object]".into(),
    }
}
pub fn cierto(v: &V) -> bool { match v { V::Nada | V::Nulo => false, V::B(b) => *b, V::N(n) => *n != 0.0 && !n.is_nan(), V::S(s) => !s.is_empty(), _ => true } }
fn ent(v: &V) -> i32 { let n = num(v); if n.is_finite() { (n.trunc() as i64) as i32 } else { 0 } }
fn tipo(v: &V) -> &'static str { match v { V::Nada => "undefined", V::B(_) => "boolean", V::N(_) => "number", V::S(_) => "string", V::F(_) | V::Nat(_) => "function", _ => "object" } }
fn clave(v: &V) -> String { txt(v) }
fn arg(a: &[V], i: usize) -> V { a.get(i).cloned().unwrap_or(V::Nada) }
fn igual(a: &V, b: &V, estricto: bool) -> bool {
    match (a, b) {
        (V::Nada, V::Nada) | (V::Nulo, V::Nulo) => true,
        (V::Nada, V::Nulo) | (V::Nulo, V::Nada) => !estricto,
        (V::N(x), V::N(y)) => x == y, (V::S(x), V::S(y)) => x == y, (V::B(x), V::B(y)) => x == y,
        (V::O(x), V::O(y)) => Rc::ptr_eq(x, y), (V::F(x), V::F(y)) => Rc::ptr_eq(x, y), (V::H(x), V::H(y)) => x == y, (V::Nat(x), V::Nat(y)) => x == y,
        _ if estricto => false,
        (V::Nada | V::Nulo, _) | (_, V::Nada | V::Nulo) => false,
        (V::N(_) | V::B(_) | V::S(_), V::N(_) | V::B(_) | V::S(_)) => num(a) == num(b),
        (V::O(_), V::S(_) | V::N(_)) | (V::S(_) | V::N(_), V::O(_)) => txt(a) == txt(b),
        _ => false,
    }
}
fn op2(o: &str, a: &V, b: &V) -> V {
    let texto = |v: &V| matches!(v, V::S(_) | V::O(_) | V::F(_) | V::H(_) | V::Nat(_));
    match o {
        "+" => if texto(a) || texto(b) { V::S((txt(a) + &txt(b)).into()) } else { V::N(num(a) + num(b)) },
        "-" => V::N(num(a) - num(b)), "*" => V::N(num(a) * num(b)), "/" => V::N(num(a) / num(b)), "%" => V::N(num(a) % num(b)),
        "<" | ">" | "<=" | ">=" => V::B(match (a, b) {
            (V::S(x), V::S(y)) => match o { "<" => x < y, ">" => x > y, "<=" => x <= y, _ => x >= y },
            _ => { let (x, y) = (num(a), num(b)); match o { "<" => x < y, ">" => x > y, "<=" => x <= y, _ => x >= y } }
        }),
        "==" => V::B(igual(a, b, false)), "!=" => V::B(!igual(a, b, false)), "===" => V::B(igual(a, b, true)), "!==" => V::B(!igual(a, b, true)),
        "&" => V::N((ent(a) & ent(b)) as f64), "|" => V::N((ent(a) | ent(b)) as f64), "^" => V::N((ent(a) ^ ent(b)) as f64),
        "<<" => V::N(ent(a).wrapping_shl(ent(b) as u32 & 31) as f64), ">>" => V::N(ent(a).wrapping_shr(ent(b) as u32 & 31) as f64), ">>>" => V::N((ent(a) as u32).wrapping_shr(ent(b) as u32 & 31) as f64),
        "instanceof" => V::B(match (a, b) { (V::O(o), V::Nat("Array")) => o.borrow().lista.is_some(), (V::O(_), V::Nat("Object")) => true, (V::O(o), V::F(f)) => o.borrow().proto.as_ref().is_some_and(|p| Rc::ptr_eq(p, &f.proto)), _ => false }),
        _ => V::Nada,
    }
}

// ───────────────────────────── leer el programa ─────────────────────────────

#[derive(Clone)]
enum T { N(f64), S(Rc<str>), I(Rc<str>), P(&'static str), Fin }
const SIGNOS: [&str; 48] = [">>>=", "===", "!==", ">>>", "<<=", ">>=", "&&", "||", "==", "!=", "<=", ">=", "++", "--", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<", ">>", "{", "}", "(", ")", "[", "]", ";", ",", "<", ">", "+", "-", "*", "/", "%", "&", "|", "^", "!", "~", "?", ":", "=", "."];
/// Parte el texto en piezas; cada una lleva si venía después de un salto de línea (ahí puede terminar una orden).
fn trozar(c: &str) -> Vec<(T, bool)> {
    let c: Vec<char> = c.chars().collect();
    let (mut i, mut v, mut salto) = (0, vec![], false);
    while i < c.len() {
        let x = c[i];
        if x == '\n' { salto = true; i += 1; continue; }
        if x.is_whitespace() || x == '\u{feff}' { i += 1; continue; }
        if (x == '/' && c.get(i + 1) == Some(&'/')) || c[i..].starts_with(&['<', '!', '-', '-']) || c[i..].starts_with(&['-', '-', '>']) { while i < c.len() && c[i] != '\n' { i += 1; } continue; }
        if x == '/' && c.get(i + 1) == Some(&'*') { i += 2; while i < c.len() && !(c[i] == '*' && c.get(i + 1) == Some(&'/')) { if c[i] == '\n' { salto = true; } i += 1; } i += 2; continue; }
        let t = if x.is_ascii_digit() || (x == '.' && c.get(i + 1).is_some_and(|d| d.is_ascii_digit())) {
            let d = i;
            if x == '0' && matches!(c.get(i + 1), Some('x' | 'X')) {
                i += 2;
                while i < c.len() && c[i].is_ascii_hexdigit() { i += 1; }
                T::N(i64::from_str_radix(&c[d + 2..i].iter().collect::<String>(), 16).unwrap_or(0) as f64)
            } else {
                while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.') { i += 1; }
                if i < c.len() && matches!(c[i], 'e' | 'E') && c.get(i + 1).is_some_and(|d| d.is_ascii_digit() || ((*d == '+' || *d == '-') && c.get(i + 2).is_some_and(|d| d.is_ascii_digit()))) { i += 2; while i < c.len() && c[i].is_ascii_digit() { i += 1; } }
                T::N(c[d..i].iter().collect::<String>().parse().unwrap_or(f64::NAN))
            }
        } else if x == '"' || x == '\'' {
            i += 1;
            let mut s = String::new();
            while let Some(&y) = c.get(i) {
                if y == '\n' { break; }
                i += 1;
                if y == x { break; }
                if y != '\\' { s.push(y); continue; }
                let Some(&z) = c.get(i) else { break };
                i += 1;
                match z {
                    'n' => s.push('\n'), 't' => s.push('\t'), 'r' => s.push('\r'), '0' => s.push('\0'), '\n' => {}
                    '\r' => if c.get(i) == Some(&'\n') { i += 1; },
                    'x' | 'u' => {
                        let n = if z == 'x' { 2 } else { 4 };
                        let h: String = c[i.min(c.len())..(i + n).min(c.len())].iter().collect();
                        match u32::from_str_radix(&h, 16).ok().filter(|_| h.len() == n).and_then(char::from_u32) { Some(ch) => { s.push(ch); i += n; } None => s.push(z) }
                    }
                    z => s.push(z),
                }
            }
            T::S(s.into())
        } else if x.is_alphabetic() || x == '_' || x == '$' {
            let d = i;
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_' || c[i] == '$') { i += 1; }
            T::I(c[d..i].iter().collect::<String>().into())
        } else {
            // un signo desconocido se salta
            let Some(s) = SIGNOS.iter().find(|s| c[i..].iter().take(s.len()).copied().eq(s.chars())) else { i += 1; continue };
            i += s.len();
            T::P(*s)
        };
        v.push((t, salto));
        salto = false;
    }
    v.push((T::Fin, true));
    v
}

enum E {
    N(f64), S(Rc<str>), Lit(V), Id(Rc<str>), Este, Lista(Vec<E>), Objeto(Vec<(Rc<str>, E)>), Fun(Rc<Def>),
    Mi(Box<E>, Rc<str>), In(Box<E>, Box<E>), Llama(Box<E>, Vec<E>), Nuevo(Box<E>, Vec<E>),
    Un(&'static str, Box<E>), Bin(&'static str, Box<E>, Box<E>), Y(Box<E>, Box<E>), O(Box<E>, Box<E>), Si(Box<E>, Box<E>, Box<E>),
    As(Option<&'static str>, Box<E>, Box<E>), Inc(bool, f64, Box<E>), Coma(Box<E>, Box<E>),
}
enum St {
    E(E), Var(Vec<(Rc<str>, Option<E>)>), Fun(Rc<Def>), Si(E, Box<St>, Option<Box<St>>), Para(Option<Box<St>>, Option<E>, Option<E>, Box<St>), ParaEn(Rc<str>, E, Box<St>),
    Mientras(E, Box<St>), Haz(Box<St>, E), Vuelve(Option<E>), Corta, Sigue, Bloque(Vec<St>), Elige(E, Vec<(Option<E>, Vec<St>)>), Intenta(Vec<St>, Option<(Rc<str>, Vec<St>)>, Vec<St>), Lanza(E), Vacio,
}
type RA<X> = Result<X, &'static str>;
const NIVELES: [&[&str]; 10] = [&["||"], &["&&"], &["|"], &["^"], &["&"], &["===", "!==", "==", "!="], &["<=", ">=", "<", ">", "instanceof"], &[">>>", "<<", ">>"], &["+", "-"], &["*", "/", "%"]];
const ASIGNA: [(&str, Option<&str>); 12] = [("=", None), ("+=", Some("+")), ("-=", Some("-")), ("*=", Some("*")), ("/=", Some("/")), ("%=", Some("%")), ("&=", Some("&")), ("|=", Some("|")), ("^=", Some("^")), ("<<=", Some("<<")), (">>=", Some(">>")), (">>>=", Some(">>>"))];
struct An { t: Vec<(T, bool)>, i: usize, h: u32 }
impl An {
    fn ve(&self) -> &T { &self.t[self.i.min(self.t.len() - 1)].0 }
    fn salto(&self) -> bool { self.t[self.i.min(self.t.len() - 1)].1 }
    fn fin(&self) -> bool { matches!(self.ve(), T::Fin) }
    fn es(&self, p: &str) -> bool { match self.ve() { T::P(x) => *x == p, T::I(x) => &**x == p, _ => false } }
    fn come(&mut self, p: &str) -> bool { let s = self.es(p); if s { self.i += 1; } s }
    fn pide(&mut self, p: &'static str) -> RA<()> { if self.come(p) { Ok(()) } else { Err(p) } }
    fn id(&mut self) -> RA<Rc<str>> { match self.ve().clone() { T::I(x) => { self.i += 1; Ok(x) } _ => Err("nombre") } }
    fn fin_st(&mut self) -> RA<()> { if self.come(";") || self.salto() || self.fin() || self.es("}") { Ok(()) } else { Err(";") } }
    fn entre(&mut self) -> RA<E> { self.pide("(")?; let c = self.expr()?; self.pide(")")?; Ok(c) }
    fn cuerpo(&mut self) -> RA<Vec<St>> { let mut v = vec![]; while !self.come("}") { if self.fin() { return Err("}"); } v.push(self.st()?); } Ok(v) }
    fn vars(&mut self) -> RA<Vec<(Rc<str>, Option<E>)>> { let mut v = vec![]; loop { let n = self.id()?; let e = if self.come("=") { Some(self.asig()?) } else { None }; v.push((n, e)); if !self.come(",") { break; } } Ok(v) }
    fn def(&mut self) -> RA<Rc<Def>> {
        self.pide("function")?;
        let nombre = if matches!(self.ve(), T::I(_)) { Some(self.id()?) } else { None };
        self.pide("(")?;
        let mut par = vec![];
        while !self.come(")") { par.push(self.id()?); self.come(","); }
        self.pide("{")?;
        Ok(Rc::new(Def { nombre, par, cuerpo: self.cuerpo()? }))
    }
    fn st(&mut self) -> RA<St> { self.h += 1; if self.h > TOPE_NIDO { return Err("hondo"); } let r = self.st2(); self.h -= 1; r }
    fn st2(&mut self) -> RA<St> {
        let k = match self.ve() { T::I(x) => x.to_string(), T::P(x) => x.to_string(), _ => String::new() };
        Ok(match k.as_str() {
            "{" => { self.i += 1; St::Bloque(self.cuerpo()?) }
            ";" => { self.i += 1; St::Vacio }
            "var" => { self.i += 1; let v = self.vars()?; self.fin_st()?; St::Var(v) }
            "function" if matches!(self.t.get(self.i + 1), Some((T::I(_), _))) => St::Fun(self.def()?),
            "if" => { self.i += 1; let c = self.entre()?; let a = self.st()?; let b = if self.come("else") { Some(Box::new(self.st()?)) } else { None }; St::Si(c, Box::new(a), b) }
            "for" => {
                self.i += 1;
                self.pide("(")?;
                // «for (k in cosa)»
                let marca = self.i;
                self.come("var");
                if let (T::I(n), true) = (self.ve().clone(), matches!(self.t.get(self.i + 1), Some((T::I(x), _)) if &**x == "in")) {
                    self.i += 2;
                    let o = self.expr()?;
                    self.pide(")")?;
                    return Ok(St::ParaEn(n, o, Box::new(self.st()?)));
                }
                self.i = marca;
                let ini = if self.come(";") { None } else if self.come("var") { let v = self.vars()?; self.pide(";")?; Some(Box::new(St::Var(v))) } else { let e = self.expr()?; self.pide(";")?; Some(Box::new(St::E(e))) };
                let c = if self.es(";") { None } else { Some(self.expr()?) };
                self.pide(";")?;
                let p = if self.es(")") { None } else { Some(self.expr()?) };
                self.pide(")")?;
                St::Para(ini, c, p, Box::new(self.st()?))
            }
            "while" => { self.i += 1; let c = self.entre()?; St::Mientras(c, Box::new(self.st()?)) }
            "do" => { self.i += 1; let s = self.st()?; self.pide("while")?; let c = self.entre()?; self.come(";"); St::Haz(Box::new(s), c) }
            "return" => { self.i += 1; let e = if self.es(";") || self.es("}") || self.salto() || self.fin() { None } else { Some(self.expr()?) }; self.fin_st()?; St::Vuelve(e) }
            "break" => { self.i += 1; self.fin_st()?; St::Corta }
            "continue" => { self.i += 1; self.fin_st()?; St::Sigue }
            "switch" => {
                self.i += 1;
                let d = self.entre()?;
                self.pide("{")?;
                let mut casos: Vec<(Option<E>, Vec<St>)> = vec![];
                while !self.come("}") {
                    if self.come("case") { let c = self.expr()?; self.pide(":")?; casos.push((Some(c), vec![])); }
                    else if self.come("default") { self.pide(":")?; casos.push((None, vec![])); }
                    else if self.fin() { return Err("}"); }
                    else { let s = self.st()?; match casos.last_mut() { Some(c) => c.1.push(s), None => return Err("case") } }
                }
                St::Elige(d, casos)
            }
            "try" => {
                self.i += 1;
                self.pide("{")?;
                let c = self.cuerpo()?;
                let at = if self.come("catch") { self.pide("(")?; let n = self.id()?; self.pide(")")?; self.pide("{")?; Some((n, self.cuerpo()?)) } else { None };
                let f = if self.come("finally") { self.pide("{")?; self.cuerpo()? } else { vec![] };
                St::Intenta(c, at, f)
            }
            "throw" => { self.i += 1; let e = self.expr()?; self.fin_st()?; St::Lanza(e) }
            _ => { let e = self.expr()?; self.fin_st()?; St::E(e) }
        })
    }
    fn expr(&mut self) -> RA<E> { let mut e = self.asig()?; while self.come(",") { e = E::Coma(Box::new(e), Box::new(self.asig()?)); } Ok(e) }
    fn asig(&mut self) -> RA<E> {
        self.h += 1;
        if self.h > TOPE_NIDO { return Err("hondo"); }
        let a = self.bin(0)?;
        let r = if self.come("?") { let x = self.asig()?; self.pide(":")?; let y = self.asig()?; E::Si(Box::new(a), Box::new(x), Box::new(y)) }
        else if let Some((_, op)) = ASIGNA.iter().find(|(s, _)| self.es(s)) { self.i += 1; E::As(*op, Box::new(a), Box::new(self.asig()?)) }
        else { a };
        self.h -= 1;
        Ok(r)
    }
    fn bin(&mut self, n: usize) -> RA<E> {
        if n == NIVELES.len() { return self.un(); }
        let mut a = self.bin(n + 1)?;
        while let Some(op) = NIVELES[n].iter().find(|o| self.es(o)) {
            self.i += 1;
            let b = Box::new(self.bin(n + 1)?);
            a = match *op { "||" => E::O(Box::new(a), b), "&&" => E::Y(Box::new(a), b), o => E::Bin(o, Box::new(a), b) };
        }
        Ok(a)
    }
    fn un(&mut self) -> RA<E> {
        for o in ["!", "-", "+", "~", "typeof", "void", "delete"] { if self.come(o) { return Ok(E::Un(o, Box::new(self.un()?))); } }
        for (o, d) in [("++", 1.0), ("--", -1.0)] { if self.come(o) { return Ok(E::Inc(true, d, Box::new(self.un()?))); } }
        let mut e = self.post()?;
        for (o, d) in [("++", 1.0), ("--", -1.0)] { if self.es(o) && !self.salto() { self.i += 1; e = E::Inc(false, d, Box::new(e)); } }
        Ok(e)
    }
    fn args(&mut self) -> RA<Vec<E>> { self.pide("(")?; let mut v = vec![]; while !self.come(")") { if self.fin() { return Err(")"); } v.push(self.asig()?); self.come(","); } Ok(v) }
    fn post(&mut self) -> RA<E> {
        let mut e = if self.come("new") {
            let mut c = self.atomo()?;
            while self.come(".") { c = E::Mi(Box::new(c), self.id()?); }
            let a = if self.es("(") { self.args()? } else { vec![] };
            E::Nuevo(Box::new(c), a)
        } else { self.atomo()? };
        loop {
            if self.come(".") { e = E::Mi(Box::new(e), self.id()?); }
            else if self.come("[") { let k = self.expr()?; self.pide("]")?; e = E::In(Box::new(e), Box::new(k)); }
            else if self.es("(") { e = E::Llama(Box::new(e), self.args()?); }
            else { return Ok(e); }
        }
    }
    fn atomo(&mut self) -> RA<E> {
        let t = self.ve().clone();
        Ok(match t {
            T::N(n) => { self.i += 1; E::N(n) }
            T::S(s) => { self.i += 1; E::S(s) }
            T::I(x) => match &*x {
                "function" => E::Fun(self.def()?),
                "true" => { self.i += 1; E::Lit(V::B(true)) }
                "false" => { self.i += 1; E::Lit(V::B(false)) }
                "null" => { self.i += 1; E::Lit(V::Nulo) }
                "undefined" => { self.i += 1; E::Lit(V::Nada) }
                "this" => { self.i += 1; E::Este }
                _ => { self.i += 1; E::Id(x) }
            },
            T::P("(") => { self.i += 1; let e = self.expr()?; self.pide(")")?; e }
            T::P("[") => { self.i += 1; let mut v = vec![]; while !self.come("]") { if self.fin() { return Err("]"); } v.push(self.asig()?); self.come(","); } E::Lista(v) }
            T::P("{") => {
                self.i += 1;
                let mut v = vec![];
                while !self.come("}") {
                    let k = match self.ve().clone() { T::I(k) | T::S(k) => k, T::N(n) => num_txt(n).into(), _ => return Err("clave") };
                    self.i += 1;
                    self.pide(":")?;
                    v.push((k, self.asig()?));
                    self.come(",");
                }
                E::Objeto(v)
            }
            _ => return Err("valor"),
        })
    }
}
/// Lee un programa entero. Lo que no se entiende se salta (una función, una orden) y se cuenta.
fn analizar(c: &str) -> (Vec<St>, u32) {
    let mut an = An { t: trozar(c), i: 0, h: 0 };
    let (mut v, mut fallas) = (vec![], 0);
    while !an.fin() {
        let d = an.i;
        an.h = 0;
        match an.st() {
            Ok(s) => v.push(s),
            Err(_) => {
                fallas += 1;
                an.i = d;
                let mut hondo = 0;
                loop {
                    match an.ve() { T::Fin => break, T::P("{") => hondo += 1, T::P("}") => { hondo -= 1; if hondo <= 0 { an.i += 1; break; } } T::P(";") if hondo == 0 => { an.i += 1; break; } _ => {} }
                    an.i += 1;
                }
            }
        }
    }
    (v, fallas)
}

// ───────────────────────────── correrlo ─────────────────────────────

/// Dónde viven los nombres: el de todo el programa y, encima, el de cada llamada.
#[derive(Clone)]
pub struct Amb(Rc<AmbD>);
struct AmbD { v: RefCell<HashMap<Rc<str>, V>>, padre: Option<Amb> }
impl Amb {
    fn nuevo(padre: Option<Amb>) -> Amb { Amb(Rc::new(AmbD { v: RefCell::new(HashMap::new()), padre })) }
    fn busca(&self, n: &str) -> Option<V> { let mut a = self; loop { if let Some(v) = a.0.v.borrow().get(n) { return Some(v.clone()); } a = a.0.padre.as_ref()?; } }
    fn pone(&self, n: &str, v: V) -> bool {
        let mut a = self;
        loop {
            if a.0.v.borrow().contains_key(n) { let viejo = a.0.v.borrow_mut().insert(n.into(), v); drop(viejo); return true; }
            match a.0.padre.as_ref() { Some(p) => a = p, None => return false }
        }
    }
    fn declara(&self, n: Rc<str>, v: V) { let viejo = self.0.v.borrow_mut().insert(n, v); drop(viejo); }
    fn propia(&self, n: &str) -> bool { self.0.v.borrow().contains_key(n) }
    fn raiz(&self) -> &Amb { let mut a = self; while let Some(p) = a.0.padre.as_ref() { a = p; } a }
}
enum Corte { Corta, Sigue, Vuelve(V), Lanza(V), Tope }
type Res<X> = Result<X, Corte>;
enum Dest { Nombre(Rc<str>), Prop(V, String), Ninguno }
const CASA: [&str; 16] = ["eval", "Math", "parseInt", "parseFloat", "isNaN", "isFinite", "String", "Number", "Boolean", "Array", "Object", "Date", "escape", "unescape", "encodeURIComponent", "decodeURIComponent"];
struct Maq<'a> { mundo: &'a mut dyn Mundo, pasos: u32, hondo: u32, fallas: u32, azar: u64, bytes: usize, raiz: Amb }
impl Maq<'_> {
    fn paso(&mut self) -> Res<()> { self.pasos += 1; if self.pasos > TOPE_PASOS { Err(Corte::Tope) } else { Ok(()) } }
    /// Lleva la cuenta de lo que el programa va fabricando: un texto enorme o demasiados cortan la corrida.
    fn pesa(&mut self, v: V) -> Res<V> {
        let n = match &v { V::S(s) => s.len(), V::O(o) => o.try_borrow().map_or(0, |o| o.lista.as_ref().map_or(0, |l| l.len() * 16)), _ => 0 };
        self.bytes += n;
        if self.bytes > TOPE_BYTES || matches!(&v, V::S(_) if n > TOPE_TEXTO) { Err(Corte::Tope) } else { Ok(v) }
    }
    fn bloque(&mut self, v: &[St], a: &Amb) -> Res<()> { for s in v { self.st(s, a)?; } Ok(()) }
    /// Una vuelta de un ciclo: dice si hay que salir de él.
    fn vuelta(&mut self, s: &St, a: &Amb) -> Res<bool> { self.paso()?; match self.st(s, a) { Err(Corte::Corta) => Ok(true), Err(Corte::Sigue) | Ok(()) => Ok(false), Err(e) => Err(e) } }
    fn st(&mut self, s: &St, a: &Amb) -> Res<()> {
        self.paso()?;
        match s {
            St::E(e) => { self.ex(e, a)?; }
            St::Var(v) => for (n, e) in v { match e { Some(e) => { let x = self.ex(e, a)?; a.declara(n.clone(), x); } None => if !a.propia(n) { a.declara(n.clone(), V::Nada); } } },
            St::Fun(_) | St::Vacio => {}
            St::Si(c, s1, s2) => { if cierto(&self.ex(c, a)?) { self.st(s1, a)?; } else if let Some(s2) = s2 { self.st(s2, a)?; } }
            St::Para(ini, c, p, cuerpo) => {
                if let Some(i) = ini { self.st(i, a)?; }
                loop {
                    if let Some(c) = c { if !cierto(&self.ex(c, a)?) { break; } }
                    if self.vuelta(cuerpo, a)? { break; }
                    if let Some(p) = p { self.ex(p, a)?; }
                }
            }
            St::ParaEn(n, o, cuerpo) => {
                let o = self.ex(o, a)?;
                let claves: Vec<Rc<str>> = match &o { V::O(o) => { let o = o.borrow(); let mut k: Vec<Rc<str>> = (0..o.lista.as_ref().map_or(0, |l| l.len())).map(|i| Rc::from(i.to_string())).collect(); k.extend(o.orden.iter().filter(|k| o.p.contains_key(*k)).cloned()); k } _ => vec![] };
                for k in claves { self.pon_nombre(n, V::S(k), a); if self.vuelta(cuerpo, a)? { break; } }
            }
            St::Mientras(c, cuerpo) => while cierto(&self.ex(c, a)?) { if self.vuelta(cuerpo, a)? { break; } },
            St::Haz(cuerpo, c) => loop { if self.vuelta(cuerpo, a)? || !cierto(&self.ex(c, a)?) { break; } },
            St::Vuelve(e) => { let v = match e { Some(e) => self.ex(e, a)?, None => V::Nada }; return Err(Corte::Vuelve(v)); }
            St::Corta => return Err(Corte::Corta),
            St::Sigue => return Err(Corte::Sigue),
            St::Bloque(v) => self.bloque(v, a)?,
            St::Elige(d, casos) => {
                let d = self.ex(d, a)?;
                let mut desde = None;
                for (i, (c, _)) in casos.iter().enumerate() { if let Some(c) = c { let x = self.ex(c, a)?; if igual(&d, &x, true) { desde = Some(i); break; } } }
                if let Some(i) = desde.or_else(|| casos.iter().position(|c| c.0.is_none())) {
                    'f: for (_, cuerpo) in &casos[i..] { for s in cuerpo { match self.st(s, a) { Err(Corte::Corta) => break 'f, r => r? } } }
                }
            }
            St::Intenta(cuerpo, atrapa, fin) => {
                let r = match self.bloque(cuerpo, a) { Err(Corte::Lanza(v)) => match atrapa { Some((n, c)) => { a.declara(n.clone(), v); self.bloque(c, a) } None => Err(Corte::Lanza(v)) }, r => r };
                self.bloque(fin, a)?;
                r?;
            }
            St::Lanza(e) => { let v = self.ex(e, a)?; return Err(Corte::Lanza(v)); }
        }
        Ok(())
    }
    fn nombre(&mut self, n: &str, a: &Amb) -> V {
        if let Some(v) = a.busca(n) { return v; }
        if let Some(c) = CASA.iter().find(|c| **c == n) { return V::Nat(*c); }
        match n { "NaN" => V::N(f64::NAN), "Infinity" => V::N(f64::INFINITY), _ => self.mundo.global(n).unwrap_or(V::Nada) }
    }
    fn pon_nombre(&mut self, n: &Rc<str>, v: V, a: &Amb) { if !a.pone(n, v.clone()) && !self.mundo.poner_global(n, &v) { a.raiz().declara(n.clone(), v); } }
    fn destino(&mut self, t: &E, a: &Amb) -> Res<Dest> {
        Ok(match t {
            E::Id(n) => Dest::Nombre(n.clone()),
            E::Mi(o, n) => Dest::Prop(self.ex(o, a)?, n.to_string()),
            E::In(o, k) => { let b = self.ex(o, a)?; let k = self.ex(k, a)?; Dest::Prop(b, clave(&k)) }
            _ => Dest::Ninguno,
        })
    }
    fn lee_d(&mut self, d: &Dest, a: &Amb) -> V { match d { Dest::Nombre(n) => self.nombre(n, a), Dest::Prop(b, k) => self.leer(b, k), Dest::Ninguno => V::Nada } }
    fn pon_d(&mut self, d: &Dest, v: V, a: &Amb) { match d { Dest::Nombre(n) => self.pon_nombre(n, v, a), Dest::Prop(b, k) => self.poner(b, k, v), Dest::Ninguno => {} } }
    fn varios(&mut self, v: &[E], a: &Amb) -> Res<Vec<V>> { let mut l = Vec::with_capacity(v.len()); for x in v { l.push(self.ex(x, a)?); } Ok(l) }
    fn ex(&mut self, e: &E, a: &Amb) -> Res<V> {
        self.paso()?;
        Ok(match e {
            E::N(n) => V::N(*n),
            E::S(s) => V::S(s.clone()),
            E::Lit(v) => v.clone(),
            E::Id(n) => self.nombre(n, a),
            E::Este => a.busca("this").unwrap_or(V::Nada),
            E::Lista(v) => lista(self.varios(v, a)?),
            E::Objeto(v) => { let mut o = Obj::default(); for (k, x) in v { let x = self.ex(x, a)?; o.pon(k.clone(), x); } V::O(Rc::new(RefCell::new(o))) }
            E::Fun(d) => cierra(d, a),
            E::Mi(o, n) => { let b = self.ex(o, a)?; self.leer(&b, n) }
            E::In(o, k) => { let b = self.ex(o, a)?; let k = self.ex(k, a)?; self.leer(&b, &clave(&k)) }
            E::Llama(f, args) => {
                let r = match &**f {
                    E::Mi(o, n) => { let b = self.ex(o, a)?; let v = self.varios(args, a)?; self.metodo(&b, n, v)? }
                    E::In(o, k) => { let b = self.ex(o, a)?; let k = self.ex(k, a)?; let v = self.varios(args, a)?; self.metodo(&b, &clave(&k), v)? }
                    f => { let f = self.ex(f, a)?; let v = self.varios(args, a)?; self.llama(&f, V::Nada, v)? }
                };
                self.pesa(r)?
            }
            E::Nuevo(c, args) => {
                let c = self.ex(c, a)?;
                let v = self.varios(args, a)?;
                match &c {
                    V::Nat("Array") => { let l = match &v[..] { [V::N(n)] => lista(vec![V::Nada; (n.max(0.0) as usize).min(TOPE_LISTA)]), _ => lista(v) }; self.pesa(l)? }
                    V::Nat("Object") => V::O(Rc::new(RefCell::new(Obj::default()))),
                    V::Nat("Date") => { let mut r = self.mundo.reloj(); if let [V::N(ms)] = &v[..] { r[0] = *ms; } V::O(Rc::new(RefCell::new(Obj { fecha: Some(r), ..Default::default() }))) }
                    V::Nat(n @ ("String" | "Number" | "Boolean")) => self.nativa(n, &v),
                    V::F(f) => { let o = V::O(Rc::new(RefCell::new(Obj { proto: Some(f.proto.clone()), ..Default::default() }))); match self.llama(&c, o.clone(), v)? { r @ V::O(_) => r, _ => o } }
                    _ => { self.fallas += 1; V::Nada }
                }
            }
            E::Un(o, x) => {
                if *o == "delete" { if let Dest::Prop(V::O(ob), k) = self.destino(x, a)? { let viejo = ob.borrow_mut().p.remove(k.as_str()); drop(viejo); } return Ok(V::B(true)); }
                let v = self.ex(x, a)?;
                match *o { "!" => V::B(!cierto(&v)), "-" => V::N(-num(&v)), "+" => V::N(num(&v)), "~" => V::N(!ent(&v) as f64), "typeof" => V::S(tipo(&v).into()), _ => V::Nada }
            }
            E::Bin(o, x, y) => { let (x, y) = (self.ex(x, a)?, self.ex(y, a)?); self.pesa(op2(o, &x, &y))? }
            E::Y(x, y) => { let v = self.ex(x, a)?; if cierto(&v) { self.ex(y, a)? } else { v } }
            E::O(x, y) => { let v = self.ex(x, a)?; if cierto(&v) { v } else { self.ex(y, a)? } }
            E::Si(c, x, y) => if cierto(&self.ex(c, a)?) { self.ex(x, a)? } else { self.ex(y, a)? },
            E::As(op, t, v) => {
                let d = self.destino(t, a)?;
                let x = match op { Some(o) => { let act = self.lee_d(&d, a); let n = self.ex(v, a)?; self.pesa(op2(o, &act, &n))? } None => self.ex(v, a)? };
                self.pon_d(&d, x.clone(), a);
                x
            }
            E::Inc(pre, d, t) => { let dst = self.destino(t, a)?; let act = num(&self.lee_d(&dst, a)); self.pon_d(&dst, V::N(act + d), a); V::N(if *pre { act + d } else { act }) }
            E::Coma(x, y) => { self.ex(x, a)?; self.ex(y, a)? }
        })
    }
    /// Declara de entrada las funciones con nombre de un cuerpo: se pueden llamar antes de donde están escritas.
    fn alzar(&mut self, v: &[St], a: &Amb) {
        for s in v {
            match s {
                St::Fun(d) => if let Some(n) = &d.nombre { a.declara(n.clone(), cierra(d, a)); },
                St::Bloque(b) => self.alzar(b, a),
                St::Si(_, x, y) => { self.alzar(std::slice::from_ref(&**x), a); if let Some(y) = y { self.alzar(std::slice::from_ref(&**y), a); } }
                _ => {}
            }
        }
    }
    fn llama(&mut self, f: &V, este: V, args: Vec<V>) -> Res<V> {
        match f {
            V::F(fun) => {
                if self.hondo >= TOPE_HONDO { return Err(Corte::Tope); }
                let a = Amb::nuevo(Some(fun.amb.clone()));
                for (i, p) in fun.def.par.iter().enumerate() { a.declara(p.clone(), arg(&args, i)); }
                a.declara("this".into(), este);
                a.declara("arguments".into(), lista(args));
                self.alzar(&fun.def.cuerpo, &a);
                self.hondo += 1;
                let r = self.bloque(&fun.def.cuerpo, &a);
                self.hondo -= 1;
                // las funciones que nacieron adentro y no salieron se sueltan: si no, quedarían amarradas a esta llamada
                let propias: Vec<Rc<str>> = a.0.v.borrow().iter().filter(|(_, v)| matches!(v, V::F(f) if Rc::strong_count(f) == 1 && Rc::ptr_eq(&f.amb.0, &a.0))).map(|(k, _)| k.clone()).collect();
                for k in propias { let v = a.0.v.borrow_mut().remove(&k); drop(v); }
                match r { Ok(()) | Err(Corte::Corta | Corte::Sigue) => Ok(V::Nada), Err(Corte::Vuelve(v)) => Ok(v), Err(e) => Err(e) }
            }
            // un texto corto que se corre como programa, en lo general (las pieles lo usan para armar nombres de piezas)
            V::Nat("eval") => {
                let Some(V::S(c)) = args.first() else { return Ok(arg(&args, 0)) };
                if c.len() > 4000 { self.fallas += 1; return Ok(V::Nada); }
                if self.hondo >= TOPE_HONDO { return Err(Corte::Tope); }
                let ((v, f), g, mut ult) = (analizar(c), self.raiz.clone(), V::Nada);
                self.fallas += f;
                self.alzar(&v, &g);
                self.hondo += 1;
                let mut r = Ok(());
                for s in &v { r = match s { St::E(e) => self.ex(e, &g).map(|x| ult = x), s => self.st(s, &g) }; if r.is_err() { break; } }
                self.hondo -= 1;
                r.map(|_| ult)
            }
            V::Nat(n) => Ok(self.nativa(n, &args)),
            _ => { self.fallas += 1; Ok(V::Nada) }
        }
    }
    fn nativa(&mut self, n: &str, a: &[V]) -> V {
        match n {
            "parseInt" => {
                let t = txt(&arg(a, 0));
                let (neg, t) = match t.trim().strip_prefix('-') { Some(r) => (true, r.to_string()), None => (false, t.trim().trim_start_matches('+').to_string()) };
                let mut base = a.get(1).map_or(0, |b| num(b) as u32);
                let t = match t.strip_prefix("0x").or(t.strip_prefix("0X")) { Some(r) if base == 0 || base == 16 => { base = 16; r.to_string() } _ => t };
                if !(2..=36).contains(&base) { base = 10; }
                let d: String = t.chars().take_while(|c| c.is_digit(base)).collect();
                if d.is_empty() { V::N(f64::NAN) } else { let x = d.chars().fold(0.0, |s, c| s * base as f64 + c.to_digit(base).unwrap_or(0) as f64); V::N(if neg { -x } else { x }) }
            }
            "parseFloat" => {
                let t = txt(&arg(a, 0));
                let t = t.trim();
                // el trozo más largo del comienzo que sea un número
                (1..=t.len().min(40)).rev().filter(|i| t.is_char_boundary(*i)).find_map(|i| t[..i].parse::<f64>().ok().filter(|_| !t[..i].ends_with(|c: char| c.is_alphabetic()))).map_or(V::N(f64::NAN), V::N)
            }
            "isNaN" => V::B(num(&arg(a, 0)).is_nan()),
            "isFinite" => V::B(num(&arg(a, 0)).is_finite()),
            "String" => V::S(a.first().map_or(String::new(), txt).into()),
            "Number" => V::N(a.first().map_or(0.0, num)),
            "Boolean" => V::B(cierto(&arg(a, 0))),
            "Array" => lista(a.to_vec()),
            "Object" => V::O(Rc::new(RefCell::new(Obj::default()))),
            "Date" => V::S("".into()),
            "escape" | "unescape" | "encodeURIComponent" | "decodeURIComponent" => V::S(txt(&arg(a, 0)).into()),
            _ => V::Nada,
        }
    }
    fn leer(&mut self, b: &V, k: &str) -> V {
        match b {
            V::H(h) => self.mundo.leer(*h, &k.to_lowercase()),
            V::S(s) => if k == "length" { V::N(s.chars().count() as f64) } else if let Ok(i) = k.parse::<usize>() { s.chars().nth(i).map_or(V::Nada, |c| V::S(c.to_string().into())) } else { V::Nada },
            V::O(o) => {
                let ob = o.borrow();
                if let Some(l) = &ob.lista { if k == "length" { return V::N(l.len() as f64); } if let Ok(i) = k.parse::<usize>() { return l.get(i).cloned().unwrap_or(V::Nada); } }
                if let Some(v) = ob.p.get(k) { return v.clone(); }
                let mut pr = ob.proto.clone();
                drop(ob);
                for _ in 0..16 {
                    let Some(p) = pr else { break };
                    if let Some(v) = p.borrow().p.get(k) { return v.clone(); }
                    pr = p.borrow().proto.clone();
                }
                V::Nada
            }
            V::F(f) => match k { "prototype" => V::O(f.proto.clone()), "length" => V::N(f.def.par.len() as f64), _ => V::Nada },
            V::Nat("Math") => match k { "PI" => V::N(std::f64::consts::PI), "E" => V::N(std::f64::consts::E), _ => V::Nada },
            V::Nat("Number") => match k { "MAX_VALUE" => V::N(f64::MAX), "MIN_VALUE" => V::N(f64::MIN_POSITIVE), _ => V::Nada },
            V::Nada | V::Nulo => { self.fallas += 1; V::Nada }
            _ => V::Nada,
        }
    }
    fn poner(&mut self, b: &V, k: &str, v: V) {
        match b {
            V::H(h) => self.mundo.poner(*h, &k.to_lowercase(), &v),
            V::O(o) => {
                let Ok(mut ob) = o.try_borrow_mut() else { return };
                if let Some(l) = &mut ob.lista {
                    if let Ok(i) = k.parse::<usize>() { if i < TOPE_LISTA { if i >= l.len() { l.resize(i + 1, V::Nada); } l[i] = v; } return; }
                    if k == "length" { let n = (num(&v).max(0.0) as usize).min(TOPE_LISTA); l.resize(n, V::Nada); return; }
                }
                ob.pon(k.into(), v);
            }
            V::Nada | V::Nulo => self.fallas += 1,
            _ => {}
        }
    }
    fn metodo(&mut self, b: &V, n: &str, a: Vec<V>) -> Res<V> {
        Ok(match b {
            V::H(h) => self.mundo.llamar(*h, &n.to_lowercase(), &a),
            V::S(s) => txt_metodo(s, n, &a),
            V::N(x) => match n { "toFixed" => V::S(format!("{:.*}", num(&arg(&a, 0)).clamp(0.0, 20.0) as usize, x).into()), _ => V::S(num_txt(*x).into()) },
            V::B(x) => V::S(x.to_string().into()),
            V::Nat("Math") => V::N(mate(n, &a, &mut self.azar)),
            V::Nat("String") if n == "fromCharCode" => V::S(a.iter().filter_map(|c| char::from_u32(num(c) as u32)).collect::<String>().into()),
            V::F(_) if n == "call" => { let este = arg(&a, 0); return self.llama(b, este, a.into_iter().skip(1).collect()); }
            V::F(_) if n == "apply" => { let args = match arg(&a, 1) { V::O(o) => { let l = o.borrow().lista.clone(); l.unwrap_or_default() } _ => vec![] }; return self.llama(b, arg(&a, 0), args); }
            V::O(o) => {
                let propia = self.leer(b, n);
                if matches!(propia, V::F(_) | V::Nat(_)) { return self.llama(&propia, b.clone(), a); }
                let (es_lista, fecha) = { let ob = o.borrow(); (ob.lista.is_some(), ob.fecha) };
                if es_lista { return self.lista_metodo(o, n, a); }
                match (fecha, n) {
                    (Some(f), _) => fecha_metodo(&f, n),
                    (_, "toString" | "valueOf") => V::S(txt(b).into()),
                    (_, "hasOwnProperty") => V::B(o.borrow().p.contains_key(txt(&arg(&a, 0)).as_str())),
                    _ => { self.fallas += 1; V::Nada }
                }
            }
            _ => { self.fallas += 1; V::Nada }
        })
    }
    fn lista_metodo(&mut self, o: &Rc<RefCell<Obj>>, n: &str, a: Vec<V>) -> Res<V> {
        // las que solo miran trabajan sobre una copia; el comparador de «sort» corre programa y la lista se saca primero
        let l = match n { "push" | "pop" | "shift" | "unshift" | "reverse" | "splice" => None, "sort" => o.borrow_mut().lista.take(), _ => o.borrow().lista.clone() };
        if let Some(mut l) = l {
            return Ok(match n {
                "sort" => {
                    let cmp = a.first().filter(|f| matches!(f, V::F(_) | V::Nat(_))).cloned();
                    let mut corte = None;
                    'f: for i in 1..l.len().min(3000) {
                        let mut j = i;
                        while j > 0 {
                            let mayor = match &cmp { Some(f) => match self.llama(f, V::Nada, vec![l[j - 1].clone(), l[j].clone()]) { Ok(r) => num(&r) > 0.0, Err(e) => { corte = Some(e); break 'f; } }, None => txt(&l[j - 1]) > txt(&l[j]) };
                            if !mayor { break; }
                            l.swap(j - 1, j);
                            j -= 1;
                        }
                    }
                    o.borrow_mut().lista = Some(l);
                    if let Some(e) = corte { return Err(e); }
                    V::O(o.clone())
                }
                "join" => { let s = a.first().filter(|s| !matches!(s, V::Nada)).map_or(",".to_string(), txt); V::S(l.iter().map(|x| match x { V::Nada | V::Nulo => String::new(), x => txt(x) }).collect::<Vec<_>>().join(&s).into()) }
                "slice" => { let (d, h) = rango(&a, l.len()); lista(l[d..h].to_vec()) }
                "concat" => { for x in &a { match x { V::O(y) if y.borrow().lista.is_some() => l.extend(y.borrow().lista.iter().flatten().cloned()), x => l.push(x.clone()) } } l.truncate(TOPE_LISTA); lista(l) }
                "indexOf" => V::N(l.iter().position(|x| igual(x, &arg(&a, 0), true)).map_or(-1.0, |i| i as f64)),
                "toString" => V::S(txt(&lista(l)).into()),
                _ => { self.fallas += 1; V::Nada }
            });
        }
        let mut ob = o.borrow_mut();
        let Some(l) = ob.lista.as_mut() else { return Ok(V::Nada) };
        Ok(match n {
            "push" => { for x in a { if l.len() < TOPE_LISTA { l.push(x); } } V::N(l.len() as f64) }
            "pop" => l.pop().unwrap_or(V::Nada),
            "shift" => if l.is_empty() { V::Nada } else { l.remove(0) },
            "unshift" => { for (i, x) in a.into_iter().enumerate() { if l.len() < TOPE_LISTA { l.insert(i.min(l.len()), x); } } V::N(l.len() as f64) }
            "reverse" => { l.reverse(); V::O(o.clone()) }
            "splice" => { let d = rango(&a[..a.len().min(1)], l.len()).0; let c = a.get(1).map_or(l.len() - d, |c| (num(c).max(0.0) as usize).min(l.len() - d)); let fuera: Vec<V> = l.splice(d..d + c, a.iter().skip(2).cloned()).collect(); l.truncate(TOPE_LISTA); lista(fuera) }
            _ => V::Nada,
        })
    }
}
fn cierra(d: &Rc<Def>, a: &Amb) -> V { V::F(Rc::new(Fun { def: d.clone(), amb: a.clone(), proto: Rc::new(RefCell::new(Obj::default())) })) }
/// De dónde a dónde, como lo entiende «slice»: los negativos cuentan desde el final.
fn rango(a: &[V], n: usize) -> (usize, usize) {
    let lugar = |v: Option<&V>, de: usize| match v { None | Some(V::Nada) => de, Some(v) => { let x = num(v); if x.is_nan() { 0 } else if x < 0.0 { (n as f64 + x).max(0.0) as usize } else { (x as usize).min(n) } } };
    let (d, h) = (lugar(a.first(), 0), lugar(a.get(1), n));
    (d, h.max(d))
}
fn txt_metodo(s: &str, n: &str, a: &[V]) -> V {
    let c: Vec<char> = s.chars().collect();
    let de = |v: &[char]| V::S(v.iter().collect::<String>().into());
    let tope = |v: Option<&V>, de: usize| match v { None | Some(V::Nada) => de, Some(v) => { let x = num(v); if x.is_nan() || x < 0.0 { 0 } else { (x as usize).min(c.len()) } } };
    match n {
        "charAt" => de(&c[tope(a.first(), 0).min(c.len())..(tope(a.first(), 0) + 1).min(c.len())]),
        "charCodeAt" => c.get(tope(a.first(), 0)).map_or(V::N(f64::NAN), |x| V::N(*x as u32 as f64)),
        "indexOf" | "lastIndexOf" => {
            let b: Vec<char> = txt(&arg(a, 0)).chars().collect();
            let desde = tope(a.get(1), 0);
            let calza = |i: &usize| c[*i..].starts_with(&b);
            let r = if b.len() > c.len() { None } else if n == "indexOf" { (desde..=c.len() - b.len()).find(calza) } else { (0..=c.len() - b.len()).rev().find(calza) };
            V::N(r.map_or(-1.0, |i| i as f64))
        }
        "substring" => { let (d, h) = (tope(a.first(), 0), tope(a.get(1), c.len())); de(&c[d.min(h)..d.max(h)]) }
        "substr" => { let d = rango(&a[..a.len().min(1)], c.len()).0; let l = a.get(1).filter(|v| !matches!(v, V::Nada)).map_or(c.len() - d, |v| (num(v).max(0.0) as usize).min(c.len() - d)); de(&c[d..d + l]) }
        "slice" => { let (d, h) = rango(a, c.len()); de(&c[d..h]) }
        "toLowerCase" => V::S(s.to_lowercase().into()),
        "toUpperCase" => V::S(s.to_uppercase().into()),
        "split" => match a.first() {
            None | Some(V::Nada) => lista(vec![V::S(s.into())]),
            Some(x) => { let x = txt(x); if x.is_empty() { lista(c.iter().map(|ch| V::S(ch.to_string().into())).collect()) } else { lista(s.split(x.as_str()).take(TOPE_LISTA).map(|p| V::S(p.into())).collect()) } }
        },
        "replace" => { let (de, por) = (txt(&arg(a, 0)), txt(&arg(a, 1))); V::S(if de.is_empty() { s.to_string() } else { s.replacen(&de, &por, 1) }.into()) }
        "concat" => V::S((s.to_string() + &a.iter().map(txt).collect::<String>()).into()),
        "trim" => V::S(s.trim().into()),
        "toString" | "valueOf" => V::S(s.into()),
        _ => V::Nada,
    }
}
fn mate(n: &str, a: &[V], azar: &mut u64) -> f64 {
    let (x, y) = (a.first().map_or(f64::NAN, num), a.get(1).map_or(f64::NAN, num));
    match n {
        "floor" => x.floor(), "ceil" => x.ceil(), "round" => (x + 0.5).floor(), "abs" => x.abs(), "sqrt" => x.sqrt(), "sin" => x.sin(), "cos" => x.cos(), "tan" => x.tan(),
        "atan" => x.atan(), "atan2" => x.atan2(y), "log" => x.ln(), "exp" => x.exp(), "pow" => x.powf(y),
        "min" => a.iter().map(num).fold(f64::INFINITY, f64::min), "max" => a.iter().map(num).fold(f64::NEG_INFINITY, f64::max),
        "random" => { *azar ^= *azar << 13; *azar ^= *azar >> 7; *azar ^= *azar << 17; (*azar >> 11) as f64 / (1u64 << 53) as f64 }
        _ => f64::NAN,
    }
}
fn fecha_metodo(f: &[f64; 8], n: &str) -> V {
    match n {
        "getTime" | "valueOf" => V::N(f[0]), "getFullYear" | "getYear" => V::N(f[1]), "getMonth" => V::N(f[2]), "getDate" => V::N(f[3]), "getHours" => V::N(f[4]), "getMinutes" => V::N(f[5]),
        "getSeconds" => V::N(f[6]), "getDay" => V::N(f[7]), "getMilliseconds" => V::N(f[0].rem_euclid(1000.0).floor()), "getTimezoneOffset" => V::N(0.0),
        _ => V::S(format!("{:02}:{:02}:{:02}", f[4] as u32, f[5] as u32, f[6] as u32).into()),
    }
}

/// Un programa cargado: sus funciones y variables, que duran mientras dure la vista de la piel.
pub struct Programa { global: Amb, azar: u64, hechos: HashMap<String, Rc<Vec<St>>>, /** cuántas cosas no se entendieron o no existían */ pub fallas: u32 }
impl Programa {
    pub fn nuevo() -> Programa { Programa { global: Amb::nuevo(None), azar: 0x9E37_79B9_7F4A_7C15, hechos: HashMap::new(), fallas: 0 } }
    /// Carga un archivo de programa: registra sus funciones y corre lo que tenga suelto.
    pub fn cargar(&mut self, codigo: &str, mundo: &mut dyn Mundo) { let (v, f) = analizar(codigo); self.fallas += f; self.ejecutar(&v, mundo); }
    /// Corre un trozo (el de un evento, o una cuenta) y da su valor; `None` si se cortó por un tope o un error suyo.
    pub fn correr(&mut self, codigo: &str, mundo: &mut dyn Mundo) -> Option<V> {
        let v = match self.hechos.get(codigo) {
            Some(v) => v.clone(),
            None => { let (v, f) = analizar(codigo); self.fallas += f; let v = Rc::new(v); if self.hechos.len() < 2000 { self.hechos.insert(codigo.to_string(), v.clone()); } v }
        };
        self.ejecutar(&v, mundo)
    }
    /// Si el programa definió ese nombre.
    #[cfg(test)]
    fn tiene(&self, n: &str) -> bool { self.global.busca(n).is_some() }
    fn ejecutar(&mut self, v: &[St], mundo: &mut dyn Mundo) -> Option<V> {
        let mut m = Maq { mundo, pasos: 0, hondo: 0, fallas: 0, azar: self.azar, bytes: 0, raiz: self.global.clone() };
        m.alzar(v, &self.global);
        let (mut ult, mut bien) = (V::Nada, true);
        for s in v {
            let r = match s { St::E(e) => m.ex(e, &self.global).map(|x| ult = x), s => m.st(s, &self.global) };
            match r { Ok(()) => {} Err(Corte::Vuelve(x)) => { ult = x; break; } Err(_) => { bien = false; break; } }
        }
        self.azar = m.azar;
        self.fallas += m.fallas;
        bien.then_some(ult)
    }
}
// las funciones guardan dónde nacieron y ese lugar las guarda a ellas: al terminar hay que soltar el nudo
impl Drop for Programa { fn drop(&mut self) { let v = std::mem::take(&mut *self.global.0.v.borrow_mut()); drop(v); } }

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn evalua_textos() {
        let (mut p, mut m) = (Programa::nuevo(), Falso::default());
        p.cargar("var caja1 = 7, caja2 = 9; function suma(a) { return a + 1; }", &mut m);
        assert_eq!(num(&p.correr("eval('caja' + 2) + eval('suma(1)') + eval(5)", &mut m).unwrap()), 16.0);
        // uno que se llama a sí mismo sin fin: lo corta el tope
        assert!(p.correr("var t = 'eval(t)'; eval(t);", &mut m).is_none());
    }
    #[derive(Default)]
    struct Falso { v: HashMap<String, V>, dicho: Vec<String> }
    impl Mundo for Falso {
        fn global(&mut self, n: &str) -> Option<V> { (n == "cosa").then_some(V::H(7)) }
        fn leer(&mut self, _: u32, p: &str) -> V { self.v.get(p).cloned().unwrap_or(V::Nada) }
        fn poner(&mut self, _: u32, p: &str, v: &V) { self.v.insert(p.into(), v.clone()); }
        fn llamar(&mut self, _: u32, m: &str, a: &[V]) -> V { self.dicho.push(format!("{m}({})", a.iter().map(txt).collect::<Vec<_>>().join(","))); V::N(a.len() as f64) }
        fn reloj(&mut self) -> [f64; 8] { [0.0; 8] }
    }
    fn da(c: &str) -> String { let mut p = Programa::nuevo(); p.correr(c, &mut Falso::default()).map_or("CORTE".into(), |v| txt(&v)) }
    #[test]
    fn cuentas_y_textos() {
        assert_eq!(da("1 + 2 * 3"), "7");
        assert_eq!(da("'a' + 1 + 2"), "a12");
        assert_eq!(da("var x = 10; x += 5; x++; x"), "16");
        assert_eq!(da("(7 / 2) + ' ' + Math.floor(7 / 2) + ' ' + (7 % 3)"), "3.5 3 1");
        assert_eq!(da("'Hola Mundo'.substring(5).toUpperCase() + 'abc'.charAt(1) + 'a,b,c'.split(',').length"), "MUNDOb3");
        assert_eq!(da("parseInt('42px') + parseInt('ff', 16) + parseFloat('1.5e1x')"), "312");
        assert_eq!(da("var a = [3, 1, 2]; a.push(0); a.sort(); a.join('-') + a.length"), "0-1-2-34");
        assert_eq!(da("var a = [5, 30, 4]; a.sort(function (x, y) { return y - x; }); a.slice(0, 2) + '/' + a.concat([1]).length"), "30,5/4");
        assert_eq!(da("typeof nada + ' ' + typeof 'x' + ' ' + (null == undefined) + ' ' + (1 === '1') + ' ' + ('1' == 1)"), "undefined string true false true");
        assert_eq!(da("0x10 + (5 > 3 ? 1 : 2) + (1 << 4) + (true && 'si' ? 100 : 0)"), "133");
        assert_eq!(da("'abcdef'.indexOf('cd') + 'abcabc'.lastIndexOf('b') + 'x'.indexOf('z') + 'hola'.substr(1, 2) + 'hola'.slice(-2)"), "5olla");
    }
    #[test]
    fn funciones_y_vueltas() {
        assert_eq!(da("function f(n) { return n <= 1 ? 1 : n * f(n - 1); } f(5)"), "120");
        assert_eq!(da("var s = 0; for (var i = 0; i < 10; i++) { if (i == 3) continue; if (i == 6) break; s += i; } s"), "12");
        assert_eq!(da("var o = { a: 1, b: 'dos' }; var t = ''; for (var k in o) t += k + o[k]; t"), "a1bdos");
        assert_eq!(da("function c() { var n = 0; return function () { return ++n; }; } var g = c(); g(); g()"), "2");
        assert_eq!(da("function P(x) { this.x = x; } P.prototype.doble = function () { return this.x * 2; }; new P(21).doble()"), "42");
        assert_eq!(da("var r = ''; switch (2) { case 1: r += 'a'; case 2: r += 'b'; case 3: r += 'c'; break; default: r += 'd'; } r"), "bc");
        assert_eq!(da("var r = 0; try { throw 5; } catch (e) { r = e; } finally { r += 1; } r"), "6");
        assert_eq!(da("var i = 0\nwhile (i < 3) i++\ni"), "3");
        assert_eq!(da("var i = 0; do { i += 2 } while (i < 5); i"), "6");
        assert_eq!(da("antes(); function antes() { hecho = 'si'; } hecho"), "si");
    }
    #[test]
    fn el_mundo_y_los_topes() {
        let (mut p, mut m) = (Programa::nuevo(), Falso::default());
        p.cargar("var veces = 0; function toca() { veces++; cosa.Visible = !cosa.visible; cosa.moveTo(10, veces * 2, 300); }", &mut m);
        p.correr("toca(); toca();", &mut m);
        assert_eq!(m.dicho, ["moveto(10,2,300)", "moveto(10,4,300)"]);
        assert!(matches!(m.v.get("visible"), Some(V::B(false))));
        // lo que no existe no bota el programa; lo que no termina se corta, y el programa sigue sirviendo
        assert_eq!(txt(&p.correr("noExiste.algo.mas(); otraCosa(1); veces", &mut m).unwrap()), "2");
        assert!(p.correr("while (true) {}", &mut m).is_none());
        assert!(p.correr("function r() { return r(); } r()", &mut m).is_none());
        assert!(p.correr("var t = 'x'; while (true) t += t;", &mut m).is_none());
        assert!(p.correr("var l = [], g = 'xxxxxxxxxxxxxxxx'; while (g.length < 500000) g += g; while (true) l.push(g + l.length);", &mut m).is_none());
        assert!(p.correr("var l = []; while (true) l.push(new Array(90000));", &mut m).is_none());
        assert_eq!(txt(&p.correr("veces", &mut m).unwrap()), "2");
        // un trozo que no se entiende no arrastra al resto
        p.cargar("function mala() { var x = /abc/; with (x) {} }\nfunction buena() { return 'ok'; }", &mut m);
        assert_eq!(txt(&p.correr("buena()", &mut m).unwrap()), "ok");
        assert!(p.tiene("buena") && !p.tiene("mala"));
    }
}
