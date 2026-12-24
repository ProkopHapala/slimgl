//! Molecule viewer: representations, labels, atom table linked to 3D picking, distance measurement, dragging atoms.
//! cargo run --release --example molecules [-- file.xyz] [--shot out.png]
//! Left: select (drag moves the atom). Right: rotate. Middle: pan. Wheel: zoom. P: perspective.
use slimgl::{gui::*, math::*, sys, view3d::*, *};
use std::fmt::Write;

struct Mol { name: String, elem: Vec<&'static Element>, p: Vec<[f32; 4]>, bonds: Vec<[usize; 2]>, hbonds: Vec<[usize; 2]> } // p = xyz + van der Waals radius
struct Element { s: &'static str, color: u32, rcov: f32, rvdw: f32 }
const fn el(s: &'static str, color: u32, rcov: f32, rvdw: f32) -> Element { Element { s, color, rcov, rvdw } }
// colours and radii [A] from SurfMol/data/ElementTypes.dat; its R_vdW is the UFF half-minimum distance
static ELEMENTS: [Element; 14] = [el("H", 0xF0F0F0, 0.354, 1.443), el("B", 0x00FF00, 0.838, 2.0415), el("C", 0x707070, 0.757, 1.9255), el("N", 0x3050F8, 0.700, 1.830), el("O", 0xFF0D0D, 0.658, 1.750), el("F", 0x1FF01F, 0.668, 1.682), el("Na", 0xAB5CF2, 1.539, 1.4915), el("Mg", 0x228B22, 1.421, 1.5105), el("Al", 0x808090, 1.244, 2.2495), el("Si", 0xDAA520, 1.117, 2.1475), el("P", 0xFFA500, 1.101, 2.0735), el("S", 0xFFC832, 1.064, 2.0175), el("Cl", 0x1FF01F, 1.044, 1.9735), el("Br", 0xA03010, 1.149, 2.000)];

fn load(txt: &str, name: &str) -> Mol {
    let n: usize = txt.lines().next().unwrap_or_else(|| panic!("{name}: empty file")).trim().parse().unwrap_or_else(|e| panic!("{name}: line 1 must be the number of atoms: {e}")); let (mut elem, mut p) = (vec![], vec![]);
    for (i, l) in txt.lines().skip(2).take(n).enumerate() { let w: Vec<&str> = l.split_whitespace().collect(); assert!(w.len() >= 4, "{name} line {}: expected 'element x y z', got {l:?}", i + 3); let e = ELEMENTS.iter().find(|e| e.s == w[0]).unwrap_or_else(|| panic!("{name} line {}: element {:?} is not in the small table of this example", i + 3, w[0])); let f = |k: usize| w[k].parse::<f32>().unwrap_or_else(|x| panic!("{name} line {}: {:?}: {x}", i + 3, w[k])); elem.push(e); p.push([f(1), f(2), f(3), e.rvdw]); }
    assert_eq!(p.len(), n, "{name}: header says {n} atoms, file has {}", p.len()); let d = |i: usize, j: usize| norm(sub(xyz(p[i]), xyz(p[j]))); let (mut bonds, mut hbonds) = (vec![], vec![]);
    for i in 0..n { for j in 0..i { if d(i, j) < 1.25 * (elem[i].rcov + elem[j].rcov) { bonds.push([j, i]); } } }
    let polar = |i: usize| matches!(elem[i].s, "N" | "O"); for b in &bonds { for (h, a) in [(b[0], b[1]), (b[1], b[0])] { if elem[h].s == "H" && polar(a) { for k in 0..n { if polar(k) && k != a && d(h, k) < 2.4 { hbonds.push([h, k]); } } } } }
    Mol { name: name.into(), elem, p, bonds, hbonds }
}

fn main() {
    let file = std::env::args().skip(1).find(|a| a.ends_with(".xyz")); let mut mol = match &file { Some(f) => load(&std::fs::read_to_string(f).unwrap_or_else(|e| panic!("{f}: {e}")), f), None => load(include_str!("data/adenine-thymine.xyz"), "adenine-thymine") }; let n = mol.p.len();
    let mut win = Window::from_args("slimgl: molecules", 1100, 700); let gl = win.gl.clone(); let mut gui = Gui::new(&gl); let mut cam = Camera::new(); let mut view = GraphView::new(&gl, gui.font()); let mut lines = Lines::new(&gl);
    println!("{}: {n} atoms, {} bonds, {} hydrogen bonds", mol.name, mol.bonds.len(), mol.hbonds.len());
    // --- GUI
    let p = gui.window("Molecule", 10, 10, 280); gui.dock(p, Side::Left, 300); gui.colored(p, &mol.name, rgb(0xFFD080)); let (_, pages) = gui.tabs(p, &["Look", "Atoms"]); let (p, pt) = (pages[0], pages[1]); let style = gui.choice(p, "style", &["ball and stick", "space filling", "sticks", "wireframe"], 0); let lab = gui.choice(p, "labels", &["none", "element", "index", "both"], 1);
    let ball = gui.slider(p, "ball size", 0.22, 0.05, 1.); let stick = gui.slider(p, "stick radius", 0.10, 0.02, 0.4); let wob = gui.check(p, "animate (positions only)", false); let axes = gui.check(p, "axes and box", true); gui.separator(p); let info = gui.label(p, "click an atom"); gui.tip(info, "left: select, drag atoms\nright: rotate, middle: pan, wheel: zoom\nP: perspective, 1 2 3: axis views (shift: from behind)");
    let table = gui.table(pt, &[("i", 3, false), ("el", 2, false), ("x", 7, false), ("y", 7, false), ("z", 7, false)], 16);
    // --- scene
    let sticks: Vec<Stick> = mol.bonds.iter().map(|b| Stick { ci: rgb(mol.elem[b[0]].color), cj: rgb(mol.elem[b[1]].color), ..Stick::new(b[0], b[1], 1., 0) }).collect(); view.set_sticks(&sticks); // radius 1, scaled by the slider
    cam.viewport(gui.free_rect()); let small: Vec<[f32; 4]> = mol.p.iter().map(|a| [a[0], a[1], a[2], 0.5]).collect(); cam.fit(&small); cam.look([0.25, -0.35, 1.], [0., 1., 0.]);
    let (mut sel, mut prev): (Option<usize>, Option<usize>) = (None, None); let mut held: Option<(usize, V3)> = None; let (mut looks, mut moved, mut t, mut mods) = (true, true, 0f32, 0u16); if win.is_offscreen() { (prev, sel) = (Some(0), Some(n / 2)); gui.set_value(wob, 0.); }
    let mut q = mol.p.clone();
    while win.pump(!gui.needs_redraw() && !looks && !moved && !gui.checked(wob)) {
        for e in std::mem::take(&mut win.events) { if let Event::KeyDown { mods: m, .. } | Event::KeyUp { mods: m, .. } = e { mods = m; }
            if held.is_none() && gui.handle(&e) { continue; } if cam.handle(&e, mods) { continue; }
            match e { Event::MouseDown { button: sys::LEFT, x, y, .. } => { let (ro, rd) = cam.ray(x, y); let hit = pick_point(&q, view.point_scale.max(0.15), ro, rd); if let Some((i, _)) = hit { if sel != Some(i) { prev = sel; } sel = Some(i); let g = ray_plane(ro, rd, xyz(q[i]), cam.fwd()).unwrap(); held = Some((i, sub(xyz(q[i]), g))); gui.select(table, i); } else { (sel, prev) = (None, None); } looks = true; }
                Event::MouseMove { x, y, .. } => if let Some((i, o)) = held { let (ro, rd) = cam.ray(x, y); if let Some(g) = ray_plane(ro, rd, xyz(mol.p[i]), cam.fwd()) { let g = add(g, o); mol.p[i][..3].copy_from_slice(&g); moved = true; } }
                Event::MouseUp { .. } => held = None, Event::KeyDown { key: k @ 49..=51, mods, .. } => cam.view([View::Xy, View::Xz, View::Yz][k as usize - 49], mods & sys::key::SHIFT != 0), _ => {} } }
        for ev in gui.events() { match ev { Ev::Select(i, k) if i == table => { if sel != Some(k) { prev = sel; } sel = Some(k); looks = true; } _ => looks = true } }
        cam.viewport(gui.free_rect());
        if looks { looks = false; let s = gui.selected(style).unwrap(); view.point_scale = [gui.value(ball) as f32, 1., 0., 0.][s]; view.stick_scale = [gui.value(stick), 0., gui.value(stick) * 1.8, 1.][s] as f32; view.line_px = if s == 3 { 2. } else { 0. }; view.label_size = 8.;
            view.set_points(&(0..n).map(|i| [i as u32, if sel == Some(i) { rgb(0xFFF040) } else if prev == Some(i) { rgb(0x40E0F0) } else { rgb(mol.elem[i].color) }]).collect::<Vec<_>>());
            let l = gui.selected(lab).unwrap(); let txt: Vec<String> = (0..n).map(|i| match l { 0 => String::new(), 1 => mol.elem[i].s.into(), 2 => i.to_string(), _ => format!("{}{i}", mol.elem[i].s) }).collect(); view.set_labels(txt.iter().enumerate().map(|(i, s)| (i, s.as_str()))); moved = true; }
        if gui.checked(wob) { t += 0.05; moved = true; }
        if moved { moved = false; let a = if gui.checked(wob) { 0.25 } else { 0. }; for (k, (q, p)) in q.iter_mut().zip(&mol.p).enumerate() { *q = [p[0], p[1], p[2] + a * (t + p[0] * 0.8 + p[1] * 0.3 + (k % 3) as f32 * 0.1).sin(), p[3]]; } view.set_pos(&q); // the only upload when atoms move
            lines.clear(); for h in &mol.hbonds { lines.dashed(xyz(q[h[0]]), xyz(q[h[1]]), 7, 2., rgb(0x208040)); } if let (Some(i), Some(j)) = (sel, prev) { lines.dashed(xyz(q[i]), xyz(q[j]), 15, 1.5, rgb(0xD08000)); }
            if gui.checked(axes) { let (c, r) = (cam.center, cam.radius * 0.72); let (lo, hi) = (add(c, [-r, -r, -r * 0.4]), add(c, [r, r, r * 0.4])); lines.aabb(lo, hi, 1., rgb(0xB8B8B8)); lines.axes(lo, r * 0.3, 3.); } lines.upload(); }
        let s = match (sel, prev) { (Some(i), Some(j)) => format!("|r{j}-r{i}| = {:.4} A", norm(sub(xyz(q[i]), xyz(q[j])))), (Some(i), None) => format!("atom {i} {}", mol.elem[i].s), _ => "click an atom".into() }; gui.set_label(info, &s);
        gui.fill_table(table, n, |r, c, s| match c { 0 => write!(s, "{r}").unwrap(), 1 => s.push_str(mol.elem[r].s), _ => write!(s, "{:7.3}", q[r][c - 2]).unwrap() });
        win.begin(rgb(0xF4F4F4)); view.draw(&cam); lines.draw(&cam); gui.draw(); win.swap();
    }
}
