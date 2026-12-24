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
    pub x: f32, pub y: f32, pub w: f32, pub h: f32, /** moves the centre of the picture sideways, in half widths, e.g. beside a floating window */ pub shift_x: f32,
}
/// Views along the axes, as in rusty_space_rocks: xy from +z with y up, xz from -y and yz from +x with z up.
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum View { Xy, Xz, Yz }
impl Default for Camera { fn default() -> Self { Self::new() } }
impl Camera {
    pub fn new() -> Camera { Camera { target: [0.; 3], rot: [0., 0., 0., 1.], zoom: 10., persp: false, fov: 0.7, center: [0.; 3], radius: 10., x: 0., y: 0., w: 1., h: 1., shift_x: 0. } }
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
    fn near_far(&self) -> (f32, f32) { let (d, r) = (self.dist(), self.reach()); if self.persp { ((d - r).max((d + r) * 1e-3), d + r) } else { (d - r, d + r) } }
    /// World to clip space, OpenGL depth -1..1. (`numtypes::Mat4f::ortho` maps depth to 0..1 for Vulkan/wgpu: do not mix them.)
    pub fn view_proj(&self) -> M4 {
        let (r, u, f, e, (n, z)) = (self.right(), self.up(), self.fwd(), self.eye(), self.near_far()); let view = [r[0], u[0], -f[0], 0., r[1], u[1], -f[1], 0., r[2], u[2], -f[2], 0., -dot(r, e), -dot(u, e), dot(f, e), 1.];
        let a = self.w / self.h; let s = self.shift_x;
        let proj = if self.persp { let c = 1. / (self.fov * 0.5).tan(); [c / a, 0., 0., 0., 0., c, 0., 0., -s, 0., -(z + n) / (z - n), -1., 0., 0., -2. * z * n / (z - n), 0.] } else { [1. / (a * self.zoom), 0., 0., 0., 0., 1. / self.zoom, 0., 0., 0., 0., -2. / (z - n), 0., s, 0., -(z + n) / (z - n), 1.] };
        mmul(&proj, &view)
    }
    /// Ray through a window pixel: origin and unit direction.
    pub fn ray(&self, x: f32, y: f32) -> (V3, V3) { let (x, y) = (x - self.x, y - self.y); let (nx, ny) = ((2. * x / self.w - 1. - self.shift_x) * self.w / self.h * self.zoom, (1. - 2. * y / self.h) * self.zoom); let o = madd(madd(self.eye(), self.right(), nx), self.up(), ny); if self.persp { (self.eye(), unit(sub(madd(o, self.fwd(), self.dist()), self.eye()))) } else { (o, self.fwd()) } }
    /// Window pixel and depth (0..1) of a world point; `None` when behind the eye.
    pub fn project(&self, p: V3) -> Option<V3> { let c = mvec(&self.view_proj(), [p[0], p[1], p[2], 1.]); (c[3] > 0.).then(|| [self.x + (c[0] / c[3] + 1.) * 0.5 * self.w, self.y + (1. - c[1] / c[3]) * 0.5 * self.h, c[2] / c[3] * 0.5 + 0.5]) }
    /// Size of one pixel in world units at the target.
    pub fn pixel(&self) -> f32 { 2. * self.zoom / self.h }
    /// Rotate as if grabbing a sphere in the middle of the view.
    pub fn drag(&mut self, a: [f32; 2], b: [f32; 2]) { let r = self.w.min(self.h) * 0.45; let f = |m: [f32; 2]| { let (x, y) = ((m[0] - self.x - self.w * 0.5 * (1. + self.shift_x)) / r, (self.y + self.h * 0.5 - m[1]) / r); let q = x * x + y * y; if q < 0.5 { [x, y, (1. - q).sqrt()] } else { unit([x, y, 0.5 / q.sqrt()]) } }; self.rot = qunit(qmul(self.rot, qarc(f(b), f(a)))); } // sphere blended into a hyperbola, so there is no kink at the rim
    pub fn pan(&mut self, dx: f32, dy: f32) { let s = self.pixel(); self.target = madd(madd(self.target, self.right(), -dx * s), self.up(), dy * s); }
    /// Default mouse: right drag rotates, middle drag (or shift + right) pans, wheel zooms, `p` toggles perspective. Left is free for the application. Returns true if used.
    pub fn handle(&mut self, e: &Event, mods: u16) -> bool { match *e {
        Event::MouseMove { x, y, dx, dy, buttons } if buttons & 6 != 0 => { if buttons & 2 != 0 || mods & key::SHIFT != 0 { self.pan(dx, dy) } else { self.drag([x - dx, y - dy], [x, y]) } true }
        Event::Wheel { dy, .. } => { self.zoom = (self.zoom * 0.9f32.powf(dy)).clamp(self.radius * 1e-4, self.radius * 1e3); true }
        Event::KeyDown { key, .. } if key == b'p' as i32 => { self.persp = !self.persp; true }
        _ => false } }
    pub(crate) fn set(&self, gl: &Gl, s: &Shader) { gl.viewport([self.x, self.y, self.w, self.h].map(|x| x as i32)); s.bind().m4("VP", &self.view_proj()).v3("Eye", self.eye()).v3("Fwd", self.fwd()).v3("Rt", self.right()).v3("Up", self.up()).v4("Vp", [self.w, self.h, self.persp as i32 as f32, self.pixel()]); }
}
#[allow(unused)] use sys::RIGHT;

