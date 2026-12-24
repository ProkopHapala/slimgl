//! The engine: objects made once by the script, then moved, computed and drawn every frame without it (../DESIGN.md section 13).
use slimgl::{gpu::*, gui::*, math::*, view3d::*, *};
use std::rc::Rc;

/// Numbers of an object that a script sets or ties to a formula; then u0..u31.
pub const PARTS: [&str; 19] = ["x", "y", "z", "rx", "ry", "rz", "ball", "stick", "wire", "rough", "metal", "coat", "height", "contours", "alpha", "show", "speed", "steps", "bank"];
const BALL: usize = 6; const ROUGH: usize = 9; const HEIGHT: usize = 12; const CONTOURS: usize = 13; const ALPHA: usize = 14; const SHOW: usize = 15; const SPEED: usize = 16; const STEPS: usize = 17; const BANK: usize = 18; const U: usize = 19;
/// Names known to every formula, before the names of the controls: time, and the variables of curves and tables.
pub const NAMES: [&str; 3] = ["t", "x", "i"];

/// Anything made of exact shapes and flat triangles.
#[derive(Default)] pub struct Body { pub pieces: Vec<Piece>, pub solids: Vec<Solid>, pub patches: Vec<Patch>, pub quads: Vec<Quad>, pub tris: Vec<([V3; 3], u32)>, pub stale: bool, pub glass: bool, r: Option<Rounds>, s: Option<Solids>, p: Option<Patches>, q: Option<Quads>, m: Option<Mesh> }
impl Body {
    pub fn clear(&mut self) { self.pieces.clear(); self.solids.clear(); self.patches.clear(); self.quads.clear(); self.tris.clear(); self.stale = true; self.glass = false; }
    /// Shaders are made only for the kinds of shapes that occur.
    fn upload(&mut self, gl: &Rc<Gl>) { if !std::mem::take(&mut self.stale) { return; }
        if self.r.is_some() || !self.pieces.is_empty() { self.r.get_or_insert_with(|| Rounds::new(gl)).set(&self.pieces); } if self.s.is_some() || !self.solids.is_empty() { self.s.get_or_insert_with(|| Solids::new(gl)).set(&self.solids); } if self.p.is_some() || !self.patches.is_empty() { self.p.get_or_insert_with(|| Patches::new(gl)).set(&self.patches); } if self.q.is_some() || !self.quads.is_empty() { self.q.get_or_insert_with(|| Quads::new(gl)).set(&self.quads); }
        if self.m.is_some() || !self.tris.is_empty() { let m = self.m.get_or_insert_with(|| Mesh::new(gl)); m.clear(); for (t, c) in &self.tris { m.tri(*t, *c); } m.upload(); } }
    fn draw(&self, c: &Camera) { if let Some(x) = &self.r { x.draw(c); } if let Some(x) = &self.s { x.draw(c); } if let Some(x) = &self.p { x.draw(c); } if let Some(x) = &self.q { x.draw(c); } if let Some(x) = &self.m { x.draw(c); } }
}
/// Values on a grid, computed by GLSL; drawn as a surface, as solid ground, or inside a plot.
pub struct Ground { pub f: Rc<Field>, pub fill: Shader, pub size: [f32; 4], /** `true`: solid, met by the ray, with walls down to the last number */ pub solid: Option<(bool, f32)>, pub shown: Vec<Id>, last: Option<[f32; 16]> }
/// Tiles of a sparse map, computed two per frame.
pub struct Tiles { pub m: Map, pub fill: Shader, pub cells: i32, pub todo: Vec<([i32; 2], [f32; 4])>, target: Target }
/// A simulation on a square of cells: `start`, `next` and `show` in GLSL.
pub struct Sim { pub a: Target, pub b: Target, pub sh: [Shader; 3], pub started: bool, pub brush: [f32; 4] }
/// Points to drag.
pub struct Handles { pub p: Vec<V3>, pub net: Vec<[usize; 2]>, pub sel: usize }
pub enum What { Group, Graph(Box<GraphView>, /** centres and radii, for the mouse */ Vec<[f32; 4]>, /** clicked */ Option<usize>), Body(Box<Body>), March(Box<March>, V3, V3), Lines(Lines), Ground(Box<Ground>), Tiles(Box<Tiles>), Sim(Box<Sim>), Handles(Handles) }

