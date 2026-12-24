//! Signed distances: negative inside, positive outside. The same shapes on the CPU, for selecting (`select`), and in GLSL (`GLSL`), for ray marching (`March`).
//! Combine with `min` (both), `max` (common part), `a.max(-b)` (a without b), `smin` (melted together), `d - r` (thicker, rounded).
//! After `SimpleSimulationEngine/cpp/common/geometry/SDfuncs.h` and Inigo Quilez, https://iquilezles.org/articles/distfunctions
use crate::{gpu::*, math::*, view3d::*};
use std::rc::Rc;

pub fn sphere(p: V3, c: V3, r: f32) -> f32 { norm(sub(p, c)) - r }
/// Box with centre `c` and half sizes `h`.
pub fn cuboid(p: V3, c: V3, h: V3) -> f32 { let q: V3 = std::array::from_fn(|k| (p[k] - c[k]).abs() - h[k]); norm(q.map(|x| x.max(0.))) + q[0].max(q[1]).max(q[2]).min(0.) }
/// Half space below the plane through `o`; `n` is the unit normal and points outside.
pub fn plane(p: V3, o: V3, n: V3) -> f32 { dot(sub(p, o), n) }
/// Everything closer than `r` to the segment a-b.
pub fn capsule(p: V3, a: V3, b: V3, r: f32) -> f32 { let (q, d) = (sub(p, a), sub(b, a)); let t = (dot(q, d) / dot(d, d)).clamp(0., 1.); norm(madd(q, d, -t)) - r }
/// Cylinder with flat ends at `a` and `b`.
pub fn cylinder(p: V3, a: V3, b: V3, r: f32) -> f32 { let d = sub(b, a); let l = norm(d); let q = sub(p, a); let h = dot(q, d) / l; let x = norm(madd(q, d, -h / l)) - r; let y = (h - l * 0.5).abs() - l * 0.5; x.max(y).min(0.) + x.max(0.).hypot(y.max(0.)) }
/// Ring around the unit axis `n` with main radius `big` and tube radius `r`.
pub fn torus(p: V3, c: V3, n: V3, big: f32, r: f32) -> f32 { let q = sub(p, c); let h = dot(q, n); (norm(madd(q, n, -h)) - big).hypot(h) - r }
/// Smooth minimum: melts shapes together over the distance `k`.
pub fn smin(a: f32, b: f32, k: f32) -> f32 { let h = (k - (a - b).abs()).max(0.) / k; a.min(b) - h * h * k * 0.25 }
/// Points inside a shape, e.g. `select(&pos, |p| sdf::capsule(p, a, b, 2.))`. For very many points see `Bvh::inside`.
pub fn select(p: &[[f32; 4]], sdf: impl Fn(V3) -> f32) -> Vec<usize> { (0..p.len()).filter(|&i| sdf(xyz(p[i])) < 0.).collect() }

/// The functions above in GLSL; a colour can be carried along: `melt` mixes vec4(rgb, distance).
pub const GLSL: &str = "float sphere(vec3 p,vec3 c,float r){ return length(p-c)-r; }
float cuboid(vec3 p,vec3 c,vec3 h){ vec3 q=abs(p-c)-h; return length(max(q,0.))+min(max(q.x,max(q.y,q.z)),0.); }
float plane(vec3 p,vec3 o,vec3 n){ return dot(p-o,n); }
float capsule(vec3 p,vec3 a,vec3 b,float r){ vec3 q=p-a,d=b-a; return length(q-d*clamp(dot(q,d)/dot(d,d),0.,1.))-r; }
float cylinder(vec3 p,vec3 a,vec3 b,float r){ vec3 d=b-a,q=p-a; float l=length(d),h=dot(q,d)/l; vec2 e=vec2(length(q-d*(h/l))-r,abs(h-l*.5)-l*.5); return min(max(e.x,e.y),0.)+length(max(e,0.)); }
float torus(vec3 p,vec3 c,vec3 n,float R,float r){ vec3 q=p-c; float h=dot(q,n); return length(vec2(length(q-n*h)-R,h))-r; }
float smin(float a,float b,float k){ float h=max(k-abs(a-b),0.)/k; return min(a,b)-h*h*k*.25; }
vec4 join(vec4 a,vec4 b){ return a.w<b.w?a:b; }
vec4 melt(vec4 a,vec4 b,float k){ return vec4(mix(b.rgb,a.rgb,clamp(.5+.5*(b.w-a.w)/k,0.,1.)),smin(a.w,b.w,k)); }\n";

