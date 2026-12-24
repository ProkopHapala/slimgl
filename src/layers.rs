//! Passes over a finished 3D picture: `Layers` = correct transparency of everything, whatever the order; `Edges` = smooth outlines of everything; `Steady` = no flicker while moving.
use crate::{gpu::*, math::*, view3d::Camera};
use std::rc::Rc;

const TOP: &str = "uniform sampler2D T; out vec4 o; void main(){ vec4 c=texelFetch(T,ivec2(gl_FragCoord.xy),0); o=vec4(c.rgb*c.a,c.a); }";
const PUT: &str = "uniform sampler2D T; out vec4 o; void main(){ o=texelFetch(T,ivec2(gl_FragCoord.xy),0); }";

/// Transparent things in the right order at every pixel, also where they cut through each other and inside one object: the nearest surface is drawn, then the
/// nearest behind it, and so on (depth peeling, Everitt 2001). Surfaces may be meshes, `Solids`, `March`, spheres, sticks or fields. Draw after everything solid.
/// Every layer draws everything again, so keep `n` small: 4 shows the front and back of two bodies; what lies deeper is left out.
pub struct Layers { gl: Rc<Gl>, a: [Target; 2], solid: Tex, sum: Target, top: Shader, put: Shader, none: Empty, /** number of layers */ pub n: usize }
impl Layers {
    pub fn new(gl: &Rc<Gl>, n: usize) -> Layers { let (_, w, h) = gl.current_fbo(); let t = |d| Target::new(gl, w, h, d); Layers { gl: gl.clone(), a: [t(true), t(true)], solid: Tex::new::<f32>(gl, w, h, DEPTH, None), sum: t(false), top: Shader::new(gl, FULL, TOP), put: Shader::new(gl, FULL, PUT), none: Empty::new(gl), n } }
    /// `f` draws all translucent things, in any order; it is called once for each layer.
    pub fn draw(&mut self, mut f: impl FnMut()) { let gl = &self.gl; assert!(gl.slab.get().is_none(), "Layers::draw inside Slabs::draw: draw glass after everything solid"); let (id, w, h) = gl.current_fbo(); if (self.sum.w, self.sum.h) != (w, h) { *self = Layers::new(&gl.clone(), self.n); } let gl = &self.gl;
        self.solid.copy(); self.sum.bind(); gl.clear(0); self.a[1].bind(); gl.clear_depth(0.);
        for k in 0..self.n { let (cur, prev) = (&self.a[k & 1], &self.a[1 - (k & 1)]); cur.bind(); gl.clear(0); gl.layer.set(Some([prev.depth.as_ref().unwrap().id, self.solid.id])); f(); gl.layer.set(None); self.sum.bind(); gl.state(false, false, Blend::Under, false); cur.color.bind(0); self.top.bind().i("T", 0); self.none.strips(4, 1); }
        gl.bind_fbo(id, w, h); gl.state(false, false, Blend::Premul, false); self.sum.color.bind(0); self.put.bind().i("T", 0); self.none.strips(4, 1); }
}

