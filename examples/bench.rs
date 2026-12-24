//! Cost of large moving scenes, offscreen: every frame all positions are uploaded and everything is drawn. Prints medians.
//! cargo run --release --example bench [-- --n 47]    (n^3 atoms; default 47 = 103,823) [--hard]
use slimgl::*;

fn main() {
    let a: Vec<String> = std::env::args().collect(); let n: usize = a.iter().position(|s| s == "--n").map_or(47, |i| a[i + 1].parse().expect("--n N")); let id = |x: usize, y: usize, z: usize| (z * n + y) * n + x; let na = n * n * n;
    let mut p = vec![[0f32; 4]; na]; let mut st = vec![]; for z in 0..n { for y in 0..n { for x in 0..n { let i = id(x, y, z); p[i] = [x as f32 * 1.5, y as f32 * 1.5, z as f32 * 1.5, 0.4]; if x + 1 < n { st.push(Stick::new(i, id(x + 1, y, z), 0.12, rgb(0x909090))); } if y + 1 < n { st.push(Stick::new(i, id(x, y + 1, z), 0.12, rgb(0x909090))); } if z + 1 < n { st.push(Stick::new(i, id(x, y, z + 1), 0.12, rgb(0x909090))); } } } }
    let names: Vec<String> = (0..na).map(|i| i.to_string()).collect(); let pts: Vec<[u32; 2]> = (0..na).map(|i| [i as u32, rgb([0xE04040, 0x4070E0, 0xB0B0B0][i % 3])]).collect(); let frames = 60;
    println!("{na} atoms, {} sticks, {} label characters, 1280x800, all moving", st.len(), names.iter().map(|s| s.len()).sum::<usize>());
    for (what, spheres, sticks, flat, labels, persp) in [("spheres", 1., 0., 0., false, false), ("ray-traced sticks", 0., 1., 0., false, false), ("flat sticks, 1.5 px", 0., 1., 1.5, false, false), ("spheres + sticks", 1., 1., 0., false, false), ("spheres + sticks, perspective", 1., 1., 0., false, true), ("spheres + sticks + labels", 1., 1., 0., true, false)] {
        let mut win = Window::offscreen(1280, 800, frames); let gl = win.gl.clone(); let gui = Gui::new(&gl); let mut v = GraphView::new(&gl, gui.font()); let mut cam = Camera::new(); cam.resize(1280, 800); cam.fit(&p); cam.persp = persp; cam.look([0.4, 0.5, 1.], [0., 1., 0.]);
        v.smooth = !a.iter().any(|s| s == "--hard"); v.set_points(&pts); v.set_sticks(&st); (v.point_scale, v.stick_scale, v.line_px) = (spheres, sticks, flat); v.label_px = false; v.label_size = 0.12; if labels { v.set_labels(names.iter().enumerate().map(|(i, s)| (i, s.as_str()))); } let (mut c, mut g) = (vec![], vec![]); let mut q = p.clone();
        while win.pump(false) { let t = win.frame as f32 * 0.1; win.begin(rgb(0xFFFFFF)); for (q, p) in q.iter_mut().zip(&p) { q[1] = p[1] + 0.3 * (p[0] * 0.3 + t).sin(); } v.set_pos(&q); v.draw(&cam); win.swap(); if win.frame > 10 { c.push(win.cpu_ms); g.push(win.gpu_ms); } }
        c.sort_by(f32::total_cmp); g.sort_by(f32::total_cmp); println!("{what:32} CPU {:6.2} ms   GPU {:6.2} ms", c[c.len() / 2], g[g.len() / 2]); if a.iter().any(|s| s == "--save") { let t = win.target(); gpu::write_png(&format!("debug/examples/bench_{}.png", what.replace([' ', ',', '+', '.'], "_")), t.w, t.h, &t.pixels()); }
    }
}