pub struct Path { pub c: Curve, pub l: Vec<f32>, pub s: f32 }
/// An object: what it is, where, and how it goes on by itself. Lengths and seconds; angles in degrees.
pub struct Thing { pub what: What, /** drawn like this other one */ pub same: Option<usize>, pub v: [f32; 51], pub formulas: Vec<(usize, Formula, String)>, pub mat: bool, pub pos: V3, pub rot: Quat, pub on: Option<usize>, pub vel: V3, /** in the world */ pub acc: V3, /** along its own axes */ pub thrust: V3, /** degrees per second around its own axes */ pub spin: V3, pub along: bool, pub path: Option<Path>,
    /// seconds on its carrier, then flight, then again
    pub launch: Option<(usize, V3, f32, f32)>, pub repeat: f32, pub age: f32, start: Option<(V3, Quat, V3)>, pub trail: Option<(usize, f32, u32)>, past: std::collections::VecDeque<V3>, /** place in the world, its change per second */ pub world: (V3, Quat), moved: V3 }
impl Thing {
    pub fn new(what: What) -> Thing { let mut v = [0.; 51]; v[BALL] = 1.; v[BALL + 1] = 1.; v[ROUGH] = 0.4; v[HEIGHT] = 1.; v[ALPHA] = 1.; v[SHOW] = 1.; v[STEPS] = 1.; Thing { what, same: None, v, formulas: vec![], mat: false, pos: [0.; 3], rot: [0., 0., 0., 1.], on: None, vel: [0.; 3], acc: [0.; 3], thrust: [0.; 3], spin: [0.; 3], along: false, path: None, launch: None, repeat: 0., age: 0., start: None, trail: None, past: Default::default(), world: ([0.; 3], [0., 0., 0., 1.]), moved: [0.; 3] } }
    /// Write one number, with what follows from it.
    pub fn put(&mut self, k: usize, x: f32) { self.v[k] = x; match k { 0..=2 => self.pos[k] = x, 3..=5 => self.rot = scene::euler([self.v[3], self.v[4], self.v[5]]), 9..=11 => self.mat = true, _ => {} } }
    fn moves(&self) -> bool { self.path.is_some() || self.launch.is_some() || [self.vel, self.acc, self.thrust, self.spin].iter().any(|v| *v != [0.; 3]) }
    fn u(&self) -> [[f32; 4]; 8] { std::array::from_fn(|i| std::array::from_fn(|k| self.v[U + 4 * i + k])) }
    fn material(&self) -> Option<Material> { self.mat.then(|| Material { rough: self.v[ROUGH], metal: self.v[ROUGH + 1], coat: self.v[ROUGH + 2] }) }
}
/// Rotation with x along `x` and z as near as possible to `up`.
fn frame(x: V3, up: V3) -> Quat { let x = unit(x); let y = unit(cross(up, x)); let m = [x, y, cross(x, y)]; let tr = x[0] + y[1] + m[2][2]; if tr > 0. { return qunit([y[2] - m[2][1], m[2][0] - x[2], x[1] - y[0], 1. + tr]); } let i = (0..3).max_by(|&a, &b| m[a][a].total_cmp(&m[b][b])).unwrap(); let (j, k) = ((i + 1) % 3, (i + 2) % 3); /* columns m[c][row] */ let mut q = [0.; 4]; q[i] = 1. + m[i][i] - m[j][j] - m[k][k]; q[j] = m[i][j] + m[j][i]; q[k] = m[i][k] + m[k][i]; q[3] = m[j][k] - m[k][j]; qunit(q) }
/// The camera as seen from an object at `p` turned by `q`: drawing with it is the same as moving the object.
fn seen(c: &Camera, (p, q): (V3, Quat)) -> Camera { let mut b = c.clone(); if p == [0.; 3] && q == [0., 0., 0., 1.] { return b; } let h = qconj(q); b.target = qrot(h, sub(c.target, p)); b.center = qrot(h, sub(c.center, p)); b.rot = qunit(qmul(h, c.rot)); b.sun = c.sun.map(|s| qrot(h, s)); b }

