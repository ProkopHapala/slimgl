//! A forest of trees with 5040 parts each, drawn from pictures with depth that are made once from all directions.
//! cargo run --release --example forest [-- --shot out.png]
//! Right: rotate, middle: pan, wheel: zoom.
use slimgl::{gpu::Array4, gui::*, math::*, view3d::*, *};

fn hash(i: u32) -> f32 { let mut x = i.wrapping_mul(0x9E3779B1); x ^= x >> 15; x = x.wrapping_mul(0x85EBCA77); x ^= x >> 13; (x & 0xFFFFFF) as f32 / 16777216. }
/// A round crown of flat leaves on a trunk, inside the unit ball.
fn tree(seed: u32) -> Vec<Solid> { let h = |k: u32| hash(k ^ seed.wrapping_mul(7717)); let mut v = vec![]; let leaf = [0xFF307030, 0xFF408838, 0xFF58A040, 0xFF286028]; let tall = 0.42 + 0.2 * h(1);
    for k in 1..5001u32 { let a = h(k * 7) * std::f32::consts::TAU; let z = h(k * 7 + 1) * 2. - 1.; let bump = 0.8 + 0.2 * (3. * a + 4. * z + seed as f32).sin(); let r = (0.45 + 0.55 * h(k * 7 + 2)) * bump; let q = qaxis([h(k * 7 + 3) - 0.5, h(k * 7 + 4) - 0.5, 0.3], h(k * 7 + 5) * 6.); let s = 0.024; let w = (1. - z * z).sqrt() * r * 0.6; v.push(Solid::new(Form::BALL, [w * a.cos(), w * a.sin(), 0.3 + tall * z * r], [qrot(q, [s * 2., 0., 0.]), qrot(q, [0., s, 0.]), qrot(q, [0., 0., s * 0.3])], leaf[k as usize % 4])); }
    for k in 0..40 { let t = k as f32 / 40.; let r = 0.055 * (1.3 - t); v.push(Solid::new(Form::BALL, [0.03 * (5. * t).sin(), 0., -0.93 + 1.1 * t], [[r, 0., 0.], [0., r, 0.], [0., 0., 0.05]], 0xFF405068)); } v }
fn ground(x: f32, y: f32) -> f32 { 2.2 * (x * 0.031).sin() * (y * 0.027).cos() + 0.8 * (x * 0.083 + 1.).sin() * (y * 0.071).sin() }

fn main() {
    let mut win = Window::from_args("slimgl: forest", 1280, 800); let gl = win.gl.clone(); let mut gui = Gui::new(&gl); let mut cam = Camera::new(); let kinds: Vec<Vec<Solid>> = (0..3).map(tree).collect(); let parts = kinds[0].len(); let mut slabs = Slabs::new(&gl, 4);
    let p = gui.window("Forest", 0, 0, 270); gui.dock(p, Side::Left, 270); let count = gui.slider(p, "trees", 20000., 3., 60000.); let direct = gui.check(p, "draw 30 trees directly", false); let hide = gui.check(p, "skip hidden pixels (slabs)", false); let info = gui.label(p, ""); let time = gui.label(p, ""); let made = gui.label(p, "");
    let t0 = std::time::Instant::now(); let mut one = Solids::new(&gl); let far: Vec<Far> = kinds.iter().map(|t| { let f = Far::new(&gl, [0.; 3], 1., 128, 13); one.set(t); f.render(|c| one.draw(c)); f }).collect(); gui.set_label(made, &format!("pictures ordered in {:.0} ms", t0.elapsed().as_secs_f32() * 1e3));
    let mut land = Mesh::new(&gl); let n = 120; let q = |i: i32, j: i32| { let (x, y) = ((i - n / 2) as f32 * 2.5, (j - n / 2) as f32 * 2.5); [x, y, ground(x, y)] }; for j in 0..n { for i in 0..n { let (a, b, c, d) = (q(i, j), q(i + 1, j), q(i + 1, j + 1), q(i, j + 1)); let k = rgb([0x3A5A30, 0x405F33][(i + j) as usize % 2]); land.tri([a, b, c], k); land.tri([a, c, d], k); } } land.upload();
    let mut poses: Vec<Array4> = (0..3).map(|_| Array4::new(&gl, 8)).collect(); let mut near = Solids::new(&gl); let (mut fresh, mut shown) = (true, 0); cam.persp = true; cam.look([0.3, -1., 0.35], [0., 0., 1.]); cam.viewport(gui.free_rect()); cam.fit(&[[-150., -150., -3., 0.], [150., 150., 4., 0.]]); cam.zoom = 14.; cam.target = [0., -60., 1.];
    while win.pump(!gui.needs_redraw() && !fresh) {
        for e in std::mem::take(&mut win.events) { if !gui.handle(&e) { cam.handle(&e, 0); } } for e in gui.events() { if matches!(e, Ev::Value(..) | Ev::Check(..)) { fresh = true; } }
        if fresh { fresh = false; let few = gui.checked(direct); let n = if few { 30 } else { gui.value(count) as u32 }; shown = n as usize; let at = |i: u32| { let (x, y) = if few { ((i % 6) as f32 * 4. - 10., (i / 6) as f32 * 4. - 64.) } else { (hash(i * 3) * 290. - 145., hash(i * 3 + 1) * 290. - 145.) }; let s = 0.8 + 0.8 * hash(i * 3 + 2); ([x, y, ground(x, y) + 0.9 * s, s], qaxis([0., 0., 1.], i as f32)) };
            for (k, a) in poses.iter_mut().enumerate() { a.upload(&(0..n).filter(|i| *i as usize % 3 == k).flat_map(|i| { let (p, q) = at(i); [p, q] }).collect::<Vec<_>>()); } let mut v = vec![]; if few { for i in 0..n { let (p, q) = at(i); let [x, y, z] = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]].map(|e| mul(qrot(q, e), p[3])); let m = [x[0], x[1], x[2], 0., y[0], y[1], y[2], 0., z[0], z[1], z[2], 0., p[0], p[1], p[2], 1.]; v.extend(kinds[i as usize % 3].iter().map(|s| s.moved(&m))); } } near.set(&v); }
        gui.set_label(info, &format!("{shown} trees, {:.1} million parts", (shown * parts) as f32 * 1e-6)); gui.set_label(time, &format!("GPU {:.1} ms", win.gpu_ms));
        cam.viewport(gui.free_rect()); win.begin(rgb(0x90A8C0)); land.draw(&cam); let f = || if gui.checked(direct) { near.draw(&cam) } else { for (f, p) in far.iter().zip(&poses) { f.draw(&cam, p); } }; if gui.checked(hide) { slabs.draw(&cam, f) } else { f() } gui.draw(); win.swap();
    }
}
