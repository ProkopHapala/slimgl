//! 2D drawing in pixels, origin top left. Record primitives into a `DrawList`, keep them on the GPU as a `Batch` and replay the batch
//! with an offset and a clip rectangle. This replaces glNewList/glCallList: moving a batch costs nothing but a uniform.
use crate::gpu::*;
use std::rc::Rc;

/// One rectangle, glyph, segment or rounded box; 32 bytes. Drawn as an instanced quad.
#[repr(C)] #[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prim { pub r: [f32; 4], pub kind: u32, pub color: u32, pub ext: [f32; 2] }
unsafe impl Pod for Prim {}
const RECT: u32 = 0; const SEGMENT: u32 = 1; const ROUND: u32 = 2; const TRI: u32 = 3; const PIN: u32 = 256; // 32.. = ASCII glyph; + PIN = size and offset in pixels at a point of a scaled drawing

/// Default character width in pixels; height is twice that. Below about 8 px the strokes get thin.
pub const CH: f32 = 8.;

#[derive(Clone, Default)]
pub struct DrawList { pub prims: Vec<Prim> }
impl DrawList {
    pub fn new() -> Self { Self::default() }
    pub fn clear(&mut self) { self.prims.clear() }
    /// Move primitives `from`.. so that `a` becomes the origin, enlarge them by `s`, then move them by `b`. When enlarged, plain rectangles snap to whole pixels: borders stay sharp and never vanish.
    pub fn place(&mut self, from: usize, a: [f32; 2], s: f32, b: [f32; 2]) { for p in &mut self.prims[from..] { let [x, y, w, h] = p.r; let (x, y) = (x - a[0], y - a[1]);
        if p.kind == TRI { p.ext = [p.ext[0] - a[0] + b[0] / s, p.ext[1] - a[1] + b[1] / s]; }
        p.r = match p.kind { SEGMENT | TRI => [x * s + b[0], y * s + b[1], (w - a[0]) * s + b[0], (h - a[1]) * s + b[1]], RECT if s != 1. => { let (u, v) = ((x * s).round(), (y * s).round()); [u + b[0], v + b[1], (((x + w) * s).round() - u).max(1.), (((y + h) * s).round() - v).max(1.)] } _ => [x * s + b[0], y * s + b[1], w * s, h * s] }; p.ext = p.ext.map(|x| x * s); } }
    #[inline] fn put(&mut self, r: [f32; 4], kind: u32, color: u32, ext: f32) { self.prims.push(Prim { r, kind, color, ext: [ext, 0.] }) }
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: u32) { if w > 0. && h > 0. { self.put([x, y, w, h], RECT, c, 0.) } }
    /// Outline of thickness `t`, inside the rectangle.
    pub fn frame(&mut self, x: f32, y: f32, w: f32, h: f32, t: f32, c: u32) { self.rect(x, y, w, t, c); self.rect(x, y + h - t, w, t, c); self.rect(x, y + t, t, h - 2. * t, c); self.rect(x + w - t, y + t, t, h - 2. * t, c); }
    /// Filled box with corner radius `rad`, antialiased (an analytic SDF).
    pub fn round(&mut self, x: f32, y: f32, w: f32, h: f32, rad: f32, c: u32) { self.put([x, y, w, h], ROUND, c, rad.min(w * 0.5).min(h * 0.5)) }
    pub fn disc(&mut self, x: f32, y: f32, rad: f32, c: u32) { self.round(x - rad, y - rad, 2. * rad, 2. * rad, rad, c) }
    /// Antialiased segment of width `t` pixels.
    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, t: f32, c: u32) { self.put([x0, y0, x1, y1], SEGMENT, c, t) }
    pub fn polyline(&mut self, p: impl IntoIterator<Item = [f32; 2]>, t: f32, c: u32) { let mut o: Option<[f32; 2]> = None; for q in p { if let Some(a) = o { self.line(a[0], a[1], q[0], q[1], t, c); } o = Some(q); } }
    /// Dashed line: `on` pixels drawn, `off` left out.
    pub fn dashed(&mut self, a: [f32; 2], b: [f32; 2], on: f32, off: f32, t: f32, c: u32) { let d = [b[0] - a[0], b[1] - a[1]]; let l = d[0].hypot(d[1]); assert!(on > 0. && off >= 0., "dashed: {on} on, {off} off"); let n = (l / (on + off)).ceil() as usize; for i in 0..n { let u = i as f32 * (on + off) / l; let v = (u + on / l).min(1.); self.line(a[0] + d[0] * u, a[1] + d[1] * u, a[0] + d[0] * v, a[1] + d[1] * v, t, c); } }
    /// Part of a circle between two angles; y points down on the screen, so angles run clockwise. In drawings with their own coordinates it is zoomed.
    pub fn arc(&mut self, x: f32, y: f32, r: f32, a0: f32, a1: f32, t: f32, c: u32) { let n = ((a1 - a0).abs() * 10.).ceil().max(1.) as usize; self.polyline((0..=n).map(|i| { let (s, k) = (a0 + (a1 - a0) * i as f32 / n as f32).sin_cos(); [x + r * k, y + r * s] }), t, c) }
    /// Cubic Bezier curve from p[0] to p[3], as `n` segments.
    pub fn bezier(&mut self, p: [[f32; 2]; 4], n: usize, t: f32, c: u32) { self.polyline((0..=n).map(|i| { let u = i as f32 / n as f32; let v = 1. - u; std::array::from_fn(|k| v * v * v * p[0][k] + 3. * v * u * (v * p[1][k] + u * p[2][k]) + u * u * u * p[3][k]) }), t, c); }
    /// Filled triangle. Edges are not antialiased, so neighbours join without a seam; draw a `polyline` around if it matters.
    pub fn tri(&mut self, p: [[f32; 2]; 3], c: u32) { self.prims.push(Prim { r: [p[0][0], p[0][1], p[1][0], p[1][1]], kind: TRI, color: c, ext: p[2] }) }
    /// Filled simple polygon (may be concave, must not cross itself), by cutting off ears.
    #[track_caller] pub fn polygon(&mut self, p: &[[f32; 2]], c: u32) {
        let cr = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]); let area: f32 = (0..p.len()).map(|i| { let q = p[(i + 1) % p.len()]; p[i][0] * q[1] - q[0] * p[i][1] }).sum(); let s = area.signum(); let mut v: Vec<usize> = (0..p.len()).collect();
        while v.len() > 3 { let n = v.len(); let e = (0..n).find(|&i| { let t = [v[(i + n - 1) % n], v[i], v[(i + 1) % n]]; let [a, b, d] = t.map(|k| p[k]); cr(a, b, d) * s >= 0. && !v.iter().any(|&k| !t.contains(&k) && cr(a, b, p[k]) * s > 0. && cr(b, d, p[k]) * s > 0. && cr(d, a, p[k]) * s > 0.) });
            let i = e.unwrap_or_else(|| panic!("polygon of {} points crosses itself or is not finite", p.len())); self.tri([p[v[(i + n - 1) % n]], p[v[i]], p[v[(i + 1) % n]]], c); v.remove(i); }
        if v.len() == 3 { self.tri([p[v[0]], p[v[1]], p[v[2]]], c); } }
    fn pin(&mut self, at: [f32; 2], off: [f32; 2], size: [f32; 2], kind: u32, c: u32) { self.prims.push(Prim { r: [at[0], at[1], off[0], off[1]], kind: kind | PIN, color: c, ext: size }) }
    /// Dot of radius `rad` pixels at any zoom.
    pub fn dot(&mut self, x: f32, y: f32, rad: f32, c: u32) { self.pin([x, y], [-rad; 2], [2. * rad; 2], ROUND, c) }
    /// Text of a fixed size in pixels beside a point: `ax`, `ay` = 0 starts there, 0.5 centres, 1 ends there.
    pub fn note(&mut self, x: f32, y: f32, ax: f32, ay: f32, s: f32, c: u32, t: &str) { let n = t.chars().count() as f32; for (i, ch) in t.chars().enumerate() { let g = if (' '..='~').contains(&ch) { ch as u32 } else { b'?' as u32 }; if g != 32 { self.pin([x, y], [((i as f32 - ax * n) * s).round(), (-ay * 2. * s).round()], [s, 2. * s], g, c); } } }
    /// Names with a coloured line, for plots.
    pub fn legend(&mut self, x: f32, y: f32, items: &[(&str, u32)]) { for (i, (n, c)) in items.iter().enumerate() { let y = y + i as f32 * 2. * CH; self.line(x, y + CH, x + 16., y + CH, 2., *c); self.text(x + 22., y, CH, 0xFFE8E8E8, n); } }
    /// Monospace text, character width `s`, height `2 s`; `\n` starts a new line. The atlas has printable ASCII only: anything else shows as `?`. Returns the end x.
    pub fn text(&mut self, x: f32, y: f32, s: f32, c: u32, t: &str) -> f32 { let (mut cx, mut cy) = (x, y); for ch in t.chars() { if ch == '\n' { cx = x; cy += 2. * s; continue; } let g = if (' '..='~').contains(&ch) { ch as u32 } else { b'?' as u32 }; if g != 32 { self.put([cx, cy, s, 2. * s], g, c, 0.); } cx += s; } cx }
    /// Text cut to at most `n` characters; a cut is marked by `~` as the last character.
    pub fn text_max(&mut self, x: f32, y: f32, s: f32, c: u32, t: &str, n: usize) { if t.chars().count() <= n { self.text(x, y, s, c, t); } else if n > 0 { let e = self.text(x, y, s, c, &t.chars().take(n - 1).collect::<String>()); self.text(e, y, s, c, "~"); } }
}

