//! Smooth solids drawn exactly, without triangles: every quadric (ellipsoid, cylinder, cone, paraboloid, hyperboloid, saddle) and many quartics (torus, drop, rounded box).
//! One box per solid; the fragment shader finds the root of a polynomial along the ray. After `rayQuadric` in `SimpleSimulationEngine/cpp/common/geometry/geom3D.h`, whose general form was left open there.
use crate::{gpu::*, math::*, view3d::*};
use std::rc::Rc;

/// Implicit shape inside the cube -1..1: solid where f(p) = (w0 x^2 + w1 y^2 + w2 z^2 + w3)^2 + a.p^4 + c.p^3 + b.p^2 + l.p + d < 0.
/// General enough because the cube can be stretched, turned and sheared: every quadric is then a diagonal form.
#[derive(Clone, Copy, PartialEq, Debug)] pub struct Form { pub w: [f32; 4], pub a: V3, pub c: V3, pub b: V3, pub l: V3, pub d: f32, /** a thin shell instead of a solid cut flat by the cube */ pub open: bool }
const F0: Form = Form { w: [0.; 4], a: [0.; 3], c: [0.; 3], b: [0.; 3], l: [0.; 3], d: 0., open: false };
impl Form {
    pub const BALL: Form = Form { b: [1., 1., 1.], d: -1., ..F0 };
    /// Along z.
    pub const CYLINDER: Form = Form { b: [1., 1., 0.], d: -1., ..F0 };
    /// Dish: x^2 + y^2 = (z + 1)/2, bottom at z = -1. Solid; see `shell`.
    pub const PARABOLOID: Form = Form { b: [1., 1., 0.], l: [0., 0., -0.5], d: -0.5, ..F0 };
    /// Saddle z = x^2 - y^2, material below.
    pub const SADDLE: Form = Form { b: [-1., 1., 0.], l: [0., 0., 1.], ..F0 };
    /// x^4 + y^4 + z^4 = 1: a box with very round edges.
    pub const CUSHION: Form = Form { a: [1., 1., 1.], d: -1., ..F0 };
    /// Drop with the round end at z = -1 and a sharp tip at z = 1.
    pub const DROP: Form = Form { a: [0., 0., 1.], b: [27. / 16., 27. / 16., 0.], c: [0., 0., -2.], l: [0., 0., 2.], d: -1., ..F0 };
    /// Cone or its part: radius `r0` at z = -1 and `r1` at z = 1; the larger should be 1.
    pub fn cone(r0: f32, r1: f32) -> Form { let (m, k) = ((r0 + r1) * 0.5, (r1 - r0) * 0.5); Form { b: [1., 1., -k * k], l: [0., 0., -2. * m * k], d: -m * m, ..F0 } }
    /// Waist: radius 1 at both ends and `r` in the middle (hyperboloid of one sheet), e.g. a nozzle throat or cooling tower.
    pub fn waist(r: f32) -> Form { Form { b: [1., 1., r * r - 1.], d: -r * r, ..F0 } }
    /// Only the surface, visible from both sides: tubes, dishes, nozzles.
    pub fn shell(self) -> Form { Form { open: true, ..self } }
    pub fn eval(&self, p: V3) -> f32 { let q = p.map(|x| x * x); let s = self.w[0] * q[0] + self.w[1] * q[1] + self.w[2] * q[2] + self.w[3]; s * s + (0..3).map(|k| (((self.a[k] * p[k] + self.c[k]) * p[k] + self.b[k]) * p[k] + self.l[k]) * p[k]).sum::<f32>() + self.d }
}
/// One solid: `form` in the parallelepiped with centre `o` and half axes `x`, `y`, `z` (world vectors).
#[repr(C)] #[derive(Clone, Copy, Debug)] pub struct Solid { o: V3, color: u32, x: V3, d: f32, y: V3, kind: f32, z: V3, _0: f32, w: [f32; 4], a: [f32; 4], c: [f32; 4], b: [f32; 4], l: [f32; 4] }
unsafe impl Pod for Solid {}
impl Solid {
    #[track_caller] pub fn new(f: Form, o: V3, [x, y, z]: [V3; 3], color: u32) -> Solid { let v = dot(cross(x, y), z); assert!(v.abs() > 1e-6 * norm(x) * norm(y) * norm(z), "Solid: flat box, half axes {x:?} {y:?} {z:?}"); let e = |v: V3| [v[0], v[1], v[2], 0.]; let quartic = f.w != [0.; 4] || f.a != [0.; 3] || f.c != [0.; 3]; Solid { o, color, x, d: f.d, y, kind: f.open as i32 as f32 + 2. * quartic as i32 as f32, z, _0: 0., w: f.w, a: e(f.a), c: e(f.c), b: e(f.b), l: e(f.l) } }
    /// `f` with its z axis from `a` to `b` and the radius `r` across.
    #[track_caller] pub fn along(f: Form, a: V3, b: V3, r: f32, color: u32) -> Solid { let z = mul(sub(b, a), 0.5); let [x, y] = across(unit(z)); Solid::new(f, mul(add(a, b), 0.5), [mul(x, r), mul(y, r), z], color) }
    pub fn ellipsoid(o: V3, axes: [V3; 3], c: u32) -> Solid { Solid::new(Form::BALL, o, axes, c) }
    /// Moved, turned, scaled, even skewed by an affine matrix, e.g. of a `scene::Node`. Exact.
    pub fn moved(mut self, m: &M4) -> Solid { self.o = mpoint(m, self.o); [self.x, self.y, self.z] = [self.x, self.y, self.z].map(|v| mdir(m, v)); self }
    pub fn color(&self) -> u32 { self.color }
    pub fn painted(self, color: u32) -> Solid { Solid { color, ..self } }
    /// Distance along a ray to the surface, for picking with the mouse; the same polynomial as in the shader.
    pub fn hit(&self, ro: V3, rd: V3) -> Option<f32> { let m = minv(&[self.x[0], self.x[1], self.x[2], 0., self.y[0], self.y[1], self.y[2], 0., self.z[0], self.z[1], self.z[2], 0., self.o[0], self.o[1], self.o[2], 1.]); let (p, e) = (mpoint(&m, ro), mdir(&m, rd)); let (mut a, mut b) = (0f32, f32::INFINITY); for k in 0..3 { let (u, v) = ((-1. - p[k]) / e[k], (1. - p[k]) / e[k]); a = a.max(u.min(v)); b = b.min(u.max(v)); } if a >= b { return None; }
        let (mut k, mut w) = ([0f64; 5], [self.w[3] as f64, 0., 0.]); k[0] = self.d as f64; for i in 0..3 { let (o, d) = ((p[i] + e[i] * a) as f64, (e[i] * (b - a)) as f64); let q = [self.l[i], self.b[i], self.c[i], self.a[i]].map(|x| x as f64); for (c, n) in q.into_iter().zip(1..) { let mut z = c; for j in 0..=n { k[j] += z * o.powi((n - j) as i32) * d.powi(j as i32); z = z * (n - j) as f64 / (j + 1) as f64; } } let s = self.w[i] as f64; w[0] += s * o * o; w[1] += 2. * s * o * d; w[2] += s * d * d; }
        for i in 0..3 { for j in 0..3 { k[i + j] += w[i] * w[j]; } } if k[0] <= 0. && self.kind as i32 & 1 == 0 { return Some(a); } roots(&k).first().map(|&s| a + (b - a) * s as f32) }
    /// Ring around the axis `n`, main radius `big`, tube radius `r` < `big`.
    #[track_caller] pub fn torus(o: V3, n: V3, big: f32, r: f32, c: u32) -> Solid { assert!(r > 0. && r <= big, "Solid::torus: tube {r}, main radius {big}"); let n = unit(n); let [x, y] = across(n); let (e, k) = (big + r, 1. / (big * big)); let (s, t) = (e * e * k, r * r * k); // in units of `big`
        Solid::new(Form { w: [s, s, t, 1. - t], b: [-4. * s, -4. * s, 0.], ..F0 }, o, [mul(x, e), mul(y, e), mul(n, r)], c) }
}

