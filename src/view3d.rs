//! 3D scientific views. Positions live in ONE texture (xyz + radius); spheres, sticks, labels and arrows store only indices into it.
//! Moving atoms or truss nodes therefore means one upload of positions and nothing else. Same design as FireCore/web/common_js/MeshRenderer.js.
//! Spheres and sticks are exact ray intersections in the fragment shader with correct depth, in orthographic and perspective projection.
use crate::{gpu::*, math::*, sys::{self, key, Event}};
use std::rc::Rc;

/// Trackball camera. Orthographic by default. `zoom` is the half-height of the view at the target, in both projections.
#[derive(Clone, Debug)]
pub struct Camera {
    pub target: V3, /** camera-to-world rotation */ pub rot: Quat, pub zoom: f32, pub persp: bool, /** vertical field of view, radians */ pub fov: f32,
    /// Bounding sphere of the scene; sets the depth range. Things further than two radii from the centre may be clipped.
    pub center: V3, pub radius: f32,
    /// Rectangle of the window the view is drawn into, see `viewport`.
    pub x: f32, pub y: f32, pub w: f32, pub h: f32, /** moves the centre of the picture sideways, in half widths, e.g. beside a floating window */ pub shift_x: f32, /** the same upwards, in half heights; `Steady` uses both */ pub shift_y: f32,
    /// Direction towards a sun fixed in the world, for scenes outdoors. `None`: the light moves with the camera, so everything seen is lit.
    pub sun: Option<V3>,
}
/// Views along the axes, as in rusty_space_rocks: xy from +z with y up, xz from -y and yz from +x with z up.
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum View { Xy, Xz, Yz }
/// How a surface sends light back, for everything drawn while `gl.material` holds it. `rough`: 0 mirror .. 1 chalk; `metal`: 0 plastic, 1 metal, whose reflections have its colour; `coat`: 1 = clear lacquer on top. All from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)] pub struct Material { pub rough: f32, pub metal: f32, pub coat: f32 }
impl Material { pub const PLASTIC: Material = Material { rough: 0.4, metal: 0., coat: 0. }; pub const LACQUER: Material = Material { rough: 0.5, metal: 0., coat: 1. }; pub const METAL: Material = Material { rough: 0.25, metal: 1., coat: 0. }; }
impl Default for Camera { fn default() -> Self { Self::new() } }
impl Camera {
    pub fn new() -> Camera { Camera { target: [0.; 3], rot: [0., 0., 0., 1.], zoom: 10., persp: false, fov: 0.7, center: [0.; 3], radius: 10., x: 0., y: 0., w: 1., h: 1., shift_x: 0., shift_y: 0., sun: None } }
    /// View along `-dir` with `up` roughly up.
    pub fn look(&mut self, dir: V3, up: V3) { let z = unit(dir); let x = unit(cross(up, z)); let q1 = if z[2] > -0.9999 { qarc([0., 0., 1.], z) } else { [0., 1., 0., 0.] }; let x1 = qrot(q1, [1., 0., 0.]); let a = dot(cross(x1, x), z).atan2(dot(x1, x)); self.rot = qunit(qmul(qaxis(z, a), q1)); }
    /// Look along an axis, from the other side if `back`. Keeps target, zoom and projection.
    pub fn view(&mut self, v: View, back: bool) { let (d, up) = match v { View::Xy => ([0., 0., 1.], [0., 1., 0.]), View::Xz => ([0., -1., 0.], [0., 0., 1.]), View::Yz => ([1., 0., 0.], [0., 0., 1.]) }; self.look(mul(d, if back { -1. } else { 1. }), up); }
    /// Draw into all of a window or target of this size.
    #[track_caller] pub fn resize(&mut self, w: i32, h: i32) { self.viewport([0, 0, w, h]) }
    /// Draw into the rectangle x, y, w, h of the window, e.g. `gui.free_rect()`. `ray`, `project` and the mouse keep using window pixels.
    #[track_caller] pub fn viewport(&mut self, r: [i32; 4]) { assert!(r[2] > 0 && r[3] > 0, "camera viewport {r:?}"); [self.x, self.y, self.w, self.h] = r.map(|x| x as f32); }
    /// Centre on the points and zoom so that all fit.
    pub fn fit(&mut self, p: &[[f32; 4]]) {
        assert!(!p.is_empty(), "Camera::fit: no points"); let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for (i, a) in p.iter().enumerate() { assert!(a.iter().all(|x| x.is_finite()), "Camera::fit: point {i} is not finite: {a:?}"); for k in 0..3 { lo[k] = lo[k].min(a[k] - a[3]); hi[k] = hi[k].max(a[k] + a[3]); } }
        self.center = mul(add(lo, hi), 0.5); self.target = self.center; self.radius = (norm(sub(hi, lo)) * 0.5).max(1e-6); self.zoom = self.radius * 1.05 / (self.w / self.h * (1. - self.shift_x.abs())).min(1.);
    }
    pub fn right(&self) -> V3 { qrot(self.rot, [1., 0., 0.]) } pub fn up(&self) -> V3 { qrot(self.rot, [0., 1., 0.]) }
    /// Viewing direction, from the eye into the scene.
    pub fn fwd(&self) -> V3 { qrot(self.rot, [0., 0., -1.]) }
    pub fn dist(&self) -> f32 { if self.persp { self.zoom / (self.fov * 0.5).tan() } else { self.reach() } }
    fn reach(&self) -> f32 { norm(sub(self.target, self.center)) + 2. * self.radius }
    pub fn eye(&self) -> V3 { madd(self.target, self.fwd(), -self.dist()) }
    pub(crate) fn near_far(&self) -> (f32, f32) { let (d, r) = (self.dist(), self.reach()); if self.persp { ((d - r).max((d + r) * 1e-3), d + r) } else { (d - r, d + r) } }
    /// World to clip space, OpenGL depth -1..1. (`numtypes::Mat4f::ortho` maps depth to 0..1 for Vulkan/wgpu: do not mix them.)
    pub fn view_proj(&self) -> M4 {
        let (r, u, f, e, (n, z)) = (self.right(), self.up(), self.fwd(), self.eye(), self.near_far()); let view = [r[0], u[0], -f[0], 0., r[1], u[1], -f[1], 0., r[2], u[2], -f[2], 0., -dot(r, e), -dot(u, e), dot(f, e), 1.];
        let a = self.w / self.h; let (s, t) = (self.shift_x, self.shift_y);
        let proj = if self.persp { let c = 1. / (self.fov * 0.5).tan(); [c / a, 0., 0., 0., 0., c, 0., 0., -s, -t, -(z + n) / (z - n), -1., 0., 0., -2. * z * n / (z - n), 0.] } else { [1. / (a * self.zoom), 0., 0., 0., 0., 1. / self.zoom, 0., 0., 0., 0., -2. / (z - n), 0., s, t, -(z + n) / (z - n), 1.] };
        mmul(&proj, &view)
    }
    /// Ray through a window pixel: origin and unit direction.
    pub fn ray(&self, x: f32, y: f32) -> (V3, V3) { let (x, y) = (x - self.x, y - self.y); let (nx, ny) = ((2. * x / self.w - 1. - self.shift_x) * self.w / self.h * self.zoom, (1. - 2. * y / self.h - self.shift_y) * self.zoom); let o = madd(madd(self.eye(), self.right(), nx), self.up(), ny); if self.persp { (self.eye(), unit(sub(madd(o, self.fwd(), self.dist()), self.eye()))) } else { (o, self.fwd()) } }
    /// Window pixel and depth (0..1) of a world point; `None` when behind the eye.
    pub fn project(&self, p: V3) -> Option<V3> { let c = mvec(&self.view_proj(), [p[0], p[1], p[2], 1.]); (c[3] > 0.).then(|| [self.x + (c[0] / c[3] + 1.) * 0.5 * self.w, self.y + (1. - c[1] / c[3]) * 0.5 * self.h, c[2] / c[3] * 0.5 + 0.5]) }
    /// Size of one pixel in world units at the depth of `p`.
    pub fn pixel_at(&self, p: V3) -> f32 { if self.persp { self.pixel() * (dot(sub(p, self.eye()), self.fwd()) / self.dist()).max(1e-6) } else { self.pixel() } }
    /// Fly: turn the head by angles (right, up; `up` = vertical axis of the world) and move the eye by `step` (right, up, forward). Use with `persp`.
    pub fn fly(&mut self, step: V3, turn: [f32; 2], up: V3) { let e = self.eye(); self.rot = qunit(qmul(qaxis(up, -turn[0]), qmul(self.rot, qaxis([1., 0., 0.], turn[1])))); let e = madd(madd(madd(e, self.right(), step[0]), self.up(), step[1]), self.fwd(), step[2]); self.target = madd(e, self.fwd(), self.dist()); }
    /// Look along the thinnest direction of the points, the longest one horizontal, and fill the view. For thumbnails and a good first view.
    #[track_caller] pub fn align(&mut self, p: &[[f32; 4]]) { let (_, a) = principal(p); self.look(a[2], a[1]); self.fit(p); let (r, u) = (self.right(), self.up()); let (mut lo, mut hi) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]); for q in p { for (k, d) in [r, u].into_iter().enumerate() { let x = dot(xyz(*q), d); lo[k] = lo[k].min(x - q[3]); hi[k] = hi[k].max(x + q[3]); } }
        let (mx, my) = ((lo[0] + hi[0]) * 0.5 - dot(self.target, r), (lo[1] + hi[1]) * 0.5 - dot(self.target, u)); self.target = madd(madd(self.target, r, mx), u, my); self.zoom = ((hi[1] - lo[1]) * 0.5).max((hi[0] - lo[0]) * 0.5 * self.h / self.w) * 1.04; }
    /// May anything in a box be seen in a rectangle of the window (two corners)? Generous, for `Bvh::visit`.
    pub fn box_in_rect(&self, lo: V3, hi: V3, a: [f32; 2], b: [f32; 2]) -> bool { let (mut l, mut h) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]); for i in 0..8 { let Some(q) = self.project(std::array::from_fn(|k| if i >> k & 1 != 0 { hi[k] } else { lo[k] })) else { return true }; for k in 0..2 { l[k] = l[k].min(q[k]); h[k] = h[k].max(q[k]); } } (0..2).all(|k| l[k] <= a[k].max(b[k]) && h[k] >= a[k].min(b[k])) }
    /// May something in this box be seen? For leaving out parts of a large scene; false only if the box lies wholly beyond one side of the view, near and far included.
    pub fn sees(&self, lo: V3, hi: V3) -> bool { let m = self.view_proj(); let mut out = 63u32; for i in 0..8 { let p: V3 = std::array::from_fn(|k| if i >> k & 1 != 0 { hi[k] } else { lo[k] }); let q: [f32; 4] = std::array::from_fn(|r| m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r]); for k in 0..3 { if q[k] >= -q[3] { out &= !(1 << k); } if q[k] <= q[3] { out &= !(8 << k); } } } out == 0 }
    /// Size of one pixel in world units at the target.
    pub fn pixel(&self) -> f32 { 2. * self.zoom / self.h }
    /// Rotate from pixel `a` to `b` as if rolling a ball under the hand: equally fast everywhere. Beside the ball, motion around the middle of the view rolls it.
    pub fn drag(&mut self, a: [f32; 2], b: [f32; 2]) { let r = self.w.min(self.h) * 0.45; let m = [(0.5 * (a[0] + b[0]) - self.x - self.w * 0.5 * (1. + self.shift_x)) / r, (self.y + self.h * 0.5 * (1. - self.shift_y) - 0.5 * (a[1] + b[1])) / r]; let d = [(b[0] - a[0]) / r, (a[1] - b[1]) / r];
        let l = m[0].hypot(m[1]).max(1e-6); let s = ((l - 1.) / 0.3).clamp(0., 1.); let round = s * (m[0] * d[1] - m[1] * d[0]) / l; let w = [d[1] - round * m[0] / l, -d[0] - round * m[1] / l, -round / l]; let n = norm(w); if n > 0. { self.rot = qunit(qmul(self.rot, qaxis(w, 1.25 * n))); } }
    pub fn pan(&mut self, dx: f32, dy: f32) { let s = self.pixel(); self.target = madd(madd(self.target, self.right(), -dx * s), self.up(), dy * s); }
    /// Default mouse: right drag rotates, middle drag (or shift + right) pans, wheel zooms, `p` toggles perspective. Left is free for the application. Returns true if used.
    pub fn handle(&mut self, e: &Event, mods: u16) -> bool { match *e {
        Event::MouseMove { x, y, dx, dy, buttons } if buttons & 6 != 0 => { if buttons & 2 != 0 || mods & key::SHIFT != 0 { self.pan(dx, dy) } else { self.drag([x - dx, y - dy], [x, y]) } true }
        Event::Wheel { dy, .. } => { self.zoom = (self.zoom * 0.9f32.powf(dy)).clamp(self.radius * 1e-4, self.radius * 1e3); true }
        Event::KeyDown { key, .. } if key == b'p' as i32 => { self.persp = !self.persp; true }
        _ => false } }
    pub(crate) fn set(&self, gl: &Gl, s: &Shader) { gl.viewport([self.x, self.y, self.w, self.h].map(|x| x as i32)); if let Some(l) = gl.layer.get() { gl.bind_id(6, l[0]); gl.bind_id(7, l[1]); } let mut cut = [-f32::MAX, f32::MAX, gl.layer.get().is_some() as i32 as f32]; if let (Some((r, z)), None) = (gl.slab.get(), gl.layer.get()) { cut = [r[0], r[1], (z != 0) as i32 as f32]; if z != 0 { gl.bind_id(7, z); } assert!(s.at("Slab") >= 0, "Slabs::draw: this kind of thing would be drawn once for every slab; only Solids, Rounds, Patches, Quads and March belong there, draw the rest before"); } let m = gl.material.get().map_or([0.; 4], |m| [m.rough, m.metal, m.coat, 1.]); assert!(m.iter().all(|x| (0. ..=1.).contains(x)), "Material: rough, metal and coat go from 0 to 1, got {:?}", &m[..3]); s.bind().v4("Mat", m).v3("Slab", cut).v3("Sun", self.sun.map_or([0.; 3], unit)).f("Lm", gl.layer.get().is_some() as i32 as f32).i("Lp", 6).i("Ls", 7).m4("VP", &self.view_proj()).v3("Eye", self.eye()).v3("Fwd", self.fwd()).v3("Rt", self.right()).v3("Up", self.up()).v4("Vp", [self.w, self.h, self.persp as i32 as f32, self.pixel()]); }
}
#[allow(unused)] use sys::RIGHT;

