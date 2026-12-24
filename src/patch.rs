//! Curved triangles (quadratic Bezier patches), met exactly by the ray in the fragment shader: only the six control points are uploaded, no mesh is built.
//! Heights over a plane need one square root per pixel. Other patches are mostly nearly flat and met once: then Newton's method from the flat triangle does it in 2-3 steps. A patch that may be met more often (seen from the side, strongly bent) is solved by a polynomial of degree 4.
use crate::{gpu::*, math::*, solid::ROOTS, view3d::*};
use std::rc::Rc;

/// Corners a, b, c and the control points of the edges ab, bc, ca. The edge curve ab starts towards its control point and arrives from it.
#[repr(C)] #[derive(Clone, Copy, Debug)] pub struct Patch { a: V3, color: u32, b: V3, _0: f32, c: V3, _1: f32, ab: V3, _2: f32, bc: V3, _3: f32, ca: V3, _4: f32 }
unsafe impl Pod for Patch {}
impl Patch {
    #[track_caller] pub fn new([a, b, c]: [V3; 3], [ab, bc, ca]: [V3; 3], color: u32) -> Patch { assert!(norm(cross(sub(b, a), sub(c, a))) > 0., "Patch: corners on a line: {a:?} {b:?} {c:?}"); Patch { a, color, b, _0: 0., c, _1: 0., ab, _2: 0., bc, _3: 0., ca, _4: 0. } }
    /// Through three corners with given surface normals (T. Nagata 2005): neighbours sharing corners and normals fit without gaps, and few of them make a smooth body.
    #[track_caller] pub fn smooth(p: [V3; 3], n: [V3; 3], color: u32) -> Patch { let e = |i: usize, j: usize| { let (d, a, b) = (sub(p[j], p[i]), unit(n[i]), unit(n[j])); let c = dot(a, b); let (s, t) = (dot(a, d), -dot(b, d)); let k = if 1. - c * c > 1e-6 { mul(add(mul(a, s - c * t), mul(b, t - c * s)), 1. / (1. - c * c)) } else { [0.; 3] }; madd(p[i], sub(d, k), 0.5) }; Patch::new(p, [e(0, 1), e(1, 2), e(2, 0)], color) }
    /// Point at the barycentric weights 1-u-v, u, v.
    pub fn at(&self, u: f32, v: f32) -> V3 { let w = 1. - u - v; [(self.a, w * w), (self.b, u * u), (self.c, v * v), (self.ab, 2. * w * u), (self.bc, 2. * u * v), (self.ca, 2. * v * w)].iter().fold([0.; 3], |s, (p, k)| madd(s, *p, *k)) }
    // If all quadratic terms point along one direction: the patch with this unit vector in the spare numbers.
    fn plane(self) -> Option<Patch> { let t = |p: V3, m: V3, q: V3| sub(add(p, q), mul(m, 2.)); let q = [t(self.a, self.ab, self.b), t(self.a, self.ca, self.c), mul(sub(add(self.a, self.bc), add(self.ab, self.ca)), 2.)]; let (u, v) = (sub(self.ab, self.a), sub(self.ca, self.a)); let size = norm(sub(self.b, self.a)).max(norm(sub(self.c, self.a))); let big = [self.a, self.b, self.c].iter().map(|&p| norm(p)).fold(0., f32::max); let tol = 2e-6 * size + 5e-7 * big; /* no more than rounding of the points */ let m = q.into_iter().max_by(|a, b| norm(*a).total_cmp(&norm(*b))).unwrap(); let f = cross(u, v); let n = if norm(m) > tol { unit(m) } else if norm(f) > 0. { unit(f) } else { return None }; (q.iter().all(|&q| norm(cross(q, n)) <= tol) && dot(f, n).abs() > 1e-3 * norm(u) * norm(v)).then_some(Patch { _0: n[0], _1: n[1], _2: n[2], ..self }) }
    pub fn painted(self, color: u32) -> Patch { Patch { color, ..self } }
    pub fn moved(self, m: &M4) -> Patch { let f = |p| mpoint(m, p); Patch { a: f(self.a), b: f(self.b), c: f(self.c), ab: f(self.ab), bc: f(self.bc), ca: f(self.ca), ..self } }
}
/// Smooth surface of quadratic triangles over a grid of control points, u fastest; `knots` as for [`crate::nurbs::spline`] with degree 2 (n + 3 of them, any distances), see DESIGN.md 5.8. Four triangles per cell. Points that are heights over an even plane (each at the middle of its cell, see [`middles`]) are drawn fastest.
#[track_caller] pub fn sheet(n: [usize; 2], knots: [&[f32]; 2], p: &[V3], color: u32) -> Vec<Patch> {
    assert!(p.len() == n[0] * n[1], "sheet: {} points for a grid of {n:?}", p.len()); let c = [0, 1].map(|d| middles(n[d], knots[d])); let t = knots.map(|k| &k[1..]); for d in 0..2 { assert!(c[d].windows(2).all(|w| w[0] < w[1]), "sheet: knots {:?} must not fall, nor repeat more than twice (three times at the ends)", knots[d]); }
    // point and slopes at a corner of the grid: bilinear between the four points around it
    let corner = |i: usize, j: usize| { let (h, k) = (c[0][i] - c[0][i - 1], c[1][j] - c[1][j - 1]); let (a, b) = ((t[0][i] - c[0][i - 1]) / h, (t[1][j] - c[1][j - 1]) / k); let q = |x, y| p[(j - 1 + y) * n[0] + i - 1 + x]; let mix = |a, b, t| madd(a, sub(b, a), t); let (lo, hi, le, ri) = (mix(q(0, 0), q(1, 0), a), mix(q(0, 1), q(1, 1), a), mix(q(0, 0), q(0, 1), b), mix(q(1, 0), q(1, 1), b)); (mix(lo, hi, b), mul(sub(ri, le), 1. / h), mul(sub(hi, lo), 1. / k)) };
    let mut out = vec![]; for j in 1..n[1] - 1 { for i in 1..n[0] - 1 { let (h, k) = (t[0][i + 1] - t[0][i], t[1][j + 1] - t[1][j]); if h == 0. || k == 0. { continue; }
        let e = [(0, 0), (1, 0), (1, 1), (0, 1)]; let q = e.map(|(x, y)| corner(i + x, j + y)); let half: [V3; 4] = std::array::from_fn(|a| madd(madd(q[a].0, q[a].1, h * (0.25 - 0.5 * e[a].0 as f32)), q[a].2, k * (0.25 - 0.5 * e[a].1 as f32))); let m = mul(add(add(half[0], half[1]), add(half[2], half[3])), 0.25);
        for a in 0..4 { let b = (a + 1) % 4; let side = madd(madd(q[a].0, q[a].1, (e[b].0 as f32 - e[a].0 as f32) * h * 0.5), q[a].2, (e[b].1 as f32 - e[a].1 as f32) * k * 0.5); out.push(Patch::new([q[a].0, q[b].0, m], [side, half[b], half[a]], color)); } } } out
}
/// Where the `n` control points of degree 2 belong along one direction, so that evenly growing knots mean evenly growing positions.
#[track_caller] pub fn middles(n: usize, knots: &[f32]) -> Vec<f32> { assert!(n > 2 && knots.len() == n + 3, "middles: {} knots for {n} points of degree 2, needed: n > 2 and n + 3 knots", knots.len()); knots[1..n + 2].windows(2).map(|w| 0.5 * (w[0] + w[1])).collect() }
// A prism around all control points; `one` if the ray can meet the patch only once: all control normals (normals are again a quadratic Bezier function) on the same side of all rays.
const V: &str = "layout(location=0) in vec4 a; layout(location=1) in vec4 b; layout(location=2) in vec4 c; layout(location=3) in vec4 ab; layout(location=4) in vec4 bc; layout(location=5) in vec4 ca; out vec3 wp; flat out vec3 A,Pu,Pv,Uu,Vv,Uv; flat out vec4 col; flat out int one;
void main(){ vec3 p[6]=vec3[6](a.xyz,b.xyz,c.xyz,ab.xyz,bc.xyz,ca.xyz), e=b.xyz-a.xyz, f=c.xyz-a.xyz, n=normalize(cross(e,f)); mat3 M=inverse(mat3(e,f,n)); vec3 lo=vec3(0), hi=vec3(0,0,1); for(int i=1;i<6;i++){ vec3 q=M*(p[i]-p[0]); lo=min(lo,q); hi=vec3(hi.xy,max(hi.z,q.x+q.y)); hi.x=max(hi.x,q.z); }
  float g=1e-3*max(length(e),length(f)); lo-=vec3(.001,.001,g); hi+=vec3(g,0,.001); int k=int[24](0,2,1,3,4,5,0,1,4,0,4,3,1,2,5,1,5,4,2,0,3,2,3,5)[gl_VertexID], j=k%3; vec3 q=vec3(j==1?hi.z-lo.y:lo.x,j==2?hi.z-lo.x:lo.y,k<3?lo.z:hi.x); wp=a.xyz+e*q.x+f*q.y+n*q.z;
  A=a.xyz; Pu=2.*(ab.xyz-A); Pv=2.*(ca.xyz-A); Uu=A-2.*ab.xyz+b.xyz; Vv=A-2.*ca.xyz+c.xyz; Uv=2.*(A+bc.xyz-ab.xyz-ca.xyz); col=unpack(floatBitsToUint(a.w));
  vec3 u0=Pu,u1=Pu+2.*Uu,u2=Pu+Uv,v0=Pv,v1=Pv+Uv,v2=Pv+2.*Vv; vec3 N[6]=vec3[6](cross(u0,v0),cross(u1,v1),cross(u2,v2),.5*(cross(u0,v1)+cross(u1,v0)),.5*(cross(u1,v2)+cross(u2,v1)),.5*(cross(u2,v0)+cross(u0,v2)));
  float x=1e30,y=-1e30,s0=1e30,s1=-1e30; for(int i=0;i<6;i++) for(int l=0;l<6;l++){ vec3 d=dirTo(p[l]); float t=dot(N[i],d), s=t/max(length(N[i]),1e-30); x=min(x,s); y=max(y,s); s0=min(s0,t); s1=max(s1,t); } if(s1<0.){ float t=-s0; s0=-s1; s1=t; } /* seen area per u, v: where it varies much, Newton may settle outside of the patch */ one=(x>.05||y<-.05)&&s0>.5*s1?1:0;
  float qx=hi.z-lo.y, qy=hi.z-lo.x; vec3 F=vec3(dot(Fwd,e),dot(Fwd,f),dot(Fwd,n)); gl_Position=place(wp,A,min(F.x*lo.x+F.y*lo.y,min(F.x*qx+F.y*lo.y,F.x*lo.x+F.y*qy))+min(F.z*lo.z,F.z*hi.x)); }";