const MARCH_V: &str = "uniform vec3 Lo,Hi; out vec3 wp; void main(){ int b=1<<gl_VertexID; vec3 k=vec3((0x287a&b)!=0,(0x02af&b)!=0,(0x31e3&b)!=0); wp=mix(Lo,Hi,k); vec3 e=min(Fwd*(Hi-Lo),0.); gl_Position=place(wp,Lo,e.x+e.y+e.z); }";
// The back faces of the box start the pixels, so it also works with the eye inside. Accuracy is a fraction of a pixel at the depth reached.
const MARCH_F: &str = "in vec3 wp; uniform vec3 Lo,Hi; uniform float Relax; uniform int Steps; uniform float Al; out vec4 o;
void main(){ hidden(); vec3 d=dirTo(wp), a=(Lo-wp)/d, b=(Hi-wp)/d, m=min(a,b); float far=Vp.z>.5?length(wp-Eye):1e30, t=max(max(max(m.x,m.y),m.z),-far), px=Vp.w; vec4 c; float z=was(), side=1.; bool away=true;
  if(z>=1.) discard; if(z>0.){ z=z*2.-1.; vec4 u=VP*vec4(wp,1), v=VP*vec4(d,0); t=max(t,(z*u.w-u.z)/(v.z-z*v.w)); if(Vp.z>.5) px=Vp.w*(far+t)*Pd; t+=px*.5; away=false; } /* `Layers`: on from the previous surface, but first clearly away from it, to either side */
 
  for(int i=0;;i++){ if(t>0.||i>=Steps) discard; vec3 p=wp+d*t; if(Vp.z>.5) px=Vp.w*(far+t)*Pd; c=map(p); if(!away){ if(abs(c.w)<px*.05){ t+=px*.5; continue; } away=true; side=sign(c.w); } c.w*=side; if(c.w<px*.05) break; t+=c.w*Relax; }
  vec3 p=wp+d*t; vec2 e=vec2(px,-px)*.5; vec3 n=normalize(e.xyy*map(p+e.xyy).w+e.yyx*map(p+e.yyx).w+e.yxy*map(p+e.yxy).w+e.xxx*map(p+e.xxx).w); if(Lm>.5&&dot(n,d)>0.) n=-n; setDepth(p); o=vec4(lit(c.rgb,n,d),Al); }";

/// Ray marching: surfaces given by a distance function in GLSL, drawn inside a box with correct depth, so they mix with everything else that is solid.
/// The source defines `vec4 map(vec3 p)`: colour and distance. It may use `GLSL`, `U[8]` (numbers from the program) and `at(P,i)`, i < `N` (positions, e.g. of a `GraphView`).
pub struct March { gl: Rc<Gl>, sh: Shader, none: Empty, empty: Array4, pub u: [[f32; 4]; 8], /** give up after so many steps */ pub steps: i32, /** below 1 for a `map` that overestimates distances (twisted, displaced shapes) */ pub relax: f32, /** opacity, inside `Layers`; without it the surface is solid */ pub alpha: f32 }
impl March {
    /// The error is the message of the compiler, with line numbers of `map`.
    pub fn new(gl: &Rc<Gl>, map: &str) -> Result<March, String> { let sh = Shader::try_new(gl, &format!("{COM}{MARCH_V}"), &format!("{COM}{POS}{LAYER}{ZOUT}uniform int N; uniform vec4 U[8]; uniform float Pd;\n{GLSL}#line 1\n{map}\n{MARCH_F}"))?; Ok(March { gl: gl.clone(), sh, none: Empty::new(gl), empty: Array4::new(gl, 1), u: [[0.; 4]; 8], steps: 128, relax: 1., alpha: 1. }) }
    /// Draw what lies between the corners `lo` and `hi`: the smaller the box, the faster.
    #[track_caller] pub fn draw(&self, cam: &Camera, lo: V3, hi: V3, pos: Option<&Array4>) { assert!((0..3).all(|k| lo[k] < hi[k]), "March: box {lo:?} .. {hi:?}"); let p = pos.unwrap_or(&self.empty); self.gl.state(true, true, Blend::Off, true); p.tex.bind(0); cam.set(&self.gl, &self.sh); self.sh.i("P", 0).i("N", p.n as i32).i("Steps", self.steps).f("Relax", self.relax).f("Al", self.alpha).f("Pd", 1. / cam.dist()).v3("Lo", lo).v3("Hi", hi).v4s("U", &self.u); self.none.strips(14, 1); }
}