pub(crate) const COM: &str = "
uniform mat4 VP; uniform vec3 Eye,Fwd,Rt,Up; uniform vec4 Vp; uniform vec3 Slab,Sun;
vec3 dirTo(vec3 p){ return Vp.z>.5?normalize(p-Eye):Fwd; }
float shade(vec3 n){ if(Sun!=vec3(0)) return .45+.12*n.z+.5*max(dot(n,Sun),0.); vec3 v=vec3(dot(n,Rt),dot(n,Up),-dot(n,Fwd)); return .35+.65*max(dot(v,vec3(.30,.50,.81)),0.); }
/* Light on a material, Mat: rough, metal, coat, on. Off: only `shade`. The mirror shows sky and ground, or without a sun a studio that moves with the eye. Colours of light until the last line. a: how blurred */
uniform vec4 Mat;
vec3 mirror(vec3 r,float a){ if(Sun!=vec3(0)){ float h=.03+.4*a; return mix(vec3(.17,.16,.14),mix(vec3(.72,.80,.90),vec3(.20,.36,.70),sqrt(max(r.z,0.))),smoothstep(-h,h,r.z)); }
  vec3 v=vec3(dot(r,Rt),dot(r,Up),-dot(r,Fwd)), L=vec3(.30,.50,.81), M=vec3(-.75,.15,.64); float e=.02+.9*a, l=dot(v,L), s=.34/(.34+.5*e), m=max(dot(v,M),0.), b=1.-smoothstep(.34-.5*e,.34+.5*e,length(v-L*l)); return mix(vec3(.10,.10,.11),vec3(.60,.63,.68),smoothstep(-.7-a,.9+a,v.y))+vec3(4.2,4.1,3.9)*(l>0.?b*s*s:0.)+vec3(.35,.40,.50)*pow(m,mix(30.,3.,a)); }
