//! What scripts can call. Names and order of arguments as in Rust; a function enters only when a demo needs it.
use rhai::{Array, Dynamic, Engine, EvalAltResult};
use slimgl::{gui::*, *};
use std::{cell::*, rc::Rc};

type Res<T> = Result<T, Box<EvalAltResult>>;
/// What belongs to the running script: its panels, camera and settings.
pub struct Ctx { gl: Rc<gpu::Gl>, pub gui: RefCell<Gui>, pub cam: RefCell<Camera>, pub back: Cell<u32>, pub animate: Cell<bool>, edges: RefCell<Edges>, smooth: Cell<bool>, /** name, control, is it a choice */ named: RefCell<Vec<(String, Id, bool)>>, before: Vec<(String, f64)>, mods: Cell<u16> }
impl Ctx {
    /// `old`: the same script before it was changed; controls with the same name start with its values.
    pub fn new(win: &Window, old: Option<&Ctx>) -> Rc<Ctx> { let before = old.map_or(vec![], |o| { let g = o.gui.borrow(); o.named.borrow().iter().map(|(n, id, choice)| (n.clone(), if *choice { g.selected(*id).unwrap() as f64 } else { g.value(*id) })).collect() }); let mut cam = Camera::new(); cam.resize(win.w, win.h); Rc::new(Ctx { gl: win.gl.clone(), gui: RefCell::new(Gui::new(&win.gl)), cam: RefCell::new(cam), back: Cell::new(rgb(0x14181E)), animate: Cell::new(false), edges: RefCell::new(Edges::new(&win.gl)), smooth: Cell::new(false), named: RefCell::new(vec![]), before, mods: Cell::new(0) }) }
    fn named(&self, name: &str, id: Id, choice: bool) -> Id { self.named.borrow_mut().push((name.into(), id, choice)); id }
    fn kept(&self, name: &str) -> Option<f64> { self.before.iter().find(|b| b.0 == name).map(|b| b.1) }
    pub fn event(&self, e: &Event) { if let Event::KeyDown { mods, .. } | Event::KeyUp { mods, .. } = e { self.mods.set(*mods); } if !self.gui.borrow_mut().handle(e) { self.cam.borrow_mut().handle(e, self.mods.get()); } }
    pub fn begin(&self) { self.gui.borrow_mut().events(); self.cam.borrow_mut().viewport(self.gui.borrow_mut().free_rect()); self.smooth.set(false); }
    pub fn end(&self) { self.gl.material.set(None); if self.smooth.get() { self.edges.borrow_mut().draw(self.gui.borrow_mut().free_rect()); } }
}

fn bad<T>(what: String) -> Res<T> { Err(what.into()) }
/// Numbers: whole ones are welcome where broken ones are expected.
fn num(d: &Dynamic) -> Res<f32> { match (d.as_float(), d.as_int()) { (Ok(x), _) => Ok(x), (_, Ok(i)) => Ok(i as f32), _ => bad(format!("a number is expected, not {} ({d})", d.type_name())) } }
fn int(d: &Dynamic) -> Res<u32> { d.as_int().map(|i| i as u32).or_else(|t| bad(format!("a whole number is expected, not {t} ({d})"))) }
fn row<'a>(d: &'a Dynamic, n: usize) -> Res<Vec<Dynamic>> { match d.read_lock::<Array>() { Some(a) if a.len() == n => Ok(a.to_vec()), Some(a) => bad(format!("a list of {n} is expected, not of {}: {d}", a.len())), None => bad(format!("a list of {n} is expected, not {} ({d})", d.type_name())) } }
fn nums<const N: usize>(d: &Dynamic) -> Res<[f32; N]> { let r = row(d, N)?; let mut v = [0.; N]; for (v, x) in v.iter_mut().zip(&r) { *v = num(x)?; } Ok(v) }

#[derive(Clone)] struct Panel(Rc<Ctx>, Id); #[derive(Clone)] struct Control(Rc<Ctx>, Id); #[derive(Clone)] struct Eye(Rc<Ctx>);
#[derive(Clone)] struct Graph(Rc<Ctx>, Rc<RefCell<GraphView>>); #[derive(Clone)] struct Bodies(Rc<Ctx>, Rc<RefCell<Solids>>); #[derive(Clone)] struct Marcher(Rc<Ctx>, Rc<RefCell<March>>); #[derive(Clone)] struct Wires(Rc<Ctx>, Rc<RefCell<Lines>>);