pub(crate) const COM: &str = "
uniform mat4 VP; uniform vec3 Eye,Fwd,Rt,Up; uniform vec4 Vp;
vec3 dirTo(vec3 p){ return Vp.z>.5?normalize(p-Eye):Fwd; }
float shade(vec3 n){ vec3 v=vec3(dot(n,Rt),dot(n,Up),-dot(n,Fwd)); return .35+.65*max(dot(v,vec3(.30,.50,.81)),0.); }
vec4 unpack(uint c){ return vec4(c>>16&255u,c>>8&255u,c&255u,c>>24)/255.; }\n";
const POS: &str = "uniform sampler2D P,Q; vec4 at(sampler2D t,int i){ return texelFetch(t,ivec2(i&1023,i>>10),0); }\n";
const DEPTH: &str = "void setDepth(vec3 h){ vec4 c=VP*vec4(h,1); float z=c.z/c.w*.5+.5; if(c.w<=0.||z<0.||z>1.) discard; gl_FragDepth=z; }\n";

const PXW: &str = "float pxw(vec4 h){ return (VP*vec4(Up,0)).y*.5*Vp.y/h.w; }\n"; // pixels per world unit at a clip-space point
// Quad perpendicular to the ray through the centre; in perspective it is enlarged to the tangent cone (d/sqrt(d^2-r^2)).
const PT_V: &str = "layout(location=0) in uvec2 a; uniform float Rs; out vec3 wp; out vec2 q; flat out vec4 c; flat out vec4 col;
void main(){ c=at(P,int(a.x)); c.w*=Rs; col=unpack(a.y); q=vec2(gl_VertexID&1,gl_VertexID>>1)*2.-1.; vec3 d=dirTo(c.xyz); float s=c.w;
  if(Vp.z>.5){ float l=length(c.xyz-Eye); s=l>c.w*1.0001?s*l/sqrt(l*l-c.w*c.w):0.; }
  vec3 u=normalize(cross(d,abs(dot(d,Up))<.99?Up:Rt)), v=cross(u,d); wp=c.xyz+(u*q.x+v*q.y)*s; gl_Position=VP*vec4(wp,1); }";
