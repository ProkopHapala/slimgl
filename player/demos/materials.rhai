// metal, lacquer and plastic on balls, solids and a melting shape
let gui = panel("Materials", 270);
gui.dock(270);
let kind = gui.choice("material", ["plastic", "lacquer", "metal", "own", "dull"], 2);
gui.slider("rough", 0.3, 0, 1);
gui.slider("metal", 0.5, 0, 1);
gui.slider("coat", 0, 0, 1);
gui.label("the sliders are for \"own\"");
gui.separator();
gui.check("run", true);
let outside = gui.check("sun instead of a studio", false);
clock("run");
smooth();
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
    let a = 2.0 * PI() * i / n;
    p.push([3.2 * cos(a), 3.2 * sin(a), 0, 0.45]);
    c.push([i, colors[i % 6]]);
    b.push([i, (i + 1) % n, 0.12, 0x9098A0]);
}
ring.pos(p); ring.points(c); ring.sticks(b);
ring.spin = [0, 0, 8];

let bodies = body();
bodies.solid("cushion", [-1.6, -0.6, -1.9], [-1.6, -0.6, -0.7], 0.6, 0xC04030);
bodies.solid("cylinder", [0, -0.6, -1.9], [0, -0.6, -0.8], 0.5, 0xE0A030);
bodies.solid("cone", [1.6, -0.6, -1.9], [1.6, -0.6, -0.6], 0.6, 0x4070D0);

// everything per pixel is GLSL; U[0].x is the number u0
let blob = march(`vec4 map(vec3 p){ vec4 a=vec4(.85,.55,.25,length(p)-.6);
    for(int i=0;i<4;i++){ float w=float(i)*1.6+U[0].x; a=melt(a,vec4(.3+.2*float(i),.6,.9-.15*float(i),length(p-vec3(cos(w),.8*sin(w*1.3),sin(w)))-.35),.5); } return a; }`,
    [-1.6, -1.6, -1.6], [1.6, 1.6, 1.6]);
blob.set("u0", "t");

fn change(s) {   // only when a control was used
    s.cam.sun = if s.outside.on { [0.4, -0.5, 0.75] } else { () };
    for x in [s.ring, s.bodies, s.blob] {
        x.material = switch s.kind.index { 0 => plastic(), 1 => lacquer(), 2 => metal(), 3 => [0, 0, 0], _ => () };
        for part in ["rough", "metal", "coat"] { if s.kind.index == 3 { x.set(part, part); } else if s.kind.index < 3 { let m = switch s.kind.index { 0 => plastic(), 1 => lacquer(), _ => metal() }; x.set(part, m[["rough", "metal", "coat"].index_of(part)]); } }
    }
}