pub enum Eye { Free, /** the target moves with the object, the mouse works as usual */ With(usize), /** behind the object: back, left, up; the mouse turns the view around it */ Behind(usize, V3) }
pub struct PlotCurve { pub plot: Id, pub f: Formula, pub n: usize, pub from: f64, pub to: f64, pub width: f32, pub color: u32 }
pub struct World { gl: Rc<Gl>, font: Rc<Tex>, pub things: Vec<Thing>, pub vars: Vec<f64>, stack: Vec<f64>, pub t: f64, /** speed of time */ pub clock: Option<Formula>, pub eye: Eye, pub sky: Option<(Shader, [f32; 32], Vec<(usize, Formula)>)>, pub smooth: bool, pub curves: Vec<PlotCurve>, drawn: Vec<f64>, pub tables: Vec<(Id, Vec<Formula>, usize)>, none: Empty, edges: Option<Edges>, layers: Option<Layers>, trails: Lines, top: Lines, dots: Option<GraphView>, gizmo: Gizmo, active: Option<usize>, last: Option<Vec<f64>>, /** the last tile is there: `change` must see it */ pub finished: bool, moved: bool, /** view behind an object: turned by the mouse, scaled by the wheel; what was set last */ around: (Quat, f32), set: Option<(Quat, f32)>, was: Option<V3> }
impl World {
    pub fn new(gl: &Rc<Gl>, font: &Rc<Tex>) -> World { let mut top = Lines::new(gl); top.on_top = true; World { gl: gl.clone(), font: font.clone(), things: vec![], vars: vec![0.; NAMES.len()], stack: vec![], t: 0., clock: None, eye: Eye::Free, sky: None, smooth: false, curves: vec![], drawn: vec![], tables: vec![], none: Empty::new(gl), edges: None, layers: None, trails: Lines::new(gl), top, dots: None, gizmo: Gizmo::new(), active: None, last: None, finished: false, moved: true, around: ([0., 0., 0., 1.], 1.), set: None, was: None } }
    /// Did the last step change anything that is seen?
    pub fn changed(&self) -> bool { let runs = self.rate() != 0.; self.moved || self.last.as_ref().is_none_or(|l| l[1..] != self.vars[1..]) || (runs && (self.things.iter().any(|t| matches!(t.what, What::Sim(_)) && t.v[STEPS] >= 1.) || self.curves.iter().any(|c| c.f.uses(0)))) || self.things.iter().any(|t| matches!(&t.what, What::Tiles(m) if !m.todo.is_empty())) }
    /// Look from behind an object; what the mouse has turned stays while it is the same view.
    pub fn behind(&mut self, i: usize, o: V3) { if !matches!(self.eye, Eye::Behind(k, p) if k == i && p == o) { self.around = ([0., 0., 0., 1.], 1.); self.set = None; } self.eye = Eye::Behind(i, o); }
    fn rate(&self) -> f64 { self.clock.as_ref().map_or(1., |c| c.eval(&self.vars, &mut vec![])) }