const RIMD: &str = "float rimd(vec2 q){ float r=length(q); return (r-1.)/max(length(vec2(dFdx(r),dFdy(r))),1e-9); }\n"; // pixels outside the silhouette |q|=1
const SPH_F: &str = "in vec3 wp; in vec2 q; flat in vec4 c; flat in vec4 col; uniform float Sm; out vec4 o;
void main(){ if(Sm>0.&&rimd(q)>-Sm) discard; vec3 d=dirTo(wp), p=wp-c.xyz; float b=dot(p,d), k=b*b-dot(p,p)+c.w*c.w; if(k<0.) discard; vec3 h=p-d*(b+sqrt(k)); setDepth(h+c.xyz); o=vec4(col.rgb*shade(h/c.w),col.a); }";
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
  vec3 p=ro+t*rd; setDepth(p); vec4 c=dot(p-A,ba)<.5*m0?ca:cb; o=vec4(c.rgb*shade(n),c.a); }";

// Soft outlines: the solid pass stops half a pixel (uniform Sm) inside the exact silhouette; then a fringe of falling coverage, up to half a
// pixel outside, is blended over everything solid, without writing depth. The fringe also reaches 1 px further in, below the solid part: no gaps.
// Only edges are drawn, so it is much cheaper than multisampling (DESIGN.md 5.2). End caps of sticks stay hard.
const PT_SV: &str = "layout(location=0) in uvec2 a; uniform float Rs; out vec3 wp; out vec2 q; flat out vec4 c; flat out vec4 col;
void main(){ c=at(P,int(a.x)); c.w*=Rs; col=unpack(a.y); vec3 d=dirTo(c.xyz); float s=c.w; if(Vp.z>.5){ float l=length(c.xyz-Eye); s=l>c.w*1.0001?s*l/sqrt(l*l-c.w*c.w):0.; }
  float k=s*pxw(VP*vec4(c.xyz,1)); if(k<=0.){ gl_Position=vec4(2,2,2,1); return; } col.a*=min(k,1.); q=(vec2(gl_VertexID&1,gl_VertexID>>1)*2.-1.)*(1.+1./k); vec3 u=normalize(cross(d,abs(dot(d,Up))<.99?Up:Rt)), v=cross(u,d); wp=c.xyz+(u*q.x+v*q.y)*s; gl_Position=VP*vec4(wp,1); }";
const PT_SF: &str = "in vec3 wp; in vec2 q; flat in vec4 c; flat in vec4 col; out vec4 o; void main(){ float d=rimd(q), a=min(.5-d,1.); if(d<-1.5||a<=0.) discard; o=vec4(col.rgb*shade(normalize(wp-c.xyz)),col.a*a); }";
// Both silhouette lines of a capped cone. Contact angle f from the direction v towards the eye: cos f = (r - tan(slope) t.x)/|t_perp|, without r in orthographic projection.
const STK_S: &str = "out float e,t; out vec3 n; flat out vec4 ca,cb; bool rim(vec3 p,float r,vec3 x,float tb,float side,out vec3 q,out vec3 m){ vec3 T=Vp.z>.5?Eye-p:-Fwd; float tx=dot(T,x); vec3 v=T-x*tx; float D=length(v), c=((Vp.z>.5?r:0.)-tb*tx)/max(D,1e-9); if(D<1e-6||abs(c)>=1.) return false; v/=D; vec3 o=v*c+cross(x,v)*side*sqrt(1.-c*c); q=p+o*r; m=normalize(o+x*tb); return true; }
void box(vec3 a,vec3 b,float ra,float rb){ gl_Position=vec4(2,2,2,1); int i=gl_VertexID, k=i<5?min(i,3):max(i,6)-6; float side=i<5?-1.:1., l=length(b-a); if(l<1e-9) return; vec3 x=(b-a)/l,A,B,na,nb; float tb=(ra-rb)/l; if(!rim(a,ra,x,tb,side,A,na)||!rim(b,rb,x,tb,side,B,nb)) return;
  vec4 p=VP*vec4(A,1),q=VP*vec4(B,1); float dp=p.z+p.w,dq=q.z+q.w,tp=0.,tq=1.; if(dp<0.&&dq<0.) return; if(dp<0.){ tp=dp/(dp-dq); p=mix(p,q,tp); } else if(dq<0.){ tq=1.-dq/(dq-dp); q=mix(q,p,dq/(dq-dp)); }
  vec2 d=(q.xy/q.w-p.xy/p.w)*Vp.xy; float dl=length(d); if(dl<1e-6) return; d/=dl; bool f=(k&1)==0; e=float(k>>1)*2.-1.5; t=f?tp:tq; n=f?na:nb; vec4 h=f?p:q; float w=min(2.*max(ra,rb)*pxw(h),1.); ca.a*=w; cb.a*=w; gl_Position=h+vec4(vec2(d.y,-d.x)*side*e*2./Vp.xy*h.w,0,0); }\n";