const F: &str = "in vec3 wp; flat in vec3 A,Pu,Pv,Uu,Vv,Uv; flat in vec4 col; flat in int one; uniform float Pd; out vec4 o; vec2 c0,cu,cv,uu,vv,uv; vec3 D; float Lim,Was,Tol,Shift,Er,best=-1e30; vec2 bu;
vec2 f(vec2 p){ return c0+cu*p.x+cv*p.y+uu*p.x*p.x+vv*p.y*p.y+uv*p.x*p.y; } bool step1(inout vec2 p){ vec2 g=f(p), a=cu+2.*uu*p.x+uv*p.y, b=cv+2.*vv*p.y+uv*p.x; float d=a.x*b.y-a.y*b.x; if(d==0.) return false; Er=1e-5+Shift*(length(a)+length(b))/abs(d); p-=vec2(g.x*b.y-g.y*b.x,a.x*g.y-a.y*g.x)/d; return dot(g,g)<Tol; }
/* The GPU places corners of the prism to 1/256 pixel, so the rays of two neighbours differ by that much and both could refuse a point on their common edge. Er is this shift (and rounding) in u, v: large only when seen from the side. */
void take(vec2 p){ float m=min(Er,2e-2); if(!(p.x>-m&&p.y>-m&&p.x+p.y<1.+m)) return; vec3 q=A-wp+Pu*p.x+Pv*p.y+Uu*p.x*p.x+Vv*p.y*p.y+Uv*p.x*p.y; float t=dot(q,D); if(t>Lim&&t<=0.&&(best<-1e29||t<best)&&(Was<0.||zof(wp+D*t)>Was)){ best=t; bu=p; } }
void main(){ hidden(); D=dirTo(wp); Was=was(); float dist=length(wp-Eye); Lim=Vp.z>.5?-dist:-1e29; float px=Vp.w*(Vp.z>.5?dist*Pd:1.); float len=length(A-wp)+length(Pu)+length(Pv); Tol=max(px*1e-3,5e-7*len); Shift=px/256.+5e-7*len; Tol*=Tol; /* seen from the side a small error here is a large one along the patch, and both neighbours would refuse the point */ vec3 x=normalize(cross(D,abs(D.z)<.7?vec3(0,0,1):vec3(1,0,0))), y=cross(D,x);
  #define T(v) vec2(dot(v,x),dot(v,y))
  c0=T(A-wp); cu=T(Pu); cv=T(Pv); uu=T(Uu); vv=T(Vv); uv=T(Uv); bool done=false;
  if(one==1){ vec2 a=cu+uu, b=cv+vv, p; float d=a.x*b.y-a.y*b.x; p=clamp(-vec2(c0.x*b.y-c0.y*b.x,a.x*c0.y-a.y*c0.x)/d,-.2,1.2); for(int i=0;i<8&&!done;i++) done=step1(p); if(done) take(p); }
  if(!done){ bool sw=dot(uu,uu)>dot(vv,vv); vec2 a=sw?uu:vv, e=sw?vv:uu, b=sw?cu:cv, c=sw?cv:cu; /* unknowns s, r: r^2 has the larger factor a; the combination of the equations without r^2 is linear in r */
    const float w=.02, l1=1.+2.*w; vec2 o0=c0-(c-e*w)*w, W=uv*l1; b-=uv*w; c=(c-2.*w*e)*l1; e*=l1*l1; /* s in -w..1+w, as wide as the largest margin in `take`, so that neighbours do not both miss a root on their common edge */
    float l=length(a); a=l>0.?a/l:vec2(1,0); vec2 n=vec2(-a.y,a.x); float b0=dot(n,b), b1=dot(n,W), g0=dot(n,o0), g1=dot(n,c), g2=dot(n,e), h0=dot(a,b), h1=dot(a,W), i0=dot(a,o0), i1=dot(a,c), i2=dot(a,e); /* (b0+b1 s) r + g(s) = 0,  l r^2 + (h0+h1 s) r + i(s) = 0 */
    float w0=b0*b0,w1=2.*b0*b1,w2=b1*b1, m0=h0*b0,m1=h0*b1+h1*b0,m2=h1*b1; k[0]=l*g0*g0-m0*g0+i0*w0; k[1]=2.*l*g0*g1-m0*g1-m1*g0+i0*w1+i1*w0; k[2]=l*(g1*g1+2.*g0*g2)-m0*g2-m1*g1-m2*g0+i0*w2+i1*w1+i2*w0; k[3]=2.*l*g1*g2-m1*g2-m2*g1+i1*w2+i2*w1; k[4]=l*g2*g2-m2*g2+i2*w2;
    float mx=max(max(abs(k[0]),abs(k[1])),max(abs(k[2]),max(abs(k[3]),abs(k[4])))); if(mx>0.) for(int i=0;i<5;i++) k[i]/=mx; vec4 s; int m=roots(s,1e-5); for(int i=0;i<m;i++){ float v=s[i], z=b0+b1*v, h=h0+h1*v, q=i0+(i1+i2*v)*v, e=h*h-4.*l*q; vec2 r=vec2(-(g0+(g1+g2*v)*v)/z); if(abs(z)<.05*(abs(b0)+abs(b1)+length(b))&&e>=0.){ e=sqrt(e); float y=-.5*(h>0.?h+e:h-e); r=vec2(y/l,q/y); } /* near the pole of the first equation: both solutions of the second */
      for(int j2=0;j2<2;j2++){ if(j2==1&&r.y==r.x) break; float x=clamp(r[j2],-.2,1.2); if(!(x==x)) continue; float y=v*l1-w; vec2 p=sw?vec2(x,y):vec2(y,x); bool ok=false; for(int j=0;j<6&&!ok;j++) ok=step1(p); if(ok) take(p); } } }
  if(best<-1e29) discard; vec2 p=bu; vec3 N=normalize(cross(Pu+2.*Uu*p.x+Uv*p.y,Pv+2.*Vv*p.y+Uv*p.x)); if(dot(N,D)>0.) N=-N; setDepth(wp+D*best);
#ifdef PAINT\n  o=paint(wp+D*best,N,col,px); return;
#endif
  o=vec4(lit(col.rgb,N,D),col.a); }";