vec2 whole(float a,float nv){ /* share of light from everywhere that comes back: f0 x + y (Karis) */ vec4 k=a*vec4(-1,-.0275,-.572,.022)+vec4(1,.0425,1.04,-.04); float q=min(k.x*k.x,exp2(-9.28*nv))*k.x+k.y; return vec2(-1.04,1.04)*q+k.zw; }
float grains(vec3 n,vec3 h,float nv,float nl,float a){ /* GGX with its shadows */ float c=max(dot(n,h),0.), d=c*c*(a*a-1.)+1.; return a*a/(3.1416*d*d)*.25/mix(nl*nv,1.,.5*a+.05)*nl; }
vec3 lit(vec3 c,vec3 n,vec3 d){ float s=shade(n); if(Mat.w<.5) return c*s; c*=c; float nv=clamp(-dot(n,d),.02,1.), a=Mat.x; vec3 r=reflect(d,n), f=mix(vec3(.04),c,Mat.y); vec2 w=whole(a,nv); vec3 o=c*s*s*(1.-Mat.y)*(1.-.04*w.x-w.y)+mirror(r,a)*(f*w.x+w.y); float k=Mat.z*(.04+.96*pow(1.-nv,5.));
  if(Sun!=vec3(0)){ float nl=max(dot(n,Sun),0.); vec3 h=normalize(Sun-d); float p=pow(1.-max(dot(h,Sun),0.),5.); o+=2.2*(f+(1.-f)*p)*min(grains(n,h,nv,nl,a*a),12.); o=o*(1.-k)+mirror(r,0.)*k+Mat.z*2.2*(.04+.96*p)*min(grains(n,h,nv,nl,.004),60.); } else o=o*(1.-k)+mirror(r,0.)*k; return sqrt(min(o,1.)); }
vec4 unpack(uint c){ return vec4(c>>16&255u,c>>8&255u,c&255u,c>>24)/255.; }
/* gl_Position of a corner p of a box whose nearest point lies t beyond o along the view (t < 0: before it): at the depth of that point, so that `hidden` can reject pixels at once. Outside of the picture if the box belongs to another slab, see `Slabs`. */
vec4 place(vec3 p,vec3 o,float t){ t-=1e-3*abs(t); float s=dot(Fwd,o)+t; if(s<Slab.x||s>=Slab.y) return vec4(2,2,2,1); vec4 v=VP*vec4(p,1), n=VP*vec4(o+Fwd*t,1); v.z=v.w*(n.w>0.?clamp(n.z/n.w-1e-6,-1.,1.):-1.); return v; }\n";
pub(crate) const POS: &str = "uniform sampler2D P,Q; vec4 at(sampler2D t,int i){ return texelFetch(t,ivec2(i&1023,i>>10),0); }\n";
// While `Layers` draws (Lm = 1): only what lies behind the previous layer (Lp) and in front of the solid things (Ls). The same surface gives exactly the same depth in every pass, so no tolerance is needed.
pub(crate) const LAYER: &str = "uniform sampler2D Lp,Ls; uniform float Lm; /* first thing in main: is all of the box behind what is there already? */ void hidden(){ if(Slab.z>.5&&gl_FragCoord.z>=texelFetch(Ls,ivec2(gl_FragCoord.xy),0).r) discard; } float was(){ return Lm>.5?texelFetch(Lp,ivec2(gl_FragCoord.xy),0).r:-1.; } void layer(float z){ if(Lm>.5&&(z<=was()||z>=texelFetch(Ls,ivec2(gl_FragCoord.xy),0).r)) discard; }\n";
pub(crate) const ZOUT: &str = "float zof(vec3 h){ vec4 c=VP*vec4(h,1); return c.w<=0.?-1.:c.z/c.w*.5+.5; } void setDepth(vec3 h){ float z=zof(h); if(z<0.||z>1.) discard; layer(z); gl_FragDepth=z; }\n";

const PXW: &str = "float pxw(vec4 h){ return (VP*vec4(Up,0)).y*.5*Vp.y/h.w; }\n"; // pixels per world unit at a clip-space point
// Quad perpendicular to the ray through the centre; in perspective it is enlarged to the tangent cone (d/sqrt(d^2-r^2)).
const PT_V: &str = "layout(location=0) in uvec2 a; uniform float Rs; out vec3 wp; out vec2 q; flat out vec4 c; flat out vec4 col;
void main(){ c=at(P,int(a.x)); c.w*=Rs; col=unpack(a.y); q=vec2(gl_VertexID&1,gl_VertexID>>1)*2.-1.; vec3 d=dirTo(c.xyz); float s=c.w;
  if(Vp.z>.5){ float l=length(c.xyz-Eye); s=l>c.w*1.0001?s*l/sqrt(l*l-c.w*c.w):0.; }
  vec3 u=normalize(cross(d,abs(dot(d,Up))<.99?Up:Rt)), v=cross(u,d); wp=c.xyz+(u*q.x+v*q.y)*s; gl_Position=VP*vec4(wp,1); }";
const RIMD: &str = "float rimd(vec2 q){ float r=length(q); return (r-1.)/max(length(vec2(dFdx(r),dFdy(r))),1e-9); }\n"; // pixels outside the silhouette |q|=1
const SPH_F: &str = "in vec3 wp; in vec2 q; flat in vec4 c; flat in vec4 col; uniform float Sm; out vec4 o;
void main(){ if(Sm>0.&&rimd(q)>-Sm) discard; vec3 d=dirTo(wp), p=wp-c.xyz; float b=dot(p,d), k=b*b-dot(p,p)+c.w*c.w; if(k<0.) discard; k=sqrt(k); vec3 h=p-d*(b+k); float f=1.; if(zof(h+c.xyz)<=was()){ h=p-d*(b-k); f=-1.; } /* its back side, for `Layers` */ setDepth(h+c.xyz); o=vec4(lit(col.rgb,h/c.w*f,d),col.a); }";
const GLOW_F: &str = "in vec3 wp; in vec2 q; flat in vec4 c; flat in vec4 col; out vec4 o; void main(){ float r=dot(q,q); if(r>1.) discard; o=vec4(col.rgb,col.a*(1.-r)*(1.-r)); }";

