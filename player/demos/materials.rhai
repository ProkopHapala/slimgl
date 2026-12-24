// metal, lacquer and plastic on balls, solids and a melting shape
let gui = panel("Materials", 270);
gui.dock(270);
let kind = gui.choice("material", ["plastic", "lacquer", "metal", "own", "dull"], 2);
let rough = gui.slider("own: rough", 0.3, 0, 1);
let metal = gui.slider("own: metal", 0.5, 0, 1);
let coat = gui.slider("own: coat", 0, 0, 1);
gui.separator();
let run = gui.check("run", true);
let outside = gui.check("sun instead of a studio", false);
let info = gui.label("");
background(0x20262E);
let cam = camera();
cam.persp = true;
cam.zoom = 4.2;
cam.radius = 9;
cam.look([0.3, -1, 0.45], [0, 0, 1]);

// a ring of balls joined by sticks
let ring = graph();
let colors = [0xE0A030, 0xC04030, 0x4070D0, 0xD0D4D8, 0x40A060, 0xB87040];
let n = 12;
let p = []; let c = []; let b = [];
for i in 0..n {
    let a = i.to_float() * 2.0 * PI() / n.to_float();
    p.push([3.2 * cos(a), 3.2 * sin(a), 0, 0.45]);
    c.push([i, colors[i % 6]]);
    b.push([i, (i + 1) % n, 0.12, 0x9098A0]);
}
ring.pos(p); ring.points(c); ring.sticks(b);

let bodies = solids([
    ["cushion", [-1.6, -0.6, -1.9], [-1.6, -0.6, -0.7], 0.6, 0xC04030],
    ["cylinder", [0, -0.6, -1.9], [0, -0.6, -0.8], 0.5, 0xE0A030],
    ["cone", [1.6, -0.6, -1.9], [1.6, -0.6, -0.6], 0.6, 0x4070D0],
]);

// everything per pixel is GLSL
let blob = march(`vec4 map(vec3 p){ vec4 a=vec4(.85,.55,.25,length(p)-.6);
    for(int i=0;i<4;i++){ float w=float(i)*1.6+U[0].x; a=melt(a,vec4(.3+.2*float(i),.6,.9-.15*float(i),length(p-vec3(cos(w),.8*sin(w*1.3),sin(w)))-.35),.5); } return a; }`);
let time = 0.0;

fn frame(s, t, dt) {
    animate(s.run.on);
    if s.run.on { s.time += dt; }
    s.cam.sun = if s.outside.on { [0.4, -0.5, 0.75] } else { () };
    switch s.kind.index {
        0 => material(0.4, 0, 0),
        1 => material(0.5, 0, 1),
        2 => material(0.25, 1, 0),
        3 => material(s.rough.value, s.metal.value, s.coat.value),
        _ => dull(),
    }
    s.ring.draw();
    s.bodies.draw();
    s.blob.u(0, [s.time, 0, 0, 0]);
    s.blob.draw([-1.6, -1.6, -1.6], [1.6, 1.6, 1.6]);
    s.info.text = `time ${s.time.to_int()} s`;
    smooth();
}