    /// Gizmo and clicks. (used, did something change that `change` should see)
    pub fn event(&mut self, e: &Event, cam: &Camera, free: [i32; 4]) -> (bool, bool) {
        for t in &mut self.things { if let What::Sim(s) = &mut t.what { let side = free[2].min(free[3]); let (x0, y0) = ((free[0] + (free[2] - side) / 2) as f32, (free[1] + (free[3] - side) / 2) as f32); let k = s.a.w as f32 / side as f32; match *e { Event::MouseDown { button: sys::LEFT, x, y, .. } => s.brush = [(x - x0) * k, s.a.w as f32 - (y - y0) * k, 6., 1.], Event::MouseMove { x, y, .. } => { s.brush[0] = (x - x0) * k; s.brush[1] = s.a.w as f32 - (y - y0) * k; } Event::MouseUp { .. } => s.brush[3] = 0., _ => {} } } }
        if let Some(a) = self.active { if let Some(s) = self.gizmo.handle(e, cam) { if let What::Handles(h) = &mut self.things[a].what { let i = h.sel; h.p[i] = s.apply(h.p[i]); } return (true, true); } if self.gizmo.grabbed() { return (true, false); } }
        let Event::MouseDown { button: sys::LEFT, x, y, .. } = *e else { return (false, false) }; let mut best: Option<(f32, usize, usize)> = None; let mut any = false;
        for (k, t) in self.things.iter().enumerate() { if t.v[SHOW] == 0. { continue; } let c = seen(cam, t.world); let (o, d) = c.ray(x, y); let hit = match &t.what { What::Handles(h) => { let r = 9. * cam.pixel(); pick_point(&h.p.iter().map(|p| [p[0], p[1], p[2], r]).collect::<Vec<_>>(), 1., o, d) } What::Graph(g, p, _) => { any = true; pick_point(p, g.point_scale.max(0.15), o, d) } _ => None }; if let Some((i, r)) = hit { if best.is_none_or(|b| r < b.0) { best = Some((r, k, i)); } } }
        for (k, t) in self.things.iter_mut().enumerate() { if let What::Graph(_, _, s) = &mut t.what { *s = best.filter(|b| b.1 == k).map(|b| b.2); } } if let Some((_, k, i)) = best { if let What::Handles(h) = &mut self.things[k].what { h.sel = i; self.active = Some(k); } } (best.is_some(), best.is_some() || any)
    }
    /// One step of time: formulas, then motion, then places in the world.
    pub fn step(&mut self, dt: f32, cam: &mut Camera) -> Result<(), String> {
        let dt = dt * self.rate() as f32; self.t += dt as f64; self.vars[0] = self.t; self.moved = false; for (k, t) in self.things.iter_mut().enumerate() { for i in 0..t.formulas.len() { let x = t.formulas[i].1.eval(&self.vars, &mut self.stack); if !x.is_finite() { return Err(format!("object {k}: {} = {:?} gives {x}", name(t.formulas[i].0), t.formulas[i].2)); } let p = t.formulas[i].0; if t.v[p] != x as f32 { t.put(p, x as f32); self.moved = true; } } if t.mat && t.v[ROUGH..ROUGH + 3].iter().any(|x| !(0. ..=1.).contains(x)) { return Err(format!("object {k}: rough, metal and coat go from 0 to 1, not {:?}", &t.v[ROUGH..ROUGH + 3])); } }
        if let Some(s) = &mut self.sky { for (p, f) in &s.2 { let x = f.eval(&self.vars, &mut self.stack) as f32; self.moved |= s.1[*p] != x; s.1[*p] = x; } }
        for i in 0..self.things.len() { let old = self.things[i].world; let first = self.things[i].start.is_none(); let mut again = first;
            let t = &mut self.things[i]; if first { t.start = Some((t.pos, t.rot, t.vel)); } t.age += dt; if t.repeat > 0. && t.age >= t.repeat { t.age -= t.repeat; again = true; let s = t.start.unwrap(); (t.pos, t.rot, t.vel) = s; if let Some(p) = &mut t.path { p.s = 0.; } }
            let dt = if again && !first { t.age } else { dt }; /* after a restart only the rest of the step */ let held = t.launch.filter(|l| t.age < l.2); let free = t.launch.map(|l| t.age - l.2).filter(|a| (0. ..dt).contains(a));
            if let Some((c, at, ..)) = held { if again { self.things[i].past.clear(); } let w = self.world(c); let v = self.things[c].moved; let t = &mut self.things[i]; (t.pos, t.rot) = (add(w.0, qrot(w.1, at)), w.1); t.vel = v; }
            else { let mut dt = dt; if let Some(r) = free { /* let go inside this step */ let (c, at, ..) = self.things[i].launch.unwrap(); let w = self.world(c); let v = self.things[c].moved; let t = &mut self.things[i]; (t.pos, t.rot, t.vel) = (madd(add(w.0, qrot(w.1, at)), v, -r), w.1, v); dt = r; } let t = &mut self.things[i]; if t.moves() && dt != 0. { let (sp, bk) = (t.v[SPEED], t.v[BANK]);
                let u = t.vel; t.vel = madd(madd(t.vel, t.acc, dt), qrot(t.rot, t.thrust), dt); t.pos = madd(t.pos, add(u, t.vel), 0.5 * dt); let w = norm(t.spin); if w > 0. { t.rot = qunit(qmul(t.rot, qaxis(t.spin, w.to_radians() * dt))); } if t.along && norm(t.vel) > 1e-6 { t.rot = frame(t.vel, if t.vel[0].hypot(t.vel[1]) < 1e-3 * t.vel[2].abs() { [1., 0., 0.] } else { [0., 0., 1.] }); }
                if let Some(p) = &mut t.path { let l = *p.l.last().unwrap(); p.s += sp * dt; if p.c.closed { p.s = p.s.rem_euclid(l); } else { p.s = p.s.clamp(0., l); } let at = |s: f32| { let s = if p.c.closed { s.rem_euclid(l) } else { s.clamp(0., l) }; let (o, d) = p.c.at(p.c.t_at(&p.l, s.min(l))); (o, unit(d)) }; let (o, d) = at(p.s); let e = l * 5e-3; let bend = mul(sub(at(p.s + e).1, at(p.s - e).1), 0.5 / e); t.pos = o; t.rot = frame(d, madd([0., 0., 9.81], [bend[0], bend[1], 0.], sp * sp * bk)); } } }
            let w = self.world(i); self.moved |= w != old; let t = &mut self.things[i]; t.world = w; if dt > 0. && !again { t.moved = mul(sub(w.0, old.0), 1. / dt); } if t.trail.is_some() { if held.is_some() || again { t.past.clear(); } else if dt != 0. && t.past.back().is_none_or(|p| *p != w.0) { t.past.push_back(w.0); while t.past.len() > t.trail.unwrap().0 { t.past.pop_front(); } } } }
        if !matches!(self.eye, Eye::Behind(..)) { self.set = None; } match self.eye { Eye::Free => {} Eye::With(i) => { let p = self.things[i].world.0; if let Some(o) = self.was { cam.target = add(cam.target, sub(p, o)); } else { cam.target = p; } cam.center = p; self.was = Some(p); }
            Eye::Behind(i, o) => { let (p, q) = self.things[i].world; let x = qrot(q, [1., 0., 0.]); let up = unit(add([0., 0., 1.8], qrot(q, [0., 0., 1.]))); let y = unit(cross(up, x)); let eye = madd(madd(madd(p, x, -o[0]), y, o[1]), up, o[2]); let ahead = madd(p, x, o[0]); let d = sub(eye, ahead); let user = self.set.map(|(q, z)| (qmul(qconj(q), cam.rot), cam.zoom / z)); cam.look(d, up); let base = cam.rot; if let Some((q, z)) = user { self.around = (q, (self.around.1 * z).clamp(0.1, 20.)); } let (q, z) = self.around; cam.rot = qunit(qmul(base, q));
                /* the object keeps its place in the picture */ let eye = add(p, mul(qrot(cam.rot, qrot(qconj(base), sub(eye, p))), z)); let l = norm(d) * z; cam.zoom = l * (cam.fov * 0.5).tan(); cam.target = madd(eye, cam.fwd(), l); cam.center = cam.target; self.set = Some((base, cam.zoom)); } } Ok(())
    }
    fn world(&self, i: usize) -> (V3, Quat) { let t = &self.things[i]; match t.on { None => (t.pos, t.rot), Some(k) => { let (p, q) = self.world(k); (add(p, qrot(q, t.pos)), qunit(qmul(q, t.rot))) } } }