/// Places in 0..1 where a polynomial (k[0] + k[1] s + ..) changes sign, in order: between two extremes there is at most one, found by halving.
fn roots(k: &[f64]) -> Vec<f64> { if k.len() < 2 { return vec![]; } let f = |s: f64| k.iter().rev().fold(0., |a, c| a * s + c); let d: Vec<f64> = (1..k.len()).map(|i| k[i] * i as f64).collect(); let mut e = roots(&d); e.push(1.); let (mut a, mut r) = (0., vec![]); for b in e { let up = f(b) > 0.; if (f(a) > 0.) != up { let (mut l, mut h) = (a, b); for _ in 0..50 { let m = 0.5 * (l + h); if (f(m) > 0.) == up { h = m } else { l = m } } r.push(0.5 * (l + h)); } a = b; } r }

const V: &str = "layout(location=0) in vec4 o; layout(location=1) in vec4 x; layout(location=2) in vec4 y; layout(location=3) in vec4 z; layout(location=4) in vec4 w; layout(location=5) in vec4 a; layout(location=6) in vec4 c; layout(location=7) in vec4 b; layout(location=8) in vec4 l;
out vec3 wp; flat out vec4 col; flat out mat3 M; flat out vec3 O; flat out vec4 fw,fa,fc,fb,fl; flat out int kind;
void main(){ int k=1<<gl_VertexID; vec3 q=vec3((0x287a&k)!=0,(0x02af&k)!=0,(0x31e3&k)!=0)*2.-1.; mat3 A=mat3(x.xyz,y.xyz,z.xyz); if(determinant(A)<0.) q.x=-q.x; wp=o.xyz+A*q; M=inverse(A); O=o.xyz; col=unpack(floatBitsToUint(o.w)); fw=w; fa=a; fc=c; fb=b; fl=vec4(l.xyz,x.w); kind=int(y.w); gl_Position=place(wp,o.xyz,-abs(dot(Fwd,x.xyz))-abs(dot(Fwd,y.xyz))-abs(dot(Fwd,z.xyz))); }";
/// Roots in 0..1 of k[0] + k[1] s + .. + k[4] s^4, in order: each lies between two extremes, those between the roots of the second derivative.
pub(crate) const ROOTS: &str = "float k[5];
float f4(float s){ return (((k[4]*s+k[3])*s+k[2])*s+k[1])*s+k[0]; } float f3(float s){ return ((4.*k[4]*s+3.*k[3])*s+2.*k[2])*s+k[1]; } float f2(float s){ return (12.*k[4]*s+6.*k[3])*s+2.*k[2]; }
float cubic(float a,float b){ float s=.5*(a+b), up=f3(b)>0.?1.:-1.; if(f3(a)*up>0.) return b; for(int i=0;i<30;i++){ float v=f3(s), l=s; if(v*up>0.) b=s; else a=s; s-=v/f2(s); if(!(s>a&&s<b)) s=.5*(a+b); if(abs(s-l)<1e-6) break; } return s; }
float quartic(float a,float b){ float s=.5*(a+b), up=f4(b)>0.?1.:-1.; for(int i=0;i<30;i++){ float v=f4(s), l=s; if(v*up>0.) b=s; else a=s; s-=v/f3(s); if(!(s>a&&s<b)) s=.5*(a+b); if(abs(s-l)<1e-6) break; } return s; }
int roots(out vec4 r,float touch){ /* touch>0: also places where f only comes this close to 0, two roots that rounding may hide; the caller must verify them */  float A=12.*k[4], B=3.*k[3], C=2.*k[2], D=B*B-A*C, r1=1., r2=1.; r=vec4(0); if(D>0.){ float q=sqrt(D), h=B>0.?-(B+q):q-B; r1=clamp(h/A,0.,1.); r2=clamp(C/h,0.,1.); if(!(r1==r1)) r1=1.; if(!(r2==r2)) r2=1.; if(r1>r2){ q=r1; r1=r2; r2=q; } }
  int n=0; float x0=0., v0=k[0]; for(int i=0;i<4;i++){ float x1=1.; if(i<3){ float lo=i==0?0.:i==1?r1:r2, hi=i==0?r1:i==1?r2:1.; if(hi<=lo) continue; x1=cubic(lo,hi); if(x1<=x0) continue; } float v1=f4(x1); if(v0>0.!=v1>0.) r[n++]=quartic(x0,x1); else if(i<3&&n<4&&abs(v1)<touch) r[n++]=x1; x0=x1; v0=v1; } return n; }\n";
