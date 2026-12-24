//! A scalar field on a regular grid, in one float texture: heatmap, contour lines, coloured plane or height surface.
//! Colours, range and contours are computed in the shader, so changing them uploads nothing. A compute shader may write to `tex`.
use crate::{gpu::*, math::*, view3d::*};
use std::{cell::{Cell, OnceCell}, rc::Rc};

/// Colours evenly spaced from the low to the high end.
pub type Ramp = &'static [u32];
pub const GRAY: Ramp = &[0xFF000000, 0xFFFFFFFF];
pub const VIRIDIS: Ramp = &[0xFF440154, 0xFF472D7B, 0xFF3B528B, 0xFF2C728E, 0xFF21918C, 0xFF28AE80, 0xFF5EC962, 0xFFADDC30, 0xFFFDE725];
/// Diverging, blue - white - red; as `rdbu` in the SurfMol viewers, reversed. For the other direction give a range with lo > hi.
pub const BLUE_RED: Ramp = &[0xFF053061, 0xFF2166AC, 0xFF4393C3, 0xFF92C5DE, 0xFFD1E5F0, 0xFFF7F7F7, 0xFFFDDBC7, 0xFFF4A582, 0xFFD6604D, 0xFFB2182B, 0xFF67001F];
pub const HEAT: Ramp = &[0xFF000000, 0xFF7A0000, 0xFFE03000, 0xFFFFA000, 0xFFFFF080, 0xFFFFFFFF];
pub const TERRAIN: Ramp = &[0xFF142864, 0xFF3C78C8, 0xFF50A050, 0xFFB4B45A, 0xFF8C643C, 0xFFF5F5F5];
/// Colour at `t` in 0..1; outside, the end colours. Not a number gives magenta.
pub fn ramp(r: &[u32], t: f32) -> u32 { if t.is_nan() { return 0xFFFF00FF; } let n = r.len() - 1; let x = t.clamp(0., 1.) * n as f32; let i = (x as usize).min(n - 1); let f = x - i as f32; (0..4).map(|k| { let g = |c: u32| (c >> (8 * k) & 255) as f32; ((g(r[i]) + (g(r[i + 1]) - g(r[i])) * f + 0.5) as u32) << (8 * k) }).sum() }

const COMMON: &str = "uniform sampler2D F,R; uniform vec4 Rg; uniform vec4 Lc; uniform float Lin;
float tx(ivec2 i){ return texelFetch(F,clamp(i,ivec2(0),textureSize(F,0)-1),0).r; }
float val(vec2 uv){ vec2 t=uv*vec2(textureSize(F,0)); if(Lin<.5) return tx(ivec2(floor(t))); t-=.5; ivec2 i=ivec2(floor(t)); vec2 f=t-floor(t); return mix(mix(tx(i),tx(i+ivec2(1,0)),f.x),mix(tx(i+ivec2(0,1)),tx(i+1),f.x),f.y); }\n";
// Contours: distance to the nearest multiple of the step, in pixels, from the screen derivative of the value. No geometry.
const COLOR: &str = "vec3 color(float v){ if(!(v-v==0.)) return vec3(1,0,1); float t=clamp((v-Rg.x)/(Rg.y-Rg.x),0.,1.), n=float(textureSize(R,0).x); return texture(R,vec2((t*(n-1.)+.5)/n,.5)).rgb; }
vec3 lines(vec3 c,float v){ if(Rg.z<=0.) return c; float q=v/Rg.z, w=length(vec2(dFdx(q),dFdy(q))), d=abs(fract(q-.5)-.5)/max(w,1e-6); return mix(c,Lc.rgb,Lc.a*clamp(Rg.w*.5+.5-d,0.,1.)*clamp(1.5-2.*w,0.,1.)); }\n";
const V2: &str = "uniform vec4 r,V; void main(){ vec2 px=r.xy+vec2(gl_VertexID&1,gl_VertexID>>1)*r.zw; gl_Position=vec4(px.x*V.x-1.,1.-px.y*V.y,0,1); }";
const F2: &str = "uniform vec4 r,clip; uniform float H; out vec4 o; void main(){ vec2 px=vec2(gl_FragCoord.x,H-gl_FragCoord.y); if(px.x<clip.x||px.y<clip.y||px.x>clip.z||px.y>clip.w) discard; float v=val((px-r.xy)/r.zw); o=vec4(lines(color(v),v),1); }";
// One strip per grid cell; nodes sit at the texel centres of the values. A flat field needs only one cell.
const V3S: &str = "uniform ivec2 N; uniform vec3 O,U,W; uniform float A; out vec2 uv; out vec3 p,n; vec3 at(vec2 t){ return O+U*t.x+W*t.y+normalize(cross(U,W))*(A==0.?0.:val(t)*A); }
void main(){ ivec2 c=ivec2(gl_InstanceID%N.x,gl_InstanceID/N.x)+ivec2(gl_VertexID&1,gl_VertexID>>1); uv=vec2(c)/vec2(N); vec2 h=1./vec2(textureSize(F,0)), a=max(uv-h*vec2(1,0),0.), b=min(uv+h*vec2(1,0),1.), d=max(uv-h*vec2(0,1),0.), e=min(uv+h*vec2(0,1),1.); p=at(uv); n=cross(at(b)-at(a),at(e)-at(d)); gl_Position=VP*vec4(p,1); }";
const F3: &str = "in vec2 uv; in vec3 p,n; uniform float Al,Sh; out vec4 o; void main(){ layer(gl_FragCoord.z); float v=val(uv); vec3 m=normalize(n); if(dot(m,dirTo(p))>0.) m=-m; vec3 c=lines(color(v),v); o=vec4(Sh>.5?lit(c,m,dirTo(p)):c,Al); }";

