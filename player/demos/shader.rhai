// reaction and diffusion of two substances (Gray and Scott) in a fragment shader; left button: paint
let gui = panel("Reaction", 300);
gui.dock(300);
gui.slider("feed", 0.037, 0.01, 0.08);
gui.slider("kill", 0.060, 0.03, 0.07);
gui.int_slider("steps per frame", 12, 1, 60);
gui.check("run", true);
let again = gui.button("Clear");
clock("run");
// at(dx, dy): a cell nearby; brush: x, y, radius, pressed; U[0].x is u0
let sim = simulation(512, `
vec4 start(vec2 p){ float d=min(min(distance(p,vec2(256)),distance(p,vec2(130,180))),min(distance(p,vec2(370,330)),distance(p,vec2(200,400)))); return vec4(1,d<8.?.5:0.,0,1); }
vec4 next(vec2 p){
  vec2 c=at(0,0).xy, lap=.2*(at(1,0)+at(-1,0)+at(0,1)+at(0,-1)).xy+.05*(at(1,1)+at(-1,1)+at(1,-1)+at(-1,-1)).xy-c;
  float r=c.x*c.y*c.y, feed=U[0].x, kill=U[0].y;
  c+=vec2(1.,.5)*lap+vec2(-r+feed*(1.-c.x),r-(kill+feed)*c.y);
  if(brush.w>0.&&distance(p,brush.xy)<brush.z) c.y=.5;
  return vec4(c,0,1); }
vec3 show(vec2 p){
  float v=at(0,0).y; vec3 n=normalize(vec3(at(-1,0).y-at(1,0).y,at(0,-1).y-at(0,1).y,.12));
  return mix(vec3(.05,.10,.18),vec3(.95,.75,.35),smoothstep(.05,.35,v))*(.35+.75*max(dot(n,normalize(vec3(-1,1,1.5))),0.)); }`);
sim.set("u0", "feed");
sim.set("u1", "kill");
sim.set("steps", "steps_per_frame");
fn change(s) { if s.again.clicked { s.sim.restart(); } }
