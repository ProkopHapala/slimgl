//! B-spline and NURBS surfaces met exactly by the ray in the fragment shader: only control points are uploaded, no mesh is built.
//! Every surface becomes bicubic Bezier patches with weights (`Quad`). `Quads` halves them until each is nearly flat: then the ray meets a piece once and Newton's method from its middle takes 2-3 steps.
//! Only where a piece is seen from the side two hits are possible; there a parabola fitted to the height of the piece above the ray tells where to start.
use crate::{gpu::*, math::*, view3d::*};
use std::rc::Rc;

struct Cone { d: [V3; 12], n: usize, mean: V3, cos: f32 }
/// Bicubic Bezier patch, 4 x 4 control points, u runs fastest. Kept as (w x, w y, w z, w).
#[derive(Clone, Copy, Debug)] pub struct Quad { p: [[f32; 4]; 16], color: u32 }
fn mix(a: [f32; 4], b: [f32; 4]) -> [f32; 4] { std::array::from_fn(|k| 0.5 * (a[k] + b[k])) }
fn flat(p: [f32; 4]) -> V3 { mul(xyz(p), 1. / p[3]) }
fn weighted(p: [f32; 4]) -> [f32; 4] { [p[0] * p[3], p[1] * p[3], p[2] * p[3], p[3]] }
impl Quad {
    /// Control points x, y, z, weight; all weights 1 for a plain Bezier patch.
    #[track_caller] pub fn new(p: &[[f32; 4]; 16], color: u32) -> Quad { assert!(p.iter().all(|q| q[3] > 0. && q.iter().all(|x| x.is_finite())), "Quad: weights must be positive and points finite: {p:?}"); Quad { p: p.map(weighted), color } }
    pub fn at(&self, u: f32, v: f32) -> V3 { let b = |t: f32| { let s = 1. - t; [s * s * s, 3. * s * s * t, 3. * s * t * t, t * t * t] }; let (a, b) = (b(u), b(v)); let mut s = [0.; 4]; for (i, q) in self.p.iter().enumerate() { for k in 0..4 { s[k] += q[k] * a[i % 4] * b[i / 4]; } } flat(s) }
    /// The same surface as two patches, cut in the middle of u (0) or v (1).
    pub fn halves(&self, dir: usize) -> [Quad; 2] { let (mut a, mut b) = (*self, *self); let (s, r) = if dir == 0 { (1, 4) } else { (4, 1) }; for l in 0..4 { let q = [0, 1, 2, 3].map(|i| self.p[l * r + i * s]); let (x, y, z) = (mix(q[0], q[1]), mix(q[1], q[2]), mix(q[2], q[3])); let (m, n) = (mix(x, y), mix(y, z)); let c = mix(m, n); for (i, (e, f)) in [(q[0], c), (x, n), (m, z), (c, q[3])].into_iter().enumerate() { a.p[l * r + i * s] = e; b.p[l * r + i * s] = f; } } [a, b] }
    pub fn moved(&self, m: &M4) -> Quad { Quad { p: self.p.map(|q| { let r = mvec(m, q); [r[0], r[1], r[2], q[3]] }), ..*self } }
    pub fn painted(&self, color: u32) -> Quad { Quad { color, ..*self } }
    // Unit steps between neighbouring control points along u and v, their mean directions, and the smallest cosine to it. Steps of length 0 (a pole) have no direction.
    fn cones(&self) -> [Cone; 2] { let q = self.p.map(flat); let size = q.iter().map(|&p| norm(sub(p, q[0]))).fold(0., f32::max); [1usize, 4].map(|s| { let mut c = Cone { d: [[0.; 3]; 12], n: 0, mean: [0.; 3], cos: 1. }; for i in (0..16).filter(|i| i / s % 4 < 3) { let d = sub(q[i + s], q[i]); let l = norm(d); if l > 1e-5 * size { c.d[c.n] = mul(d, 1. / l); c.mean = add(c.mean, c.d[c.n]); c.n += 1; } } let l = norm(c.mean); c.mean = if l > 1e-3 { mul(c.mean, 1. / l) } else { [0.; 3] }; for d in &c.d[..c.n] { c.cos = c.cos.min(dot(*d, c.mean)); } c }) }
    // Halve until the directions along u and along v each stay within about 14 degrees. Cusps never get there: they end at 1/64 of the patch.
    fn split(&self, size: [u32; 2], out: &mut Vec<Quad>, inst: &mut Vec<Inst>) { let c = self.cones(); let bad = |k: usize| if size[k] < 64 { 1. - c[k].cos } else { 0. }; let k = (bad(1) > bad(0)) as usize; if bad(k) > 0.03 { let mut z = size; z[k] *= 2; for h in self.halves(k) { h.split(z, out, inst); } } else { out.push(*self); inst.push(Inst::new(self, &c)); } }
}
/// Knots for `n` control points of degree `deg`. `clamped`: the surface starts and ends at the outer control points; otherwise evenly spaced, for closed surfaces that repeat their first `deg` points at the end.
#[track_caller] pub fn knots(n: usize, deg: usize, clamped: bool) -> Vec<f32> { assert!(n > deg, "knots: {n} points are too few for degree {deg}"); (0..n + deg + 1).map(|i| if clamped { i.clamp(deg, n) - deg } else { i } as f32).collect() }
// For each piece between two different knots: index of its first control point, and the 4 Bezier points as weights of deg+1 control points.
// Bezier point j of a cubic is its polar form at (a,..,b,..) with j times b; the polar form of a lower degree is the mean over its choices of arguments, which raises the degree without error.
fn spans(n: usize, deg: usize, t: &[f32]) -> Vec<(usize, [[f32; 4]; 4])> {
    (deg..n).filter(|&k| t[k + 1] > t[k]).map(|k| (k - deg, std::array::from_fn(|j| { let x: [f32; 3] = std::array::from_fn(|i| if i < 3 - j { t[k] } else { t[k + 1] }); let mut w = [0.; 4]; let sets: Vec<u32> = (0..8u32).filter(|m| m.count_ones() as usize == deg).collect();
        for m in &sets { let x: Vec<f32> = (0..3).filter(|i| m >> i & 1 != 0).map(|i| x[i]).collect(); let mut d: Vec<[f32; 4]> = (0..=deg).map(|i| std::array::from_fn(|q| (q == i) as i32 as f32)).collect(); for r in 1..=deg { for i in (r..=deg).rev() { let (lo, hi) = (t[i + k - deg], t[i + 1 + k - r]); let a = (x[r - 1] - lo) / (hi - lo); d[i] = std::array::from_fn(|q| (1. - a) * d[i - 1][q] + a * d[i][q]); } } for q in 0..4 { w[q] += d[deg][q] / sets.len() as f32; } } w }))).collect() }