const STK_SF: &str = "in float e,t; in vec3 n; flat in vec4 ca,cb; out vec4 o; void main(){ vec4 c=t<.5?ca:cb; o=vec4(c.rgb*shade(normalize(n)),c.a*min(.5-e,1.)); }";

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
    gl: Rc<Gl>, /** positions xyz + radius; a compute shader may write to it directly */ pub pos: Array4, vec: Array4, pts: VBuf, stk: VBuf, lab: VBuf, none: Empty, font: Rc<Tex>, stage: Vec<[f32; 4]>,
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
        GraphView { gl: gl.clone(), pos: Array4::new(gl, 1), vec: Array4::new(gl, 1), pts: VBuf::new(gl, &[Attr::U(2)], true), stk: VBuf::new(gl, &[Attr::U(4), Attr::F(2)], true), lab: VBuf::new(gl, &[Attr::U(4)], true), none: Empty::new(gl), font: font.clone(), stage: vec![],
            sph: sh(&[PT_V], &[RIMD, DEPTH, SPH_F]), glow: sh(&[PT_V], &[GLOW_F]), stick: sh(&[ST_OUT, PXW, BOX, STK_V], &[DEPTH, STK_F]), arrow: sh(&[ST_OUT, PXW, BOX, ARW_V], &[DEPTH, STK_F]), flat: sh(&[SEG_BODY, FLT_V], &[LIN_F]), label: sh(&[LAB_V], &[LAB_F]), sph_s: sh(&[PXW, PT_SV], &[RIMD, PT_SF]), stick_s: sh(&[PXW, STK_S, STK_V], &[STK_SF]), arrow_s: sh(&[PXW, STK_S, ARW_V], &[STK_SF]), smooth: true,
            style: PointStyle::Sphere, point_scale: 1., stick_scale: 1., line_px: 0., label_size: 8., label_px: true, label_offset: [0.; 2], label_color: 0xFF000000, arrow_scale: 1., arrow_radius: 0.05, arrow_color: 0xFF20A020 }
    }
    /// Positions xyz + radius. The only call needed when things move.
    pub fn set_pos(&mut self, p: &[[f32; 4]]) { self.pos.upload(p) }
    /// Double precision positions, relative to `origin` (keeps f32 accuracy for scenes far from zero, e.g. orbits), with one radius per point.
    pub fn set_pos_f64(&mut self, p: &[[f64; 3]], radius: &[f32], origin: [f64; 3]) { assert_eq!(p.len(), radius.len(), "set_pos_f64: {} positions, {} radii", p.len(), radius.len()); self.stage.clear(); self.stage.extend(p.iter().zip(radius).map(|(a, &r)| [(a[0] - origin[0]) as f32, (a[1] - origin[1]) as f32, (a[2] - origin[2]) as f32, r])); self.pos.upload(&self.stage) }
    /// Which points to draw and their colour.
    pub fn set_points(&mut self, idx_color: &[[u32; 2]]) { self.pts.upload(idx_color) }
    pub fn set_sticks(&mut self, s: &[Stick]) { self.stk.upload(s) }
    /// Text attached to points, centred on them.
    pub fn set_labels<'a>(&mut self, l: impl IntoIterator<Item = (usize, &'a str)>) { let mut v: Vec<[u32; 4]> = vec![]; for (i, s) in l { let n = s.chars().count() as u32; v.extend(s.chars().enumerate().filter(|c| c.1 != ' ').map(|(k, c)| [i as u32, if (' '..='~').contains(&c) { c as u32 } else { b'?' as u32 }, k as u32, n])); } self.lab.upload(&v) }
    /// One arrow per point (force, velocity), drawn with length `|v| * arrow_scale`. An empty slice removes them.
    pub fn set_arrows(&mut self, v: &[[f32; 4]]) { self.vec.upload(v) }
    fn check(&self) { // an index beyond the positions would read stale memory and draw nonsense without any error
        let m = [("points", self.pts.n), ("sticks", self.stk.n)]; assert!(self.pos.n > 0 || m.iter().all(|x| x.1 == 0), "GraphView: {m:?} set but there are no positions"); assert!(self.vec.n == 0 || self.vec.n == self.pos.n, "GraphView: {} arrows for {} positions", self.vec.n, self.pos.n); }
    pub fn draw(&self, cam: &Camera) {
        self.check(); let g = &self.gl; let bind = |s: &Shader| { cam.set(g, s); s.i("P", 1).i("Q", 2).i("T", 0).f("Rs", 1.).f("Sm", if self.smooth { 0.5 } else { 0. }); }; self.pos.tex.bind(1); self.vec.tex.bind(2); self.font.bind(0);
        // Solid things first: antialiased lines write depth at their soft edges too and would cut gaps into anything drawn later behind them.
        let glow = self.style == PointStyle::Glow; let points = || if self.point_scale > 0. { let s = if glow { &self.glow } else { &self.sph }; g.state(true, !glow, if glow { Blend::Add } else { Blend::Off }, false); bind(s); s.f("Rs", self.point_scale); self.pts.strips(4); };
        if !glow { points(); }
        if self.stick_scale > 0. { if self.line_px > 0. { g.state(true, true, Blend::Alpha, false); bind(&self.flat); self.flat.f("Lw", self.line_px); self.stk.strips(4); } else { g.state(true, true, Blend::Off, true); bind(&self.stick); self.stick.f("Rs", self.stick_scale); self.stk.strips(14); } }
        if self.vec.n > 0 { let c = unpack(self.arrow_color); g.state(true, true, Blend::Off, true); bind(&self.arrow); self.arrow.v4("Ar", [self.arrow_scale, self.arrow_radius, 0., 0.]).v4("Ac", c); self.none.strips(14, 2 * self.vec.n); }
        if self.smooth { g.state(true, false, Blend::Alpha, false);
            if !glow && self.point_scale > 0. { bind(&self.sph_s); self.sph_s.f("Rs", self.point_scale); self.pts.strips(4); }
            if self.stick_scale > 0. && self.line_px <= 0. { bind(&self.stick_s); self.stick_s.f("Rs", self.stick_scale); self.stk.strips(10); }
            if self.vec.n > 0 { bind(&self.arrow_s); self.arrow_s.v4("Ar", [self.arrow_scale, self.arrow_radius, 0., 0.]).v4("Ac", unpack(self.arrow_color)); self.none.strips(10, 2 * self.vec.n); } }
        if glow { points(); }
        if self.lab.n > 0 { g.state(true, false, Blend::Alpha, false); bind(&self.label); self.label.f("Rs", self.point_scale).v4("Lb", [self.label_size, self.label_px as i32 as f32, self.label_offset[0], self.label_offset[1]]).v4("Lc", unpack(self.label_color)); self.lab.strips(4); }
    }
}
pub(crate) fn unpack(c: u32) -> [f32; 4] { [16, 8, 0, 24].map(|s| (c >> s & 255) as f32 / 255.) }