// All quadratic terms along one direction n, as in any spline of heights over a plane: S = A + Pu u + Pv v + n q(u,v). In the coordinates Pu, Pv, n of the patch u and v grow evenly along the ray,
// so height = q(u,v) is one quadratic equation for the distance. M: into these coordinates; q = k.x u^2 + k.y v^2 + k.z u v.
const PV: &str = "layout(location=0) in vec4 a; layout(location=1) in vec4 b; layout(location=2) in vec4 c; layout(location=3) in vec4 ab; layout(location=4) in vec4 bc; layout(location=5) in vec4 ca; out vec3 wp; flat out vec3 A,k,NL; flat out mat3 M; flat out vec4 col;
void main(){ A=a.xyz; col=unpack(floatBitsToUint(a.w)); vec3 u=2.*(ab.xyz-A), v=2.*(ca.xyz-A), uu=A-2.*ab.xyz+b.xyz, vv=A-2.*ca.xyz+c.xyz, uv=2.*(A+bc.xyz-ab.xyz-ca.xyz), n=vec3(b.w,c.w,ab.w); k=vec3(dot(uu,n),dot(vv,n),dot(uv,n)); M=inverse(mat3(u,v,n)); NL=n;
  vec3 h=vec3(0,k.x,k.y); float lo=0., hi=0.; for(int i=1;i<6;i++){ float z=i==1?k.x:i==2?k.y:i==5?.5*k.z:0.; lo=min(lo,z); hi=max(hi,z); } /* heights of the control points above the tangent plane at A */ float g=1e-3*max(length(u),length(v)); int l=int[24](0,2,1,3,4,5,0,1,4,0,4,3,1,2,5,1,5,4,2,0,3,2,3,5)[gl_VertexID], j=l%3; vec2 q=vec2(j==1?1.003:-.001,j==2?1.003:-.001); if(dot(cross(u,v),n)<0.) l=(l+3)%6;
  wp=A+u*q.x+v*q.y+n*(l<3?lo-g:hi+g); vec3 F=vec3(dot(Fwd,u),dot(Fwd,v),dot(Fwd,n)); gl_Position=place(wp,A,min(min(F.x,F.y)*1.003,0.)-.001*(abs(F.x)+abs(F.y))+min(F.z*(lo-g),F.z*(hi+g))); }";
