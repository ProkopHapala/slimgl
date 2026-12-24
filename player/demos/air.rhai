// jets on trajectories over an island, with rockets, sea and sky; the script only describes them
let gui = panel("Air", 270);
gui.dock(270);
gui.slider("speed", 160, 0, 400);
gui.slider("time", 1, 0, 3);
let eye = gui.choice("camera", ["behind the leader", "with the leader", "free"], 0);
gui.label("F: leave the plane, arrows fly");
clock("time");
smooth();
let cam = camera();
cam.persp = true;
cam.fov = 0.9;
cam.sun = [0.55, -0.45, 0.6];
cam.radius = 11000;
cam.fly_speed = 400;

// --- sky, haze and sea, used by the sky and by the ground
let air = `
float hash(ivec2 i){ uint h=uint(i.x)*0x8DA6B343u^uint(i.y)*0xD8163841u; h^=h>>13; h*=0x5BD1E995u; h^=h>>15; return float(h&0xFFFFFFu)/16777216.; }
vec3 noised(vec2 x){ vec2 g=floor(x), f=x-g, u=f*f*(3.-2.*f); ivec2 i=ivec2(g); float a=hash(i), b=hash(i+ivec2(1,0)), c=hash(i+ivec2(0,1)), k=a-b-c+hash(i+1); return vec3(a+(b-a)*u.x+(c-a)*u.y+k*u.x*u.y,6.*f*(1.-f)*(vec2(b-a,c-a)+k*u.yx)); }`;
let light = `
vec3 blue(vec3 d){ float h=max(d.z,0.), s=max(dot(d,Sun),0.); return mix(vec3(.72,.80,.88),vec3(.16,.34,.66),pow(h,.45))+vec3(1.,.8,.5)*(.25*pow(s,8.)+.4*pow(s,64.)); }
vec3 haze(vec3 c,vec3 d,float t){ return mix(blue(normalize(vec3(d.xy,max(d.z,0.)+.02))),c,exp(-t/vec3(17e3,14e3,11e3))); }
vec3 sea(vec3 p,vec3 d,float px,float deep){ vec2 g=vec2(0); float l=190.; for(int i=0;i<6;i++){ float k=clamp(l/px*.5-1.,0.,1.); if(k<=0.) break; g+=noised(p.xy/l*mat2(.8,.6,-.6,.8)+float(i)*7.7).yz*k*.035; l*=.45; } vec3 n=normalize(vec3(-g,1)), r=reflect(d,n); r.z=abs(r.z); float f=.03+.97*pow(1.-max(dot(n,-d),0.),5.)*.75; return mix(mix(vec3(.02,.13,.23),vec3(.06,.38,.42),exp(-deep/6.)),blue(r),f)+vec3(1.,.9,.7)*.6*pow(max(dot(r,Sun),0.),90.); }`;
sky(air + light + `
vec3 sky(vec3 d){ if(d.z>-1e-4) return blue(d)+vec3(1.,.95,.8)*smoothstep(.9994,.9998,dot(d,Sun)); float t=-Eye.z/d.z; return haze(sea(Eye+d*t,d,t*.0012/sqrt(-d.z),99.),d,t); }`);

// --- an island, 16 x 16 km: heights by GLSL, coloured by height, slope and noise
let island = field(2048, [-8000, -8000, 16000, 16000], air + `
float f(vec2 w){ float r=length(w)/7200.+.25*noised(w/2600.+9.).x-.12, land=clamp((1.-r)*3.,-1.,1.); if(land<=0.) return 40.*land-2.;
  float s=0., a=.5; vec2 q=w/2600.+90.; for(int i=0;i<5;i++){ s+=a*noised(q).x; a*=.42; q*=2.07; }
  float ridge=max(1.-pow((w.x*.6+w.y*.8-900.)/3600.,2.),0.), m=0., b=1.; vec2 p=w/1900.+40., d=vec2(0); for(int i=0;i<10;i++){ vec3 n=noised(p); d+=n.yz; m+=b*n.x/(1.+dot(d,d)); b*=.5; p=mat2(1.6,1.2,-1.2,1.6)*p; }
  return land*(20.+160.*s*s+900.*ridge*ridge*m*(.35+s))-2.; }`);