#[repr(C)] #[derive(Clone, Copy)] struct Seg { a: V3, b: V3, w: f32, c: u32 }
unsafe impl Pod for Seg {}
/// Free lines with a width in pixels: axes, boxes, trajectories, ropes. Record, `upload` once, draw many times.
/// Draw them after solid objects: they are hidden by what is in front, but do not write depth themselves (soft edges would cut gaps).
pub struct Lines { gl: Rc<Gl>, sh: Shader, buf: VBuf, seg: Vec<Seg> }
impl Lines {
    pub fn new(gl: &Rc<Gl>) -> Lines { Lines { gl: gl.clone(), sh: Shader::new(gl, &format!("{COM}{SEG_BODY}{LIN_V}"), LIN_F), buf: VBuf::new(gl, &[Attr::F(3), Attr::F(3), Attr::F(1), Attr::U(1)], true), seg: vec![] } }
    pub fn clear(&mut self) { self.seg.clear() }
    pub fn line(&mut self, a: V3, b: V3, w: f32, c: u32) { self.seg.push(Seg { a, b, w, c }) }
    pub fn dashed(&mut self, a: V3, b: V3, n: usize, w: f32, c: u32) { let d = sub(b, a); for i in 0..n { let t = |k: f32| (i as f32 + k) / n as f32; self.line(madd(a, d, t(0.2)), madd(a, d, t(0.8)), w, c); } }
    pub fn polyline(&mut self, p: &[V3], w: f32, c: u32) { for s in p.windows(2) { self.line(s[0], s[1], w, c); } }
    /// x red, y green, z blue.
    pub fn axes(&mut self, o: V3, l: f32, w: f32) { for (k, c) in [0xFFE03030, 0xFF30B030, 0xFF4060F0].into_iter().enumerate() { let mut e = o; e[k] += l; self.line(o, e, w, c); } }
    pub fn aabb(&mut self, lo: V3, hi: V3, w: f32, c: u32) { let p = |i: usize| -> V3 { std::array::from_fn(|k| if i >> k & 1 != 0 { hi[k] } else { lo[k] }) }; for i in 0..8 { for k in 0..3 { if i >> k & 1 == 0 { self.line(p(i), p(i | 1 << k), w, c); } } } }
    /// Grid in the plane through `o` spanned by `u`, `v`, reaching `n` cells each way.
    pub fn grid(&mut self, o: V3, u: V3, v: V3, n: i32, w: f32, c: u32) { let m = n as f32; for i in -n..=n { let i = i as f32; for (a, b) in [(u, v), (v, u)] { let p = madd(o, a, i); self.line(madd(p, b, -m), madd(p, b, m), w, c); } } }
    pub fn upload(&mut self) { self.buf.upload(&self.seg) }
    pub fn draw(&self, cam: &Camera) { self.gl.state(true, false, Blend::Alpha, false); cam.set(&self.gl, &self.sh); self.buf.strips(4); }
}

