//! 2D drawing in pixels, origin top left. Record primitives into a `DrawList`, keep them on the GPU as a `Batch` and replay the batch
//! with an offset and a clip rectangle. This replaces glNewList/glCallList: moving a batch costs nothing but a uniform.
use crate::gpu::*;
use std::rc::Rc;

/// One rectangle, glyph, segment or rounded box; 32 bytes. Drawn as an instanced quad.
#[repr(C)] #[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prim { pub r: [f32; 4], pub kind: u32, pub color: u32, pub ext: f32, pub _pad: u32 }
unsafe impl Pod for Prim {}
const RECT: u32 = 0; const SEGMENT: u32 = 1; const ROUND: u32 = 2; // 32.. = ASCII glyph

/// Default character width in pixels; height is twice that. Below about 8 px the strokes get thin.
pub const CH: f32 = 8.;

#[derive(Clone, Default)]
pub struct DrawList { pub prims: Vec<Prim> }
impl DrawList {
    pub fn new() -> Self { Self::default() }
    pub fn clear(&mut self) { self.prims.clear() }
    /// Move primitives `from`.. so that `a` becomes the origin, enlarge them by `s`, then move them by `b`. When enlarged, plain rectangles snap to whole pixels: borders stay sharp and never vanish.
    pub fn place(&mut self, from: usize, a: [f32; 2], s: f32, b: [f32; 2]) { for p in &mut self.prims[from..] { let [x, y, w, h] = p.r; let (x, y) = (x - a[0], y - a[1]);
        p.r = match p.kind { SEGMENT => [x * s + b[0], y * s + b[1], (w - a[0]) * s + b[0], (h - a[1]) * s + b[1]], RECT if s != 1. => { let (u, v) = ((x * s).round(), (y * s).round()); [u + b[0], v + b[1], (((x + w) * s).round() - u).max(1.), (((y + h) * s).round() - v).max(1.)] } _ => [x * s + b[0], y * s + b[1], w * s, h * s] }; p.ext *= s; } }
    #[inline] fn put(&mut self, r: [f32; 4], kind: u32, color: u32, ext: f32) { self.prims.push(Prim { r, kind, color, ext, _pad: 0 }) }
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: u32) { if w > 0. && h > 0. { self.put([x, y, w, h], RECT, c, 0.) } }
    /// Outline of thickness `t`, inside the rectangle.
    pub fn frame(&mut self, x: f32, y: f32, w: f32, h: f32, t: f32, c: u32) { self.rect(x, y, w, t, c); self.rect(x, y + h - t, w, t, c); self.rect(x, y + t, t, h - 2. * t, c); self.rect(x + w - t, y + t, t, h - 2. * t, c); }
    /// Filled box with corner radius `rad`, antialiased (an analytic SDF).
    pub fn round(&mut self, x: f32, y: f32, w: f32, h: f32, rad: f32, c: u32) { self.put([x, y, w, h], ROUND, c, rad.min(w * 0.5).min(h * 0.5)) }
    pub fn disc(&mut self, x: f32, y: f32, rad: f32, c: u32) { self.round(x - rad, y - rad, 2. * rad, 2. * rad, rad, c) }
    /// Antialiased segment of width `t` pixels.
    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, t: f32, c: u32) { self.put([x0, y0, x1, y1], SEGMENT, c, t) }
    pub fn polyline(&mut self, p: impl IntoIterator<Item = [f32; 2]>, t: f32, c: u32) { let mut o: Option<[f32; 2]> = None; for q in p { if let Some(a) = o { self.line(a[0], a[1], q[0], q[1], t, c); } o = Some(q); } }
    /// Monospace text, character width `s`, height `2 s`; `\n` starts a new line. The atlas has printable ASCII only: anything else shows as `?`. Returns the end x.
    pub fn text(&mut self, x: f32, y: f32, s: f32, c: u32, t: &str) -> f32 { let (mut cx, mut cy) = (x, y); for ch in t.chars() { if ch == '\n' { cx = x; cy += 2. * s; continue; } let g = if (' '..='~').contains(&ch) { ch as u32 } else { b'?' as u32 }; if g != 32 { self.put([cx, cy, s, 2. * s], g, c, 0.); } cx += s; } cx }
    /// Text cut to at most `n` characters; a cut is marked by `~` as the last character.
    pub fn text_max(&mut self, x: f32, y: f32, s: f32, c: u32, t: &str, n: usize) { if t.chars().count() <= n { self.text(x, y, s, c, t); } else if n > 0 { let e = self.text(x, y, s, c, &t.chars().take(n - 1).collect::<String>()); self.text(e, y, s, c, "~"); } }
}

// Fragments get their position from gl_FragCoord, not from interpolation: interpolated values round differently depending on where on
// the screen a quad lies, so a window drawn into an image differed by 1/255 from the same window drawn directly (tests/checks.rs).
const VS: &str = "
layout(location=0) in vec4 r; layout(location=1) in uvec2 kc; layout(location=2) in vec2 ext; uniform vec4 V;
flat out uint k; flat out vec4 col; flat out vec4 b; flat out float e;
void main(){
  vec2 q=vec2(gl_VertexID&1,gl_VertexID>>1), p; k=kc.x; uint c=kc.y; col=vec4(c>>16&255u,c>>8&255u,c&255u,c>>24)/255.; b=r; e=ext.x;
  if(k==1u){ vec2 d=r.zw-r.xy; float l=length(d); d=l>1e-6?d/l:vec2(1,0); p=mix(r.xy-d*(e*.5+1.),r.zw+d*(e*.5+1.),q.x)+vec2(-d.y,d.x)*(e*.5+1.)*(q.y*2.-1.); } else p=r.xy+q*r.zw;
  p+=V.zw; gl_Position=vec4(p.x*V.x-1.,1.-p.y*V.y,0,1); }";