island.relief(-60);
island.paint(air + light + `
vec3 paint(vec3 p,vec3 n,float px){ vec3 v=p-Eye; float t=length(v); vec3 d=v/t; if(p.z<0.) { vec3 q=Eye+d*(Eye.z/max(-d.z,1e-4)); if(max(abs(q.x),abs(q.y))>7900.) discard; return haze(sea(q,d,px,-p.z*.6),d,length(q-Eye)); }
  vec2 w=p.xy, g=vec2(0); float s=0., l=70., a=.5; for(int i=0;i<7;i++){ float k=clamp(l/px*.5-1.,0.,1.); if(k<=0.) break; vec3 q=noised(w/l+float(i)*17.3); g+=q.yz*k; s+=(q.x-.5)*a*k; a*=.62; l*=.46; }
  float big=noised(w/700.).x, wood=smoothstep(.42,.60,noised(w/420.+5.).x+.4*s)*smoothstep(420.,300.,p.z);
  vec3 c=mix(vec3(.13,.21,.045),vec3(.27,.27,.09),clamp(big+.6*s,0.,1.)); c=mix(c,vec3(.27,.23,.12),smoothstep(260.,460.,p.z+120.*s)); c=mix(c,vec3(.045,.08,.022)*(1.+.8*s),wood);
  float rock=smoothstep(.86,.70,n.z+.14*s), snow=smoothstep(480.,620.,p.z+200.*s)*smoothstep(.58,.74,n.z+.2*s);
  c=mix(c,mix(vec3(.17,.145,.12),vec3(.30,.27,.235),clamp(noised(vec2(p.z/17.,big*5.)).x+s,0.,1.)),rock); c=mix(c,vec3(.50,.43,.29),smoothstep(6.,2.,p.z+3.*s)*(1.-rock)); c=mix(c,vec3(.56,.61,.69)*(1.+.25*s),snow);
  n=normalize(n-vec3(g,0)*mix(.14,.40,rock)*(1.-.5*snow)); return haze(sqrt(c*(max(dot(n,Sun),0.)*vec3(1.75,1.55,1.25)+(.55+.45*n.z)*vec3(.36,.46,.64))),d,t); }`);

// --- a business jet of smooth sheets, nose along x, metres
fn tube(b, s, color) {      // circles: x, height of the centre, radius
    let k = 2 / (1 + cos(PI() / 16)); let rows = [];
    for q in s { let r = []; for i in 0..16 { let a = 2 * PI() * i / 16; r.push([q[0], k * q[2] * sin(a), q[1] - k * q[2] * cos(a)]); } rows.push(r); }
    b.loft(rows, true, color);
}
fn wing(b, thick, up, s, color) {      // airfoils NACA 00xx: leading edge, chord
    let rows = [];
    for q in s { let r = []; for i in 0..21 {
        let a = PI() * i / 10; let x = 0.5 + 0.5 * cos(a); let y = 5 * thick * (0.2969 * sqrt(max(x, 0.0)) - 0.126 * x - 0.3516 * x * x + 0.2843 * x ** 3 - 0.1036 * x ** 4) * if i <= 10 { 1 } else { -1 };
        let o = q[0]; let c = q[1]; r.push([o[0] - c * x, o[1] + up[1] * c * y, o[2] + up[2] * c * y]);
    } rows.push(r); }
    b.loft(rows, false, color);
}
let paint = body(); let bare = body(); let canopy = body(); let dark = body();
paint.material = lacquer(); bare.material = [0.27, 1, 0]; canopy.material = [0.05, 0, 1]; dark.material = [0.6, 0, 0];
let hull = []; for i in 0..19 { let x = 0.5 - 0.5 * cos(PI() * i / 18); hull.push([12 - 24 * x, 4.4 * max(x - 0.55, 0.0) ** 2, max(1.45 * (max(4 * x * (1 - x), 0.0)) ** 0.75, 0.015)]); }
tube(paint, hull, 0xF0F0EC);
let g = []; for i in 0..11 { let x = 0.5 - 0.5 * cos(PI() * i / 10); g.push([9.4 - 4.6 * x, 0.35 + 0.55 * x, max(0.86 * (max(4 * x * (1 - x), 0.0)) ** 0.6, 0.01)]); }
tube(canopy, g, 0x182430);
for s in [-1, 1] {
    wing(bare, 0.13, [0, 0, 1], [[[3.6, 0.2 * s, -0.75], 6.2], [[1.3, 3.2 * s, -0.55], 4], [[-0.7, 6.5 * s, -0.25], 3.1], [[-2.8, 10.0 * s, 0.05], 2.2], [[-3.7, 11.5 * s, 0.2], 1.8], [[-4.2, 12.0 * s, 0.5], 1.5], [[-5.5, 12.4 * s, 1.9], 0.7], [[-5.7, 12.42 * s, 2], 0.4]], 0xD0D4D8);
    wing(paint, 0.1, [0, 0, 1], [[[-10.9, 0, 4.75], 2.2], [[-11.8, 2.6 * s, 4.85], 1.5], [[-12.4, 4.0 * s, 4.9], 1.1], [[-12.6, 4.2 * s, 4.9], 0.6]], 0xF0F0EC);
    for p in [[paint, [[-8.6, 0.42], [-8.2, 0.5], [-7, 0.68], [-5.6, 0.76], [-4.6, 0.74], [-4.15, 0.68], [-4.1, 0.61], [-4.3, 0.56]], 0xE4E4E0], [dark, [[-4.2, 0.56], [-5, 0.55], [-5.1, 0.02]], 0x34383C], [dark, [[-8.3, 0.42], [-8.5, 0.36], [-9, 0.2], [-9.4, 0.02]], 0x34383C]] {
        let k = 2 / (1 + cos(PI() / 16)); let rows = [];
        for q in p[1] { let r = []; for i in 0..16 { let a = 2 * PI() * i / 16; r.push([q[0], 2.2 * s + k * q[1] * sin(a), 0.85 - k * q[1] * cos(a)]); } rows.push(r); }
        p[0].loft(rows, true, p[2]);
    }
}
wing(paint, 0.11, [0, 1, 0], [[[-6.6, 0, 0.7], 5], [[-7.6, 0, 1.4], 4.3], [[-8.9, 0, 2.6], 3.5], [[-10.3, 0, 4.2], 2.9], [[-10.8, 0, 4.8], 2.6], [[-11, 0, 4.95], 2.2]], 0xB02018);
let parts = [paint, bare, canopy, dark];