// Sticks and arrows: 14-vertex strip of a bounding box, back faces only, then an exact capped cone (after Inigo Quilez, iCappedCone).
const BOX: &str = "vec3 corner(int i){ int b=1<<i; return vec3((0x287a&b)!=0,(0x02af&b)!=0,(0x31e3&b)!=0)*2.-1.; }
uniform float Sm; void box(vec3 a,vec3 b,float ra,float rb){ if(Sm>0.){ ra=max(ra-Sm/pxw(VP*vec4(a,1)),0.); rb=max(rb-Sm/pxw(VP*vec4(b,1)),0.); } /* 1/pxw is linear in depth, so this holds even with an end behind the eye */ vec3 x=b-a; float l=length(x); x=l>1e-9?x/l:vec3(0,0,1); vec3 y=normalize(cross(x,abs(x.z)<.8?vec3(0,0,1):vec3(1,0,0))), z=cross(x,y), k=corner(gl_VertexID); float r=max(ra,rb); wp=(a+b)*.5+x*k.x*l*.5+(y*k.y+z*k.z)*r; A=a; B=b; R=vec2(ra,rb); gl_Position=l>1e-9&&r>0.?VP*vec4(wp,1):vec4(2,2,2,1); }\n";
const ST_OUT: &str = "out vec3 wp; flat out vec3 A,B; flat out vec2 R; flat out vec4 ca,cb;\n";
const STK_V: &str = "layout(location=0) in uvec4 ij; layout(location=1) in vec2 r; uniform float Rs; void main(){ vec3 a=at(P,int(ij.x)).xyz,b=at(P,int(ij.y)).xyz; ca=unpack(ij.z); cb=unpack(ij.w); box(a,b,r.x*Rs,r.y*Rs); }";
const ARW_V: &str = "uniform vec4 Ar; uniform vec4 Ac; void main(){ int i=gl_InstanceID>>1; vec3 a=at(P,i).xyz, v=at(Q,i).xyz*Ar.x; float l=length(v), h=min(Ar.y*5.,l*.5); vec3 m=a+v*(l>1e-9?(l-h)/l:0.); ca=cb=Ac; if((gl_InstanceID&1)==0) box(a,m,Ar.y,Ar.y); else box(m,a+v,Ar.y*2.2,0.); }";
const STK_F: &str = "in vec3 wp; flat in vec3 A,B; flat in vec2 R; flat in vec4 ca,cb; out vec4 o;
void main(){ vec3 rd=dirTo(wp), ba=B-A; float ra=R.x,rb=R.y,m0=dot(ba,ba); vec3 ro=wp-rd*(sqrt(m0)+4.*max(ra,rb)), oa=ro-A, ob=ro-B; float m1=dot(oa,ba),m2=dot(rd,ba),m3=dot(rd,oa),m5=dot(oa,oa),m9=dot(ob,ba),t=-1.; vec3 n;
  if(m1<0.&&m2>0.){ vec3 e=oa-rd*(m1/m2); if(dot(e,e)<ra*ra){ t=-m1/m2; n=-ba/sqrt(m0); } } else if(m9>0.&&m2<0.){ vec3 e=ob-rd*(m9/m2); if(dot(e,e)<rb*rb){ t=-m9/m2; n=ba/sqrt(m0); } }
  if(t<0.){ float rr=ra-rb,hy=m0+rr*rr,k2=m0*m0-m2*m2*hy,k1=m0*m0*m3-m1*m2*hy+m0*ra*rr*m2,k0=m0*m0*m5-m1*m1*hy+m0*ra*(rr*m1*2.-m0*ra),h=k1*k1-k2*k0; if(h<0.) discard; t=(-k1-sqrt(h))/k2; float y=m1+t*m2; if(y<0.||y>m0) discard; n=normalize(m0*(m0*(oa+t*rd)+rr*ba*ra)-ba*hy*y); }
  vec3 p=ro+t*rd; setDepth(p); vec4 c=dot(p-A,ba)<.5*m0?ca:cb; o=vec4(lit(c.rgb,n,rd),c.a); }";

// Soft outlines: the solid pass stops half a pixel (uniform Sm) inside the exact silhouette; then a fringe of falling coverage, up to half a
// pixel outside, is blended over everything solid, without writing depth. The fringe also reaches 1 px further in, below the solid part: no gaps.
// Only edges are drawn, so it is much cheaper than multisampling (DESIGN.md 5.2). End caps of sticks stay hard.
const PT_SV: &str = "layout(location=0) in uvec2 a; uniform float Rs,Ow; out vec3 wp; out vec2 q; flat out vec4 c; flat out vec4 col;
void main(){ c=at(P,int(a.x)); c.w*=Rs; col=unpack(a.y); vec3 d=dirTo(c.xyz); float s=c.w; if(Vp.z>.5){ float l=length(c.xyz-Eye); s=l>c.w*1.0001?s*l/sqrt(l*l-c.w*c.w):0.; }
  float k=s*pxw(VP*vec4(c.xyz,1)); if(k<=0.){ gl_Position=vec4(2,2,2,1); return; } if(Ow<=0.) col.a*=min(k,1.); q=(vec2(gl_VertexID&1,gl_VertexID>>1)*2.-1.)*(1.+(1.+Ow)/k); vec3 u=normalize(cross(d,abs(dot(d,Up))<.99?Up:Rt)), v=cross(u,d); wp=c.xyz+(u*q.x+v*q.y)*s; gl_Position=VP*vec4(wp,1); }";
const PT_SF: &str = "in vec3 wp; in vec2 q; flat in vec4 c; flat in vec4 col; uniform float Ow; out vec4 o; void main(){ float d=rimd(q), a=min(.5-d,1.); if(Ow>0.){ a=clamp(Ow+.5-d,0.,1.); if(d<-.5||a<=0.) discard; o=vec4(col.rgb,col.a*a); return; } if(d<-1.5||a<=0.) discard; o=vec4(lit(col.rgb,normalize(wp-c.xyz),dirTo(wp)),col.a*a); }";
// Both silhouette lines of a capped cone. Contact angle f from the direction v towards the eye: cos f = (r - tan(slope) t.x)/|t_perp|, without r in orthographic projection.
const STK_S: &str = "out float e,t; out vec3 n,wq; flat out vec4 ca,cb; bool rim(vec3 p,float r,vec3 x,float tb,float side,out vec3 q,out vec3 m){ vec3 T=Vp.z>.5?Eye-p:-Fwd; float tx=dot(T,x); vec3 v=T-x*tx; float D=length(v), c=((Vp.z>.5?r:0.)-tb*tx)/max(D,1e-9); if(D<1e-6||abs(c)>=1.) return false; v/=D; vec3 o=v*c+cross(x,v)*side*sqrt(1.-c*c); q=p+o*r; m=normalize(o+x*tb); return true; }
void box(vec3 a,vec3 b,float ra,float rb){ gl_Position=vec4(2,2,2,1); int i=gl_VertexID, k=i<5?min(i,3):max(i,6)-6; float side=i<5?-1.:1., l=length(b-a); if(l<1e-9) return; vec3 x=(b-a)/l,A,B,na,nb; float tb=(ra-rb)/l; if(!rim(a,ra,x,tb,side,A,na)||!rim(b,rb,x,tb,side,B,nb)) return;
  vec4 p=VP*vec4(A,1),q=VP*vec4(B,1); float dp=p.z+p.w,dq=q.z+q.w,tp=0.,tq=1.; if(dp<0.&&dq<0.) return; if(dp<0.){ tp=dp/(dp-dq); p=mix(p,q,tp); } else if(dq<0.){ tq=1.-dq/(dq-dp); q=mix(q,p,dq/(dq-dp)); }
  vec2 d=(q.xy/q.w-p.xy/p.w)*Vp.xy; float dl=length(d); if(dl<1e-6) return; d/=dl; bool f=(k&1)==0; e=float(k>>1)*2.-1.5; t=f?tp:tq; n=f?na:nb; wq=f?A:B; vec4 h=f?p:q; float w=min(2.*max(ra,rb)*pxw(h),1.); ca.a*=w; cb.a*=w; gl_Position=h+vec4(vec2(d.y,-d.x)*side*e*2./Vp.xy*h.w,0,0); }\n";
const STK_SF: &str = "in float e,t; in vec3 n,wq; flat in vec4 ca,cb; out vec4 o; void main(){ vec4 c=t<.5?ca:cb; o=vec4(lit(c.rgb,normalize(n),dirTo(wq)),c.a*min(.5-e,1.)); }";

// Segments with a width in pixels. Clipped at the near plane before the divide.
const SEG_BODY: &str = "out float e; flat out float hw; out vec4 col;
void seg(vec3 a,vec3 b,float w,vec4 c0,vec4 c1){ vec4 p=VP*vec4(a,1),q=VP*vec4(b,1); float dp=p.z+p.w,dq=q.z+q.w; if(dp<0.&&dq<0.){ gl_Position=vec4(2,2,2,1); return; } if(dp<0.) p=mix(p,q,dp/(dp-dq)); else if(dq<0.) q=mix(q,p,dq/(dq-dp));
  vec2 s=vec2(gl_VertexID&1,(gl_VertexID>>1)*2-1), d=(q.xy/q.w-p.xy/p.w)*Vp.xy; float l=length(d); d=l>1e-6?d/l:vec2(1,0); hw=w*.5; e=(hw+1.)*s.y; vec4 r=s.x<.5?p:q; col=s.x<.5?c0:c1; gl_Position=r+vec4(vec2(-d.y,d.x)*e*2./Vp.xy*r.w,0,0); }\n";