    /// Everything computed on the GPU, plots and tables, before the window is cleared.
    pub fn prepare(&mut self, gui: &mut Gui) { let gl = self.gl.clone(); let time = self.rate() != 0.;
        for t in &mut self.things { let u = t.u(); match &mut t.what {
            What::Body(b) => b.upload(&gl), What::Ground(g) => { let k: [f32; 16] = std::array::from_fn(|i| t.v[U + i]); if g.last != Some(k) { g.last = Some(k); g.f.tex.draw_into(|| { gl.state(false, false, Blend::Off, false); g.fill.bind().v4s("U", &u).v4("R", g.size); self.none.strips(4, 1); }); g.f.changed(); for id in &g.shown { gui.redraw_in(*id); } } let c = t.v[CONTOURS]; g.f.set_contours(c.max(0.), 1., 0xB0000000); g.f.u.set(u); }
            What::Tiles(m) => for _ in 0..2 { let Some((ij, w)) = m.todo.pop() else { break }; self.finished |= m.todo.is_empty(); let n = m.cells + 3; let old = gl.current_fbo(); m.target.bind(); gl.state(false, false, Blend::Off, false); m.fill.bind().v4("W", w).i2("At", [ij[0] * m.cells - 1, ij[1] * m.cells - 1]); self.none.strips(4, 1); let z = m.target.floats(); gl.bind_fbo(old.0, old.1, old.2); let o = [ij[0] * m.cells - 1, ij[1] * m.cells - 1]; m.m.put(ij, |x, y| z[((y - o[1]) * n + x - o[0]) as usize][0]); },
            What::Sim(s) => { let old = gl.current_fbo(); gl.state(false, false, Blend::Off, false); if !s.started { s.started = true; s.a.bind(); s.sh[0].bind().v4s("U", &u); self.none.strips(4, 1); } if time { s.sh[1].bind().i("S", 0).v4s("U", &u).v4("brush", s.brush); for _ in 0..t.v[STEPS].max(0.) as usize { s.b.bind(); s.a.color.bind(0); self.none.strips(4, 1); std::mem::swap(&mut s.a, &mut s.b); } } gl.bind_fbo(old.0, old.1, old.2); }
            _ => {} } }
        if self.drawn != self.vars { let ids: Vec<Id> = { let mut v: Vec<Id> = vec![]; for c in &self.curves { let old = self.drawn.is_empty() || (0..self.vars.len()).any(|k| c.f.uses(k) && self.drawn[k] != self.vars[k]); if old && !v.contains(&c.plot) { v.push(c.plot); } } v }; let mut x = self.vars.clone(); for id in ids { let (c, s) = (&self.curves, &mut self.stack); gui.draw_in(id, |d| for c in c.iter().filter(|c| c.plot == id) { d.polyline((0..=c.n).map(|i| { x[1] = c.from + (c.to - c.from) * i as f64 / c.n as f64; x[2] = i as f64; [x[1] as f32, c.f.eval(&x, s) as f32] }), c.width, c.color); }); } self.drawn = self.vars.clone(); }
        use std::fmt::Write; let mut x = self.vars.clone(); for (id, c, n) in &self.tables { let s = &mut self.stack; gui.fill_table(*id, *n, |r, k, o| { x[2] = r as f64; let v = c[k].eval(&x, s); if v == v.trunc() && v.abs() < 1e9 { write!(o, "{v}") } else { write!(o, "{v:.6}") }.unwrap() }); }
        self.last = Some(self.vars.clone());
    }
    pub fn draw(&mut self, cam: &Camera, free: [i32; 4]) { let gl = self.gl.clone(); let shown = |t: &Thing| t.v[SHOW] != 0.;
        if let Some((s, u, _)) = &self.sky { let h = (cam.fov * 0.5).tan(); gl.viewport(free); gl.state(false, false, Blend::Off, false); let mut w = [[0f32; 4]; 8]; for i in 0..32 { w[i / 4][i % 4] = u[i]; } s.bind().v3("Rt", mul(cam.right(), h * cam.w / cam.h)).v3("Up", mul(cam.up(), h)).v3("Fwd", cam.fwd()).v3("Eye", cam.eye()).v3("Sun", cam.sun.unwrap_or([0., 0., 1.])).v4s("U", &w); self.none.strips(4, 1); }
        // solid things, then points and sticks with their soft edges
        let mut glass = false; for graphs in [false, true] { for i in 0..self.things.len() { let t = &self.things[i]; if !shown(t) { continue; } let (c, v, src) = (seen(cam, t.world), t.v, t.same.unwrap_or(i)); gl.material.set(t.material()); match &mut self.things[src].what {
            What::Graph(g, ..) if graphs => { (g.point_scale, g.stick_scale, g.line_px) = (v[BALL], v[BALL + 1], v[BALL + 2]); g.draw(&c) } _ if graphs => {}
            What::Body(b) => if b.glass { glass = true } else { b.draw(&c) }, What::March(m, lo, hi) => { m.u = std::array::from_fn(|a| std::array::from_fn(|b| v[U + 4 * a + b])); m.draw(&c, *lo, *hi, None) } What::Tiles(m) => m.m.draw(&c),
            What::Ground(g) => if let Some((solid, floor)) = g.solid { let [x, y, w, h] = g.size; let (o, a, b) = ([x, y, 0.], [w, 0., 0.], [0., h, 0.]); if !solid { if v[ALPHA] >= 1. { g.f.draw3(&c, o, a, b, v[HEIGHT], 1.); } } else if v[HEIGHT] > 0. { g.f.relief(&c, o, a, b, v[HEIGHT], floor); } }, _ => {} } } } gl.material.set(None);
        for t in &self.things { if let (true, What::Lines(l)) = (shown(t), &t.what) { l.draw(&seen(cam, t.world)); } } self.trails.clear(); let mut any = false; for t in &mut self.things { if let Some((_, w, c)) = t.trail { if t.past.len() > 1 && t.v[SHOW] != 0. { any = true; self.trails.trail(t.past.make_contiguous(), w, c); } } } if any { self.trails.upload(); self.trails.draw(cam); }
        if self.smooth { self.edges.get_or_insert_with(|| Edges::new(&gl)).draw(free); }
        if glass { let things = &self.things; self.layers.get_or_insert_with(|| Layers::new(&gl, 4)).draw(|| for (i, t) in things.iter().enumerate() { if let (true, What::Body(b)) = (t.v[SHOW] != 0., &things[t.same.unwrap_or(i)].what) { if b.glass { gl.material.set(t.material()); b.draw(&seen(cam, t.world)); } } }); gl.material.set(None); }
        for t in &self.things { if let (true, What::Ground(g)) = (shown(t), &t.what) { if g.solid.is_some_and(|s| !s.0) && t.v[ALPHA] < 1. { let [x, y, w, h] = g.size; g.f.draw3(&seen(cam, t.world), [x, y, 0.], [w, 0., 0.], [0., h, 0.], t.v[HEIGHT], t.v[ALPHA]); } } }
        self.top.clear(); let mut pts: Vec<([f32; 4], u32)> = vec![]; for (k, t) in self.things.iter().enumerate() { if let (true, What::Handles(h)) = (shown(t), &t.what) { if self.active.is_none() { self.active = Some(k); } for [a, b] in &h.net { self.top.line(h.p[*a], h.p[*b], 1., alpha(0xFFFFFF, 90)); } for (i, p) in h.p.iter().enumerate() { let on = self.active == Some(k) && i == h.sel; if on { self.gizmo.pos = *p; } pts.push(([p[0], p[1], p[2], 5. * cam.pixel()], if on { rgb(0xFFF060) } else { rgb(0xE0E0E0) })); } } }
        if !pts.is_empty() { let d = self.dots.get_or_insert_with(|| GraphView::new(&gl, &self.font)); d.set_pos(&pts.iter().map(|p| p.0).collect::<Vec<_>>()); d.set_points(&pts.iter().enumerate().map(|(i, p)| [i as u32, p.1]).collect::<Vec<_>>()); d.draw(cam); self.gizmo.draw(&mut self.top, cam); self.top.upload(); self.top.draw(cam); }
        for t in &self.things { if let (true, What::Sim(s)) = (shown(t), &t.what) { let side = free[2].min(free[3]); gl.state(false, false, Blend::Off, false); gl.viewport([free[0] + (free[2] - side) / 2, free[1] + (free[3] - side) / 2, side, side]); s.a.color.bind(0); s.sh[2].bind().i("S", 0).v4s("U", &t.u()); self.none.strips(4, 1); } }
    }
}
pub fn name(k: usize) -> String { if k < U { PARTS[k].into() } else { format!("u{}", k - U) } }
pub fn part(s: &str) -> Option<usize> { PARTS.iter().position(|p| *p == s).or_else(|| s.strip_prefix('u')?.parse().ok().filter(|i| *i < 32).map(|i: usize| U + i)) }