/// Saves work on hidden pixels of everything met by the ray (`Solids`, `Rounds`, `Patches`, `Quads`, `March`): the scene is drawn in `n` slabs from near to far, and a pixel whose part begins behind what is
/// already there stops at once. The graphics card cannot do this itself, because it learns the depth only from the finished shader. Worth it when many things hide each other, see DESIGN.md 5.9.
pub struct Slabs { gl: Rc<Gl>, z: Tex, /** number of slabs */ pub n: usize }
impl Slabs {
    pub fn new(gl: &Rc<Gl>, n: usize) -> Slabs { assert!(n > 0, "Slabs: none"); let (_, w, h) = gl.current_fbo(); Slabs { gl: gl.clone(), z: Tex::new::<f32>(gl, w, h, DEPTH, None), n } }
    /// `f` draws the things, in any order; it is called once for each slab. The slabs divide the ball `cam.center`, `cam.radius`. Draw other solid things before.
    pub fn draw(&mut self, cam: &Camera, mut f: impl FnMut()) { assert!(self.gl.layer.get().is_none() && self.gl.slab.get().is_none(), "Slabs::draw inside Layers::draw or Slabs::draw"); let (_, w, h) = self.gl.current_fbo(); if (self.z.w, self.z.h) != (w, h) { *self = Slabs::new(&self.gl.clone(), self.n); }
        let (m, step) = (dot(cam.fwd(), cam.center) - cam.radius, 2. * cam.radius / self.n as f32); for k in 0..self.n { if k > 0 { self.z.copy(); } let r = [if k == 0 { -f32::MAX } else { m + k as f32 * step }, if k + 1 == self.n { f32::MAX } else { m + (k + 1) as f32 * step }]; self.gl.slab.set(Some((r, if k > 0 { self.z.id } else { 0 }))); f(); } self.gl.slab.set(None); }
}

// Finds edges by brightness, walks along each to both ends and mixes the two sides as much as the true edge covers the pixel (after FXAA 3.11, T. Lottes).
const FX: &str = "uniform sampler2D T; uniform vec2 Px; out vec4 o; float lum(vec3 c){ return dot(sqrt(c),vec3(.3,.59,.11)); } float L(vec2 p){ return lum(textureLod(T,p*Px,0.).rgb); }
void main(){ vec2 p=gl_FragCoord.xy; vec3 c=texelFetch(T,ivec2(p),0).rgb; float m=lum(c), n=L(p+vec2(0,1)), s=L(p-vec2(0,1)), e=L(p+vec2(1,0)), w=L(p-vec2(1,0)); float hi=max(m,max(max(n,s),max(e,w))), lo=min(m,min(min(n,s),min(e,w))), r=hi-lo; if(r<max(.04,hi*.1)) discard;
  float ne=L(p+1.), sw=L(p-1.), nw=L(p+vec2(-1,1)), se=L(p+vec2(1,-1)); float eh=abs(nw+sw-2.*w)+2.*abs(n+s-2.*m)+abs(ne+se-2.*e), ev=abs(nw+ne-2.*n)+2.*abs(e+w-2.*m)+abs(sw+se-2.*s); bool h=eh>=ev;
  float a=h?s:w, b=h?n:e, ga=abs(a-m), gb=abs(b-m), sg=ga>=gb?-1.:1., g=.25*max(ga,gb), mid=.5*(m+(ga>=gb?a:b)); vec2 up=h?vec2(0,sg):vec2(sg,0), al=h?vec2(1,0):vec2(0,1), q=p+up*.5;
  float d1=0.,d2=0.,v1=0.,v2=0.; bool f1=false,f2=false; for(int i=0;i<10;i++){ float st=i<4?1.:i<7?2.:4.; if(!f1){ d1+=st; v1=L(q-al*d1)-mid; f1=abs(v1)>=g; } if(!f2){ d2+=st; v2=L(q+al*d2)-mid; f2=abs(v2)>=g; } if(f1&&f2) break; }
  float v=d1<d2?v1:v2, k=(v<0.)!=(m<mid)?.5-min(d1,d2)/(d1+d2):0.; float av=(2.*(n+s+e+w)+ne+nw+se+sw)/12., x=smoothstep(0.,1.,clamp(abs(av-m)/r,0.,1.)); k=max(k,x*x*.5); o=vec4(textureLod(T,(p+up*k)*Px,0.).rgb,1); }";
