// a molecule from an .xyz file: styles, labels, materials, distance between two clicked atoms
let gui = panel("Molecule", 300);
gui.dock(300);
let style = gui.choice("style", ["ball and stick", "space filling", "sticks", "wireframe"], 0);
let lab = gui.choice("labels", ["none", "element", "index", "both"], 1);
let stuff = gui.choice("material", ["dull", "plastic", "lacquer", "metal"], 1);
gui.slider("ball size", 0.22, 0.05, 1);
gui.slider("stick radius", 0.1, 0.02, 0.4);
gui.slider("turning", 0, 0, 90);
let axes = gui.check("axes and box", true);
gui.separator();
let info = gui.label("click an atom");
background(0xF4F4F4);

let mol = graph();
let m = mol.molecule("../../examples/data/adenine-thymine.xyz");
let lo = m.pos[0]; let hi = m.pos[0];
for p in m.pos { for k in 0..3 { lo[k] = min(lo[k], p[k] - 1); hi[k] = max(hi[k], p[k] + 1); } }
let cam = camera();
cam.fit(lo, hi);
cam.look([0.25, -0.35, 1], [0, 1, 0]);
let marks = lines();
let box = lines();
box.frame(lo, hi, 0xB8B8B8);
box.axes(lo, 1.5);
box.set("show", "axes_and_box");
mol.set("ry", "turning * t");
marks.set("ry", "turning * t");
let last = -1; let before = -1;

fn change(s) {
    let k = s.style.index;
    s.mol.set("ball", ["ball_size", "1", "0", "0"][k]);
    s.mol.set("stick", ["stick_radius", "0", "1.8 * stick_radius", "1"][k]);
    s.mol.set("wire", if k == 3 { 2 } else { 0 });
    s.mol.material = switch s.stuff.index { 1 => plastic(), 2 => lacquer(), 3 => metal(), _ => () };
    let l = []; let i = 0;
    for e in s.m.elements { l.push(switch s.lab.index { 0 => "", 1 => e, 2 => `${i}`, _ => `${e}${i}` }); i += 1; }
    s.mol.labels(l);
    // what was clicked, and before that
    let a = s.mol.picked;
    if a != s.last { s.before = if a < 0 { -1 } else { s.last }; s.last = a; }
    let o = []; if s.last >= 0 { o.push([s.last, 0xE0A000]); } if s.before >= 0 { o.push([s.before, 0x20A0C0]); }
    s.mol.outline(o);
    s.marks.clear();
    for h in s.m.hbonds { s.marks.dashed(s.m.pos[h[0]], s.m.pos[h[1]], 7, 2, 0x208040); }
    s.info.label = if s.last < 0 { "click an atom" } else { `atom ${s.last} ${s.m.elements[s.last]}` };
    if s.before >= 0 {
        let p = s.m.pos[s.last]; let q = s.m.pos[s.before]; let d = 0.0;
        for k in 0..3 { d += (p[k] - q[k]) * (p[k] - q[k]); }
        s.marks.dashed(p, q, 15, 1.5, 0xD08000);
        s.info.label = `|r${s.before}-r${s.last}| = ${sqrt(d)} A`;
    }
}