const PF: &str = "in vec3 wp; flat in vec3 A,k,NL; flat in mat3 M; flat in vec4 col; uniform float Pd; out vec4 o;
/* shift: how far the ray may be off, see Er above. A hit moves by that much, and along the ray by shift * |G| / |G.D|, where G is the gradient. */
void main(){ hidden(); float dist=length(wp-Eye), shift=Vp.w*(Vp.z>.5?dist*Pd:1.)/256.+5e-7*length(wp-A), row=length(vec3(M[0].x,M[1].x,M[2].x))+length(vec3(M[0].y,M[1].y,M[2].y)); vec3 D=dirTo(wp), p=M*(wp-A), g=M*D; float a=k.x*g.x*g.x+k.y*g.y*g.y+k.z*g.x*g.y, b=.5*(2.*(k.x*p.x*g.x+k.y*p.y*g.y)+k.z*(p.x*g.y+p.y*g.x)-g.z), c=k.x*p.x*p.x+k.y*p.y*p.y+k.z*p.x*p.y-p.z, d=b*b-a*c; if(d<0.) discard;
  d=sqrt(d); float q=-(b>0.?b+d:b-d), was=was(), lim=Vp.z>.5?-dist:-1e29; vec2 t=vec2(q/a,c/q); if(!(t.x<t.y)) t=t.yx; for(int i=0;i<2;i++){ float s=t[i]; vec2 h=p.xy+g.xy*s; vec3 G=vec3(-(2.*k.x*h.x+k.z*h.y),-(2.*k.y*h.y+k.z*h.x),1.)*M; float m=min(1e-5+shift*(row+length(g.xy)*length(G)/abs(dot(G,D))),1e-2); if(s<=0.&&s>lim&&min(h.x,h.y)>-m&&h.x+h.y<1.+m&&(was<0.||zof(wp+D*s)>was)){ vec3 N=normalize(G); if(dot(N,D)>0.) N=-N; setDepth(wp+D*s);
#ifdef PAINT
  o=paint(wp+D*s,N,col,Vp.w*(Vp.z>.5?dist*Pd:1.)); return;
#endif
  o=vec4(lit(col.rgb,N,D),col.a); return; } } discard; }";
