//! Connections between controls and numbers of the program, written as text while it runs, not compiled in:
//! ```text
//! speed: 0 .. 10 = 2          a slider of its own
//! arm.x: -5 .. 5              a slider tied to a number of the program; dragging the arm moves the slider too
//! wheel.rz = 90 * speed * t   a formula, computed again every frame
//! ```
//! A program gives names to its numbers with [`Props`]; `Scene` has them already.
use crate::gui::{Gui, Id};

/// Numbers of a program that can be reached by name. The name is looked up once, then the index is used.
pub trait Props { fn find(&self, name: &str) -> Option<usize>; fn get(&self, i: usize) -> f64; fn set(&mut self, i: usize, v: f64); }

#[derive(Clone, Copy)] enum Op { Num(f64), Var(usize), Neg, Bin(u8), Fun(fn(f64) -> f64) }
const FUNS: [(&str, fn(f64) -> f64); 9] = [("sin", f64::sin), ("cos", f64::cos), ("tan", f64::tan), ("sqrt", f64::sqrt), ("abs", f64::abs), ("exp", f64::exp), ("log", f64::ln), ("floor", f64::floor), ("sign", f64::signum)];
struct Var { name: String, v: f64, out: Option<usize> }
enum Rule { Slider(Id), Formula(Vec<Op>) }
#[derive(Default)] pub struct Binds { vars: Vec<Var>, rules: Vec<(usize, Rule, String)>, stack: Vec<f64> }