const LIN_V: &str = "layout(location=0) in vec3 a; layout(location=1) in vec3 b; layout(location=2) in float w; layout(location=3) in uint c; void main(){ vec4 k=unpack(c); seg(a,b,w,k,k); }";
const FLT_V: &str = "layout(location=0) in uvec4 ij; layout(location=1) in vec2 r; uniform float Lw; void main(){ seg(at(P,int(ij.x)).xyz,at(P,int(ij.y)).xyz,Lw,unpack(ij.z),unpack(ij.w)); }";
const LIN_F: &str = "in float e; flat in float hw; in vec4 col; out vec4 o; void main(){ float a=clamp(hw-abs(e)+.5,0.,1.); if(a<.01) discard; o=vec4(col.rgb,col.a*a); }";

const LAB_V: &str = "layout(location=0) in uvec4 l; uniform vec4 Lb; uniform float Rs; out vec2 uv;
void main(){ vec4 p=at(P,int(l.x)); vec2 q=vec2(gl_VertexID&1,gl_VertexID>>1); uint g=l.y-32u; uv=(vec2(g%16u,g/16u)+vec2(q.x,1.-q.y))/vec2(16,6); vec3 c=p.xyz-dirTo(p.xyz)*p.w*Rs*1.02; vec2 k=vec2(float(l.z)-float(l.w)*.5+q.x,(q.y-.5)*2.)+Lb.zw;
  if(Lb.y>.5){ vec4 h=VP*vec4(c,1); vec2 o=floor((h.xy/h.w*.5+.5)*Vp.xy+k*Lb.x+.5)/Vp.xy*2.-1.; gl_Position=vec4(o*h.w,h.zw); } else gl_Position=VP*vec4(c+(Rt*k.x+Up*k.y)*Lb.x,1); }";
const LAB_F: &str = "in vec2 uv; uniform sampler2D T; uniform vec4 Lc; out vec4 o; void main(){ float d=texture(T,uv).r, a=clamp((d-.5)/max(fwidth(d),1e-4)+.5,0.,1.); if(a<.02) discard; o=vec4(Lc.rgb,Lc.a*a); }";

/// A stick (bond, truss girder, cone) between points `i` and `j`: a colour for each half and a radius at each end.
#[repr(C)] #[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stick { pub i: u32, pub j: u32, pub ci: u32, pub cj: u32, pub ri: f32, pub rj: f32 }
unsafe impl Pod for Stick {}
impl Stick { pub fn new(i: usize, j: usize, r: f32, c: u32) -> Stick { Stick { i: i as u32, j: j as u32, ci: c, cj: c, ri: r, rj: r } } }

#[derive(Clone, Copy, PartialEq, Debug)] pub enum PointStyle { /** shaded, exact depth */ Sphere, /** soft additive sprite for particles */ Glow }

/// Points with sticks, labels and arrows that follow them: molecule, truss, particle system, graph.
/// Change what is drawn through the public fields; call the `set_*` functions only when that data changes.
pub struct GraphView {
    gl: Rc<Gl>, /** positions xyz + radius; a compute shader may write to it directly */ pub pos: Array4, vec: Array4, /** index and colour of the points, 2 x u32; may be written like `pos` */ pub pts: VBuf, stk: VBuf, lab: VBuf, sel: VBuf, /** width in pixels of the outline of selected points */ pub outline: f32, none: Empty, font: Rc<Tex>, stage: Vec<[f32; 4]>,
    sph: Shader, glow: Shader, stick: Shader, flat: Shader, label: Shader, arrow: Shader, sph_s: Shader, stick_s: Shader, arrow_s: Shader,
    /// Antialiased outlines of spheres, sticks and arrows. Draw other solid objects before this view, or they cover the soft edges.
    pub smooth: bool,
    pub style: PointStyle, /** multiplies all point radii; 0 hides points */ pub point_scale: f32, /** multiplies all stick radii; 0 hides sticks */ pub stick_scale: f32,
    /// If > 0, sticks are drawn as flat lines of this many pixels: cheaper, for very large systems.
    pub line_px: f32,
    pub label_size: f32, /** `label_size` is the character width in pixels (true) or world units (false) */ pub label_px: bool, /** in characters: right, up */ pub label_offset: [f32; 2], pub label_color: u32,
    pub arrow_scale: f32, pub arrow_radius: f32, pub arrow_color: u32,
}
impl GraphView {
    pub fn new(gl: &Rc<Gl>, font: &Rc<Tex>) -> GraphView {
        let sh = |v: &[&str], f: &[&str]| Shader::new(gl, &format!("{COM}{POS}{}", v.concat()), &format!("{COM}{}", f.concat()));
        GraphView { gl: gl.clone(), pos: Array4::new(gl, 1), vec: Array4::new(gl, 1), pts: VBuf::new(gl, &[Attr::U(2)], true), stk: VBuf::new(gl, &[Attr::U(4), Attr::F(2)], true), lab: VBuf::new(gl, &[Attr::U(4)], true), sel: VBuf::new(gl, &[Attr::U(2)], true), outline: 3., none: Empty::new(gl), font: font.clone(), stage: vec![],
            sph: sh(&[PT_V], &[RIMD, LAYER, ZOUT, SPH_F]), glow: sh(&[PT_V], &[GLOW_F]), stick: sh(&[ST_OUT, PXW, BOX, STK_V], &[LAYER, ZOUT, STK_F]), arrow: sh(&[ST_OUT, PXW, BOX, ARW_V], &[LAYER, ZOUT, STK_F]), flat: sh(&[SEG_BODY, FLT_V], &[LIN_F]), label: sh(&[LAB_V], &[LAB_F]), sph_s: sh(&[PXW, PT_SV], &[RIMD, PT_SF]), stick_s: sh(&[PXW, STK_S, STK_V], &[STK_SF]), arrow_s: sh(&[PXW, STK_S, ARW_V], &[STK_SF]), smooth: true,
            style: PointStyle::Sphere, point_scale: 1., stick_scale: 1., line_px: 0., label_size: 8., label_px: true, label_offset: [0.; 2], label_color: 0xFF000000, arrow_scale: 1., arrow_radius: 0.05, arrow_color: 0xFF20A020 }
    }
    /// Positions xyz + radius. The only call needed when things move.
    pub fn set_pos(&mut self, p: &[[f32; 4]]) { self.pos.upload(p) }
    /// Double precision positions, relative to `origin` (keeps f32 accuracy for scenes far from zero, e.g. orbits), with one radius per point.
    pub fn set_pos_f64(&mut self, p: &[[f64; 3]], radius: &[f32], origin: [f64; 3]) { assert_eq!(p.len(), radius.len(), "set_pos_f64: {} positions, {} radii", p.len(), radius.len()); self.stage.clear(); self.stage.extend(p.iter().zip(radius).map(|(a, &r)| [(a[0] - origin[0]) as f32, (a[1] - origin[1]) as f32, (a[2] - origin[2]) as f32, r])); self.pos.upload(&self.stage) }
    /// Which points to draw and their colour.
    pub fn set_points(&mut self, idx_color: &[[u32; 2]]) { self.pts.upload(idx_color) }
    /// Points drawn with an outline in a colour, e.g. a selection.
    pub fn set_outlined(&mut self, idx_color: &[[u32; 2]]) { self.sel.upload(idx_color) }
    pub fn set_sticks(&mut self, s: &[Stick]) { self.stk.upload(s) }
    /// Text attached to points, centred on them.
    pub fn set_labels<'a>(&mut self, l: impl IntoIterator<Item = (usize, &'a str)>) { let mut v: Vec<[u32; 4]> = vec![]; for (i, s) in l { let n = s.chars().count() as u32; v.extend(s.chars().enumerate().filter(|c| c.1 != ' ').map(|(k, c)| [i as u32, if (' '..='~').contains(&c) { c as u32 } else { b'?' as u32 }, k as u32, n])); } self.lab.upload(&v) }
    /// One arrow per point (force, velocity), drawn with length `|v| * arrow_scale`. An empty slice removes them.
    pub fn set_arrows(&mut self, v: &[[f32; 4]]) { self.vec.upload(v) }
    fn check(&self) { // an index beyond the positions would read stale memory and draw nonsense without any error
        let m = [("points", self.pts.n), ("sticks", self.stk.n)]; assert!(self.pos.n > 0 || m.iter().all(|x| x.1 == 0), "GraphView: {m:?} set but there are no positions"); assert!(self.vec.n == 0 || self.vec.n == self.pos.n, "GraphView: {} arrows for {} positions", self.vec.n, self.pos.n); }
    pub fn draw(&self, cam: &Camera) {
        self.check(); let g = &self.gl; let soft = self.smooth && g.layer.get().is_none(); /* fringes would count as layers */ let bind = |s: &Shader| { cam.set(g, s); s.i("P", 1).i("Q", 2).i("T", 0).f("Rs", 1.).f("Sm", if soft { 0.5 } else { 0. }).f("Ow", 0.); }; self.pos.tex.bind(1); self.vec.tex.bind(2); self.font.bind(0);
        // Solid things first: antialiased lines write depth at their soft edges too and would cut gaps into anything drawn later behind them.
        let glow = self.style == PointStyle::Glow; let points = || if self.point_scale > 0. { let s = if glow { &self.glow } else { &self.sph }; g.state(true, !glow, if glow { Blend::Add } else { Blend::Off }, false); bind(s); s.f("Rs", self.point_scale); self.pts.strips(4); };
        if !glow { points(); }
        if self.stick_scale > 0. { if self.line_px > 0. { g.state(true, true, Blend::Alpha, false); bind(&self.flat); self.flat.f("Lw", self.line_px); self.stk.strips(4); } else { g.state(true, true, Blend::Off, true); bind(&self.stick); self.stick.f("Rs", self.stick_scale); self.stk.strips(14); } }
        if self.vec.n > 0 { let c = unpack(self.arrow_color); g.state(true, true, Blend::Off, true); bind(&self.arrow); self.arrow.v4("Ar", [self.arrow_scale, self.arrow_radius, 0., 0.]).v4("Ac", c); self.none.strips(14, 2 * self.vec.n); }
        if soft { g.state(true, false, Blend::Alpha, false);
            if !glow && self.point_scale > 0. { bind(&self.sph_s); self.sph_s.f("Rs", self.point_scale); self.pts.strips(4); }
            if self.stick_scale > 0. && self.line_px <= 0. { bind(&self.stick_s); self.stick_s.f("Rs", self.stick_scale); self.stk.strips(10); }
            if self.vec.n > 0 { bind(&self.arrow_s); self.arrow_s.v4("Ar", [self.arrow_scale, self.arrow_radius, 0., 0.]).v4("Ac", unpack(self.arrow_color)); self.none.strips(10, 2 * self.vec.n); } }
        if self.sel.n > 0 && self.point_scale > 0. { g.state(true, false, Blend::Alpha, false); bind(&self.sph_s); self.sph_s.f("Rs", self.point_scale).f("Ow", self.outline); self.sel.strips(4); }
        if glow { points(); }
        if self.lab.n > 0 { g.state(true, false, Blend::Alpha, false); bind(&self.label); self.label.f("Rs", self.point_scale).v4("Lb", [self.label_size, self.label_px as i32 as f32, self.label_offset[0], self.label_offset[1]]).v4("Lc", unpack(self.label_color)); self.lab.strips(4); }
    }
}
pub(crate) fn unpack(c: u32) -> [f32; 4] { [16, 8, 0, 24].map(|s| (c >> s & 255) as f32 / 255.) }

