//! Truss dynamics: a cantilever girder under gravity and a tip load, coloured by strain (tension red, compression blue).
//! The simulation is double precision and knows nothing about graphics; slimgl only gets slices.
//! cargo run --release --example truss [-- --bays 40] [--shot out.png]
//! Left: pull a node. Right: rotate. Middle: pan. Wheel: zoom. P: perspective. Space: pause. 1, 2, 3: views along the axes (shift: from behind).
use slimgl::{gui::*, math, sys, view3d::*, *};
use std::fmt::Write;
type D3 = [f64; 3];
fn dot(a: D3, b: D3) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }

struct Truss { p: Vec<D3>, v: Vec<D3>, f: Vec<D3>, m: Vec<f64>, fixed: Vec<bool>, bars: Vec<Bar> }
struct Bar { i: usize, j: usize, l0: f64, strain: f64, main: bool }
impl Truss {
    /// Square girder along x: 1 m bays, 1 m x 1 m section, first four nodes clamped. Nodes weigh 1 kg.
    fn girder(n: usize) -> Truss {
        let mut p = vec![]; for i in 0..=n { for (y, z) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] { p.push([i as f64, y, z]); } } let mut b = vec![];
        for i in 0..=n { let o = i * 4; for k in 0..4 { let k1 = (k + 1) % 4; b.push((o + k, o + k1, false)); if i < n { b.push((o + k, o + 4 + k, true)); b.push(if (i + k) % 2 == 0 { (o + k, o + 4 + k1, false) } else { (o + k1, o + 4 + k, false) }); } } b.push((o, o + 2, false)); }
        let np = p.len(); let bars = b.into_iter().map(|(i, j, main)| { let d = [p[j][0] - p[i][0], p[j][1] - p[i][1], p[j][2] - p[i][2]]; let d: D3 = d; Bar { i, j, l0: dot(d, d).sqrt(), strain: 0., main } }).collect(); Truss { v: vec![[0.; 3]; np], f: vec![[0.; 3]; np], m: vec![1.; np], fixed: (0..np).map(|i| i < 4).collect(), p, bars }
    }
    /// Semi-implicit Euler. `ea` = Young modulus x area [N], `c` = axial damping [N s], `pull` = (node, target, spring constant).
    fn step(&mut self, dt: f64, ea: f64, c: f64, g: f64, tip: f64, pull: Option<(usize, D3, f64)>) -> f64 {
        let n = self.p.len(); for i in 0..n { self.f[i] = [0., -g * self.m[i], 0.]; } for i in n - 4..n { self.f[i][1] -= tip * 0.25; } if let Some((i, q, k)) = pull { for a in 0..3 { self.f[i][a] += k * (q[a] - self.p[i][a]); } }
        for b in &mut self.bars { let (p, q, u, w) = (self.p[b.i], self.p[b.j], self.v[b.i], self.v[b.j]); let d: D3 = std::array::from_fn(|a| q[a] - p[a]); let l = dot(d, d).sqrt(); let h = d.map(|x| x / l); b.strain = l / b.l0 - 1.; let vr = dot(h, std::array::from_fn(|a| w[a] - u[a])); let t = ea * b.strain + c * vr / b.l0; for a in 0..3 { self.f[b.i][a] += t * h[a]; self.f[b.j][a] -= t * h[a]; } }
        let mut ek = 0.; for i in 0..n { if self.fixed[i] { continue; } for a in 0..3 { self.v[i][a] += self.f[i][a] / self.m[i] * dt; self.p[i][a] += self.v[i][a] * dt; } ek += 0.5 * self.m[i] * dot(self.v[i], self.v[i]); } assert!(ek.is_finite(), "truss diverged: kinetic energy {ek}, dt={dt}, EA={ea}; the time step is too long for this stiffness"); ek
    }
    fn tip(&self) -> f64 { self.p[self.p.len() - 4..].iter().map(|p| p[1]).sum::<f64>() * 0.25 }
}
/// Tension red, compression blue, grey at rest; as in rusty_space_rocks/sc_visual.
fn strain_color(s: f64, max: f64) -> u32 { let f = (s / max).clamp(-1., 1.) as f32; let g = 0.55 * (1. - f.abs()); if f > 0. { rgbf(g + 0.9 * f, g + 0.1 * f, g) } else { rgbf(g, g - 0.2 * f, g - 0.95 * f) } }

