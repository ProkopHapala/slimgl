//! Things too expensive to draw in every frame, or too many: drawn once into small pictures with depth from all directions, then shown from those. Thousands of copies in one draw call.
use crate::{gpu::*, math::*, view3d::*};
use std::rc::Rc;

// Directions are the corners of a grid on an octahedron unfolded into a square. The one towards the eye lies between three corners. Each copy is a square facing the eye.
const V: &str = "uniform sampler2D I; uniform vec4 Ball; uniform float N,S0,Pe; out vec3 wp; flat out vec4 Ce; flat out mat3 A0,A1,A2; flat out ivec2 T0,T1,T2; flat out vec3 W; flat out float Sz;
vec3 rot(vec4 q,vec3 v){ return v+2.*cross(q.xyz,cross(q.xyz,v)+q.w*v); }
mat3 side(vec2 c,vec4 q){ vec2 u=c/(N-1.)*2.-1.; vec3 z=vec3(u,1.-abs(u.x)-abs(u.y)); if(z.z<0.) z.xy=(1.-abs(z.yx))*vec2(z.x<0.?-1.:1.,z.y<0.?-1.:1.); z=normalize(z); vec3 x=normalize(cross(abs(z.z)<.95?vec3(0,0,1):vec3(0,1,0),z)); return mat3(rot(q,x),rot(q,cross(z,x)),rot(q,z)); }
void main(){ int j=gl_InstanceID*2; vec4 a=texelFetch(I,ivec2(j&1023,j>>10),0), q=texelFetch(I,ivec2((j&1023)+1,j>>10),0); Ce=vec4(a.xyz+rot(q,Ball.xyz)*a.w,Ball.w*a.w);
  float r=Ce.w, l=length(Eye-Ce.xyz), px=Vp.w*(Vp.z>.5?l*Pe:1.); /* size of a pixel there */ vec3 z=Vp.z>.5?(Eye-Ce.xyz)/l:-Fwd, x=normalize(cross(abs(dot(z,Up))<.99?Up:Rt,z)), y=cross(z,x);
  vec2 k=vec2(gl_VertexID&1,gl_VertexID>>1)*2.-1.; float b=Vp.z>.5?r/sqrt(max(1.-r*r/(l*l),.01)):r; wp=Ce.xyz+(x*k.x+y*k.y)*b*1.01;
  vec3 d=rot(vec4(-q.xyz,q.w),z); d/=abs(d.x)+abs(d.y)+abs(d.z); vec2 u=d.z>=0.?d.xy:(1.-abs(d.yx))*vec2(d.x<0.?-1.:1.,d.y<0.?-1.:1.); u=(u+1.)*.5*(N-1.); vec2 i=clamp(floor(u),0.,N-2.), f=u-i, c0,c1=i+vec2(1,0),c2=i+vec2(0,1);
  if(f.x+f.y<1.){ c0=i; W=vec3(1.-f.x-f.y,f.x,f.y); } else { c0=i+1.; W=vec3(f.x+f.y-1.,1.-f.y,1.-f.x); }
  A0=side(c0,q); A1=side(c1,q); A2=side(c2,q); float lv=clamp(floor(log2(S0*px/(2.*r))),0.,3.); Sz=S0*exp2(-lv); ivec2 o=lv<.5?ivec2(0):ivec2(N*S0,N*S0*(1.-exp2(1.-lv))); T0=o+ivec2(c0*Sz); T1=o+ivec2(c1*Sz); T2=o+ivec2(c2*Sz);
  gl_Position=place(wp,Ce.xyz,-r); }";
// Heights in a picture run from 1 (towards its viewer) to -1. The ray crosses it texel by texel. In front of a texel and then below its height: hit (know = 1). Already behind when entering, by more than a steep slope explains: it passes behind an edge, where this picture knows nothing (know = 2).
const F: &str = "in vec3 wp; flat in vec4 Ce; flat in mat3 A0,A1,A2; flat in ivec2 T0,T1,T2; flat in vec3 W; flat in float Sz; uniform sampler2D C,Z; out vec4 o; vec3 Q,D; float Ta,Tb;
vec3 look(mat3 A,ivec2 T,out float t,out int know,out float gap){ gap=1e9; vec3 q=Q*A, d=D*A; vec2 k=d.xy/d.z; float w=q.z+d.z*Ta, we=q.z+d.z*Tb, len=length(k)*(w-we)*.5*Sz, cnt=ceil(len*1.01+.01), m=(w-we)/cnt, p=-9., fw=0.; int n=int(min(cnt,512.)); know=0; bool back=false; ivec2 fi;
  for(int i=0;i<n;i++,w-=m){ vec2 u=q.xy+(w-.5*m-q.z)*k; ivec2 x=ivec2(floor((u+1.)*.5*Sz)); float h=-9.; if(all(greaterThanEqual(x,ivec2(0)))&&all(lessThan(x,ivec2(Sz)))){ float z=texelFetch(Z,T+x,0).r; if(z<1.) h=2.-4.*z; }
    if(h>w-m){ if(h<=w||(!back&&p>-5.&&h-p<8./Sz+m)){ t=(min(h,w)-q.z)/d.z; know=1; return texelFetch(C,T+x,0).rgb; } if(!back&&h-w<gap){ gap=h-w; fi=x; fw=w; } back=true; know=2; } else back=false; p=h; }
  t=(fw-q.z)/d.z; return know==2?texelFetch(C,T+fi,0).rgb:vec3(0); }
