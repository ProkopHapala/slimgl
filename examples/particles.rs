//! Particle system: test particles in the softened gravity field of three moving bodies.
//! With OpenGL 4.3 a compute shader moves them inside the position texture and nothing is copied; otherwise, or with --cpu, the CPU does the same arithmetic.
//! cargo run --release --example particles [-- --n 1000000] [--cpu] [--shot out.png]
//! Right: rotate. Middle: pan. Wheel: zoom. P: perspective.
use slimgl::{gpu::Array4, gui::*, math::*, *};

const DT: f32 = 0.004; const EPS2: f32 = 0.01;
/// Bodies circle the origin; w = G*mass.
fn bodies(t: f32) -> [[f32; 4]; 3] { std::array::from_fn(|k| { let (r, w, m) = [(0., 0., 1.), (1.6, 0.5, 0.12), (2.6, 0.24, 0.2)][k]; let a = w * t + k as f32; [r * a.cos(), 0.15 * a.sin() * r, r * a.sin(), m] }) }
fn step_cpu(p: &mut [[f32; 4]], v: &mut [[f32; 4]], b: &[[f32; 4]; 3]) { for (p, v) in p.iter_mut().zip(v) { let mut a = [0f32; 3]; for b in b { let d = [b[0] - p[0], b[1] - p[1], b[2] - p[2]]; let r2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2] + EPS2; let s = b[3] / (r2 * r2.sqrt()); for k in 0..3 { a[k] += d[k] * s; } } for k in 0..3 { v[k] += a[k] * DT; p[k] += v[k] * DT; } } }
const STEP: &str = "layout(local_size_x=32) in; layout(rgba32f,binding=0) uniform image2D P; layout(rgba32f,binding=1) uniform image2D V; uniform vec4 b0,b1,b2; uniform float dt,eps2; uniform int n;
vec3 acc(vec3 p,vec4 b){ vec3 d=b.xyz-p; float r2=dot(d,d)+eps2; return d*(b.w/(r2*sqrt(r2))); }
void main(){ ivec2 i=ivec2(gl_GlobalInvocationID.xy); if(i.y*1024+i.x>=n) return; vec4 p=imageLoad(P,i),v=imageLoad(V,i); v.xyz+=(acc(p.xyz,b0)+acc(p.xyz,b1)+acc(p.xyz,b2))*dt; p.xyz+=v.xyz*dt; imageStore(P,i,p); imageStore(V,i,v); }";

fn main() {
    let a: Vec<String> = std::env::args().collect(); let n: usize = a.iter().position(|s| s == "--n").map_or(200_000, |i| a[i + 1].parse().expect("--n N")); let mut win = Window::from_args("slimgl: particles", 1100, 700); let gl = win.gl.clone();
    let gpu = gl.has_compute() && !a.iter().any(|s| s == "--cpu"); println!("{n} particles moved by the {}", if gpu { "GPU (compute shader)" } else { "CPU" });
    // a thin disc on roughly circular orbits
    let mut s = 12345u32; let mut rnd = || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; s as f32 / u32::MAX as f32 }; let (mut p, mut v, mut c) = (Vec::with_capacity(n), Vec::with_capacity(n), Vec::with_capacity(n));
    for i in 0..n { let r = 0.35 + 3.2 * rnd().sqrt(); let a = rnd() * std::f32::consts::TAU; let (sa, ca) = a.sin_cos(); let u = (1. / (r * r + EPS2)).sqrt() * r.sqrt() * (0.97 + 0.06 * rnd()); p.push([r * ca, (rnd() - 0.5) * 0.12, r * sa, 1.]); v.push([-u * sa, 0., u * ca, 0.]); let f = r / 3.5; c.push([i as u32, rgbf(1. - 0.7 * f, 0.55 - 0.1 * f, 0.25 + 0.75 * f)]); }
    let mut gui = Gui::new(&gl); let mut cam = Camera::new(); cam.persp = true; cam.resize(win.w, win.h); cam.zoom = 3.6; cam.radius = 6.; cam.look([0.2, 0.75, 1.], [0., 1., 0.]); let mut view = GraphView::new(&gl, gui.font()); view.style = PointStyle::Glow; view.set_pos(&p); view.set_points(&c);
    let mut heavy = GraphView::new(&gl, gui.font()); heavy.set_points(&[[0, rgb(0xFFE090)], [1, rgb(0x80C0FF)], [2, rgb(0xFF9070)]]); heavy.label_offset = [0., 1.6]; heavy.label_color = 0xFFFFFFFF; heavy.set_labels([(0, "sun"), (1, "A"), (2, "B")]); let mut orbit = Lines::new(&gl); for k in 1..3 { let w = [0., 0.5, 0.24][k]; let q: Vec<V3> = (0..=128).map(|i| xyz(bodies(i as f32 / 128. * std::f32::consts::TAU / w)[k])).collect(); orbit.polyline(&q, 1., 0x80FFFFFF); } orbit.upload();
    let sim = gpu.then(|| { let mut t = Array4::new(&gl, n); t.upload(&v); (Shader::compute(&gl, STEP), t) });
    let w = gui.window("Particles", 10, 10, 260); gui.label(w, &format!("{n} on the {}", if gpu { "GPU" } else { "CPU" })); let run = gui.check(w, "run", true); let sub = gui.int_slider(w, "steps per frame", 4, 1, 20); let size = gui.slider(w, "size", 0.012, 0.002, 0.05); let bright = gui.slider(w, "brightness", 0.35, 0.02, 1.); let stat = gui.label(w, ""); gui.cache(stat, Cache::Live);
    let mut t = 0f32; let mut mods = 0; let mut br = -1.;
    while win.pump(!gui.needs_redraw() && !gui.checked(run)) {
        for e in std::mem::take(&mut win.events) { if let Event::KeyDown { mods: m, .. } | Event::KeyUp { mods: m, .. } = e { mods = m; } if let Event::Resize(w, h) = e { cam.resize(w, h); } if !gui.handle(&e) { cam.handle(&e, mods); } } gui.events();
        if gui.value(bright) != br { br = gui.value(bright); for q in &mut c { q[1] = alpha(q[1], (br * 255.) as u32); } view.set_points(&c); }
        win.begin(rgb(0x05060A));
        if gui.checked(run) { for _ in 0..gui.value(sub) as usize { let b = bodies(t); match &sim { Some((s, vel)) => { s.bind().v4("b0", b[0]).v4("b1", b[1]).v4("b2", b[2]).f("dt", DT).f("eps2", EPS2).i("n", n as i32); s.dispatch(&[&view.pos.tex, &vel.tex], [32, n.div_ceil(1024) as u32, 1]); } None => step_cpu(&mut p, &mut v, &b) } t += DT; } if sim.is_none() { view.set_pos(&p); } }
        view.point_scale = gui.value(size) as f32; let b = bodies(t); heavy.set_pos(&[0, 1, 2].map(|k| [b[k][0], b[k][1], b[k][2], 0.22 * b[k][3].cbrt()])); let s = format!("t={t:.2}  gpu {:.2} ms cpu {:.2} ms", win.gpu_ms, win.cpu_ms); gui.edit_item(stat, |i| i.label = s);
        heavy.draw(&cam); orbit.draw(&cam); view.draw(&cam); gui.draw(); win.swap();
    }
    if win.is_offscreen() { let q = view.pos.read(); let m = q.iter().map(|p| norm(xyz(*p)) as f64).sum::<f64>() / n as f64; println!("t={t:.3}: mean distance from the centre {m:.6}, particle 0 at {:.5?}", xyz(q[0])); assert!(m.is_finite(), "particles are not finite"); }
}