// --- a rocket: ogive nose, fins, 3.4 m
let shot = body();
shot.material = lacquer();
tube(shot, [[1.7, 0, 0.004], [1.62, 0, 0.03], [1.4, 0, 0.075], [1.1, 0, 0.11], [0.8, 0, 0.12], [-1, 0, 0.12], [-1.5, 0, 0.12], [-1.62, 0, 0.105], [-1.6, 0, 0.07], [-1.4, 0, 0.004]], 0xE8E8E8);
for k in 0..4 { let a = PI() / 2 * (k + 0.5); let y = sin(a); let z = cos(a); for f in [[0.35, 0.55, 0.42], [-1.0, 0.5, 0.48]] { wing(shot, 0.05, [0, -z, y], [[[f[0], 0.1 * y, 0.1 * z], f[1]], [[f[0] - 0.15, 0.25 * y, 0.25 * z], f[1] * 0.7], [[f[0] - 0.3, f[2] * y, f[2] * z], f[1] * 0.4]], 0xB02018); } }

// --- three jets on one closed trajectory; they lean into the turns by themselves
let round = [[-5200, -2600, 900], [-1500, -4200, 700], [2600, -3600, 620], [5200, -600, 800], [3600, 2600, 1050], [200, 1500, 1150], [-2400, 3600, 950], [-5200, 1800, 800]];
let jets = [];
for k in 0..3 {
    let j = group();
    j.path(round, 160, true);
    j.set("speed", "speed");
    j.set("bank", 0.6);
    let place = group();                 // beside the leader
    place.on(j);
    place.pos = [[0, 0, 0], [-30, 34, 4], [-28, -36, -5]][k];
    if k > 0 { place.set("ry", `1.5 * sin(0.6 * t + ${k})`); place.set("rx", `3 * sin(0.5 * t + ${2 * k})`); }
    for x in parts { let y = if k == 0 { x } else { x.copy() }; y.on(place); }
    jets.push(place);
}
// --- rockets: on their rails, then released with the speed of the plane, burning, falling, and again
for k in 0..4 {
    let r = if k == 0 { shot } else { shot.copy() };
    r.launch(jets[k % 2], [[-0.6, 4.6, -1.05], [-0.6, -4.6, -1.05], [-1.9, 7.2, -0.85], [-1.9, -7.2, -0.85]][k], 3 + 1.5 * k, 16);
    r.gravity = [0, 0, -4];
    r.thrust = [45, 0, 0];
    r.along = true;
    r.trail(240, 3, 0xF4F4F0);
}

fn change(s) {
    if s.eye.index == 0 { s.cam.behind(s.jets[0], [85, 0, 14]); } else if s.eye.index == 1 { s.cam.follow(s.jets[0]); s.cam.zoom = 35; } else { s.cam.follow(s.island); s.cam.zoom = 3000; }
}