/// NURBS surface of n[0] x n[1] control points (x, y, z, weight; u runs fastest), degree 1, 2 or 3 in each direction, n + degree + 1 knots. Weights all 1: B-spline.
#[track_caller] pub fn spline(n: [usize; 2], deg: [usize; 2], knots: [&[f32]; 2], p: &[[f32; 4]], color: u32) -> Vec<Quad> {
    assert!(p.len() == n[0] * n[1], "spline: {} points for a grid {n:?}", p.len()); assert!(p.iter().all(|q| q[3] > 0. && q.iter().all(|x| x.is_finite())), "spline: weights must be positive and points finite");
    for k in 0..2 { assert!((1..=3).contains(&deg[k]) && n[k] > deg[k] && knots[k].len() == n[k] + deg[k] + 1 && knots[k].windows(2).all(|w| w[0] <= w[1]), "spline: direction {k}: {} points, degree {} (1..3), {} knots (points + degree + 1, never falling)", n[k], deg[k], knots[k].len()); }
    let s = [0, 1].map(|k| spans(n[k], deg[k], knots[k])); let mut out = Vec::with_capacity(s[0].len() * s[1].len());
    for (j0, b) in &s[1] { for (i0, a) in &s[0] { let mut q = [[0f32; 4]; 16]; for j in 0..=deg[1] { for i in 0..=deg[0] { let c = weighted(p[(j0 + j) * n[0] + i0 + i]); for (k, q) in q.iter_mut().enumerate() { let w = a[k % 4][i] * b[k / 4][j]; for e in 0..4 { q[e] += c[e] * w; } } } } out.push(Quad { p: q, color }); } } out }