#[repr(C)] #[derive(Clone, Copy)] struct Seg { a: V3, b: V3, w: f32, c: u32 }
unsafe impl Pod for Seg {}
/// Free lines with a width in pixels: axes, boxes, trajectories, ropes. Record, `upload` once, draw many times.
/// Draw them after solid objects: they are hidden by what is in front, but do not write depth themselves (soft edges would cut gaps).
pub struct Lines { /** not hidden by anything, for gizmos */ pub on_top: bool, gl: Rc<Gl>, sh: Shader, buf: VBuf, seg: Vec<Seg> }
impl Lines {
    pub fn new(gl: &Rc<Gl>) -> Lines { Lines { on_top: false, gl: gl.clone(), sh: Shader::new(gl, &format!("{COM}{SEG_BODY}{LIN_V}"), LIN_F), buf: VBuf::new(gl, &[Attr::F(3), Attr::F(3), Attr::F(1), Attr::U(1)], true), seg: vec![] } }
    pub fn clear(&mut self) { self.seg.clear() }
    pub fn line(&mut self, a: V3, b: V3, w: f32, c: u32) { self.seg.push(Seg { a, b, w, c }) }
    pub fn dashed(&mut self, a: V3, b: V3, n: usize, w: f32, c: u32) { let d = sub(b, a); for i in 0..n { let t = |k: f32| (i as f32 + k) / n as f32; self.line(madd(a, d, t(0.2)), madd(a, d, t(0.8)), w, c); } }
    pub fn polyline(&mut self, p: &[V3], w: f32, c: u32) { for s in p.windows(2) { self.line(s[0], s[1], w, c); } }
    /// Polyline fading from invisible at the first point to `c` at the last.
    pub fn trail(&mut self, p: &[V3], w: f32, c: u32) { let n = p.len() as f32; for (i, s) in p.windows(2).enumerate() { self.line(s[0], s[1], w, (c & 0xFFFFFF) | (((c >> 24) as f32 * (i as f32 + 1.) / n) as u32) << 24); } }
    /// Circle around `o` with axis `n`.
    pub fn ring(&mut self, o: V3, n: V3, r: f32, w: f32, c: u32) { let z = unit(n); let [x, y] = across(z); let p: Vec<V3> = (0..=64).map(|i| { let (s, k) = (i as f32 * std::f32::consts::TAU / 64.).sin_cos(); madd(madd(o, x, r * k), y, r * s) }).collect(); self.polyline(&p, w, c); }
    /// x red, y green, z blue.
    pub fn axes(&mut self, o: V3, l: f32, w: f32) { for (k, c) in [0xFFE03030, 0xFF30B030, 0xFF4060F0].into_iter().enumerate() { let mut e = o; e[k] += l; self.line(o, e, w, c); } }
    pub fn aabb(&mut self, lo: V3, hi: V3, w: f32, c: u32) { let p = |i: usize| -> V3 { std::array::from_fn(|k| if i >> k & 1 != 0 { hi[k] } else { lo[k] }) }; for i in 0..8 { for k in 0..3 { if i >> k & 1 == 0 { self.line(p(i), p(i | 1 << k), w, c); } } } }
    /// Unit cell: parallelepiped from corner `o` along the vectors `a`, repeated `n` times in each direction (periodic images).
    pub fn cell(&mut self, o: V3, a: [V3; 3], n: [i32; 3], w: f32, c: u32) { for k in 0..3 { let (u, v) = ((k + 1) % 3, (k + 2) % 3); for i in 0..=n[u] { for j in 0..=n[v] { let p = madd(madd(o, a[u], i as f32), a[v], j as f32); self.line(p, madd(p, a[k], n[k] as f32), w, c); } } } }
    /// Three crossing lines marking a point.
    pub fn cross(&mut self, p: V3, r: f32, w: f32, c: u32) { for k in 0..3 { let mut d = [0.; 3]; d[k] = r; self.line(sub(p, d), add(p, d), w, c); } }
    /// Grid in the plane through `o` spanned by `u`, `v`, reaching `n` cells each way.
    pub fn grid(&mut self, o: V3, u: V3, v: V3, n: i32, w: f32, c: u32) { let m = n as f32; for i in -n..=n { let i = i as f32; for (a, b) in [(u, v), (v, u)] { let p = madd(o, a, i); self.line(madd(p, b, -m), madd(p, b, m), w, c); } } }
    pub fn upload(&mut self) { self.buf.upload(&self.seg) }
    pub fn draw(&self, cam: &Camera) { self.gl.state(!self.on_top, false, Blend::Alpha, false); cam.set(&self.gl, &self.sh); self.buf.strips(4); }
}