// Fragments get their position from gl_FragCoord, not from interpolation: interpolated values round differently depending on where on
// the screen a quad lies, so a window drawn into an image differed by 1/255 from the same window drawn directly (tests/checks.rs).
const VS: &str = "
layout(location=0) in vec4 r; layout(location=1) in uvec2 kc; layout(location=2) in vec2 ext; uniform vec4 V,W; uniform float G;
flat out uint k; flat out vec4 col; flat out vec4 b; flat out float e;
void main(){
  vec2 q=vec2(gl_VertexID&1,gl_VertexID>>1), p; k=kc.x; uint c=kc.y; col=vec4(c>>16&255u,c>>8&255u,c&255u,c>>24)/255.; e=ext.x*G; vec2 m=(r.xy-W.xy)*W.zw, u=(r.zw-W.xy)*W.zw;
  if(k>=256u){ k-=256u; b=vec4(m+r.zw*G,ext*G); e*=.5; } else if(k==1u||k==3u) b=vec4(m,u); else if(k>=32u) b=vec4(m,r.zw*abs(W.zw)); else { u=(r.xy+r.zw-W.xy)*W.zw; b=vec4(min(m,u),abs(u-m)); e=ext.x*min(abs(W.z),abs(W.w)); }
  vec4 r=b; if(k==3u) p=gl_VertexID==0?r.xy:gl_VertexID==1?r.zw:(ext-W.xy)*W.zw; else if(k==1u){ vec2 d=r.zw-r.xy; float l=length(d); d=l>1e-6?d/l:vec2(1,0); p=mix(r.xy-d*(e*.5+1.),r.zw+d*(e*.5+1.),q.x)+vec2(-d.y,d.x)*(e*.5+1.)*(q.y*2.-1.); } else p=r.xy+q*r.zw;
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
const IMG_FS: &str = "uniform vec4 r,clip; uniform float H; uniform sampler2D T; uniform ivec2 S; out vec4 o; void main(){ vec2 px=vec2(gl_FragCoord.x,H-gl_FragCoord.y); if(px.x<clip.x||px.y<clip.y||px.x>clip.z||px.y>clip.w) discard; ivec2 i=ivec2(px-r.xy)+S; o=texelFetch(T,ivec2(i.x,textureSize(T,0).y-1-i.y),0); }";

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
    pub fn draw(&self, b: &Batch, off: [f32; 2], clip: [f32; 4]) { self.draw_scaled(b, [0.; 2], [1.; 2], 1., off, clip) }
    /// The same for a drawing in its own coordinates: point `o` goes to pixel `off`, one unit is `s` pixels (negative = upwards). Line widths, dots and
    /// notes keep their size in pixels, times `ui`. Zooming and moving only change uniforms.
    pub fn draw_scaled(&self, b: &Batch, o: [f32; 2], s: [f32; 2], ui: f32, off: [f32; 2], clip: [f32; 4]) { let (_, w, h) = self.gl.current_fbo(); self.gl.viewport([0, 0, w, h]); self.gl.state(false, false, Blend::Alpha, false); self.font.bind(0); self.sh.bind().v4("V", [2. / w as f32, 2. / h as f32, off[0], off[1]]).v4("W", [o[0], o[1], s[0], s[1]]).f("G", ui).v4("clip", clip).f("H", h as f32); b.0.strips(4); }
    /// Draw a list once (immediate mode).
    pub fn once(&mut self, d: &DrawList) { self.live.set(d); self.draw(&self.live, [0.; 2], NO_CLIP); }
    /// Copy an image 1:1 to whole-pixel position `at`. Opaque copies do not blend.
    pub fn image(&self, t: &Tex, at: [f32; 2], clip: [f32; 4], opaque: bool) { self.copy(t, [0, 0, t.w, t.h], at, clip, opaque) }
    /// Copy the opaque rectangle `src` (x, y, w, h, y down) of an image.
    pub fn part(&self, t: &Tex, src: [i32; 4], at: [f32; 2], clip: [f32; 4]) { self.copy(t, src, at, clip, true) }
    fn copy(&self, t: &Tex, src: [i32; 4], at: [f32; 2], clip: [f32; 4], opaque: bool) { let (_, w, h) = self.gl.current_fbo(); self.gl.viewport([0, 0, w, h]); self.gl.state(false, false, if opaque { Blend::Off } else { Blend::Premul }, false); t.bind(0); self.img.bind().v4("V", [2. / w as f32, 2. / h as f32, 0., 0.]).v4("r", [at[0].round(), at[1].round(), src[2] as f32, src[3] as f32]).i2("S", [src[0], src[1]]).v4("clip", clip).f("H", h as f32); self.quad.strips(4, 1); }
}