/// Recursive descent: sums of products of powers; writes operations in the order of evaluation.
struct Parser<'a, P: Props> { s: &'a [u8], i: usize, out: Vec<Op>, b: &'a mut Binds, p: &'a P }
impl<P: Props> Parser<'_, P> {
    fn peek(&mut self) -> u8 { while self.s.get(self.i) == Some(&b' ') { self.i += 1; } *self.s.get(self.i).unwrap_or(&0) }
    fn sum(&mut self) -> Result<(), String> { self.product()?; loop { let c = self.peek(); if c != b'+' && c != b'-' { return Ok(()); } self.i += 1; self.product()?; self.out.push(Op::Bin(c)); } }
    fn product(&mut self) -> Result<(), String> { self.unary()?; loop { let c = self.peek(); if c != b'*' && c != b'/' && c != b'%' { return Ok(()); } self.i += 1; self.unary()?; self.out.push(Op::Bin(c)); } }
    fn unary(&mut self) -> Result<(), String> { if self.peek() == b'-' { self.i += 1; self.unary()?; self.out.push(Op::Neg); return Ok(()); } self.atom()?; if self.peek() == b'^' { self.i += 1; self.unary()?; self.out.push(Op::Bin(b'^')); } Ok(()) }
    fn atom(&mut self) -> Result<(), String> { let c = self.peek(); let from = self.i; let text = |s: &[u8]| String::from_utf8_lossy(s).into_owned();
        if c == b'(' { self.i += 1; self.sum()?; if self.peek() != b')' { return Err("missing )".into()); } self.i += 1; return Ok(()); }
        if c.is_ascii_digit() || c == b'.' { while self.i < self.s.len() && (self.s[self.i].is_ascii_alphanumeric() || self.s[self.i] == b'.' || b"+-".contains(&self.s[self.i]) && b"eE".contains(&self.s[self.i - 1])) { self.i += 1; } let t = text(&self.s[from..self.i]); self.out.push(Op::Num(t.parse().map_err(|_| format!("{t:?} is not a number"))?)); return Ok(()); }
        if !c.is_ascii_alphabetic() && c != b'_' { return Err(if c == 0 { "something is missing at the end".into() } else { format!("unexpected {:?}", c as char) }); }
        while self.i < self.s.len() && (self.s[self.i].is_ascii_alphanumeric() || b"._".contains(&self.s[self.i])) { self.i += 1; } let t = text(&self.s[from..self.i]);
        if self.peek() == b'(' { let f = FUNS.iter().find(|f| f.0 == t).ok_or(format!("no function {t:?}"))?.1; self.i += 1; self.sum()?; if self.peek() != b')' { return Err("missing )".into()); } self.i += 1; self.out.push(Op::Fun(f)); return Ok(()); }
        if t == "pi" { self.out.push(Op::Num(std::f64::consts::PI)); return Ok(()); } let v = self.b.lookup(&t, self.p).ok_or(format!("unknown name {t:?}"))?; self.out.push(Op::Var(v)); Ok(()) }
}
fn compute(ops: &[Op], var: impl Fn(usize) -> f64, s: &mut Vec<f64>) -> f64 { s.clear(); for o in ops { match *o { Op::Num(x) => s.push(x), Op::Var(i) => s.push(var(i)), Op::Neg => { let a = s.pop().unwrap(); s.push(-a) } Op::Fun(f) => { let a = s.pop().unwrap(); s.push(f(a)) } Op::Bin(c) => { let b = s.pop().unwrap(); let a = s.pop().unwrap(); s.push(match c { b'+' => a + b, b'-' => a - b, b'*' => a * b, b'/' => a / b, b'%' => a.rem_euclid(b), _ => a.powf(b) }) } } } s[0] }
/// One formula alone, compiled once: `Formula::new("a * sin(x)", &["a", "x"])`, then `eval(&[2., 0.5], ..)` with the values in the same order.
pub struct Formula(Vec<Op>);
struct Nothing; impl Props for Nothing { fn find(&self, _: &str) -> Option<usize> { None } fn get(&self, _: usize) -> f64 { unreachable!() } fn set(&mut self, _: usize, _: f64) { unreachable!() } }
impl Formula {
    pub fn new(s: &str, names: &[&str]) -> Result<Formula, String> { let mut b = Binds::new(); b.vars.extend(names.iter().map(|n| Var { name: n.to_string(), v: 0., out: None })); let mut q = Parser { s: s.as_bytes(), i: 0, out: vec![], b: &mut b, p: &Nothing }; q.sum().map_err(|e| format!("{s:?}: {e}"))?; if q.peek() != 0 { return Err(format!("{s:?}: unexpected {:?}", &s[q.i..])); } Ok(Formula(q.out)) }
    /// Does it need the name number `i`?
    pub fn uses(&self, i: usize) -> bool { self.0.iter().any(|o| matches!(o, Op::Var(k) if *k == i)) }
    /// `stack`: memory, kept by the caller to avoid allocation.
    pub fn eval(&self, v: &[f64], stack: &mut Vec<f64>) -> f64 { compute(&self.0, |i| v[i], stack) }
}
impl Binds {
    pub fn new() -> Binds { Binds::default() }
    fn lookup(&mut self, n: &str, p: &impl Props) -> Option<usize> { self.vars.iter().position(|v| v.name == n).or_else(|| p.find(n).map(|k| { self.vars.push(Var { name: n.into(), v: p.get(k), out: Some(k) }); self.vars.len() - 1 })) }
    /// Give the formulas a number of the program, e.g. the time `t`. Also creates it.
    pub fn set(&mut self, name: &str, v: f64) { match self.vars.iter_mut().find(|x| x.name == name) { Some(x) => x.v = v, None => self.vars.push(Var { name: name.into(), v, out: None }) } }
    pub fn get(&self, name: &str) -> Option<f64> { self.vars.iter().find(|x| x.name == name).map(|x| x.v) }
    /// Add one line (see the top of this file); sliders appear in `panel`. A new line for the same name replaces the old one; `name =` alone removes it. The error says what is wrong.
    pub fn line(&mut self, gui: &mut Gui, panel: Id, p: &impl Props, s: &str) -> Result<(), String> { let s = s.trim(); let at = s.find([':', '=']).ok_or(format!("{s:?}: expected `name: low .. high` or `name = formula`"))?; let name = s[..at].trim(); let slider = s.as_bytes()[at] == b':'; let rest = s[at + 1..].trim(); let err = |e: String| format!("{s:?}: {e}");
        if name.is_empty() || !name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.') { return Err(err(format!("{name:?} is not a name"))); } if !slider && rest.is_empty() { return if self.remove(gui, name) { Ok(()) } else { Err(err("nothing to remove".into())) }; }
        let known = self.vars.iter().any(|v| v.name == name) || p.find(name).is_some(); if !known && name.contains('.') { return Err(err(format!("unknown name {name:?}"))); }
        let rule = if slider { let num = |t: &str| t.trim().parse::<f64>().ok().filter(|x| x.is_finite()).ok_or(err(format!("{:?} is not a number", t.trim()))); let (lo, hi) = rest.split_once("..").ok_or(err("expected low .. high".into()))?; let (hi, start) = match hi.split_once('=') { Some((h, v)) => (h, Some(num(v)?)), None => (hi, None) }; let (lo, hi) = (num(lo)?, num(hi)?); if lo >= hi { return Err(err(format!("{lo} is not below {hi}"))); } let now = start.or_else(|| self.get(name)).or_else(|| p.find(name).map(|k| p.get(k))).unwrap_or(lo); self.remove(gui, name);
                let id = gui.slider(panel, name, now, lo.min(now), hi.max(now)); if start.is_some() { gui.set_changed(id); } if !known { self.set(name, now); } Rule::Slider(id) }
            else { let mut q = Parser { s: rest.as_bytes(), i: 0, out: vec![], b: self, p }; q.sum().map_err(err)?; if q.peek() != 0 { return Err(err(format!("unexpected {:?}", &rest[q.i..]))); } let out = q.out; self.remove(gui, name); if !known { self.set(name, 0.); } Rule::Formula(out) };
        let v = self.lookup(name, p).unwrap(); self.rules.push((v, rule, s.into())); Ok(()) }
    fn remove(&mut self, gui: &mut Gui, name: &str) -> bool { let Some(k) = self.rules.iter().position(|r| self.vars[r.0].name == name) else { return false }; if let Rule::Slider(id) = self.rules.remove(k).1 { gui.show(id, false); } true }
    /// The lines in force, e.g. to save them.
    pub fn lines(&self) -> impl Iterator<Item = &str> { self.rules.iter().map(|r| r.2.as_str()) }
    /// Once per frame: read the program, then the sliders, then compute the formulas from top to bottom and write what changed. `Ok(true)` if the program was changed.
    pub fn run(&mut self, gui: &mut Gui, p: &mut impl Props) -> Result<bool, String> { let mut changed = false; for v in &mut self.vars { if let Some(k) = v.out { v.v = p.get(k); } }
        for (k, rule, text) in &self.rules { let old = self.vars[*k].v; let v = match rule {
                Rule::Slider(id) => { let mut v = old; if !gui.is_changed(*id) { let i = gui.get(*id); if v < i.lo || v > i.hi { gui.edit_item(*id, |i| { i.lo = i.lo.min(v); i.hi = i.hi.max(v); }); } } gui.sync(*id, &mut v); v }
                Rule::Formula(ops) => { let v = compute(ops, |i| self.vars[i].v, &mut self.stack); if !v.is_finite() { return Err(format!("{text:?} gives {v}")); } v } };
            self.vars[*k].v = v; if let Some(i) = self.vars[*k].out { if v as f32 != old as f32 { p.set(i, v); changed = true; } } } Ok(changed) }
}