#[repr(C)] #[derive(Clone, Copy)] struct Vert { p: V3, n: V3, c: u32 }
unsafe impl Pod for Vert {}
/// Lit triangles (surfaces, plates, isosurfaces), two-sided. Translucent if any colour has alpha < 255; draw those last.
pub struct Mesh { gl: Rc<Gl>, sh: Shader, buf: VBuf, v: Vec<Vert>, translucent: bool, /** model to world */ pub model: M4 }
impl Mesh {
    pub fn new(gl: &Rc<Gl>) -> Mesh { let v = format!("{COM}layout(location=0) in vec3 p; layout(location=1) in vec3 n; layout(location=2) in uint c; uniform mat4 M; out vec3 N,W; out vec4 col; void main(){{ vec4 w=M*vec4(p,1); W=w.xyz; N=mat3(M)*n; col=unpack(c); gl_Position=VP*w; }}"); let f = format!("{COM}in vec3 N,W; in vec4 col; out vec4 o; void main(){{ vec3 n=normalize(N); if(dot(n,dirTo(W))>0.) n=-n; o=vec4(col.rgb*shade(n),col.a); }}");
        Mesh { gl: gl.clone(), sh: Shader::new(gl, &v, &f), buf: VBuf::new(gl, &[Attr::F(3), Attr::F(3), Attr::U(1)], false), v: vec![], translucent: false, model: M4_ID } }
    pub fn clear(&mut self) { self.v.clear(); self.translucent = false; }
    /// Triangle with a normal and colour per vertex.
    pub fn tri_n(&mut self, p: [V3; 3], n: [V3; 3], c: [u32; 3]) { for k in 0..3 { self.translucent |= c[k] >> 24 < 255; self.v.push(Vert { p: p[k], n: n[k], c: c[k] }); } }
    /// Flat triangle. Degenerate triangles have no normal and are skipped: they cover no pixels.
    pub fn tri(&mut self, p: [V3; 3], c: u32) { let n = cross(sub(p[1], p[0]), sub(p[2], p[0])); if norm(n) > 0. { self.tri_n(p, [unit(n); 3], [c; 3]) } }
    pub fn quad(&mut self, p: [V3; 4], c: u32) { self.tri([p[0], p[1], p[2]], c); self.tri([p[0], p[2], p[3]], c); }
    pub fn upload(&mut self) { self.buf.upload(&self.v) }
    pub fn draw(&self, cam: &Camera) { self.gl.state(true, !self.translucent, if self.translucent { Blend::Alpha } else { Blend::Off }, false); cam.set(&self.gl, &self.sh); self.sh.m4("M", &self.model); self.buf.triangles(); }
}

