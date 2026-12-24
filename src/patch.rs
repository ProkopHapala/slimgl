//! Curved triangles (quadratic Bezier patches), met exactly by the ray in the fragment shader: only the six control points are uploaded, no mesh is built.
//! Most patches are nearly flat and met once: then Newton's method from the flat triangle does it in 2-3 steps. A patch that may be met more often (seen from the side, strongly bent) is solved by a polynomial of degree 4.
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
    pub fn painted(self, color: u32) -> Patch { Patch { color, ..self } }
    pub fn moved(self, m: &M4) -> Patch { let f = |p| mpoint(m, p); Patch { a: f(self.a), b: f(self.b), c: f(self.c), ab: f(self.ab), bc: f(self.bc), ca: f(self.ca), ..self } }
}
// A prism around all control points; `one` if the ray can meet the patch only once: all control normals (normals are again a quadratic Bezier function) on the same side of all rays.
const V: &str = "layout(location=0) in vec4 a; layout(location=1) in vec4 b; layout(location=2) in vec4 c; layout(location=3) in vec4 ab; layout(location=4) in vec4 bc; layout(location=5) in vec4 ca; out vec3 wp; flat out vec3 A,Pu,Pv,Uu,Vv,Uv; flat out vec4 col; flat out int one;
void main(){ vec3 p[6]=vec3[6](a.xyz,b.xyz,c.xyz,ab.xyz,bc.xyz,ca.xyz), e=b.xyz-a.xyz, f=c.xyz-a.xyz, n=normalize(cross(e,f)); mat3 M=inverse(mat3(e,f,n)); vec3 lo=vec3(0), hi=vec3(0,0,1); for(int i=1;i<6;i++){ vec3 q=M*(p[i]-p[0]); lo=min(lo,q); hi=vec3(hi.xy,max(hi.z,q.x+q.y)); hi.x=max(hi.x,q.z); }
  float g=1e-3*max(length(e),length(f)); lo-=vec3(.001,.001,g); hi+=vec3(g,0,.001); int k=int[24](0,2,1,3,4,5,0,1,4,0,4,3,1,2,5,1,5,4,2,0,3,2,3,5)[gl_VertexID], j=k%3; vec3 q=vec3(j==1?hi.z-lo.y:lo.x,j==2?hi.z-lo.x:lo.y,k<3?lo.z:hi.x); wp=a.xyz+e*q.x+f*q.y+n*q.z;
  A=a.xyz; Pu=2.*(ab.xyz-A); Pv=2.*(ca.xyz-A); Uu=A-2.*ab.xyz+b.xyz; Vv=A-2.*ca.xyz+c.xyz; Uv=2.*(A+bc.xyz-ab.xyz-ca.xyz); col=unpack(floatBitsToUint(a.w));
  vec3 u0=Pu,u1=Pu+2.*Uu,u2=Pu+Uv,v0=Pv,v1=Pv+Uv,v2=Pv+2.*Vv; vec3 N[6]=vec3[6](cross(u0,v0),cross(u1,v1),cross(u2,v2),.5*(cross(u0,v1)+cross(u1,v0)),.5*(cross(u1,v2)+cross(u2,v1)),.5*(cross(u2,v0)+cross(u0,v2)));
  float x=1e30,y=-1e30; for(int i=0;i<6;i++) for(int l=0;l<6;l++){ vec3 d=dirTo(p[l]); float s=dot(N[i],d)/max(length(N[i]),1e-30); x=min(x,s); y=max(y,s); } one=x>.05||y<-.05?1:0; gl_Position=VP*vec4(wp,1); }";
