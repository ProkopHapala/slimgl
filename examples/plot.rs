//! Plot, heatmap with contours, the same field as a surface, and a 2D diagram. Everything is zoomed on the GPU.
//! cargo run --release --example plot [-- --shot out.png]
//! In plots: right or middle drag moves, wheel zooms (over the labels: one axis), double click resets. In the diagram: drag boxes with the left button.
use slimgl::{field::*, gui::*, math::V3, *};

const N: usize = 128;
fn main() {
    let mut win = Window::from_args("slimgl: plot", 1200, 800); let gl = win.gl.clone(); let mut gui = Gui::new(&gl); let mut cam = Camera::new(); let mut lines = Lines::new(&gl);
    let p = gui.window("Field", 0, 0, 260); gui.dock(p, Side::Left, 340); let ramps: [(&str, Ramp); 5] = [("viridis", VIRIDIS), ("blue - red", BLUE_RED), ("heat", HEAT), ("terrain", TERRAIN), ("gray", GRAY)]; let rc = gui.choice(p, "colours", &ramps.map(|r| r.0), 1); let range = gui.slider(p, "range", 1., 0.1, 2.); let step = gui.slider(p, "contour step", 0.2, 0., 1.); let height = gui.slider(p, "height", 0.6, 0., 2.); let smooth = gui.check(p, "interpolate", true); let run = gui.check(p, "run", !win.is_offscreen());
    let map = gui.plot(p, 300, [-3., -3., 3., 3.]); let bar = gui.canvas(p, 150);
    let b = gui.window("Curves: 3 x 100000 points", 0, 0, 400); gui.dock(b, Side::Bottom, 240); let r = gui.row(b); let curves = gui.plot(r, 0, [0., -1.1, 50., 1.1]); let logp = gui.plot(r, 0, [0., -6., 4., 1.]); gui.log_axes(logp, true, true); gui.cache(curves, Cache::Image); /* 300,000 segments: drawn again only when zoomed */
    let e = gui.window("Diagram", 0, 0, 300); gui.dock(e, Side::Right, 330); let dia = gui.space(e, 0, [0., 300., 300., 0.]); gui.tip(dia, "left: drag boxes, right: move, wheel: zoom");
    let field = std::rc::Rc::new(Field::new(&gl, N, N)); gui.set_field(map, Some((&field, [-3., -3., 3., 3.]))); let mut v = vec![0f32; N * N];
    let col = [rgb(0xFFC040), rgb(0x40D0FF), rgb(0x60E070)]; gui.draw_in(curves, |d| for k in 0..3 { d.polyline((0..100_000).map(|i| { let x = i as f64 * 5e-4; [x as f32, ((x * (1.3 + k as f64) + 40. * (-x * 0.1).exp()).sin() * (-x * 0.03 * (k + 1) as f64).exp()) as f32] }), 1.5, col[k]); });
    gui.paint(curves, |d, _, _| d.legend(74., 10., &[("mode 1", col[0]), ("mode 2", col[1]), ("mode 3", col[2])]));
    gui.draw_in(logp, |d| for (k, a) in [-1f64, -2., -0.5].into_iter().enumerate() { let y = |i: i32| [i as f32 * 0.04, (a * i as f64 * 0.04 - 0.3 * (1. + (i as f64 * 0.05).sin())) as f32]; d.polyline((0..=100).map(y), 1.5, col[k]); for i in (0..=100).step_by(10) { let q = y(i); d.dot(q[0], q[1], 3., col[k]); } });
    let mut boxes = [[30f32, 40.], [170., 30.], [180., 150.], [40., 190.]]; let names = ["source", "pump", "reactor", "store"]; let links = [(0, 1), (1, 2), (2, 3), (0, 3)]; let (mut held, mut moved): (Option<(usize, [f32; 2])>, bool) = (None, true);
    cam.persp = true; cam.look([0.5, 0.8, 1.], [0., 1., 0.]); let (mut t, mut dirty) = (0f32, true); let (o, u, w): (V3, V3, V3) = ([-3., 0., 3.], [6., 0., 0.], [0., 0., -6.]); lines.aabb([-3., -1., -3.], [3., 1., 3.], 1., rgb(0x808890)); lines.axes([-3., -1., -3.], 1., 3.); lines.upload(); cam.viewport(gui.free_rect()); cam.fit(&[[-3., -1., -3., 0.], [3., 1., 3., 0.]]);
    while win.pump(!gui.needs_redraw() && !dirty && !gui.checked(run)) {
        for e in std::mem::take(&mut win.events) { if !gui.handle(&e) { cam.handle(&e, 0); } }
        for ev in gui.events() { match ev {
            Ev::Point { id, at, what } if id == dia => { let q = at.map(|x| x as f32); match what { Press::Down => held = boxes.iter().rposition(|b| (b[0]..b[0] + 80.).contains(&q[0]) && (b[1]..b[1] + 36.).contains(&q[1])).map(|i| (i, [q[0] - boxes[i][0], q[1] - boxes[i][1]])), Press::Move => if let Some((i, g)) = held { boxes[i] = [q[0] - g[0], q[1] - g[1]]; moved = true; }, Press::Up => held = None } }
            _ => dirty = true } }
        if gui.checked(run) { t += 0.02; dirty = true; }
        if dirty { dirty = false; for j in 0..N { for i in 0..N { let (x, y) = ((i as f32 + 0.5) / N as f32 * 6. - 3., (j as f32 + 0.5) / N as f32 * 6. - 3.); let g = |a: f32, b: f32, s: f32| (-((x - a).powi(2) + (y - b).powi(2)) * s).exp(); v[j * N + i] = g(t.cos(), t.sin(), 0.8) - g(-1.3 * (t * 0.7).cos(), 1.2, 1.1) + 0.12 * (3. * x + t).sin() * (2. * y).cos(); } }
            let (c, m) = (ramps[gui.selected(rc).unwrap()].1, gui.value(range) as f32); field.set(&v); field.set_ramp(c); field.set_range(-m, m); field.set_contours(gui.value(step) as f32, 1., 0xB0000000); field.set_smooth(gui.checked(smooth)); gui.redraw_in(map); gui.paint(bar, |d, _, h| colorbar(d, [80., 8., 24., h - 16.], c, -m, m)); }
        if moved { moved = false; gui.draw_in(dia, |d| { for (a, b) in links { let (p, q) = (boxes[a], boxes[b]); let (p, q) = ([p[0] + 80., p[1] + 18.], [q[0], q[1] + 18.]); d.bezier([p, [p[0] + 50., p[1]], [q[0] - 50., q[1]], q], 24, 2., rgb(0x90A0B0)); d.polygon(&[[q[0], q[1]], [q[0] - 9., q[1] - 5.], [q[0] - 6., q[1]], [q[0] - 9., q[1] + 5.]], rgb(0x90A0B0)); }
            d.dashed([10., 270.], [290., 270.], 8., 5., 1.5, rgb(0xFFC040)); for (b, n) in boxes.iter().zip(names) { d.round(b[0], b[1], 80., 36., 6., rgb(0x3D6A8A)); d.text(b[0] + 40. - n.len() as f32 * 3.5, b[1] + 11., 7., rgb(0xFFFFFF), n); } }); }
        cam.viewport(gui.free_rect()); win.begin(rgb(0x1C2026)); field.draw3(&cam, o, u, w, gui.value(height) as f32, 1.); lines.draw(&cam); gui.draw(); win.swap();
    }
}