/// Many patches in one draw call. Colours with alpha < 255 need `Layers`.
pub struct Patches { gl: Rc<Gl>, plane: Shader, sh: Shader, buf: [VBuf; 2], stage: [Vec<Patch>; 2], /** numbers for the painter, `U[8]` there */ pub u: [[f32; 4]; 8], paint: bool }
impl Patches {
    pub fn new(gl: &Rc<Gl>) -> Patches { Self::with(gl, "") }
    /// Lets a piece of GLSL colour and light the surface: `vec4 paint(vec3 p, vec3 n, vec4 c, float px)` gets the point, the normal towards the eye, the colour of the patch and the size of a pixel there. It may use `Eye`, `Sun`, `U[8]` (from `u`). Without `Layers` the alpha of the patches is free, e.g. for the number of a material.
    pub fn painted(gl: &Rc<Gl>, paint: &str) -> Patches { Self::with(gl, &format!("uniform vec4 U[8];\n#define PAINT\n#line 1\n{paint}\n")) }
    fn with(gl: &Rc<Gl>, paint: &str) -> Patches { let buf = || VBuf::new(gl, &[Attr::F(4); 6], true); Patches { gl: gl.clone(), plane: Shader::new(gl, &format!("{COM}{PV}"), &format!("{COM}{LAYER}{ZOUT}{paint}{PF}")), sh: Shader::new(gl, &format!("{COM}{V}"), &format!("{COM}{LAYER}{ZOUT}{paint}{ROOTS}{F}")), buf: [buf(), buf()], stage: [vec![], vec![]], u: [[0.; 4]; 8], paint: !paint.is_empty() } }
    pub fn set(&mut self, p: &[Patch]) { for s in &mut self.stage { s.clear(); } for &p in p { match p.plane() { Some(q) => self.stage[0].push(q), None => self.stage[1].push(p) } } for (b, s) in self.buf.iter_mut().zip(&self.stage) { b.upload(s); } }
    /// How many of them are drawn by the fast solver.
    pub fn heights(&self) -> usize { self.stage[0].len() }
    pub fn draw(&self, cam: &Camera) { self.gl.state(true, true, Blend::Off, true); if self.buf[0].n > 0 { cam.set(&self.gl, &self.plane); self.set_paint(&self.plane, cam); self.buf[0].solids(24); } if self.buf[1].n > 0 { cam.set(&self.gl, &self.sh); self.set_paint(&self.sh, cam); self.buf[1].solids(24); } }
    fn set_paint(&self, s: &Shader, cam: &Camera) { s.f("Pd", 1. / cam.dist()); if self.paint { s.v4s("U", &self.u); } }
}
