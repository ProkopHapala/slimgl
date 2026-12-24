//! Runs demos described by Rhai scripts (../DESIGN.md section 13). The script runs once and creates objects; the engine (world.rs) moves and draws them.
//! cargo run --release --manifest-path player/Cargo.toml [-- demo.rhai] [--shot out.png] [--frames N]
//! Without a file: list of all demos. Escape: back to the list. F: fly with the arrows, right button looks around. A saved script is loaded again at once; camera and controls keep their values.
mod api; mod world;
use api::Ctx;
use slimgl::{gui::*, *};
use std::{path::{Path, PathBuf}, rc::Rc, time::*};

/// `f`, with a panic of the library turned into a message.
fn guard<T>(f: impl FnOnce() -> Result<T, String>) -> Result<T, String> { std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|e| Err(e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or("panic without a message".into()))) }

/// One running script. `state`: all its variables, for `change(s)` and `frame(s, t, dt)`, if it has them.
struct Demo { ctx: Rc<Ctx>, engine: rhai::Engine, ast: rhai::AST, state: rhai::Dynamic, change: bool, frame: bool, last: Instant, dirty: bool, stopped: bool }
impl Demo {
    fn load(win: &Window, file: &Path, old: Option<&Ctx>) -> Result<Demo, String> {
        let text = std::fs::read_to_string(file).map_err(|e| e.to_string())?; let ctx = Ctx::new(win, file.parent().unwrap().into(), old); let mut engine = rhai::Engine::new(); engine.set_max_expr_depths(0, 0); api::register(&mut engine, &ctx); let all = engine.compile(&text).map_err(|e| e.to_string())?; let mut scope = rhai::Scope::new();
        guard(|| engine.run_ast_with_scope(&mut scope, &all).map_err(|e| e.to_string()))?; let mut m = rhai::Map::new(); for (name, _, v) in scope.iter() { m.insert(name.into(), v); } let has = |n: &str, k: usize| all.iter_functions().any(|f| f.name == n && f.params.len() == k);
        // the view of the user stays, unless the script now begins with another one
        let now = ctx.cam.borrow().clone(); if let Some(o) = old { let a = o.cam0.borrow(); if (a.target, a.rot, a.zoom, a.persp, a.radius) == (now.target, now.rot, now.zoom, now.persp, now.radius) { let mut c = o.cam.borrow().clone(); (c.sun, c.fov) = (now.sun, now.fov); *ctx.cam.borrow_mut() = c; } } *ctx.cam0.borrow_mut() = now;
        Ok(Demo { change: has("change", 1), frame: has("frame", 3), ctx, engine, ast: all.clone_functions_only(), state: rhai::Dynamic::from_map(m).into_shared(), last: Instant::now(), dirty: true, stopped: false })
    }
    fn call(&self, name: &str, args: impl rhai::FuncArgs) -> Result<(), String> { self.engine.call_fn::<rhai::Dynamic>(&mut rhai::Scope::new(), &self.ast, name, args).map(|_| ()).map_err(|e| e.to_string()) }
    fn frame(&mut self, win: &Window) -> Result<(), String> { let dt = if win.is_offscreen() { if win.frame == 0 { 0. } else { 1. / 60. } } else { self.last.elapsed().as_secs_f32().min(0.1) }; self.last = Instant::now(); guard(|| { let used = self.ctx.controls(); if (used || self.dirty) && self.change { self.call("change", (self.state.clone(),))?; } self.dirty = false; if self.frame { let t = self.ctx.world.borrow().t as f32; self.call("frame", (self.state.clone(), t, dt))?; } self.ctx.step(dt) }) }
}
fn demos() -> Vec<PathBuf> { let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/demos"); let mut v: Vec<PathBuf> = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{dir}: {e}")).map(|f| f.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "rhai")).collect(); v.sort(); assert!(!v.is_empty(), "no .rhai files in {dir}"); v }

