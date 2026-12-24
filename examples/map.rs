//! A large height map drawn by a fragment shader alone, without triangles: 16 million heights by default.
//! cargo run --release --example map [-- --n 8192] [--shot out.png]
//! F: fly (arrows move, right button looks around). Otherwise right: rotate, middle: pan, wheel: zoom.
use slimgl::{field, gui::*, sys::{self, key}, *};

/// Smooth noise: values on a grid, repeated in 8 finer and lower octaves; mountains where the coarse ones are high.
fn heights(n: usize) -> Vec<f32> {
    let h = |x: i32, y: i32| { let mut a = (x as u32).wrapping_mul(0x9E3779B1) ^ (y as u32).wrapping_mul(0x85EBCA77); a ^= a >> 15; a = a.wrapping_mul(0x2C1B3C6D); a ^= a >> 12; (a & 0xFFFF) as f32 / 65535. }; let noise = |x: f32, y: f32| { let (i, j) = (x.floor(), y.floor()); let s = |t: f32| t * t * (3. - 2. * t); let (u, v, i, j) = (s(x - i), s(y - j), i as i32, j as i32); let (a, b) = (h(i, j) + (h(i + 1, j) - h(i, j)) * u, h(i, j + 1) + (h(i + 1, j + 1) - h(i, j + 1)) * u); a + (b - a) * v };
    let mut z = vec![0f32; n * n]; let t = std::thread::available_parallelism().map_or(4, |t| t.get()); let rows = n.div_ceil(t); std::thread::scope(|s| for (k, part) in z.chunks_mut(rows * n).enumerate() { s.spawn(move || for (i, z) in part.iter_mut().enumerate() { let (mut x, mut y) = ((i % n) as f32 * 6. / n as f32, (k * rows + i / n) as f32 * 6. / n as f32); let (mut a, mut sum) = (0.5f32, 0f32); for _ in 0..10 { let r = 1. - (2. * noise(x, y) - 1.).abs(); sum += a * r * r; a *= 0.45 * (0.4 + sum).min(1.); (x, y) = (1.6 * x + 1.2 * y + 7., -1.2 * x + 1.6 * y + 3.); } *z = sum; }); }); z
}
fn main() {
    let a: Vec<String> = std::env::args().collect(); let n: usize = a.iter().position(|s| s == "--n").map_or(4096, |i| a[i + 1].parse().expect("--n N")); let mut win = Window::from_args("slimgl: map", 1200, 800); let gl = win.gl.clone(); let mut gui = Gui::new(&gl); let mut cam = Camera::new();
    let t0 = std::time::Instant::now(); let z = heights(n); let (lo, hi) = z.iter().fold((f32::MAX, f32::MIN), |m, &x| (m.0.min(x), m.1.max(x))); let t1 = t0.elapsed().as_secs_f32(); let f = Field::new(&gl, n, n); f.set(&z); f.set_ramp(field::TERRAIN); println!("{n}x{n} heights {lo:.3}..{hi:.3}: computed in {t1:.2} s, sent in {:.2} s", t0.elapsed().as_secs_f32() - t1);
    let p = gui.window("Map", 10, 10, 250); let height = gui.slider(p, "height", 2.5, 0.2, 6.); let step = gui.slider(p, "contours", 0., 0., 0.2); let info = gui.label(p, &format!("{n} x {n} heights")); gui.tip(info, "F: fly, arrows move, right button looks around");
    cam.persp = true; cam.fov = 0.9; cam.look([0.6, -0.8, 0.45], [0., 0., 1.]); cam.viewport(gui.free_rect()); cam.fit(&[[-10., -10., 0., 0.], [10., 10., 3., 0.]]); cam.zoom *= 0.55; f.set_range(lo, hi); let (mut fly, mut look, mut held, mut mods) = (false, false, [0f32; 4], 0u16); let mut moved = true;
    while win.pump(!gui.needs_redraw() && !fly && !moved) { moved = false;
        for e in std::mem::take(&mut win.events) { moved = true; if let Event::KeyDown { mods: m, .. } | Event::KeyUp { mods: m, .. } = e { mods = m; } if let Event::KeyUp { key: k, .. } = e { if let Some(i) = [key::RIGHT, key::LEFT, key::UP, key::DOWN].iter().position(|&a| a == k) { held[i] = 0.; } } if gui.handle(&e) { continue; } match e { Event::KeyDown { key: k, .. } if k == b'f' as i32 => { fly = !fly; held = [0.; 4]; look = false; continue; } _ => {} }
            if fly { match e { Event::MouseDown { button: sys::RIGHT, .. } => { look = true; continue } Event::MouseUp { button: sys::RIGHT, .. } => { look = false; continue } Event::MouseMove { dx, dy, .. } if look => { cam.fly([0.; 3], [dx * 0.004, -dy * 0.004], [0., 0., 1.]); continue } Event::KeyDown { key: k, .. } => if let Some(i) = [key::RIGHT, key::LEFT, key::UP, key::DOWN].iter().position(|&a| a == k) { held[i] = 1.; continue; }, _ => {} } } cam.handle(&e, mods); }
        if !gui.events().is_empty() { moved = true; } if fly { cam.fly([(held[0] - held[1]) * 0.05, 0., (held[2] - held[3]) * 0.05], [0., 0.], [0., 0., 1.]); } f.set_contours(gui.value(step) as f32, 1., 0x80000000);
        cam.viewport(gui.free_rect()); win.begin(rgb(0x9DB4CC)); f.relief(&cam, [-10., -10., 0.], [20., 0., 0.], [0., 20., 0.], gui.value(height) as f32, lo - 0.05); gui.draw(); win.swap();
    }
}