/// Smooth outlines for meshes, solids, ray-marched shapes, seams: one pass over the picture, no matter how much is in it. Call after the 3D view and before the GUI, whose text it would blur.
pub struct Edges { gl: Rc<Gl>, tex: Tex, sh: Shader, none: Empty }
impl Edges {
    pub fn new(gl: &Rc<Gl>) -> Edges { let (_, w, h) = gl.current_fbo(); Edges { gl: gl.clone(), tex: Tex::new::<u8>(gl, w, h, RGBA8L, None), sh: Shader::new(gl, FULL, FX), none: Empty::new(gl) } }
    /// `r` = the part of the window with the 3D view, e.g. `gui.free_rect()`.
    pub fn draw(&mut self, r: [i32; 4]) { let gl = &self.gl; let (_, w, h) = gl.current_fbo(); if (self.tex.w, self.tex.h) != (w, h) { *self = Edges::new(&gl.clone()); } let gl = &self.gl; self.tex.copy(); gl.viewport(r); gl.state(false, false, Blend::Off, false); self.sh.bind().i("T", 0).v2("Px", [1. / w as f32, 1. / h as f32]); self.none.strips(4, 1); }
}

// Where was this point in the picture before? From its depth and both cameras. The old colour, read by 5 x 5 texels (Catmull-Rom, sharp), is kept within the spread of the 3 x 3 new colours around, which removes trails.
const AGAIN: &str = "uniform sampler2D T,Old,Z,Who; uniform vec4 R,M[6]; uniform vec2 NF,H; uniform float Two,Have; in vec2 uv; out vec4 o;
vec3 old(vec2 p){ vec2 g=floor(p-.5)+.5, f=p-g, w0=f*(-.5+f*(1.-.5*f)), w1=1.+f*f*(-2.5+1.5*f), w2=f*(.5+f*(2.-1.5*f)), w3=f*f*(-.5+.5*f), w=w1+w2, s=1./vec2(textureSize(Old,0)), a=(g-1.)*s, b=(g+w2/w)*s, c=(g+2.)*s; return max(texture(Old,vec2(b.x,b.y)).rgb*w.x*w.y+(texture(Old,vec2(b.x,a.y)).rgb*w0.y+texture(Old,vec2(b.x,c.y)).rgb*w3.y)*w.x+(texture(Old,vec2(a.x,b.y)).rgb*w0.x+texture(Old,vec2(c.x,b.y)).rgb*w3.x)*w.y+texture(Old,a).rgb*w0.x*w0.y+texture(Old,c).rgb*w3.x*w3.y+texture(Old,vec2(a.x,c.y)).rgb*w0.x*w3.y+texture(Old,vec2(c.x,a.y)).rgb*w3.x*w0.y,0.); }
void main(){ ivec2 i=ivec2(gl_FragCoord.xy), lo=ivec2(R.xy), hi=lo+ivec2(R.zw)-1, j=i; vec3 c=texelFetch(T,i,0).rgb, m=vec3(0), s=vec3(0); float z=2.; for(int y=-1;y<2;y++) for(int x=-1;x<2;x++){ ivec2 q=clamp(i+ivec2(x,y),lo,hi); vec3 a=texelFetch(T,q,0).rgb; m+=a; s+=a*a; float d=texelFetch(Z,q,0).r; if(d<z){ z=d; j=q; } }
  o=vec4(c,1); if(Have<.5) return; m/=9.; s=sqrt(max(s/9.-m*m,0.))*1.25; float w=2.*NF.x*NF.y/(NF.y+NF.x-(z*2.-1.)*(NF.y-NF.x)); vec4 v=vec4((uv*2.-1.)*H*w,w,1); int k=Two>.5&&texelFetch(Who,j,0).a<.5?3:0; vec3 q=vec3(dot(M[k],v),dot(M[k+1],v),dot(M[k+2],v)); if(q.z<=0.) return; vec2 p=q.xy/q.z/H*.5+.5; if(any(lessThan(p,vec2(0)))||any(greaterThan(p,vec2(1)))) return;
  o.rgb=mix(clamp(old(R.xy+p*R.zw),m-s,m+s),c,.15); }";