// --- shaders of the engine; the script gives the middle part
const HEAD: &str = "in vec2 uv; out vec4 o; uniform vec4 U[8];\n#line 1\n";
fn sh(gl: &Rc<Gl>, head: &str, glsl: &str, main: &str) -> Result<Shader, String> { Shader::try_new(gl, FULL, &format!("{head}{HEAD}{glsl}\n{main}")) }
impl Ground { /// `float f(vec2 p)`: the value at p inside the rectangle x, y, width, height.
    pub fn new(gl: &Rc<Gl>, n: usize, size: [f32; 4], glsl: &str) -> Result<Ground, String> { let f = Field::new(gl, n, n); f.set_range(-1., 1.); Ok(Ground { f: Rc::new(f), fill: sh(gl, "uniform vec4 R; ", glsl, "void main(){ o=vec4(f(R.xy+uv*R.zw)); }")?, size, solid: None, shown: vec![], last: None }) }
    pub fn stale(&mut self) { self.last = None; } }
impl Tiles { /// `float f(vec2 p, vec4 w)`: height at p cells from the place `w.xy`.
    pub fn new(gl: &Rc<Gl>, cells: i32, slots: usize, ramp: field::Ramp, lo: f32, hi: f32, glsl: &str) -> Result<Tiles, String> { let fill = sh(gl, "uniform ivec2 At; uniform vec4 W; ", glsl, "void main(){ o=vec4(f(vec2(ivec2(gl_FragCoord.xy)+At-ivec2(W.xy)),W)); }")?; Ok(Tiles { m: Map::new(gl, [cells as usize + 1; 2], slots, 1., 1., ramp, lo, hi), fill, cells, todo: vec![], target: Target::float(gl, cells + 3, cells + 3) }) } }
