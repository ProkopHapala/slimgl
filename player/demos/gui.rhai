// all common widgets, a plot, a table of 100,000 rows
let p = panel("Controls", 300);
p.at(20, 20);
let freq = p.slider("frequency", 3, 0.5, 20);
freq.tip("drag the bar\ndouble-click or right-click to type\nTab: next field");
let damp = p.slider("damping", 0.8, 0, 5);
let modes = p.int_slider("harmonics", 3, 1, 3);
let r = p.row();
let reset = r.button("Reset");
let copy = r.button("Copy to log");
let g = p.group("Appearance");
let gray = g.slider("background", 0.1, 0, 0.5);
p.number("shift", 0, 0.02);
let title = p.text("title", "damped wave");
let msg = p.label("drag a slider; double-click to type");
let l = panel("Lists", 300);
l.at(20, 330);
let names = ["bonds", "angles", "torsions", "inversions", "non-covalent", "surface", "electrostatics", "tip"];
let kinds = l.list("kinds", names, 5);
let s = l.scroll(120);
for i in 0..60 { s.slider(`coef_${i}`, sin(0.7 * i), -1, 1); }
let w = panel("Plot, kept as a picture", 460);
w.at(340, 20);
let plot = w.plot(300, [0, -1.6, 5, 1.6]);
plot.keep();
plot.curve("(sin(frequency * x + shift) + (sign(harmonics - 1.5) + 1) / 4 * sin(2 * frequency * x) + (sign(harmonics - 2.5) + 1) / 6 * sin(3 * frequency * x)) * exp(-damping * x)", 0, 5, 2000, 1.5, 0xFFC040);
let q = panel("Table, 100000 rows", 270);
q.at(820, 20);
q.table([["i", 6, "i"], ["x", 9, "i * 0.0001"], ["f(x)", 10, "sin(i * 0.001) * frequency"]], 100000, 24);
let o = panel("Log", 460);
o.at(340, 400);
let log = o.label("nothing yet");

fn change(s) {
    if s.reset.clicked { s.freq.value = 3; s.damp.value = 0.8; s.modes.value = 3; }
    if s.copy.clicked { s.log.label = `${s.title.text}: f = ${s.freq.value}, d = ${s.damp.value}`; }
    s.msg.label = `${s.names[s.kinds.index]} is selected`;
    let k = (s.gray.value * 255).to_int();
    background(k * 0x10101);
}