// f along the ray is a polynomial of degree 4 in s, 0 at the entry of the cube and 1 at the exit. Its first root is found between the roots of its derivative,
// those between the roots of the second derivative (after C. Yuksel, High-Performance Polynomial Root Finding): no special cases, exact enough in 32 bits.
const F: &str = "in vec3 wp; flat in vec4 col; flat in mat3 M; flat in vec3 O; flat in vec4 fw,fa,fc,fb,fl; flat in int kind; out vec4 o; float T,Was; vec3 D3; bool take(float s){ return Was<0.||zof(wp+D3*(T*(1.-s)))>Was; } /* behind the previous layer? */
void main(){ hidden(); vec3 d=dirTo(wp), e=M*(wp-O), g=M*d, a=(-1.-e)/g, b=(1.-e)/g, m=min(a,b); float t=max(max(m.x,m.y),m.z); vec3 n=t==m.x?vec3(-sign(g.x),0,0):t==m.y?vec3(0,-sign(g.y),0):vec3(0,0,-sign(g.z)); if(Vp.z>.5) t=max(t,-length(wp-Eye)); if(t>=0.) discard;
  vec3 p=e+g*t, q=-g*t; bool open=(kind&1)!=0; /* p + q s */
  k[0]=dot(((fa.xyz*p+fc.xyz)*p+fb.xyz)*p+fl.xyz,p)+fl.w; k[1]=dot(((4.*fa.xyz*p+3.*fc.xyz)*p+2.*fb.xyz)*p+fl.xyz,q); k[2]=dot((6.*fa.xyz*p+3.*fc.xyz)*p+fb.xyz,q*q); k[3]=dot(4.*fa.xyz*p+fc.xyz,q*q*q); k[4]=dot(fa.xyz,q*q*q*q);
  float w0=dot(fw.xyz,p*p)+fw.w, w1=2.*dot(fw.xyz,p*q), w2=dot(fw.xyz,q*q); k[0]+=w0*w0; k[1]+=2.*w0*w1; k[2]+=w1*w1+2.*w0*w2; k[3]+=2.*w1*w2; k[4]+=w2*w2;
  T=t; D3=d; Was=was(); float s=0.; bool in0=k[0]<=0.&&!open, cut=in0&&take(0.);
  if(!cut){ s=2.; if(kind<2){ float A=k[2], B=.5*k[1], D=B*B-A*k[0]; if(D<0.&&!in0) discard; float r=sqrt(max(D,0.)), h=B>0.?-(B+r):r-B, s1=h/A, s2=k[0]/h; if(s1>s2){ r=s1; s1=s2; s2=r; } if(D<0.) s1=s2=2.; s=s1>=0.&&s1<=1.&&take(s1)?s1:s2>=0.&&s2<=1.&&take(s2)?s2:2.; }
    else { float A=12.*k[4], B=3.*k[3], C=2.*k[2], D=B*B-A*C, r1=1., r2=1.; if(D>0.){ float r=sqrt(D), h=B>0.?-(B+r):r-B; r1=clamp(h/A,0.,1.); r2=clamp(C/h,0.,1.); if(!(r1==r1)) r1=1.; if(!(r2==r2)) r2=1.; if(r1>r2){ r=r1; r1=r2; r2=r; } }
      float x0=0., v0=k[0]; for(int i=0;i<4;i++){ float x1=1.; if(i<3){ float lo=i==0?0.:i==1?r1:r2, hi=i==0?r1:i==1?r2:1.; if(hi<=lo) continue; x1=cubic(lo,hi); if(x1<=x0) continue; } float v1=f4(x1); if(v0>0.!=v1>0.){ s=quartic(x0,x1); if(take(s)) break; s=2.; } x0=x1; v0=v1; } }
    if(!(s>=0.&&s<=1.)&&Was>=0.&&!open&&f4(1.)<=0.&&take(1.)){ s=1.; vec3 u=abs(e); n=u.x>u.y&&u.x>u.z?vec3(sign(e.x),0,0):u.y>u.z?vec3(0,sign(e.y),0):vec3(0,0,sign(e.z)); } /* leaving through a flat end */
    else { if(!(s>=0.&&s<=1.)) discard; vec3 z=p+q*s; n=4.*(dot(fw.xyz,z*z)+fw.w)*fw.xyz*z+((4.*fa.xyz*z+3.*fc.xyz)*z+2.*fb.xyz)*z+fl.xyz; } }
  n=normalize(n*M); if((open||Was>=0.)&&dot(n,d)>0.) n=-n; vec3 h=wp+d*(t*(1.-s)); setDepth(h); o=vec4(col.rgb*shade(n),col.a); }";

/// A list of solids, drawn in one call. Upload only when they change.
pub struct Solids { gl: Rc<Gl>, sh: Shader, buf: VBuf }
impl Solids {
    pub fn new(gl: &Rc<Gl>) -> Solids { Solids { gl: gl.clone(), sh: Shader::new(gl, &format!("{COM}{V}"), &format!("{COM}{LAYER}{ZOUT}{ROOTS}{F}")), buf: VBuf::new(gl, &[Attr::F(4); 9], true) } }
    pub fn set(&mut self, s: &[Solid]) { self.buf.upload(s) }
    /// Colours with alpha < 255 need `Layers`; without it everything is solid.
    pub fn draw(&self, cam: &Camera) { self.gl.state(true, true, Blend::Off, true); cam.set(&self.gl, &self.sh); self.buf.strips(14); }
}
