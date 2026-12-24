// islands scattered over 1000 x 1000 km, one height per metre; only tiles with land exist
let gui = panel("World", 260);
gui.dock(260);
let info = gui.label("");
let tilt = gui.slider("tilt", 30, 0, 60);
let steep = gui.label("");
let lines = gui.slider("contours", 0, 0, 50);
let persp = gui.check("perspective", false);
background(0x102051);
smooth();
fn hash(a, b) { let x = sin(a * 127.1 + b * 311.7) * 43758.5; x - floor(x) }

let isles = []; let names = []; let need = 0;
for k in 0..24 {
    let r = 1 + (hash(k, 3) * 2.9).to_int();
    isles.push([(hash(k, 1) * 3900).to_int(), (hash(k, 2) * 3900).to_int(), r]);
    names.push(`island ${k}   ${isles[k][0] * 256 / 1000} km  ${isles[k][1] * 256 / 1000} km`);
    need += 4 * r * r;
}
// height in metres at p cells from the middle of an island; w.z: radius in tiles, w.w: number of the island
let map = tiles(256, need, "terrain", -20, 150, `
float h(ivec2 p){ uint a=uint(p.x)*0x9E3779B1u^uint(p.y)*0x85EBCA77u; a^=a>>15; a*=0x2C1B3C6Du; a^=a>>12; return float(a&0xFFFFu)/65535.; }
float noise(vec2 x){ vec2 g=floor(x), f=x-g; ivec2 i=ivec2(g); f=f*f*(3.-2.*f); return mix(mix(h(i),h(i+ivec2(1,0)),f.x),mix(h(i+ivec2(0,1)),h(i+1),f.x),f.y); }
float f(vec2 p, vec4 w){ float q=min(length(p)/(w.z*256.),1.), s=0., a=.5; vec2 u=p/300.+vec2(w.w*17.,0); for(int i=0;i<6;i++){ s+=a*noise(u); a*=.42; u=vec2(1.6*u.x+1.2*u.y,-1.2*u.x+1.6*u.y); } return (s*190.+15.)*(1.-q*q)*(1.-q*q)-20.*q*q; }`);
for k in 0..24 { let c = isles[23 - k]; for j in -c[2]..c[2] { for i in -c[2]..c[2] { map.put(c[0] + i, c[1] + j, [c[0] * 256, c[1] * 256, c[2], 23 - k]); } } }
let list = gui.list("islands", names, 20);
let mast = body();
mast.turned([0, 0, 0], [0, 0, 1], [[0, 0, 0], [0, 5, 1], [180, 5, 25], [210, 0, 0.5]], 0xE8E8F0);
let now = -1;
let cam = camera();
cam.radius = 2000;
cam.turns = false;      // the slider tilts; the map cannot be seen from the side
cam.fov = 0.3;

fn change(s) {
    // numbers of a GPU have 7 digits: the island in view is the origin
    let k = s.list.index;
    if k != s.now { s.now = k; let c = s.isles[k]; s.map.origin = [-256.0 * c[0], -256.0 * c[1], 0]; s.cam.target = [0, 0, 60]; s.cam.zoom = 205 * c[2]; }
    let a = s.tilt.value * PI() / 180;
    s.cam.persp = s.persp.on;
    s.cam.look([0, -sin(a), cos(a)], [0, cos(a), sin(a)]);
    s.map.contour_step = s.lines.value;
    s.info.label = `${s.need} tiles`;
    let q = s.map.tilt();
    s.steep.label = if q < 1 { `steepness ${q}: exact` } else { "too flat a view" };
}