fn main() {
    let mut win = Window::from_args("slimgl player", 1200, 800); let gl = win.gl.clone(); let mut file: Option<PathBuf> = std::env::args().skip(1).find(|a| a.ends_with(".rhai")).map(PathBuf::from); let list = demos();
    let mut menu = Gui::new(&gl); let p = menu.window("Demos", 30, 30, 1000); let texts: Vec<String> = list.iter().map(|f| { let about = std::fs::read_to_string(f).unwrap_or_default(); let about = about.lines().next().unwrap_or("").trim_start_matches("//").trim(); format!("{:<12} {about}", f.file_stem().unwrap().to_string_lossy()) }).collect(); let wide = texts.iter().map(|t| t.chars().count()).max().unwrap(); let buttons: Vec<Id> = texts.iter().map(|t| menu.button(p, &format!("{t:<wide$}"))).collect();
    let (mut demo, mut seen, mut looked, mut error): (Option<Demo>, Option<SystemTime>, Instant, Option<String>) = (None, None, Instant::now(), None); let mut note = Gui::new(&gl); let bad = note.window("The script has an error; correct it and save", 30, 30, 900); let lines: Vec<Id> = (0..8).map(|_| note.label(bad, "")).collect(); let mut dirty = true;
    while win.pump(false) {
        let mut events = std::mem::take(&mut win.events); dirty |= !events.is_empty(); if file.is_some() && events.iter().any(|e| matches!(e, Event::KeyDown { key: 27, .. })) { (file, demo, seen, error) = (None, None, None, None); events.clear(); }
        // a new or changed file; what ran before keeps running if it is wrong
        if let Some(f) = &file { if seen.is_none() || looked.elapsed().as_millis() > 200 { looked = Instant::now(); let stamp = std::fs::metadata(f).and_then(|m| m.modified()).ok(); if seen.is_none() || (stamp.is_some() && stamp != seen) { seen = Some(stamp.unwrap_or(UNIX_EPOCH)); dirty = true; let old = demo.as_ref().map(|d| d.ctx.clone()); let t = Instant::now(); match Demo::load(&win, f, old.as_deref()) { Ok(d) => { demo = Some(d); error = None; if win.is_offscreen() { println!("{} loaded in {:.0} ms", f.display(), t.elapsed().as_secs_f32() * 1e3); } } Err(e) => error = Some(e) } } } }
        for e in &events { if error.is_some() && note.handle(e) { continue; } if let Some(d) = &mut demo { d.dirty |= d.ctx.event(e); } else { menu.handle(e); } } note.events();
        for e in menu.events() { if let Ev::Click(id) = e { file = buttons.iter().position(|b| *b == id).map(|i| list[i].clone()); (demo, seen, dirty) = (None, None, true); } }
        // a step costs next to nothing; a picture is made only if something changed
        let mut live = file.is_none() && menu.needs_redraw(); if let Some(d) = &mut demo { if !d.stopped { match d.frame(&win) { Ok(()) => live |= d.frame || d.ctx.changed(), Err(e) => { error = Some(e); d.stopped = true; dirty = true; } } } } if !(dirty || live || win.is_offscreen()) { std::thread::sleep(Duration::from_millis(10)); continue; } dirty = false;
        win.begin(demo.as_ref().map_or(rgb(0x20262E), |d| d.ctx.back.get())); match &mut demo { Some(d) => match guard(|| Ok(d.ctx.draw())) { Ok(again) => { d.dirty |= again; dirty |= again; } Err(e) => { error = Some(e); d.stopped = true; dirty = true; } }, None => if file.is_none() { menu.draw(); } }
        if let Some(e) = &error { let text = format!("{}: {e}", file.as_ref().unwrap().display()); if win.is_offscreen() { eprintln!("{text}"); std::process::exit(1); } let mut rows = text.lines().flat_map(|l| l.as_bytes().chunks(108).map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>()); let fresh: Vec<String> = lines.iter().map(|_| rows.next().unwrap_or_default()).collect(); if note.get(lines[0]).label != fresh[0] || note.get(lines[1]).label != fresh[1] { eprintln!("{text}"); } for (l, r) in lines.iter().zip(&fresh) { note.set_label(*l, r); } note.draw(); } win.swap();
    }
}
