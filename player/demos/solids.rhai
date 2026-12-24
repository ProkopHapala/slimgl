// a turning space station of exact curved solids, and ray marching of a distance function
let gui = panel("Solids", 260);
gui.dock(260);
gui.check("ray marching", true);
gui.check("run", true);
gui.slider("turning", 12, -60, 60);
let kind = gui.choice("material", ["dull", "plastic", "lacquer", "metal"], 1);
clock("run");
smooth();
let cam = camera();
cam.persp = true;
cam.look([0.6, -0.9, 0.45], [0, 0, 1]);
cam.fit([-7, -4, -4], [8, 4, 4]);
cam.zoom = cam.zoom * 0.8;
let floor = lines();
floor.grid([0, 0, -4.5], 9, 1, 0x303840);

let white = 0xD8DCE0; let gray = 0x808890; let gold = 0xD0A040;
let s = body();
s.solid("cylinder", [0, 0, -2], [0, 0, 2], 0.5, white);
s.solid("cushion", [0, 0, 2], [0, 0, 3.2], 0.8, 0x4070B0);
s.solid("bowl", [0, 0, 3.6], [0, 0, 4.3], 1.1, gold);
s.solid("cylinder", [0, 0, 3.1], [0, 0, 3.65], 0.12, gray);
s.solid("funnel", [0, 0, -3.4], [0, 0, -2], 0.7, gray);
s.torus([0, 0, 0.6], [0, 0, 1], 2.4, 0.32, white);
for k in 0..4 {
    let a = PI() / 2 * k; let x = cos(a); let y = sin(a);
    s.solid("cylinder", [0.4 * x, 0.4 * y, 0.6], [2.2 * x, 2.2 * y, 0.6], 0.1, gray);
    s.solid("ball", [0.85 * x, 0.85 * y, -1.9], [0.85 * x, 0.85 * y, -0.7], 0.4, gold);
}
s.set("rz", "turning * t");
let row = body();
let i = 0;
for f in ["ball", "cone", "saddle", "waist", "drop", "cushion"] {
    let y = i * 1.7 - 4.2;
    row.solid(f, [-5, y, -3.4], [-5, y, -2], 0.7, [0x4C78A8, 0xF58518, 0x54A24B, 0xE45756, 0x72B7B2, 0xEECA3B][i]);
    i += 1;
}
let m = march(`vec4 map(vec3 p){ float t=U[0].x; vec3 q=p-vec3(7,0,-3.5);
  vec4 a=vec4(.95,.55,.25,sphere(q,vec3(0),.9)); for(int i=0;i<4;i++){ float w=float(i)*1.6+t; a=melt(a,vec4(.3+.2*float(i),.6,.9-.15*float(i),sphere(q,1.5*vec3(cos(w),.7*sin(w*1.3),sin(w)),.45)),.7); }
  vec3 r=p-vec3(7,0,1.2); float b=max(cuboid(r,vec3(0),vec3(1.1))-.08,-cylinder(r,vec3(0,-2,0),vec3(0,2,0),.75)); b=max(b,-cylinder(r,vec3(-2,0,0),vec3(2,0,0),.75)); b=max(b,-cylinder(r,vec3(0,0,-2),vec3(0,0,2),.75));
  return join(a,join(vec4(.55,.75,.5,b),vec4(.8,.35,.4,torus(r,vec3(0),normalize(vec3(sin(t),1,cos(t))),.45,.13)))); }`, [4.9, -2.1, -5.6], [9.1, 2.1, 2.5]);
m.set("u0", "0.6 * t + 0.6");
m.set("show", "ray_marching");

fn change(g) { for x in [g.s, g.row, g.m] { x.material = switch g.kind.index { 1 => plastic(), 2 => lacquer(), 3 => metal(), _ => () }; } }
