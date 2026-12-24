// a moving field as a map and as a surface, curves with 100,000 points, logarithmic axes
let gui = panel("Field", 340);
gui.dock(340);
let colors = gui.choice("colours", ["viridis", "blue - red", "heat", "terrain", "gray"], 1);
let range = gui.slider("range", 1, 0.1, 2);
gui.slider("contour step", 0.2, 0, 1);
gui.slider("height", 0.6, 0, 2);
let soft = gui.check("interpolate", true);
gui.check("run", true);
let map = gui.plot(300, [-3, -3, 3, 3]);
let below = panel("Curves: 3 x 100000 points", 400);
below.dock("bottom", 260);
below.slider("damping", 0.03, 0, 0.2);
let r = below.row();
let curves = r.plot(0, [0, -1.1, 50, 1.1]);
curves.keep();                                      // kept as a picture until something changes
let logs = r.plot(0, [0, -6, 4, 1]);
logs.log_axes(true, true);
clock("1.2 * run");
background(0x1C2026);
let cam = camera();
cam.persp = true;
cam.look([0.5, -1, 0.8], [0, 0, 1]);
cam.fit([-3, -3, -1], [3, 3, 1]);

// values are computed on the GPU, again whenever u0 (the time) changes
let f = field(128, [-3, -3, 6, 6], `float g(vec2 p, vec2 a, float s){ return exp(-dot(p-a,p-a)*s); }
float f(vec2 p){ float t=U[0].x; return g(p,vec2(cos(t),sin(t)),.8)-g(p,vec2(-1.3*cos(t*.7),1.2),1.1)+.12*sin(3.*p.x+t)*cos(2.*p.y); }`);
f.surface();
f.set("u0", "t");
f.set("height", "height");
f.set("contours", "contour_step");
map.field(f);
let box = lines();
box.frame([-3, -3, -1], [3, 3, 1], 0x808890);
box.axes([-3, -3, -1], 1);

let c = [0xFFC040, 0x40D0FF, 0x60E070];
for k in 0..3 {
    curves.curve(`sin(x * ${1.3 + k} + 40 * exp(-x * 0.1)) * exp(-x * damping * ${k + 1})`, 0, 50, 100000, 1.5, c[k]);
    logs.curve(`${[-1.0, -2.0, -0.5][k]} * x - 0.3 * (1 + sin(1.25 * x))`, 0, 4, 100, 1.5, c[k]);
}
curves.legend([["mode 1", c[0]], ["mode 2", c[1]], ["mode 3", c[2]]]);

fn change(s) {
    s.f.colors(["viridis", "blue - red", "heat", "terrain", "gray"][s.colors.index], -s.range.value, s.range.value);
    s.f.interpolate(s.soft.on);
}