/// No jagged edges and no flicker of things smaller than a pixel, while the camera moves: every frame looks through slightly different points of the pixels, and what was seen before is carried along and averaged (temporal antialiasing). Costs one pass.
/// Each frame: add [`Steady::offset`] to `shift_x`, `shift_y` of the camera that draws; draw the scene; then [`Steady::draw`], before the GUI.
pub struct Steady { gl: Rc<Gl>, new: Tex, z: Tex, old: [Target; 2], sh: Shader, put: Shader, none: Empty, last: Option<[Camera; 2]>, n: u32 }
impl Steady {
    pub fn new(gl: &Rc<Gl>) -> Steady { let (_, w, h) = gl.current_fbo(); let t = || Target::with(gl, Tex::new::<u8>(gl, w, h, RGBA16F, None), false); Steady { gl: gl.clone(), new: Tex::new::<u8>(gl, w, h, RGBA8, None), z: Tex::new::<f32>(gl, w, h, DEPTH, None), old: [t(), t()], sh: Shader::new(gl, FULL, AGAIN), put: Shader::new(gl, FULL, PUT), none: Empty::new(gl), last: None, n: 0 } }
    /// Forget the past, after a jump to another place.
    pub fn reset(&mut self) { self.last = None }
    /// Shift of this frame, less than half a pixel, for `shift_x`, `shift_y`.
    pub fn offset(&self, cam: &Camera) -> [f32; 2] { let part = |b: u32| { let (mut i, mut f, mut s) = (self.n % 16 + 1, 1., 0.); while i > 0 { f /= b as f32; s += f * (i % b) as f32; i /= b; } s }; [(2. * part(2) - 1.) / cam.w, (2. * part(3) - 1.) / cam.h] }
    /// `cam`: the camera of the scene, without the shift. Things that move with a camera of their own, e.g. the vehicle followed: `Some((picture, its camera))`; they are where the alpha of the picture is below one half.
    #[track_caller] pub fn draw(&mut self, cam: &Camera, own: Option<(&Tex, &Camera)>) { assert!(cam.persp, "Steady: needs a camera with perspective"); let (id, w, h) = self.gl.current_fbo(); if (self.new.w, self.new.h) != (w, h) { let n = self.n; *self = Steady::new(&self.gl.clone()); self.n = n; }
        let now = [cam.clone(), own.map_or(cam, |o| o.1).clone()]; let same = |a: &Camera| [a.x, a.y, a.w, a.h, a.fov] == [cam.x, cam.y, cam.w, cam.h, cam.fov]; let have = self.last.as_ref().is_some_and(|l| same(&l[0])); let mut m = [[0f32; 4]; 6]; if let Some(l) = &self.last { for k in 0..2 { let (a, b) = (&now[k], &l[k]); let go = sub(a.eye(), b.eye()); for (i, r) in [b.right(), b.up(), b.fwd()].into_iter().enumerate() { m[3 * k + i] = [dot(r, a.right()), dot(r, a.up()), dot(r, a.fwd()), dot(r, go)]; } } }
        let gl = &self.gl; self.new.copy(); self.z.copy(); let [to, from] = [0, 1].map(|k| &self.old[(self.n as usize + k) & 1]); let r = [cam.x, cam.y, cam.w, cam.h].map(|x| x as i32); let t = (cam.fov * 0.5).tan(); let (a, b) = cam.near_far(); to.bind(); gl.viewport(r); gl.state(false, false, Blend::Off, false); self.new.bind(0); from.color.bind(1); self.z.bind(2); if let Some((p, _)) = own { p.bind(3); }
        self.sh.bind().i("T", 0).i("Old", 1).i("Z", 2).i("Who", 3).v4("R", [cam.x, h as f32 - cam.y - cam.h, cam.w, cam.h]).v4s("M", &m).v2("NF", [a, b]).v2("H", [t * cam.w / cam.h, t]).f("Two", own.is_some() as i32 as f32).f("Have", have as i32 as f32); self.none.strips(4, 1);
        gl.bind_fbo(id, w, h); gl.viewport(r); to.color.bind(0); self.put.bind().i("T", 0); self.none.strips(4, 1); self.last = Some(now); self.n += 1; }
}