#[repr(C)] #[derive(Clone, Copy)] struct Vert { p: V3, n: V3, c: u32 }
unsafe impl Pod for Vert {}
/// Lit triangles (surfaces, plates, isosurfaces), two-sided. Translucent if any colour has alpha < 255; draw those last.
pub struct Mesh { gl: Rc<Gl>, none: Array4, sh: Shader, buf: VBuf, v: Vec<Vert>, translucent: bool, /** model to world */ pub model: M4 }
impl Mesh {
    pub fn new(gl: &Rc<Gl>) -> Mesh { let v = format!("{COM}layout(location=0) in vec3 p; layout(location=1) in vec3 n; layout(location=2) in uint c; uniform mat4 M; uniform sampler2D I; uniform float Im; out vec3 N,W; out vec4 col; vec3 rot(vec4 q,vec3 v){{ vec3 t=2.*cross(q.xyz,v); return v+q.w*t+cross(q.xyz,t); }}
void main(){{ vec4 w=M*vec4(p,1); N=mat3(cross(M[1].xyz,M[2].xyz),cross(M[2].xyz,M[0].xyz),cross(M[0].xyz,M[1].xyz))*n; /* right also when scaled unevenly */ if(Im>.5){{ int i=gl_InstanceID*2; vec4 a=texelFetch(I,ivec2(i&1023,i>>10),0), q=texelFetch(I,ivec2((i&1023)+1,i>>10),0); w.xyz=a.xyz+rot(q,w.xyz)*a.w; N=rot(q,N); }} W=w.xyz; col=unpack(c); gl_Position=VP*w; }}"); let f = format!("{COM}{LAYER}in vec3 N,W; in vec4 col; out vec4 o; void main(){{ layer(gl_FragCoord.z); vec3 n=normalize(N), d=dirTo(W); if(dot(n,d)>0.) n=-n; o=vec4(lit(col.rgb,n,d),col.a); }}");
        Mesh { gl: gl.clone(), none: Array4::new(gl, 1), sh: Shader::new(gl, &v, &f), buf: VBuf::new(gl, &[Attr::F(3), Attr::F(3), Attr::U(1)], false), v: vec![], translucent: false, model: M4_ID } }
    pub fn clear(&mut self) { self.v.clear(); self.translucent = false; }
    /// Triangle with a normal and colour per vertex.
    pub fn tri_n(&mut self, p: [V3; 3], n: [V3; 3], c: [u32; 3]) { for k in 0..3 { self.translucent |= c[k] >> 24 < 255; self.v.push(Vert { p: p[k], n: n[k], c: c[k] }); } }
    /// Flat triangle. Degenerate triangles have no normal and are skipped: they cover no pixels.
    pub fn tri(&mut self, p: [V3; 3], c: u32) { let n = cross(sub(p[1], p[0]), sub(p[2], p[0])); if norm(n) > 0. { self.tri_n(p, [unit(n); 3], [c; 3]) } }
    /// Surface of revolution around the axis `a` -> `b`: `profile` holds (position along the axis 0..1, radius). Cylinder, cone, capsule, disc, nozzle.
    pub fn lathe(&mut self, a: V3, b: V3, profile: &[[f32; 2]], n: usize, c: u32) { let d = sub(b, a); let l = norm(d); let z = unit(d); let [x, y] = across(z); let dir = |i: usize| { let (s, k) = (i as f32 * std::f32::consts::TAU / n as f32).sin_cos(); add(mul(x, k), mul(y, s)) };
        for s in profile.windows(2) { let ([t0, r0], [t1, r1]) = (s[0], s[1]); let e = [r1 - r0, (t1 - t0) * l]; let m = e[0].hypot(e[1]); if m == 0. { continue; } for i in 0..n { let (u, v) = (dir(i), dir(i + 1)); let p = |t: f32, r: f32, u: V3| madd(madd(a, d, t), u, r); let q = |u: V3| add(mul(u, e[1] / m), mul(z, -e[0] / m)); let (nu, nv) = (q(u), q(v)); if r0 > 0. { self.tri_n([p(t0, r0, u), p(t0, r0, v), p(t1, r1, v)], [nu, nv, nv], [c; 3]); } if r1 > 0. { self.tri_n([p(t0, r0, u), p(t1, r1, v), p(t1, r1, u)], [nu, nv, nu], [c; 3]); } } } }
    /// Surface where the values `f` on an `n[0]` x `n[1]` x `n[2]` grid (x fastest, first point at `o`, spacing `h`) cross `level`. Marching tetrahedra: no tables, no holes; normals from the gradient.
    #[track_caller] pub fn iso(&mut self, n: [usize; 3], o: V3, h: V3, f: &[f32], level: f32, color: impl Fn(V3) -> u32) {
        assert_eq!(f.len(), n[0] * n[1] * n[2], "Mesh::iso: {} values for a {n:?} grid", f.len()); const T: [[usize; 4]; 6] = [[0, 1, 3, 7], [0, 3, 2, 7], [0, 2, 6, 7], [0, 6, 4, 7], [0, 4, 5, 7], [0, 5, 1, 7]]; let step = [1, n[0], n[0] * n[1]]; let id = |c: [usize; 3]| c[0] + n[0] * (c[1] + n[1] * c[2]);
        let grad = |c: [usize; 3]| -> V3 { let i = id(c); std::array::from_fn(|k| { let (a, b) = (if c[k] > 0 { step[k] } else { 0 }, if c[k] + 1 < n[k] { step[k] } else { 0 }); (f[i + b] - f[i - a]) / (h[k] * ((a + b) / step[k]) as f32) }) };
        for z in 0..n[2].saturating_sub(1) { for y in 0..n[1].saturating_sub(1) { for x in 0..n[0].saturating_sub(1) { let i0 = id([x, y, z]); let v: [f32; 8] = std::array::from_fn(|k| f[i0 + (k & 1) + (k >> 1 & 1) * step[1] + (k >> 2) * step[2]] - level); let m = v.iter().filter(|&&a| a > 0.).count(); if m == 0 || m == 8 { continue; }
            let c = |k: usize| [x + (k & 1), y + (k >> 1 & 1), z + (k >> 2)]; let cut = |a: usize, b: usize| { let t = v[a] / (v[a] - v[b]); let (ca, cb) = (c(a), c(b)); let p: V3 = std::array::from_fn(|k| o[k] + h[k] * (ca[k] as f32 + t * (cb[k] as f32 - ca[k] as f32))); let (ga, gb) = (grad(ca), grad(cb)); (p, madd(mul(ga, 1. - t), gb, t)) };
            for t in T { let (mut a, mut b) = ([0; 4], [0; 4]); let (mut na, mut nb) = (0, 0); for k in t { if v[k] > 0. { a[na] = k; na += 1 } else { b[nb] = k; nb += 1 } } if na == 0 || nb == 0 { continue; }
                let (e, m) = match na { 1 => ([(0, 0), (0, 1), (0, 2), (0, 2)], 3), 3 => ([(0, 0), (1, 0), (2, 0), (2, 0)], 3), _ => ([(0, 0), (0, 1), (1, 1), (1, 0)], 4) }; let q = e.map(|(i, j)| cut(a[i], b[j]));
                for w in 1..m - 1 { let t = [q[0], q[w], q[w + 1]]; let p = t.map(|e| e.0); let g = cross(sub(p[1], p[0]), sub(p[2], p[0])); if norm(g) == 0. { continue; } self.tri_n(p, t.map(|e| if norm(e.1) > 0. { unit(e.1) } else { unit(g) }), p.map(&color)); } } } } } }
    /// Corners of the recorded triangles, e.g. for picking.
    pub fn triangles(&self) -> Vec<[V3; 3]> { self.v.chunks_exact(3).map(|t| [t[0].p, t[1].p, t[2].p]).collect() }
    pub fn len(&self) -> usize { self.v.len() / 3 }
    pub fn is_empty(&self) -> bool { self.v.is_empty() }
    /// Smooth surface from a function of two parameters in 0..1, in n[0] x n[1] cells: wings, hulls, horns, any curved sheet.
    pub fn uv(&mut self, n: [usize; 2], c: u32, f: impl Fn(f32, f32) -> V3) { let at = |i: usize, j: usize| { let (u, v) = (i as f32 / n[0] as f32, j as f32 / n[1] as f32); let e = 1e-3; let d = cross(sub(f(u + e, v), f(u - e, v)), sub(f(u, v + e), f(u, v - e))); (f(u, v), d) };
        let p: Vec<_> = (0..=n[1]).flat_map(|j| (0..=n[0]).map(move |i| (i, j))).map(|(i, j)| at(i, j)).collect(); let w = n[0] + 1; for j in 0..n[1] { for i in 0..n[0] { let k = j * w + i; for t in [[k, k + 1, k + w + 1], [k, k + w + 1, k + w]] { let q = t.map(|i| p[i].0); let g = cross(sub(q[1], q[0]), sub(q[2], q[0])); if norm(g) == 0. { continue; } self.tri_n(q, t.map(|i| unit(if norm(p[i].1) > 0. { p[i].1 } else { g })), [c; 3]); } } } }
    /// Parallelepiped with centre `o` and half axes `a`.
    pub fn block(&mut self, o: V3, a: [V3; 3], c: u32) { for k in 0..3 { let (u, v) = (a[(k + 1) % 3], a[(k + 2) % 3]); for s in [-1., 1.] { let m = madd(o, a[k], s); let p = |x: f32, y: f32| madd(madd(m, u, x * s), v, y); self.quad([p(-1., -1.), p(1., -1.), p(1., 1.), p(-1., 1.)], c); } } }
    pub fn quad(&mut self, p: [V3; 4], c: u32) { self.tri([p[0], p[1], p[2]], c); self.tri([p[0], p[2], p[3]], c); }
    pub fn upload(&mut self) { self.buf.upload(&self.v) }
    fn bind(&self, cam: &Camera, poses: &Array4, many: bool) { self.gl.state(true, !self.translucent, if self.translucent { Blend::Alpha } else { Blend::Off }, false); poses.tex.bind(0); cam.set(&self.gl, &self.sh); self.sh.m4("M", &self.model).i("I", 0).f("Im", many as i32 as f32); }
    pub fn draw(&self, cam: &Camera) { self.bind(cam, &self.none, false); self.buf.triangles(); }
    /// Draw many copies. `poses` holds two entries for each: position + scale, rotation quaternion; applied after `model`.
    #[track_caller] pub fn draw_many(&self, cam: &Camera, poses: &Array4) { assert!(poses.n % 2 == 0, "Mesh::draw_many: {} entries, need two for each copy", poses.n); self.bind(cam, poses, true); self.buf.triangles_many(poses.n / 2); }
}