// A box around the control points along the mean directions of u and v: corner o, edges e, f, g. n, s: the ray meets the piece at most once if |n . ray| > s.
#[repr(C)] #[derive(Clone, Copy)] struct Inst { o: V3, color: u32, e: V3, s: f32, f: V3, _0: f32, g: V3, _1: f32, n: V3, _2: f32 }
unsafe impl Pod for Inst {}
impl Inst { fn new(q: &Quad, c: &[Cone; 2]) -> Inst { let x = cross(c[0].mean, c[1].mean); let skew = norm(x) > 0.3; let e = if norm(c[0].mean) > 0. { c[0].mean } else { [1., 0., 0.] }; let side = if e[0].abs() < 0.7 { [1., 0., 0.] } else { [0., 1., 0.] }; let n = if norm(x) > 1e-3 { unit(x) } else { unit(cross(e, side)) }; let f = if skew { c[1].mean } else { cross(n, e) };
        let cos = if skew { c[0].d[..c[0].n].iter().flat_map(|&a| c[1].d[..c[1].n].iter().map(move |&b| { let x = cross(a, b); if norm(x) > 1e-3 { dot(unit(x), n) } else { 0. } })).fold(1., f32::min) } else { 0. }; let s = if cos > 0. { (1. - cos * cos).max(0.).sqrt() + 0.03 } else { 2. };
        let (a, b) = (cross(f, n), cross(n, e)); let (a, b) = (mul(a, 1. / dot(a, e)), mul(b, 1. / dot(b, f))); let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]); for p in q.p { let p = flat(p); let l = [dot(a, p), dot(b, p), dot(n, p)]; for k in 0..3 { lo[k] = lo[k].min(l[k]); hi[k] = hi[k].max(l[k]); } } let m = 2e-3 * (0..3).map(|k| hi[k] - lo[k]).fold(0., f32::max); for k in 0..3 { lo[k] -= m; hi[k] += m; }
        Inst { o: madd(madd(mul(e, lo[0]), f, lo[1]), n, lo[2]), color: q.color, e: mul(e, hi[0] - lo[0]), s, f: mul(f, hi[1] - lo[1]), _0: 0., g: mul(n, hi[2] - lo[2]), _1: 0., n, _2: 0. } } }

// Drawn twice: pieces that every ray meets at most once by a small, fast shader (`steep`: true at all corners of the box, so everywhere inside), the few others, mostly at outlines, by one that also searches for a second hit.
const V: &str = "layout(location=0) in vec4 a; layout(location=1) in vec4 e; layout(location=2) in vec4 f; layout(location=3) in vec4 g; layout(location=4) in vec4 n; out vec3 wp; flat out vec4 col; flat out vec4 ns; flat out int id; uniform float Side;
void main(){ bool steep=true; float sg=0.; for(int i=0;i<8;i++){ vec3 q=a.xyz; if((i&1)!=0) q+=e.xyz; if((i&2)!=0) q+=f.xyz; if((i&4)!=0) q+=g.xyz; float t=dot(dirTo(q),n.xyz); if(i==0) sg=sign(t); steep=steep&&t*sg>e.w; } if(steep==(Side>.5)){ gl_Position=vec4(2,2,2,1); return; } int b=1<<gl_VertexID; wp=a.xyz; if((0x287a&b)!=0) wp+=e.xyz; if((0x02af&b)!=0) wp+=f.xyz; if((0x31e3&b)!=0) wp+=g.xyz; col=unpack(floatBitsToUint(a.w)); ns=vec4(n.xyz,e.w); id=gl_InstanceID*16; gl_Position=place(wp,a.xyz,min(0.,dot(Fwd,e.xyz))+min(0.,dot(Fwd,f.xyz))+min(0.,dot(Fwd,g.xyz))); }";
// Two planes through the ray of this pixel, applied to the weighted control points, leave two numbers per point: X and Y. The ray meets the surface where both polynomials are 0.
// The planes come from the pixel alone, so neighbouring patches see exactly the same ray and rounding is all that is left at their common edge (Er).
const F: &str = "in vec3 wp; flat in vec4 col; flat in vec4 ns; flat in int id; uniform sampler2D T; uniform vec4 Vo; out vec4 o; mat4 Mx,My,Mz,Mw,X,Y; float Was,Tol,Rnd,best=2.; vec2 bp, old=vec2(9), old2=old;
vec4 B(float t){ float s=1.-t; return vec4(s*s*s,3.*s*s*t,3.*s*t*t,t*t*t); } vec4 dB(float t){ float s=1.-t; return 3.*vec4(-s*s,s*(s-2.*t),t*(2.*s-t),t*t); }
vec4 world(vec4 u,vec4 v){ return vec4(dot(u*Mx,v),dot(u*My,v),dot(u*Mz,v),dot(u*Mw,v)); }
void from(vec2 p){ for(int i=0;i<10;i++){ vec4 u=B(p.x), v=B(p.y), du=dB(p.x), dv=dB(p.y), x=u*X, y=u*Y; vec2 f=vec2(dot(x,v),dot(y,v)), a=vec2(dot(du*X,v),dot(du*Y,v)), b=vec2(dot(x,dv),dot(y,dv)); float d=a.x*b.y-a.y*b.x; if(d==0.) return;
    vec2 s=-vec2(f.x*b.y-f.y*b.x,a.x*f.y-a.y*f.x)/d; float l=max(abs(s.x),abs(s.y)); p=clamp(p+s*min(1.,.5/l),-.2,1.2);
    if(max(abs(f.x),abs(f.y))<Tol){ float m=min(1e-6+Rnd*(length(a)+length(b))/abs(d),1e-2); if(min(p.x,p.y)<-m||max(p.x,p.y)>1.+m) return; if(min(distance(p,old),distance(p,old2))<1e-3) return; old2=old; old=p; /* two starts found the same point: its last digits differ and `Layers` would count it twice */ vec4 h=world(B(p.x),B(p.y)); float z=zof(h.xyz/h.w); if(z>0.&&z<best&&z>Was){ best=z; bp=p; } return; } } }