const FS: &str = "
flat in uint k; flat in vec4 col; flat in vec4 b; flat in float e; uniform vec4 V,clip; uniform float H; uniform sampler2D T; out vec4 o;
void main(){
  vec2 px=vec2(gl_FragCoord.x,H-gl_FragCoord.y); if(px.x<clip.x||px.y<clip.y||px.x>clip.z||px.y>clip.w) discard;
  vec2 p=px-V.zw-b.xy; float a=1.;
  if(k>=32u){ uint g=k-32u; a=clamp((texture(T,(vec2(g%16u,g/16u)+clamp(p/b.zw,0.,1.))/vec2(16,6)).r-.5)*.5*b.z+.5,0.,1.); } // SDF units -> pixels: spread 4 of 16 texels per glyph width
  else if(k==1u){ vec2 d=b.zw-b.xy; float t=clamp(dot(p,d)/max(dot(d,d),1e-12),0.,1.); a=clamp(e*.5-length(p-d*t)+.5,0.,1.); } // round ends
  else if(k==2u){ vec2 h=b.zw*.5, d=abs(p-h)-h+e; a=clamp(.5-(length(max(d,0.))+min(max(d.x,d.y),0.)-e),0.,1.); }
  o=vec4(col.rgb,col.a*a); }";
const IMG_VS: &str = "uniform vec4 r,V; void main(){ vec2 q=vec2(gl_VertexID&1,gl_VertexID>>1); vec2 px=r.xy+q*r.zw; gl_Position=vec4(px.x*V.x-1.,1.-px.y*V.y,0,1); }";
const IMG_FS: &str = "uniform vec4 r,clip; uniform float H; uniform sampler2D T; out vec4 o; void main(){ vec2 px=vec2(gl_FragCoord.x,H-gl_FragCoord.y); if(px.x<clip.x||px.y<clip.y||px.x>clip.z||px.y>clip.w) discard; ivec2 i=ivec2(px-r.xy); o=texelFetch(T,ivec2(i.x,textureSize(T,0).y-1-i.y),0); }";

pub const NO_CLIP: [f32; 4] = [-1e9, -1e9, 1e9, 1e9];

/// A `DrawList` stored on the GPU.
pub struct Batch(VBuf);
impl Batch {
    pub fn new(gl: &Rc<Gl>) -> Batch { Batch(VBuf::new(gl, &[Attr::F(4), Attr::U(2), Attr::F(2)], true)) }
    pub fn set(&mut self, d: &DrawList) { self.0.upload(&d.prims) }
    pub fn len(&self) -> usize { self.0.n }
    pub fn is_empty(&self) -> bool { self.0.n == 0 }
}

/// Shaders + font of the 2D layer. Draws into whichever target is bound.
pub struct Draw2 { gl: Rc<Gl>, sh: Shader, img: Shader, pub font: Rc<Tex>, live: Batch, quad: Empty }
impl Draw2 {
    pub fn new(gl: &Rc<Gl>) -> Draw2 { let font = Rc::new(Tex::new(gl, 256, 192, R8, Some(include_bytes!("font.bin").as_slice()))); Draw2 { gl: gl.clone(), sh: Shader::new(gl, VS, FS), img: Shader::new(gl, IMG_VS, IMG_FS), font, live: Batch::new(gl), quad: Empty::new(gl) } }
    /// Replay a batch moved by `off`, clipped to `clip` = x0,y0,x1,y1 in target pixels.
    pub fn draw(&self, b: &Batch, off: [f32; 2], clip: [f32; 4]) { let (_, w, h) = self.gl.current_fbo(); self.gl.viewport([0, 0, w, h]); self.gl.state(false, false, Blend::Alpha, false); self.font.bind(0); self.sh.bind().v4("V", [2. / w as f32, 2. / h as f32, off[0], off[1]]).v4("clip", clip).f("H", h as f32); b.0.strips(4); }
    /// Draw a list once (immediate mode).
    pub fn once(&mut self, d: &DrawList) { self.live.set(d); self.draw(&self.live, [0.; 2], NO_CLIP); }
    /// Copy an image 1:1 to whole-pixel position `at`. Opaque copies do not blend.
    pub fn image(&self, t: &Tex, at: [f32; 2], clip: [f32; 4], opaque: bool) { let (_, w, h) = self.gl.current_fbo(); self.gl.viewport([0, 0, w, h]); self.gl.state(false, false, if opaque { Blend::Off } else { Blend::Premul }, false); t.bind(0); self.img.bind().v4("V", [2. / w as f32, 2. / h as f32, 0., 0.]).v4("r", [at[0].round(), at[1].round(), t.w as f32, t.h as f32]).v4("clip", clip).f("H", h as f32); self.quad.strips(4, 1); }
}