fn main() {
    let a: Vec<String> = std::env::args().collect(); let bays: usize = a.iter().position(|s| s == "--bays").map_or(16, |i| a[i + 1].parse().expect("--bays N")); assert!(bays > 0, "--bays must be positive"); let mut tr = Truss::girder(bays); let (np, nb) = (tr.p.len(), tr.bars.len());
    let mut win = Window::from_args("slimgl: truss", 1100, 700); let gl = win.gl.clone(); let mut gui = Gui::new(&gl); let mut cam = Camera::new(); let mut view = GraphView::new(&gl, gui.font()); let mut lines = Lines::new(&gl); let mut mesh = Mesh::new(&gl);
    let p = gui.window("Truss", 10, 10, 280); gui.dock(p, Side::Left, 290); gui.label(p, &format!("{np} nodes, {nb} girders")); let ea = gui.slider(p, "stiffness EA [kN]", 200., 20., 400.); let grav = gui.slider(p, "gravity [m/s2]", 9.81, 0., 20.); let tip = gui.slider(p, "tip load [N]", 100., -1000., 1000.); let damp = gui.slider(p, "damping", 150., 0., 400.); gui.tip(damp, "along the girders [N s]"); gui.separator(p); let smax = gui.slider(p, "colour range [%]", 1., 0.05, 5.);
    let run = gui.check(p, "run", true); let forces = gui.check(p, "net forces", false); let labels = gui.check(p, "node numbers", false); let plot = gui.canvas(p, 80); let info = gui.label(p, ""); let info2 = gui.label(p, ""); let table = gui.table(p, &[("girder", 9, false), ("strain %", 9, false), ("force N", 9, false)], 14);
    let radius = vec![0.09f32; np]; view.set_points(&(0..np).map(|i| [i as u32, rgb(if tr.fixed[i] { 0x303030 } else { 0x9098A0 })]).collect::<Vec<_>>()); let names: Vec<String> = (0..np).map(|i| i.to_string()).collect(); view.arrow_scale = 0.004; view.arrow_radius = 0.03;
    mesh.quad([[-0.02, -1.6, -1.6], [-0.02, 1.6, -1.6], [-0.02, 1.6, 1.6], [-0.02, -1.6, 1.6]], rgb(0xB0B4BC)); mesh.upload(); // the wall
    let mut p4: Vec<[f32; 4]> = tr.p.iter().map(|p| [p[0] as f32, p[1] as f32, p[2] as f32, 0.09]).collect(); cam.viewport(gui.free_rect()); cam.fit(&p4); cam.radius *= 1.5; cam.target[1] -= 1.; cam.look([0.25, 0.3, 1.], [0., 1., 0.]); cam.persp = true;
    let mut sticks: Vec<Stick> = tr.bars.iter().map(|b| Stick::new(b.i, b.j, if b.main { 0.045 } else { 0.025 }, 0)).collect(); let (mut held, mut mods): (Option<(usize, D3)>, u16) = (None, 0); let mut hist: Vec<f32> = vec![]; let (mut trail, y0): (Vec<V>, f64) = (vec![], tr.tip()); let mut sel = 0; type V = math::V3;
    const DT: f64 = 2.5e-4; const SUB: usize = 64; // 16 ms of motion per frame; the stable limit is about 2/omega, omega ~ sqrt(12 EA/m) = 2200/s at 400 kN
    while win.pump(!gui.needs_redraw() && !gui.checked(run) && held.is_none()) {
        for e in std::mem::take(&mut win.events) { if let Event::KeyDown { mods: m, .. } | Event::KeyUp { mods: m, .. } = e { mods = m; }
            if held.is_none() && gui.handle(&e) { continue; } if cam.handle(&e, mods) { continue; }
            match e { Event::MouseDown { button: sys::LEFT, x, y, .. } => { let (ro, rd) = cam.ray(x, y); held = pick_point(&p4, 2., ro, rd).map(|(i, _)| (i, tr.p[i])); if held.is_none() { if let Some((k, _)) = pick_stick(&p4, &sticks, 4. * cam.pixel(), ro, rd) { sel = k; } } }
                Event::MouseMove { x, y, .. } => if let Some((i, q)) = &mut held { let (ro, rd) = cam.ray(x, y); if let Some(g) = ray_plane(ro, rd, math::xyz(p4[*i]), cam.fwd()) { *q = g.map(|x| x as f64); } }
                Event::MouseUp { .. } => held = None, Event::KeyDown { key: k @ 49..=51, mods, .. } => cam.view([View::Xy, View::Xz, View::Yz][k as usize - 49], mods & sys::key::SHIFT != 0), Event::KeyDown { key: sys::key::SPACE, .. } => { let on = gui.checked(run); gui.set_value(run, !on as i32 as f64); } _ => {} } }
        for ev in gui.events() { match ev { Ev::Check(i, on) if i == labels => view.set_labels(names.iter().enumerate().filter(|_| on).map(|(i, s)| (i, s.as_str()))), Ev::Select(_, k) => sel = k, _ => {} } }
        let k = gui.value(ea) * 1e3; let mut ek = 0.; if gui.checked(run) { for _ in 0..SUB { ek = tr.step(DT, k, gui.value(damp), gui.value(grav), gui.value(tip), held.map(|(i, q)| (i, q, 2000.))); } hist.push((tr.tip() - y0) as f32); if hist.len() > 272 { hist.remove(0); } let t = tr.p[np - 1]; trail.push(t.map(|x| x as f32)); if trail.len() > 400 { trail.remove(0); } }
        cam.viewport(gui.free_rect()); // follows the window and the edge of the docked panel
        // --- hand over slices
        view.set_pos_f64(&tr.p, &radius, [0.; 3]); for (a, p) in p4.iter_mut().zip(&tr.p) { *a = [p[0] as f32, p[1] as f32, p[2] as f32, 0.09]; } let m = gui.value(smax) * 0.01; for (i, (s, b)) in sticks.iter_mut().zip(&tr.bars).enumerate() { let c = if i == sel { rgb(0xFFE030) } else { strain_color(b.strain, m) }; s.ci = c; s.cj = c; } view.set_sticks(&sticks);
        if gui.checked(forces) { view.set_arrows(&tr.f.iter().map(|f| [f[0] as f32, f[1] as f32, f[2] as f32, 0.]).collect::<Vec<_>>()); } else { view.set_arrows(&[]); }
        lines.clear(); lines.grid([bays as f32 * 0.5, -3.5, 0.], [1., 0., 0.], [0., 0., 1.], bays as i32 / 2 + 2, 1., rgb(0xD0D4D8)); lines.polyline(&trail, 2., rgb(0xD08020)); if let Some((i, q)) = held { lines.line(math::xyz(p4[i]), q.map(|x| x as f32), 2., rgb(0x20A020)); } lines.upload();
        let d = tr.tip() - y0; gui.set_label(info, &format!("tip deflection {d:8.4} m")); gui.set_label(info2, &format!("kinetic energy {ek:8.3} J")); gui.paint(plot, |l, w, h| { let m = hist.iter().fold(1e-3f32, |a, b| a.max(b.abs())); l.rect(0., h * 0.5, w, 1., 0x60FFFFFF); l.polyline(hist.iter().enumerate().map(|(i, y)| [i as f32 * w / 272., h * 0.5 - y / m * h * 0.45]), 1.5, rgb(0xFFC040)); l.text(3., 1., 7., 0xFFC0C0C0, "tip deflection"); });
        gui.fill_table(table, nb, |r, c, s| { let b = &tr.bars[r]; match c { 0 => write!(s, "{}-{}", b.i, b.j), 1 => write!(s, "{:8.4}", b.strain * 100.), _ => write!(s, "{:8.1}", b.strain * k) }.unwrap() });
        win.begin(rgb(0xECEEF0)); mesh.draw(&cam); view.draw(&cam); lines.draw(&cam); gui.draw(); win.swap();
    }
    if win.is_offscreen() { println!("after {:.2} s: tip deflection {:.4} m", win.frame as f64 * DT * SUB as f64, tr.tip() - y0); }
}
