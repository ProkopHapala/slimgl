//! A huge, sparsely filled map: islands scattered over 1000 x 1000 km, one height per metre, seen from above or tilted. Only tiles with land exist.
//! cargo run --release --example world [-- --shot out.png]
//! List: go to an island. Middle: pan, wheel: zoom. The tilt slider shows how steep the ground is against the view.
use slimgl::{field, gui::*, round::turned, *};

const T: i32 = 256; // cells of a tile
fn hash(x: i32, y: i32) -> f32 { let mut a = (x as u32).wrapping_mul(0x9E3779B1) ^ (y as u32).wrapping_mul(0x85EBCA77); a ^= a >> 15; a = a.wrapping_mul(0x2C1B3C6D); a ^= a >> 12; (a & 0xFFFF) as f32 / 65535. }
fn noise(x: f32, y: f32) -> f32 { let (i, j) = (x.floor(), y.floor()); let s = |t: f32| t * t * (3. - 2. * t); let (u, v, i, j) = (s(x - i), s(y - j), i as i32, j as i32); let (a, b) = (hash(i, j) + (hash(i + 1, j) - hash(i, j)) * u, hash(i, j + 1) + (hash(i + 1, j + 1) - hash(i, j + 1)) * u); a + (b - a) * v }
/// Height in metres on island `k` with radius `r` tiles, at x, y cells from its middle; the sea bed is at -20.
fn ground(k: usize, r: f32, x: f32, y: f32) -> f32 { let q = (x.hypot(y) / (r * T as f32)).min(1.); let (mut s, mut a, mut u, mut v) = (0., 0.5, x / 300. + k as f32 * 17., y / 300.); for _ in 0..6 { s += a * noise(u, v); a *= 0.42; (u, v) = (1.6 * u + 1.2 * v, -1.2 * u + 1.6 * v); } (s * 190. + 15.) * (1. - q * q) * (1. - q * q) - 20. * q * q }

fn main() {
    let mut win = Window::from_args("slimgl: world", 1200, 800); let gl = win.gl.clone(); let mut gui = Gui::new(&gl); let mut cam = Camera::new(); let mut fx = Edges::new(&gl);
    let isles: Vec<([i32; 2], i32)> = (0..24).map(|k| ([(hash(k, 1) * 3900.) as i32, (hash(k, 2) * 3900.) as i32], 1 + (hash(k, 3) * 2.9) as i32)).collect(); let mut todo: Vec<([i32; 2], usize)> = isles.iter().enumerate().rev().flat_map(|(k, &(c, r))| (-r..r).flat_map(move |j| (-r..r).map(move |i| ([c[0] + i, c[1] + j], k)))).collect(); let total = todo.len();
    let mut map = Map::new(&gl, [T as usize + 1; 2], total, 1., 1., field::TERRAIN, -20., 150.); let mut rockets = Rounds::new(&gl); let o = |k: usize| isles[k].0.map(|x| (x * T) as f32); map.origin = [0.; 3];
    let p = gui.window("World", 0, 0, 260); gui.dock(p, Side::Left, 260); let info = gui.label(p, ""); let tilt = gui.slider(p, "tilt [degrees]", if win.is_offscreen() { 30. } else { 0. }, 0., 60.); let steep = gui.label(p, ""); let lines = gui.slider(p, "contours [m]", 0., 0., 50.); let persp = gui.check(p, "perspective", false); let names: Vec<String> = isles.iter().enumerate().map(|(k, i)| format!("island {k:2}  {:4} km {:4} km", i.0[0] * T / 1000, i.0[1] * T / 1000)).collect(); let list = gui.list(p, &names.iter().map(|s| s.as_str()).collect::<Vec<_>>(), 0, false); gui.select(list, 0); let (mut go, mut mods) = (Some(0), 0u16);
    while win.pump(!gui.needs_redraw() && todo.is_empty() && go.is_none()) {
        for e in std::mem::take(&mut win.events) { if let Event::KeyDown { mods: m, .. } | Event::KeyUp { mods: m, .. } = e { mods = m; } if gui.handle(&e) { continue; } match e { Event::MouseMove { buttons, .. } if buttons & 4 != 0 => {} Event::KeyDown { key, .. } if key == b'p' as i32 => {} _ => { cam.handle(&e, mods); } } } for e in gui.events() { if let Ev::Select(i, k) = e { if i == list { go = Some(k); } } }
        // numbers of a GPU have 7 digits: the island in view is the origin, tile numbers stay whole
        if let Some(k) = go.take() { let c = o(k); map.origin = [-c[0], -c[1], 0.]; let r = isles[k].1 as f32; cam.target = [0., 0., 60.]; cam.center = cam.target; cam.radius = 2000.; cam.zoom = r * T as f32 * 0.8; let v: Vec<_> = (0..7).flat_map(|i| { let (x, y) = ((i * 37 % 100) as f32 - 50., (i * 61 % 100) as f32 - 50.); turned([x, y, ground(k, r, x, y) - 1.], [0., 0., 1.], &[[0., 0., 0.], [0., 5., 1.], [28., 5., 25.], [45., 0., 0.5]], rgb(0xE8E8F0)) }).collect(); rockets.set(&v); }
        for _ in 0..if win.is_offscreen() { 1000 } else { 2 } { let Some((t, k)) = todo.pop() else { break }; let (c, r) = isles[k]; map.put(t, |x, y| ground(k, r as f32, (x - c[0] * T) as f32, (y - c[1] * T) as f32)); }
        let a = (gui.value(tilt) as f32).to_radians(); cam.persp = gui.checked(persp); cam.fov = 0.3; cam.look([0., -a.sin(), a.cos()], [0., a.cos(), a.sin()]); cam.viewport(gui.free_rect()); map.contours = [gui.value(lines) as f32, 1.]; let q = map.tilt(&cam); gui.set_label(steep, &if q < 1. { format!("steepness {q:.2}: exact") } else { format!("steepness {q:.2}: too flat a view") }); gui.set_label(info, &format!("{} of {total} tiles", total - todo.len()));
        win.begin(rgb(0x102051)); map.draw(&cam); rockets.draw(&cam); fx.draw(gui.free_rect()); gui.draw(); win.swap();
    }
}
