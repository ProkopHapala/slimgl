//! Simulation in a fragment shader (two float targets, drawn in turn). The shader file is reloaded when it changes; its errors appear in the window and the old one goes on.
//! cargo run --release --example shader [-- file.glsl] [--shot out.png]
//! Left button: paint.
use slimgl::{gpu::{Blend, Empty, FULL}, gui::*, sys, *};

const N: i32 = 512;
fn main() {
    let path = std::env::args().skip(1).find(|a| a.ends_with(".glsl")).unwrap_or(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/data/gray_scott.glsl").into()); let mut win = Window::from_args("slimgl: shader", 1000, 700); let gl = win.gl.clone(); let mut gui = Gui::new(&gl);
    let load = || -> Result<[Shader; 2], String> { let s = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?; Ok([Shader::try_new(&gl, FULL, &s)?, Shader::try_new(&gl, FULL, &format!("#define SHOW\n#line 1\n{s}"))?]) }; let stamp = || std::fs::metadata(&path).and_then(|m| m.modified()).ok();
    let p = gui.window("Reaction", 0, 0, 280); gui.dock(p, Side::Left, 300); let feed = gui.slider(p, "feed", 0.037, 0.01, 0.08); let kill = gui.slider(p, "kill", 0.060, 0.03, 0.07); let steps = gui.int_slider(p, "steps per frame", 12, 1, 60); let run = gui.check(p, "run", true); let clear = gui.button(p, "Clear"); gui.label(p, &format!("edit {}", path.rsplit('/').next().unwrap())); let log = gui.list(p, &[], 12, false);
    let start = || -> Vec<[f32; 4]> { (0..N * N).map(|i| { let (x, y) = (i % N, i / N); let on = [(256, 256), (130, 180), (370, 330), (200, 400)].iter().any(|c| (x - c.0).abs() < 8 && (y - c.1).abs() < 8); [1., if on { 0.5 } else { 0. }, 0., 1.] }).collect() };
    let mut sh = load().unwrap_or_else(|e| panic!("{e}")); let mut seen = stamp(); let (mut a, mut b) = (Target::float(&gl, N, N), Target::float(&gl, N, N)); a.color.update(0, 0, N, N, &start()); let full = Empty::new(&gl); let mut brush = [0f32, 0., 6., 0.]; let mut frame = 0u32;
    while win.pump(!gui.needs_redraw() && !gui.checked(run)) {
        let f = gui.free_rect(); let side = f[2].min(f[3]); let r = [f[0] + (f[2] - side) / 2, f[1] + (f[3] - side) / 2, side, side];
        for e in std::mem::take(&mut win.events) { if gui.handle(&e) { continue; } match e { Event::MouseDown { button: sys::LEFT, .. } => brush[3] = 1., Event::MouseUp { .. } => brush[3] = 0., _ => {} } if let Event::MouseDown { x, y, .. } | Event::MouseMove { x, y, .. } = e { brush[0] = (x - r[0] as f32) / side as f32 * N as f32; brush[1] = (1. - (y - r[1] as f32) / side as f32) * N as f32; } }
        for e in gui.events() { if e == Ev::Click(clear) { a.color.update(0, 0, N, N, &start()); } }
        frame += 1; if frame % 20 == 0 && stamp() != seen { seen = stamp(); match load() { Ok(s) => { sh = s; gui.push_line(log, "loaded", 200); } Err(e) => for l in e.lines() { for (k, c) in l.chars().collect::<Vec<_>>().chunks(33).enumerate() { gui.push_line(log, &format!("{}{}", if k > 0 { "   " } else { "" }, c.iter().collect::<String>()), 200); } } } }
        win.begin(rgb(0x14181E)); let screen = gl.current_fbo(); gl.state(false, false, Blend::Off, false);
        if gui.checked(run) { sh[0].bind().i("T", 0).f("feed", gui.value(feed) as f32).f("kill", gui.value(kill) as f32).v4("brush", brush); for _ in 0..gui.value(steps) as usize { b.bind(); a.color.bind(0); full.strips(4, 1); std::mem::swap(&mut a, &mut b); } gl.bind_fbo(screen.0, screen.1, screen.2); }
        gl.viewport(r); a.color.bind(0); sh[1].bind().i("T", 0); full.strips(4, 1); gui.draw(); win.swap();
    }
}