void main(){ hidden(); Q=(wp-Ce.xyz)/Ce.w; D=dirTo(wp); float b=dot(Q,D), h=b*b-dot(Q,Q)+1.; if(h<0.) discard; h=sqrt(h)*1.001; Ta=-b-h; Tb=-b+h; vec3 t, e, c[3]; ivec3 k; c[0]=look(A0,T0,t.x,k.x,e.x); c[1]=look(A1,T1,t.y,k.y,e.y); c[2]=look(A2,T2,t.z,k.z,e.z); float em=min(e.x,min(e.y,e.z));
  /* the nearest sure hit wins, unless pictures of more weight looked through that place (outlines would grow by a pixel); those that agree are mixed. No sure hit: if one picture saw that nothing is here, nothing is; else it is most likely a surface too steep for the pictures: take the edge that the ray passes most closely */
  vec4 s=vec4(0); float a=0.; for(int r=0;r<3;r++){ float near=1e9, no=0.; for(int i=0;i<3;i++) if(k[i]==1) near=min(near,t[i]); if(near>1e8&&(k.x==0||k.y==0||k.z==0)) discard; s=vec4(0); a=0.;
    for(int i=0;i<3;i++){ float g=W[i]+1e-3; if(near>1e8?k[i]==2&&e[i]==em:k[i]==1&&t[i]<near+12./Sz){ s+=vec4(c[i],1)*g; a+=g*t[i]; } else if(k[i]<2) no+=g; } if(near>1e8||no<=s.w) break; for(int i=0;i<3;i++) if(k[i]==1&&t[i]<near+12./Sz) k[i]=3; }
  o=vec4(s.rgb/s.w,1); setDepth(Ce.xyz+Ce.w*(Q+D*a/s.w)); }";

/// One thing inside a ball, seen from `n` x `n` directions, `size` pixels each, and again at 1/2, 1/4, 1/8 of the size for copies further away. Solid things only.
pub struct Far { gl: Rc<Gl>, sh: Shader, none: Empty, pic: Target, ball: [f32; 4], size: i32, n: i32, /** as in `Camera`, before `render`; then copies must not be turned, because the light is in the pictures */ pub sun: Option<V3> }
impl Far {
    /// `n` = 9: pictures about 22 degrees apart; `size`: as large as the largest copy on the screen. Needs 12 n^2 size^2 bytes.
    #[track_caller] pub fn new(gl: &Rc<Gl>, center: V3, radius: f32, size: i32, n: i32) -> Far { assert!(radius > 0. && size >= 16 && size % 8 == 0 && n >= 3 && n % 2 == 1, "Far: radius {radius}, size {size} (a multiple of 8), n {n} (odd, from 3)"); let mut m = 0; unsafe { gl.glGetIntegerv(0x0D33, &mut m) }; assert!(n * size * 3 / 2 <= m, "Far: {n} pictures of {size} side by side, 1.5 times, do not fit into a {m} wide texture");
        Far { gl: gl.clone(), sh: Shader::new(gl, &format!("{COM}{V}"), &format!("{COM}{LAYER}{ZOUT}{F}")), none: Empty::new(gl), pic: Target::new(gl, n * size * 3 / 2, n * size, true), ball: [center[0], center[1], center[2], radius], size, n, sun: None } }
    /// Draw all pictures: `f` draws the thing with the camera it gets, 4 n^2 times. Again whenever the thing changes.
    pub fn render(&self, mut f: impl FnMut(&Camera)) { let old = self.gl.current_fbo(); self.pic.bind(); self.gl.clear(0xFF000000); let mut c = Camera::new(); c.sun = self.sun; c.center = xyz(self.ball); c.target = c.center; c.radius = self.ball[3]; c.zoom = c.radius;
        for l in 0..4 { let s = self.size >> l; let o = if l == 0 { [0, 0] } else { [self.n * self.size, self.n * (self.size - (self.size >> (l - 1)))] }; for j in 0..self.n { for i in 0..self.n { let [x, y] = [i, j].map(|k| k as f32 / (self.n - 1) as f32 * 2. - 1.); let z = 1. - x.abs() - y.abs(); let sg = |v: f32| if v < 0. { -1. } else { 1. }; let d = unit(if z < 0. { [(1. - y.abs()) * sg(x), (1. - x.abs()) * sg(y), z] } else { [x, y, z] });
            c.look(d, if d[2].abs() < 0.95 { [0., 0., 1.] } else { [0., 1., 0.] }); c.viewport([o[0] + i * s, self.pic.h - o[1] - (j + 1) * s, s, s]); f(&c); } } } self.gl.bind_fbo(old.0, old.1, old.2); }
    /// Copies as for `Mesh::draw_many`: two entries each, position + scale and rotation.
    #[track_caller] pub fn draw(&self, cam: &Camera, poses: &Array4) { assert!(poses.n % 2 == 0, "Far::draw: {} entries, need two for each copy", poses.n); self.gl.state(true, true, Blend::Off, false); poses.tex.bind(0); self.pic.color.bind(1); self.pic.depth.as_ref().unwrap().bind(2); cam.set(&self.gl, &self.sh); self.sh.i("I", 0).i("C", 1).i("Z", 2).v4("Ball", self.ball).f("N", self.n as f32).f("S0", self.size as f32).f("Pe", 1. / cam.dist()); self.none.strips(4, poses.n / 2); }
}