pub fn register(e: &mut Engine, ctx: &Rc<Ctx>) {
    // panels: `value` of a slider, `on` of a check, `index` of a choice
    let c = ctx.clone(); e.register_fn("panel", move |title: &str, w: i32| Panel(c.clone(), c.gui.borrow_mut().window(title, 10, 10, w)));
    e.register_fn("dock", |p: &mut Panel, w: i32| p.0.gui.borrow_mut().dock(p.1, Side::Left, w)).register_fn("label", |p: &mut Panel, s: &str| Control(p.0.clone(), p.0.gui.borrow_mut().label(p.1, s))).register_fn("separator", |p: &mut Panel| { p.0.gui.borrow_mut().separator(p.1); });
    e.register_fn("slider", |p: &mut Panel, s: &str, v: Dynamic, lo: Dynamic, hi: Dynamic| -> Res<Control> { let [v, lo, hi] = [num(&v)?, num(&lo)?, num(&hi)?].map(|x| x as f64); if !(lo < hi && (lo..=hi).contains(&v)) { return bad(format!("slider {s:?}: {v} is not in {lo}..{hi}")); } let v = p.0.kept(s).filter(|v| (lo..=hi).contains(v)).unwrap_or(v); let id = p.0.gui.borrow_mut().slider(p.1, s, v, lo, hi); Ok(Control(p.0.clone(), p.0.named(s, id, false))) });
    e.register_fn("check", |p: &mut Panel, s: &str, on: bool| { let id = p.0.gui.borrow_mut().check(p.1, s, p.0.kept(s).map_or(on, |v| v != 0.)); Control(p.0.clone(), p.0.named(s, id, false)) });
    e.register_fn("choice", |p: &mut Panel, s: &str, items: Array, i: i32| -> Res<Control> { let t: Vec<String> = items.iter().map(|x| x.to_string()).collect(); let i = p.0.kept(s).map_or(i as usize, |v| v as usize); if i >= t.len() { return bad(format!("choice {s:?}: number {i} of {}", t.len())); } let id = p.0.gui.borrow_mut().choice(p.1, s, &t.iter().map(|s| s.as_str()).collect::<Vec<_>>(), i); Ok(Control(p.0.clone(), p.0.named(s, id, true))) });
    e.register_get("value", |c: &mut Control| c.0.gui.borrow().value(c.1) as f32).register_get("on", |c: &mut Control| c.0.gui.borrow().checked(c.1)).register_get("index", |c: &mut Control| c.0.gui.borrow().selected(c.1).map_or(-1, |i| i as i32)); e.register_set("text", |c: &mut Control, s: &str| c.0.gui.borrow_mut().set_label(c.1, s));
    // view and light
    let c = ctx.clone(); e.register_fn("background", move |k: i32| c.back.set(rgb(k as u32))); let c = ctx.clone(); e.register_fn("animate", move |on: bool| c.animate.set(on)); let c = ctx.clone(); e.register_fn("smooth", move || c.smooth.set(true));
    let c = ctx.clone(); e.register_fn("material", move |rough: Dynamic, metal: Dynamic, coat: Dynamic| -> Res<()> { let m = [num(&rough)?, num(&metal)?, num(&coat)?]; if !m.iter().all(|x| (0. ..=1.).contains(x)) { return bad(format!("material: rough, metal, coat go from 0 to 1, not {m:?}")); } c.gl.material.set(Some(Material { rough: m[0], metal: m[1], coat: m[2] })); Ok(()) }); let c = ctx.clone(); e.register_fn("dull", move || c.gl.material.set(None));
    let c = ctx.clone(); e.register_fn("camera", move || Eye(c.clone())); e.register_set("zoom", |c: &mut Eye, z: Dynamic| -> Res<()> { let z = num(&z)?; if !(z > 0.) { return bad(format!("camera.zoom = {z}, must be positive")); } c.0.cam.borrow_mut().zoom = z; Ok(()) }).register_set("persp", |c: &mut Eye, on: bool| c.0.cam.borrow_mut().persp = on).register_set("target", |c: &mut Eye, p: Dynamic| -> Res<()> { let p = nums(&p)?; let mut c = c.0.cam.borrow_mut(); c.target = p; c.center = p; Ok(()) }).register_set("radius", |c: &mut Eye, r: Dynamic| -> Res<()> { c.0.cam.borrow_mut().radius = num(&r)?; Ok(()) }).register_set("sun", |c: &mut Eye, d: Dynamic| -> Res<()> { c.0.cam.borrow_mut().sun = if d.is_unit() { None } else { Some(nums(&d)?) }; Ok(()) });
    e.register_fn("look", |c: &mut Eye, dir: Dynamic, up: Dynamic| -> Res<()> { let (d, u) = (nums(&dir)?, nums(&up)?); c.0.cam.borrow_mut().look(d, u); Ok(()) });
    // points and sticks: [number, colour], [i, j, radius, colour], [x, y, z, radius]
    let c = ctx.clone(); e.register_fn("graph", move || { let g = GraphView::new(&c.gl, c.gui.borrow().font()); Graph(c.clone(), Rc::new(RefCell::new(g))) });
    e.register_fn("points", |g: &mut Graph, a: Array| -> Res<()> { let v = a.iter().map(|d| { let r = row(d, 2)?; Ok([int(&r[0])?, rgb(int(&r[1])?)]) }).collect::<Res<Vec<_>>>()?; g.1.borrow_mut().set_points(&v); Ok(()) });
    e.register_fn("sticks", |g: &mut Graph, a: Array| -> Res<()> { let v = a.iter().map(|d| { let r = row(d, 4)?; Ok(Stick::new(int(&r[0])? as usize, int(&r[1])? as usize, num(&r[2])?, rgb(int(&r[3])?))) }).collect::<Res<Vec<_>>>()?; g.1.borrow_mut().set_sticks(&v); Ok(()) });
    e.register_fn("pos", |g: &mut Graph, a: Array| -> Res<()> { let v = a.iter().map(nums::<4>).collect::<Res<Vec<_>>>()?; g.1.borrow_mut().set_pos(&v); Ok(()) }); e.register_fn("draw", |g: &mut Graph| g.1.borrow().draw(&g.0.cam.borrow()));
    // curved solids: [form, from, to, radius, colour]
    let c = ctx.clone(); e.register_fn("solids", move |a: Array| -> Res<Bodies> { let v = a.iter().map(|d| { let r = row(d, 5)?; let name = r[0].to_string(); let f = match name.as_str() { "ball" => Form::BALL, "cylinder" => Form::CYLINDER, "cone" => Form::cone(1., 0.), "cushion" => Form::CUSHION, "drop" => Form::DROP, "saddle" => Form::SADDLE, "waist" => Form::waist(0.4), "paraboloid" => Form::PARABOLOID, _ => return bad(format!("no solid is called {name:?}")) }; Ok(Solid::along(f, nums(&r[1])?, nums(&r[2])?, num(&r[3])?, rgb(int(&r[4])?))) }).collect::<Res<Vec<_>>>()?; let mut s = Solids::new(&c.gl); s.set(&v); Ok(Bodies(c.clone(), Rc::new(RefCell::new(s)))) }); e.register_fn("draw", |s: &mut Bodies| s.1.borrow().draw(&s.0.cam.borrow()));
    // a distance function in GLSL; `u(i, [x, y, z, w])` sets U[i]
    let c = ctx.clone(); e.register_fn("march", move |map: &str| -> Res<Marcher> { March::new(&c.gl, map).map(|m| Marcher(c.clone(), Rc::new(RefCell::new(m)))).or_else(bad) }); e.register_fn("u", |m: &mut Marcher, i: i32, v: Dynamic| -> Res<()> { let v = nums(&v)?; if !(0..8).contains(&i) { return bad(format!("u: {i} is not in 0..7")); } m.1.borrow_mut().u[i as usize] = v; Ok(()) }); e.register_fn("draw", |m: &mut Marcher, lo: Dynamic, hi: Dynamic| -> Res<()> { let (lo, hi) = (nums(&lo)?, nums(&hi)?); m.1.borrow().draw(&m.0.cam.borrow(), lo, hi, None); Ok(()) });
    // lines: recorded with `line`, sent by `upload`
    let c = ctx.clone(); e.register_fn("lines", move || Wires(c.clone(), Rc::new(RefCell::new(Lines::new(&c.gl))))); e.register_fn("line", |l: &mut Wires, a: Dynamic, b: Dynamic, w: Dynamic, k: i32| -> Res<()> { l.1.borrow_mut().line(nums(&a)?, nums(&b)?, num(&w)?, rgb(k as u32)); Ok(()) }).register_fn("clear", |l: &mut Wires| l.1.borrow_mut().clear()).register_fn("upload", |l: &mut Wires| l.1.borrow_mut().upload()).register_fn("draw", |l: &mut Wires| l.1.borrow().draw(&l.0.cam.borrow()));
}