#ifdef SIDE
// Seen from the side. The plane through the ray and the normal cuts the piece along a curve; the hits lie on it. Walk along the ray's own direction on the surface (d in u, v) and correct at right angles to it in space (g):
// unlike the axes u and v these stay apart also in sheared pieces. The parabola through three heights H above the ray gives the starts for Newton, also where two hits nearly touch.
mat4 Z,H; vec2 G, Start[4]; int Ns=1; vec2 onto(vec2 p){ for(int i=0;i<3;i++){ vec4 u=B(p.x), v=B(p.y), z=u*Z, w=u*Mw, du=dB(p.x), dv=dB(p.y); float f=dot(z,v), W=dot(w,v); p-=G*clamp(f*W/dot(vec2(dot(du*Z,v)*W-f*dot(du*Mw,v),dot(z,dv)*W-f*dot(w,dv)),G),-.5,.5); } return p; }
void side(vec3 D,vec3 N,float s,float r){ Z=s*X+r*Y; H=s*Y-r*X; vec4 c=vec4(.125,.375,.375,.125), dc=vec4(-.75,-.75,.75,.75), h=world(c,c), u=world(dc,c), v=world(c,dc); vec3 su=u.xyz*h.w-h.xyz*u.w, sv=v.xyz*h.w-h.xyz*v.w, t=cross(N,D); /* across the ray */
  G=vec2(dot(cross(t,sv),N),dot(cross(su,t),N)); vec2 d=vec2(dot(cross(D,sv),N),dot(cross(su,D),N)); G/=max(abs(G.x),abs(G.y)); d/=max(abs(d.x),abs(d.y)); float f=dot(c*Z,c); vec2 e=vec2(.5)-G*f*h.w/dot(vec2(dot(dc*Z,c)*h.w-f*u.w,dot(c*Z,dc)*h.w-f*v.w),G); /* slope of a quotient: weights have slopes too */
  vec2 k=1./mix(vec2(1e-9),d,greaterThan(abs(d),vec2(1e-9))), m=(-.3-e)*k, n=(1.3-e)*k, lo=min(m,n), hi=max(m,n); float t0=max(lo.x,lo.y), t1=min(hi.x,hi.y); if(t0>t1){ if(t0-t1>.5){ Ns=0; return; } float q=t0; t0=t1; t1=q; }
  vec2 q[5]; float y[5]; for(int i=0;i<5;i++){ vec2 a=onto(e+d*mix(t0,t1,.25*float(i))); q[i]=a; y[i]=dot(B(a.x)*H,B(a.y)); }
  for(int i=0;i<2;i++){ vec2 a=q[2*i], m=q[2*i+1], b=q[2*i+2]; vec3 h=vec3(y[2*i],y[2*i+1],y[2*i+2]); float A=2.*(h.x+h.z-2.*h.y), C=4.*h.y-3.*h.x-h.z, w=sqrt(max(C*C-4.*A*h.x,1e-4*C*C)), k=-.5*(C>0.?C+w:C-w); vec2 x=clamp(vec2(k/A,h.x/k),-9.,9.);
    Start[2*i]=clamp(a+x.x*(4.*m-3.*a-b+x.x*2.*(a+b-2.*m)),-.2,1.2); Start[2*i+1]=clamp(a+x.y*(4.*m-3.*a-b+x.y*2.*(a+b-2.*m)),-.2,1.2); } Ns=4; } /* also beyond the ends: where a ray clips a corner of the piece they are only estimates */