impl Sim { /// `vec4 start(vec2 p)`, `vec4 next(vec2 p)`, `vec3 show(vec2 p)`; `at(dx, dy)`: a cell nearby, `brush`: x, y, radius, pressed.
    pub fn new(gl: &Rc<Gl>, n: i32, glsl: &str) -> Result<Sim, String> { let h = format!("uniform sampler2D S; uniform vec4 brush; ivec2 I; vec4 at(int x,int y){{ return texelFetch(S,(I+ivec2(x,y)+{n})%{n},0); }}\n"); let s = |main: &str| sh(gl, &h, glsl, &format!("void main(){{ I=ivec2(uv*{n}.); {main} }}")); Ok(Sim { a: Target::float(gl, n, n), b: Target::float(gl, n, n), sh: [s(&format!("o=start(uv*{n}.);"))?, s(&format!("o=next(uv*{n}.);"))?, s(&format!("o=vec4(show(uv*{n}.),1);"))?], started: false, brush: [0.; 4] }) } }
/// `vec3 sky(vec3 d)`: colour along the direction d.
pub fn sky(gl: &Rc<Gl>, glsl: &str) -> Result<Shader, String> { sh(gl, "uniform vec3 Rt,Up,Fwd,Eye,Sun; ", glsl, "void main(){ vec2 q=uv*2.-1.; o=vec4(sky(normalize(Fwd+Rt*q.x+Up*q.y)),1); }") }