const F: &str = "in vec3 wp; flat in vec3 A,Pu,Pv,Uu,Vv,Uv; flat in vec4 col; flat in int one; uniform float Pd; out vec4 o; vec2 c0,cu,cv,uu,vv,uv; vec3 D; float Lim,Was,Tol,Shift,Er,best=-1e30; vec2 bu;
vec2 f(vec2 p){ return c0+cu*p.x+cv*p.y+uu*p.x*p.x+vv*p.y*p.y+uv*p.x*p.y; } bool step1(inout vec2 p){ vec2 g=f(p), a=cu+2.*uu*p.x+uv*p.y, b=cv+2.*vv*p.y+uv*p.x; float d=a.x*b.y-a.y*b.x; if(d==0.) return false; Er=1e-5+Shift*(length(a)+length(b))/abs(d); p-=vec2(g.x*b.y-g.y*b.x,a.x*g.y-a.y*g.x)/d; return dot(g,g)<Tol; }
/* The GPU places corners of the prism to 1/256 pixel, so the rays of two neighbours differ by that much and both could refuse a point on their common edge. Er is this shift (and rounding) in u, v: large only when seen from the side. */
void take(vec2 p){ float m=min(Er,1e-2); if(!(p.x>-m&&p.y>-m&&p.x+p.y<1.+m)) return; vec3 q=A-wp+Pu*p.x+Pv*p.y+Uu*p.x*p.x+Vv*p.y*p.y+Uv*p.x*p.y; float t=dot(q,D); if(t>Lim&&t<=0.&&(best<-1e29||t<best)&&(Was<0.||zof(wp+D*t)>Was)){ best=t; bu=p; } }
void main(){ D=dirTo(wp); Was=was(); float dist=length(wp-Eye); Lim=Vp.z>.5?-dist:-1e29; float px=Vp.w*(Vp.z>.5?dist*Pd:1.); float len=length(A-wp)+length(Pu)+length(Pv); Tol=max(px*1e-3,5e-7*len); Shift=px/256.+5e-7*len; Tol*=Tol; /* seen from the side a small error here is a large one along the patch, and both neighbours would refuse the point */ vec3 x=normalize(cross(D,abs(D.z)<.7?vec3(0,0,1):vec3(1,0,0))), y=cross(D,x);
  #define T(v) vec2(dot(v,x),dot(v,y))
  c0=T(A-wp); cu=T(Pu); cv=T(Pv); uu=T(Uu); vv=T(Vv); uv=T(Uv); bool done=false;
  if(one==1){ vec2 a=cu+uu, b=cv+vv, p; float d=a.x*b.y-a.y*b.x; p=clamp(-vec2(c0.x*b.y-c0.y*b.x,a.x*c0.y-a.y*c0.x)/d,-.2,1.2); for(int i=0;i<8&&!done;i++) done=step1(p); if(done) take(p); }
  if(!done){ bool sw=dot(uu,uu)>dot(vv,vv); vec2 a=sw?uu:vv, e=sw?vv:uu, b=sw?cu:cv, c=sw?cv:cu; /* unknowns s, r: r^2 has the larger factor a; the combination of the equations without r^2 is linear in r */
    vec2 o0=c0-(c-e*1e-3)*1e-3, W=uv*1.002; b-=uv*1e-3; c=(c-2e-3*e)*1.002; e*=1.002*1.002; /* s in -.001..1.001, so that neighbours do not both miss a root on their common edge */
    float l=length(a); a=l>0.?a/l:vec2(1,0); vec2 n=vec2(-a.y,a.x); float b0=dot(n,b), b1=dot(n,W), g0=dot(n,o0), g1=dot(n,c), g2=dot(n,e), h0=dot(a,b), h1=dot(a,W), i0=dot(a,o0), i1=dot(a,c), i2=dot(a,e); /* (b0+b1 s) r + g(s) = 0,  l r^2 + (h0+h1 s) r + i(s) = 0 */
    float w0=b0*b0,w1=2.*b0*b1,w2=b1*b1, m0=h0*b0,m1=h0*b1+h1*b0,m2=h1*b1; k[0]=l*g0*g0-m0*g0+i0*w0; k[1]=2.*l*g0*g1-m0*g1-m1*g0+i0*w1+i1*w0; k[2]=l*(g1*g1+2.*g0*g2)-m0*g2-m1*g1-m2*g0+i0*w2+i1*w1+i2*w0; k[3]=2.*l*g1*g2-m1*g2-m2*g1+i1*w2+i2*w1; k[4]=l*g2*g2-m2*g2+i2*w2;
    float mx=max(max(abs(k[0]),abs(k[1])),max(abs(k[2]),max(abs(k[3]),abs(k[4])))); if(mx>0.) for(int i=0;i<5;i++) k[i]/=mx; vec4 s; int m=roots(s,1e-5); for(int i=0;i<m;i++){ float v=s[i], z=b0+b1*v, h=h0+h1*v, q=i0+(i1+i2*v)*v, e=h*h-4.*l*q; vec2 r=vec2(-(g0+(g1+g2*v)*v)/z); if(abs(z)<.05*(abs(b0)+abs(b1)+length(b))&&e>=0.){ e=sqrt(e); float y=-.5*(h>0.?h+e:h-e); r=vec2(y/l,q/y); } /* near the pole of the first equation: both solutions of the second */
      for(int w=0;w<2;w++){ if(w==1&&r.y==r.x) break; float x=clamp(r[w],-.2,1.2); if(!(x==x)) continue; float y=v*1.002-1e-3; vec2 p=sw?vec2(x,y):vec2(y,x); bool ok=false; for(int j=0;j<6&&!ok;j++) ok=step1(p); if(ok) take(p); } } }
  if(best<-1e29) discard; vec2 p=bu; vec3 N=normalize(cross(Pu+2.*Uu*p.x+Uv*p.y,Pv+2.*Vv*p.y+Uv*p.x)); if(dot(N,D)>0.) N=-N; setDepth(wp+D*best); o=vec4(col.rgb*shade(N),col.a); }";
/// Many patches in one draw call. Colours with alpha < 255 need `Layers`.
pub struct Patches { gl: Rc<Gl>, sh: Shader, buf: VBuf }
impl Patches {
    pub fn new(gl: &Rc<Gl>) -> Patches { Patches { gl: gl.clone(), sh: Shader::new(gl, &format!("{COM}{V}"), &format!("{COM}{LAYER}{ZOUT}{ROOTS}{F}")), buf: VBuf::new(gl, &[Attr::F(4); 6], true) } }
    pub fn set(&mut self, p: &[Patch]) { self.buf.upload(p) }
    pub fn draw(&self, cam: &Camera) { self.gl.state(true, true, Blend::Off, true); cam.set(&self.gl, &self.sh); self.sh.f("Pd", 1. / cam.dist()); self.buf.solids(24); }
}