/// The last `len` positions of many points as fading lines. History stays on the GPU: a new frame uploads only the new positions.
pub struct Trails { gl: Rc<Gl>, sh: Shader, tex: Tex, none: Empty, head: usize, used: usize, pub width: f32, pub color: u32 }
impl Trails {
    pub fn new(gl: &Rc<Gl>, points: usize, len: usize) -> Trails { assert!(points <= 8192 && (2..=8192).contains(&len), "Trails: {points} points, {len} positions; at most 8192 each"); let v = format!("{COM}{SEG_BODY}uniform sampler2D P; uniform vec4 C; uniform ivec2 Hu; uniform float Wd; vec4 h(int i,int s){{ int m=textureSize(P,0).y; return texelFetch(P,ivec2(i,(Hu.x-s+m)%m),0); }}\nvoid main(){{ int n=textureSize(P,0).x, i=gl_InstanceID%n, s=gl_InstanceID/n; float u=float(Hu.y-1); seg(h(i,s).xyz,h(i,s+1).xyz,Wd,vec4(C.rgb,C.a*(1.-float(s)/u)),vec4(C.rgb,C.a*(1.-float(s+1)/u))); }}"); Trails { gl: gl.clone(), sh: Shader::new(gl, &v, LIN_F), tex: Tex::new::<f32>(gl, points as i32, len as i32, RGBA32F, None), none: Empty::new(gl), head: 0, used: 0, width: 1.5, color: 0xFFD08020 } }
    /// Append the current positions, the same slice as for `GraphView::set_pos`.
    pub fn push(&mut self, p: &[[f32; 4]]) { self.head = (self.head + 1) % self.tex.h as usize; self.used = (self.used + 1).min(self.tex.h as usize); self.tex.update(0, self.head as i32, self.tex.w, 1, p); }
    pub fn clear(&mut self) { self.used = 0; }
    pub fn draw(&self, cam: &Camera) { if self.used < 2 { return; } self.gl.state(true, false, Blend::Alpha, false); self.tex.bind(0); cam.set(&self.gl, &self.sh); self.sh.i("P", 0).i2("Hu", [self.head as i32, self.used as i32]).v4("C", unpack(self.color)).f("Wd", self.width); self.none.strips(4, self.tex.w as usize * (self.used - 1)); }
}

// ---- Picking on the CPU: plain loops. 100k spheres take well under a millisecond; add a tree when a measurement asks for one.

/// Distance along a ray (unit direction) to the front of a sphere; `None` for a miss or if the front is behind the origin.
pub fn ray_sphere(ro: V3, rd: V3, c: V3, r: f32) -> Option<f32> { let p = sub(ro, c); let b = dot(p, rd); let q = madd(p, rd, -b); let k = r * r - dot(q, q); if k < 0. { return None; } let t = -b - k.sqrt(); (t >= 0.).then_some(t) }
/// Closest approach of a ray (unit direction) to segment ab: (distance between them, t along the ray).
pub fn ray_segment(ro: V3, rd: V3, a: V3, b: V3) -> (f32, f32) { let (u, w) = (sub(b, a), sub(a, ro)); let (uu, ur, uw, rw) = (dot(u, u), dot(u, rd), dot(u, w), dot(rd, w)); let den = uu - ur * ur; let s = if den > 1e-9 * uu { ((ur * rw - uw) / den).clamp(0., 1.) } else { 0. }; let p = madd(a, u, s); let t = dot(sub(p, ro), rd).max(0.); (norm(sub(p, madd(ro, rd, t))), t) }
/// Nearest sphere hit: (index, distance). Radii are multiplied by `scale`.
pub fn pick_point(p: &[[f32; 4]], scale: f32, ro: V3, rd: V3) -> Option<(usize, f32)> { let mut best: Option<(usize, f32)> = None; for (i, a) in p.iter().enumerate() { if let Some(t) = ray_sphere(ro, rd, xyz(*a), a[3] * scale) { if best.is_none_or(|b| t < b.1) { best = Some((i, t)); } } } best }
/// Points whose centre lies in a rectangle of the window, given by two corners.
pub fn pick_rect(cam: &Camera, p: &[[f32; 4]], a: [f32; 2], b: [f32; 2]) -> Vec<usize> { let (x0, x1, y0, y1) = (a[0].min(b[0]), a[0].max(b[0]), a[1].min(b[1]), a[1].max(b[1])); (0..p.len()).filter(|&i| cam.project(xyz(p[i])).is_some_and(|q| q[0] >= x0 && q[0] <= x1 && q[1] >= y0 && q[1] <= y1)).collect() }
/// Ray against a triangle, both sides: distance.
pub fn ray_triangle(ro: V3, rd: V3, p: [V3; 3]) -> Option<f32> { let (e, g) = (sub(p[1], p[0]), sub(p[2], p[0])); let h = cross(rd, g); let a = dot(e, h); if a.abs() < 1e-12 { return None; } let s = sub(ro, p[0]); let u = dot(s, h) / a; let q = cross(s, e); let v = dot(rd, q) / a; let t = dot(g, q) / a; (u >= 0. && v >= 0. && u + v <= 1. && t >= 0.).then_some(t) }
/// Nearest stick within `tol` + its mean radius of the ray.
pub fn pick_stick(p: &[[f32; 4]], s: &[Stick], tol: f32, ro: V3, rd: V3) -> Option<(usize, f32)> { let mut best: Option<(usize, f32)> = None; for (k, q) in s.iter().enumerate() { let (d, t) = ray_segment(ro, rd, xyz(p[q.i as usize]), xyz(p[q.j as usize])); if d < tol + 0.5 * (q.ri + q.rj) && best.is_none_or(|b| t < b.1) { best = Some((k, t)); } } best }
/// Point of a ray in the plane through `p` with normal `n`; used to drag a picked atom parallel to the screen.
pub fn ray_plane(ro: V3, rd: V3, p: V3, n: V3) -> Option<V3> { let d = dot(rd, n); (d.abs() > 1e-9).then(|| madd(ro, rd, dot(sub(p, ro), n) / d)) }