// ---- Picking on the CPU: plain loops. 100k spheres take well under a millisecond; add a tree when a measurement asks for one.

/// Distance along a ray (unit direction) to the front of a sphere; `None` for a miss or if the front is behind the origin.
pub fn ray_sphere(ro: V3, rd: V3, c: V3, r: f32) -> Option<f32> { let p = sub(ro, c); let b = dot(p, rd); let q = madd(p, rd, -b); let k = r * r - dot(q, q); if k < 0. { return None; } let t = -b - k.sqrt(); (t >= 0.).then_some(t) }
/// Closest approach of a ray (unit direction) to segment ab: (distance between them, t along the ray).
pub fn ray_segment(ro: V3, rd: V3, a: V3, b: V3) -> (f32, f32) { let (u, w) = (sub(b, a), sub(a, ro)); let (uu, ur, uw, rw) = (dot(u, u), dot(u, rd), dot(u, w), dot(rd, w)); let den = uu - ur * ur; let s = if den > 1e-9 * uu { ((ur * rw - uw) / den).clamp(0., 1.) } else { 0. }; let p = madd(a, u, s); let t = dot(sub(p, ro), rd).max(0.); (norm(sub(p, madd(ro, rd, t))), t) }
/// Nearest sphere hit: (index, distance). Radii are multiplied by `scale`.
pub fn pick_point(p: &[[f32; 4]], scale: f32, ro: V3, rd: V3) -> Option<(usize, f32)> { let mut best: Option<(usize, f32)> = None; for (i, a) in p.iter().enumerate() { if let Some(t) = ray_sphere(ro, rd, xyz(*a), a[3] * scale) { if best.is_none_or(|b| t < b.1) { best = Some((i, t)); } } } best }
/// Nearest stick within `tol` + its mean radius of the ray.
pub fn pick_stick(p: &[[f32; 4]], s: &[Stick], tol: f32, ro: V3, rd: V3) -> Option<(usize, f32)> { let mut best: Option<(usize, f32)> = None; for (k, q) in s.iter().enumerate() { let (d, t) = ray_segment(ro, rd, xyz(p[q.i as usize]), xyz(p[q.j as usize])); if d < tol + 0.5 * (q.ri + q.rj) && best.is_none_or(|b| t < b.1) { best = Some((k, t)); } } best }
/// Point of a ray in the plane through `p` with normal `n`; used to drag a picked atom parallel to the screen.
pub fn ray_plane(ro: V3, rd: V3, p: V3, n: V3) -> Option<V3> { let d = dot(rd, n); (d.abs() > 1e-9).then(|| madd(ro, rd, dot(sub(p, ro), n) / d)) }