// Relief: the ray walks over the grid seen from above. A pyramid of maxima tells how high the ground reaches in squares of 2, 4, 8 .. cells, so free air is crossed in large steps;
// in a single cell the patch between four values is met exactly (quadratic equation). Cost depends on the pixels, hardly on the size of the map.
const TALL: &str = "uniform sampler2D T; uniform int K; out float o; float v(ivec2 i){ ivec2 s=textureSize(T,0); if(any(greaterThanEqual(i,s))) return -1e30; float x=texelFetch(T,i,0).r; return x-x==0.?x:-1e30; }
void main(){ ivec2 i=ivec2(gl_FragCoord.xy)*2; int n=K==0?3:2; o=-1e30; for(int y=0;y<n;y++) for(int x=0;x<n;x++) o=max(o,v(i+ivec2(x,y))); }";
const REL_V: &str = "uniform sampler2D Q; uniform vec3 O,Ux,W; uniform float A,Fl; uniform int Lv; out vec3 wp; flat out float top; void main(){ int b=1<<gl_VertexID; vec3 k=vec3((0x287a&b)!=0,(0x02af&b)!=0,(0x31e3&b)!=0); vec3 N=cross(Ux,W); top=texelFetch(Q,ivec2(0),Lv-1).r; if(dot(cross(Ux,W),N)<0.) k.x=1.-k.x; wp=O+Ux*k.x+W*k.y+normalize(N)*A*mix(Fl,top,k.z); gl_Position=VP*vec4(wp,1); gl_Position.z=0.; /* the far wall of the box may lie beyond the end of the view; the depth comes from the hit */ }";
const REL_F: &str = "uniform sampler2D Q; uniform vec3 O,Ux,W; uniform float A,Fl,Reach,Near,Pd; uniform int Lv; in vec3 wp; flat in float top; out vec4 o; float h(ivec2 i){ return texelFetch(F,i,0).r; }
void main(){ vec3 d=dirTo(wp), N=normalize(cross(Ux,W))*A; mat3 M=inverse(mat3(Ux,W,N)); vec2 sz=vec2(textureSize(F,0)); ivec2 n=ivec2(sz)-1; vec3 a=M*(wp-O), b=M*d; a.xy=a.xy*sz-.5; b.xy*=sz; b=mix(b,vec3(1e-7),lessThan(abs(b),vec3(1e-7)));
  vec3 e=(vec3(0,0,Fl)-a)/b, g=(vec3(n,top)-a)/b, m=min(e,g), q=max(e,g); float t0=max(max(m.x,m.y),m.z), t1=min(min(q.x,q.y),q.z); float len=length(wp-Eye); bool cut=false; if(Vp.z>.5){ float s=Near/dot(d,Fwd)-len; cut=s>t0; t0=max(t0,s); if(Reach>0.) t1=min(t1,Reach-len); } if(t0>=t1) discard; a+=b*t0; t1-=t0; float t=0.; int L=Lv; ivec2 c=clamp(ivec2(floor(a.xy)),ivec2(0),n-1); bool wall=false; int i=0;
  for(;;i++){ if(i>1000){ o=vec4(1,0,1,1); gl_FragDepth=0.; return; } /* never seen; must not pass unnoticed */
    int s=1<<L; ivec2 k=(c>>L)<<L; vec2 te=(vec2(k)+vec2(greaterThan(b.xy,vec2(0)))*float(s)-a.xy)/b.xy; float x=min(min(te.x,te.y),t1);
    if(L>0){ if(min(a.z+b.z*t,a.z+b.z*x)<=texelFetch(Q,c>>L,L-1).r){ L--; continue; } }
    else { vec2 p=a.xy+b.xy*t-vec2(c); float h0=h(c), hx=h(c+ivec2(1,0))-h0, hy=h(c+ivec2(0,1))-h0, hh=h(c+1)-h0-hx-hy, C=a.z+b.z*t-(h0+hx*p.x+hy*p.y+hh*p.x*p.y); if(C<=0.){ wall=t==0.; if(wall&&cut) discard; /* the view begins inside the ground */ break; }
      float B=b.z-hx*b.x-hy*b.y-hh*(p.x*b.y+p.y*b.x), H=-hh*b.x*b.y, D=B*B-4.*H*C, l=x-t; if(D>=0.){ float r=sqrt(D), z=-.5*(B>0.?B+r:B-r), s1=z/H, s2=C/z; if(!(s1>=0.&&s1<=l)) s1=1e30; if(!(s2>=0.&&s2<=l)) s2=1e30; s1=min(s1,s2); if(s1<1e30){ t+=s1; break; } } }
    if(x>=t1) discard; t=max(t,x); vec2 w=a.xy+b.xy*t; if(te.x<te.y){ c.x=b.x>0.?k.x+s:k.x-1; c.y=clamp(int(floor(w.y)),k.y,k.y+s-1); } else { c.y=b.y>0.?k.y+s:k.y-1; c.x=clamp(int(floor(w.x)),k.x,k.x+s-1); }
    if(any(lessThan(c,ivec2(0)))||any(greaterThanEqual(c,n))) discard; L=min(L+1,Lv); }
  vec3 p=wp+d*(t+t0); vec2 uv=(a.xy+b.xy*t+.5)/sz, r=1./sz; float v=wall?a.z:val(uv); vec3 no; if(wall) no=t0==m.x?cross(W,N):t0==m.y?cross(N,Ux):N; else { float gx=(val(uv+vec2(r.x,0))-val(uv-vec2(r.x,0)))*.5*sz.x, gy=(val(uv+vec2(0,r.y))-val(uv-vec2(0,r.y)))*.5*sz.y; no=cross(Ux+N*gx,W+N*gy); }
  no=normalize(no); if(wall?dot(no,d)>0.:dot(no,N)<0.) no=-no; /* the ground is seen from above, also where its smooth normal turns away */ setDepth(p);
#ifdef PAINT
  o=vec4(paint(p,no,Vp.w*(Vp.z>.5?(len+t+t0)*Pd:1.)),1); return;
#endif
  o=vec4(lit(wall?vec3(.45):lines(color(v),v),no,d),1); }";