#endif
void main(){ hidden(); Was=was(); vec2 q=(gl_FragCoord.xy-Vo.xy)/Vo.zw*2.-1.; mat4 R=transpose(VP); vec4 a=R[0]-q.x*R[3], b=R[1]-q.y*R[3];
  for(int j=0;j<4;j++) for(int i=0;i<4;i++){ int k=id+j*4+i; vec4 p=texelFetch(T,ivec2(k&1023,k>>10),0); Mx[j][i]=p.x; My[j][i]=p.y; Mz[j][i]=p.z; Mw[j][i]=p.w; }
  X=a.x*Mx+a.y*My+a.z*Mz+a.w*Mw; Y=b.x*Mx+b.y*My+b.z*Mz+b.w*Mw; vec4 c=vec4(.125,.375,.375,.125), dc=vec4(-.75,-.75,.75,.75), h=world(c,c), t=abs(h); Rnd=4e-7*max(dot(abs(a),t),dot(abs(b),t)); Tol=max(2e-2/Vo.w*abs(dot(R[3],h)),4.*Rnd);
  vec3 D=dirTo(wp); 
#ifdef SIDE
  side(D,ns.xyz,dot(b.xyz,ns.xyz),-dot(a.xyz,ns.xyz)); for(int i=0;i<Ns;i++) from(Start[i]);
#else
  from(vec2(.5));
#endif
  if(best>1.) discard; vec4 g=world(B(bp.x),B(bp.y)); vec2 p=clamp(bp,1e-3,.999); vec4 bu=B(p.x), bv=B(p.y), s=world(bu,bv), u=world(dB(p.x),bv), v=world(bu,dB(p.y)); /* a little inside: at a pole one direction vanishes */
  vec3 N=cross(u.xyz*s.w-s.xyz*u.w,v.xyz*s.w-s.xyz*v.w); N=dot(N,N)>0.?normalize(N):ns.xyz; if(dot(N,D)>0.) N=-N; setDepth(g.xyz/g.w); o=vec4(lit(col.rgb,N,D),col.a); }";
/// Many bicubic patches in one draw call. Colours with alpha < 255 need `Layers`.
pub struct Quads { gl: Rc<Gl>, sh: [Shader; 2], tex: Array4, buf: VBuf, pts: Vec<Quad>, inst: Vec<Inst>, flat: Vec<[f32; 4]> }
impl Quads {
    pub fn new(gl: &Rc<Gl>) -> Quads { Quads { gl: gl.clone(), sh: ["", "#define SIDE\n"].map(|d| Shader::new(gl, &format!("{COM}{V}"), &format!("{COM}{d}{LAYER}{ZOUT}{F}"))), tex: Array4::new(gl, 1), buf: VBuf::new(gl, &[Attr::F(4); 5], true), pts: vec![], inst: vec![], flat: vec![] } }
    /// Splits into nearly flat pieces and uploads them; returns their number.
    pub fn set(&mut self, q: &[Quad]) -> usize { self.pts.clear(); self.inst.clear(); self.flat.clear(); for q in q { q.split([1, 1], &mut self.pts, &mut self.inst); } self.flat.extend(self.pts.iter().flat_map(|q| q.p)); self.tex.upload(&self.flat); self.buf.upload(&self.inst); self.inst.len() }
    pub fn draw(&self, cam: &Camera) { self.gl.state(true, true, Blend::Off, true); self.tex.tex.bind(0); let h = self.gl.current_fbo().2 as f32; let [x, y, w, k] = [cam.x, cam.y, cam.w, cam.h].map(|x| x as i32 as f32); for (i, sh) in self.sh.iter().enumerate() { cam.set(&self.gl, sh); sh.i("T", 0).f("Side", i as f32).v4("Vo", [x, h - y - k, w, k]); self.buf.strips(14); } }
}