/// Shaders and texture of one field. Settings are changed through `&self`, so it can be shared as `Rc<Field>` between a plot and a 3D view.
pub struct Field { gl: Rc<Gl>, /** one float per value; row 0 first */ pub tex: Tex, ramp: Tex, s2: Shader, s3: Shader, none: Empty, range: Cell<[f32; 2]>, step: Cell<f32>, line: Cell<(f32, u32)>, lin: Cell<bool>, /** for `relief`, made when first needed: maxima, their shader, the drawing shader */ rel: OnceCell<(Tex, Shader, Shader)>, stale: Cell<bool>, paint: Option<(String, Tex)>, /** numbers for the painter of `relief`, `U[8]` there */ pub u: Cell<[[f32; 4]; 8]>, /** `relief` ends at this distance from the eye; 0: no end */ pub reach: Cell<f32> }
impl Field {
    pub fn new(gl: &Rc<Gl>, w: usize, h: usize) -> Field { let f3 = format!("{COM}{LAYER}{COMMON}{COLOR}{F3}"); Field { gl: gl.clone(), tex: Tex::new::<f32>(gl, w as i32, h as i32, R32F, None), ramp: Tex::new::<u32>(gl, 64, 1, RGBA8L, None), s2: Shader::new(gl, V2, &format!("{COMMON}{COLOR}{F2}")), s3: Shader::new(gl, &format!("{COM}{COMMON}{V3S}"), &f3), none: Empty::new(gl), range: Cell::new([0., 1.]), step: Cell::new(0.), line: Cell::new((1., 0xA0000000)), lin: Cell::new(true), rel: OnceCell::new(), stale: Cell::new(true), paint: None, u: Cell::new([[0.; 4]; 8]), reach: Cell::new(0.) }.colors(VIRIDIS) }
    /// Lets a piece of GLSL colour and light the surface of `relief`: `vec3 paint(vec3 p, vec3 n, float px)` gets the point, the normal and the size of a pixel there. It may `discard`, and use `Eye`, `Sun`, `U[8]` (from `u`) and the picture `X` (any size, e.g. materials and shadows made in advance).
    pub fn painted(self, paint: &str, x: Tex) -> Field { Field { paint: Some((paint.to_string(), x)), rel: OnceCell::new(), ..self } }
    fn colors(self, r: Ramp) -> Field { self.set_ramp(r); self }
    /// All values, row by row.
    pub fn set(&self, v: &[f32]) { self.tex.update(0, 0, self.tex.w, self.tex.h, v); self.changed(); }
    /// Call after writing into `tex` directly (`tex.update`, a compute shader), so that `relief` sees it.
    pub fn changed(&self) { self.stale.set(true) }
    pub fn set_ramp(&self, r: Ramp) { let c: Vec<[u8; 4]> = (0..64).map(|i| { let c = ramp(r, i as f32 / 63.); [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255] }).collect(); self.ramp.update(0, 0, 64, 1, &c) }
    /// Values shown with the first and the last colour. lo > hi reverses the ramp.
    #[track_caller] pub fn set_range(&self, lo: f32, hi: f32) { assert!(lo != hi && lo.is_finite() && hi.is_finite(), "Field: colour range {lo}..{hi}"); self.range.set([lo, hi]) }
    /// Contour lines at every multiple of `step`, `px` wide; 0 = none.
    #[track_caller] pub fn set_contours(&self, step: f32, px: f32, color: u32) { assert!(step >= 0. && step.is_finite(), "Field: contour step {step}"); self.step.set(step); self.line.set((px, color)) }
    /// Interpolate between values (default) or show them as squares.
    pub fn set_smooth(&self, on: bool) { self.lin.set(on) }
    fn bind(&self, s: &Shader) { let r = self.range.get(); let (px, c) = self.line.get(); self.tex.bind(0); self.ramp.bind(1); s.i("F", 0).i("R", 1).v4("Rg", [r[0], r[1], self.step.get(), px]).v4("Lc", unpack(c)).f("Lin", self.lin.get() as i32 as f32); }
    /// Fill a rectangle of the bound target, in pixels. The first value is at the corner x, y; w and h may be negative.
    pub fn draw(&self, r: [f32; 4], clip: [f32; 4]) { let (_, w, h) = self.gl.current_fbo(); self.gl.viewport([0, 0, w, h]); self.gl.state(false, false, Blend::Off, false); self.s2.bind().v4("V", [2. / w as f32, 2. / h as f32, 0., 0.]).v4("r", r).v4("clip", clip).f("H", h as f32); self.bind(&self.s2); self.none.strips(4, 1); }
    /// The same surface as `draw3`, without triangles: for large maps, at a cost given by the pixels, not by the size. Solid, with side walls down to the value `floor`; from the first to the last value, half a cell less on each side.
    #[track_caller] pub fn relief(&self, cam: &Camera, o: V3, u: V3, v: V3, height: f32, floor: f32) {
        let (gl, n) = (&self.gl, self.tex.w.max(self.tex.h) - 1); assert!(height > 0. && self.tex.w > 1 && self.tex.h > 1, "Field::relief: height {height}, {}x{} values", self.tex.w, self.tex.h); let lv = (32 - (n as u32 - 1).leading_zeros() as i32).max(1); // 1 << lv cells cover the map
        let (q, tall, sh) = self.rel.get_or_init(|| (Tex::pyramid(gl, lv), Shader::new(gl, FULL, TALL), Shader::new(gl, &format!("{COM}{REL_V}"), &match &self.paint { None => format!("{COM}{LAYER}{ZOUT}{COMMON}{COLOR}{REL_F}"), Some((p, _)) => format!("{COM}{LAYER}{ZOUT}{COMMON}{COLOR}uniform sampler2D X; uniform vec4 U[8];\n#define PAINT\n#line 1\n{p}\n{REL_F}") }))); if self.stale.replace(false) { q.fill_pyramid(&self.tex, tall, &self.none); }
        gl.state(true, true, Blend::Off, true); cam.set(gl, sh); self.bind(sh); q.bind(2); if let Some((_, x)) = &self.paint { x.bind(3); sh.i("X", 3).v4s("U", &self.u.get()); } sh.f("Reach", self.reach.get()).f("Near", cam.near_far().0).f("Pd", 1. / cam.dist()).i("Q", 2).i("Lv", lv).v3("O", o).v3("Ux", u).v3("W", v).f("A", height).f("Fl", floor); self.none.strips(14, 1); }
    /// Parallelogram in space from corner `o` along `u` and `v`; raised along `u x v` by `height` times the value. With `alpha` < 1 draw it after everything solid.
    pub fn draw3(&self, cam: &Camera, o: V3, u: V3, v: V3, height: f32, alpha: f32) {
        let n = if height == 0. { [1, 1] } else { [self.tex.w - 1, self.tex.h - 1] }; assert!(n[0] > 0 && n[1] > 0, "Field: a surface needs at least 2x2 values, got {}x{}", self.tex.w, self.tex.h);
        self.gl.state(true, alpha >= 1., if alpha < 1. { Blend::Alpha } else { Blend::Off }, false); cam.set(&self.gl, &self.s3); self.bind(&self.s3); self.s3.i2("N", n).v3("O", o).v3("U", u).v3("W", v).f("A", height).f("Al", alpha).f("Sh", (height != 0.) as i32 as f32); self.none.strips(4, n[0] as usize * n[1] as usize); }
}
/// Vertical colour bar with labels to its right, for `Gui::paint`.
pub fn colorbar(d: &mut crate::DrawList, [x, y, w, h]: [f32; 4], r: Ramp, lo: f32, hi: f32) { use crate::{draw::CH, gui::{tick_text, ticks}}; let n = h as i32; for i in 0..n { d.rect(x, y + i as f32, w, 1., ramp(r, 1. - (i as f32 + 0.5) / n as f32)); } let (a, b) = (lo as f64, hi as f64); let (first, s, k) = ticks(a, b, (h / 34.).max(2.) as usize, false); for i in 0..k { let z = (first + i as f64) * s; let v = (y + h * (1. - (z - a) / (b - a)) as f32).round(); d.rect(x + w, v, 4., 1., 0xFFE8E8E8); d.text(x + w + 8., (v - CH).clamp(y - CH, y + h - CH), CH, 0xFFE8E8E8, &tick_text(z, s, false)); } }
