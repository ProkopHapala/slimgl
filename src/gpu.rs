//! Thin OpenGL layer. Baseline GL 3.3 core; compute needs 4.3 and is optional.
//! Browser rule (DESIGN.md section 3): outside `Shader::compute` use only what WebGL2 also has: no texture buffers, geometry shaders or SSBOs.
#![allow(non_snake_case)]
use crate::sys::{Context, SDL_GL_GetProcAddress};
use std::{cell::{Cell, RefCell}, ffi::{c_char, c_void, CStr, CString}, ops::Deref, ptr::null, rc::Rc};

macro_rules! gl { ($S:ident; $($n:ident($($a:ident:$t:ty),*) $(-> $r:ty)?;)*) => {
    pub struct $S { $($n: unsafe extern "system" fn($($t),*) $(-> $r)?),* }
    #[allow(clippy::too_many_arguments, clippy::missing_safety_doc)]
    impl $S {
        unsafe fn load() -> $S { $S { $($n: { let c = CString::new(stringify!($n)).unwrap(); let p = SDL_GL_GetProcAddress(c.as_ptr()); assert!(!p.is_null(), "OpenGL function {} is missing in this driver", stringify!($n)); std::mem::transmute::<*mut c_void, unsafe extern "system" fn($($t),*) $(-> $r)?>(p) }),* } }
        $(#[inline(always)] pub unsafe fn $n(&self, $($a:$t),*) $(-> $r)? { (self.$n)($($a),*) })*
    } } }
gl! { Fns;
    glGetString(n:u32) -> *const c_char; glGetIntegerv(n:u32,v:*mut i32); glGetError() -> u32; glEnable(c:u32); glDisable(c:u32); glBlendFuncSeparate(a:u32,b:u32,c:u32,d:u32); glDepthMask(b:u8); glCullFace(m:u32); glViewport(x:i32,y:i32,w:i32,h:i32); glClearColor(r:f32,g:f32,b:f32,a:f32); glClear(m:u32); glScissor(x:i32,y:i32,w:i32,h:i32); glFinish(); glClearBufferfv(b:u32,i:i32,v:*const f32);
    glCreateShader(t:u32) -> u32; glDeleteShader(s:u32); glShaderSource(s:u32,n:i32,p:*const *const c_char,l:*const i32); glCompileShader(s:u32); glGetShaderiv(s:u32,p:u32,v:*mut i32); glGetShaderInfoLog(s:u32,n:i32,l:*mut i32,b:*mut u8);
    glCreateProgram() -> u32; glDeleteProgram(p:u32); glAttachShader(p:u32,s:u32); glLinkProgram(p:u32); glGetProgramiv(p:u32,q:u32,v:*mut i32); glGetProgramInfoLog(s:u32,n:i32,l:*mut i32,b:*mut u8); glUseProgram(p:u32); glGetUniformLocation(p:u32,n:*const c_char) -> i32;
    glUniform1i(l:i32,v:i32); glUniform2i(l:i32,a:i32,b:i32); glUniform1f(l:i32,v:f32); glUniform2f(l:i32,a:f32,b:f32); glUniform3f(l:i32,a:f32,b:f32,c:f32); glUniform4f(l:i32,a:f32,b:f32,c:f32,d:f32); glUniform4fv(l:i32,n:i32,v:*const f32); glUniformMatrix4fv(l:i32,n:i32,t:u8,v:*const f32);
    glGenBuffers(n:i32,b:*mut u32); glDeleteBuffers(n:i32,b:*const u32); glBindBuffer(t:u32,b:u32); glBufferData(t:u32,s:isize,d:*const c_void,u:u32); glBufferSubData(t:u32,o:isize,s:isize,d:*const c_void); glGetBufferSubData(t:u32,o:isize,s:isize,d:*mut c_void);
    glGenVertexArrays(n:i32,v:*mut u32); glDeleteVertexArrays(n:i32,v:*const u32); glBindVertexArray(v:u32); glEnableVertexAttribArray(i:u32); glVertexAttribPointer(i:u32,n:i32,t:u32,z:u8,s:i32,o:*const c_void); glVertexAttribIPointer(i:u32,n:i32,t:u32,s:i32,o:*const c_void); glVertexAttribDivisor(i:u32,d:u32);
    glDrawArraysInstanced(m:u32,f:i32,n:i32,k:i32); glDrawArrays(m:u32,f:i32,n:i32); glDrawElements(m:u32,n:i32,t:u32,o:*const c_void);
    glGenTextures(n:i32,t:*mut u32); glDeleteTextures(n:i32,t:*const u32); glActiveTexture(t:u32); glBindTexture(t:u32,x:u32); glTexImage2D(t:u32,l:i32,i:i32,w:i32,h:i32,b:i32,f:u32,y:u32,d:*const c_void); glTexSubImage2D(t:u32,l:i32,x:i32,y:i32,w:i32,h:i32,f:u32,k:u32,d:*const c_void); glTexImage3D(t:u32,l:i32,i:i32,w:i32,h:i32,d:i32,b:i32,f:u32,y:u32,p:*const c_void); glTexSubImage3D(t:u32,l:i32,x:i32,y:i32,z:i32,w:i32,h:i32,d:i32,f:u32,k:u32,p:*const c_void); glCopyTexSubImage2D(t:u32,l:i32,x:i32,y:i32,a:i32,b:i32,w:i32,h:i32); glTexParameteri(t:u32,p:u32,v:i32); glPixelStorei(p:u32,v:i32);
    glGenFramebuffers(n:i32,f:*mut u32); glDeleteFramebuffers(n:i32,f:*const u32); glBindFramebuffer(t:u32,f:u32); glFramebufferTexture2D(t:u32,a:u32,x:u32,e:u32,l:i32); glCheckFramebufferStatus(t:u32) -> u32; glReadPixels(x:i32,y:i32,w:i32,h:i32,f:u32,t:u32,d:*mut c_void);
    glGenQueries(n:i32,q:*mut u32); glDeleteQueries(n:i32,q:*const u32); glBeginQuery(t:u32,q:u32); glEndQuery(t:u32); glGetQueryObjectiv(q:u32,p:u32,v:*mut i32); glGetQueryObjectui64v(q:u32,p:u32,v:*mut u64);
}
gl! { ComputeFns; glBindBufferBase(t:u32,i:u32,b:u32); glDispatchCompute(x:u32,y:u32,z:u32); glMemoryBarrier(b:u32); glBindImageTexture(u:u32,t:u32,l:i32,y:u8,k:i32,a:u32,f:u32); }

/// GL functions + context + the little state we track. Shared as `Rc<Gl>`; every GL object keeps it alive.
pub struct Gl { fns: Fns, compute: Option<ComputeFns>, fbo: Cell<(u32, i32, i32)>, view: Cell<[i32; 4]>, /** while `Layers` draws: depth of the previous layer and of the solid things */ pub(crate) layer: Cell<Option<[u32; 2]>>, /** while `Slabs` draws: range of distances along the view, and the depth of what is drawn already */ pub(crate) slab: Cell<Option<([f32; 2], u32)>>, /** light on what is drawn from now on; `None` (the start): dull */ pub material: Cell<Option<crate::view3d::Material>>, pub version: (i32, i32), pub renderer: String, _ctx: Context }
impl Deref for Gl { type Target = Fns; #[inline(always)] fn deref(&self) -> &Fns { &self.fns } }

#[derive(Clone, Copy, PartialEq, Debug)] pub enum Blend { Off, Alpha, Premul, Add, /** behind what is already there; premultiplied */ Under }

impl Gl {
    pub(crate) fn load(ctx: Context, w: i32, h: i32) -> Gl { unsafe {
        let f = Fns::load(); let (mut a, mut b) = (0, 0); f.glGetIntegerv(0x821B, &mut a); f.glGetIntegerv(0x821C, &mut b);
        let compute = if (a, b) >= (4, 3) { Some(ComputeFns::load()) } else { None }; // by version: GLX returns non-null pointers even for unsupported functions
        let renderer = CStr::from_ptr(f.glGetString(0x1F01)).to_string_lossy().into_owned();
        Gl { fns: f, compute, fbo: Cell::new((0, w, h)), view: Cell::new([0, 0, w, h]), layer: Cell::new(None), slab: Cell::new(None), material: Cell::new(None), version: (a, b), renderer, _ctx: ctx }
    } }
    pub fn has_compute(&self) -> bool { self.compute.is_some() }
    fn cf(&self) -> &ComputeFns { self.compute.as_ref().unwrap_or_else(|| panic!("compute shaders need OpenGL 4.3, this context is {}.{} on {}; test gl.has_compute() first", self.version.0, self.version.1, self.renderer)) }
    /// Bind a framebuffer and set the viewport to all of it. Remembered, so code that renders to a texture can restore the caller's target.
    pub fn bind_fbo(&self, id: u32, w: i32, h: i32) { self.fbo.set((id, w, h)); self.view.set([0, 0, w, h]); unsafe { self.glBindFramebuffer(0x8D40, id); self.glViewport(0, 0, w, h); } }
    /// Restrict drawing to a rectangle x, y, w, h of the bound target (pixels, y down). Every 2D and 3D draw sets the one it needs. Does not limit `clear`.
    pub fn viewport(&self, r: [i32; 4]) { if self.view.get() != r { self.view.set(r); unsafe { self.glViewport(r[0], self.fbo.get().2 - r[1] - r[3], r[2], r[3]); } } }
    pub fn current_fbo(&self) -> (u32, i32, i32) { self.fbo.get() }
    pub fn clear(&self, c: u32) { let f = |s: u32| (c >> s & 255) as f32 / 255.; unsafe { self.glDepthMask(1); self.glClearColor(f(16), f(8), f(0), f(24)); self.glClear(0x4100); } }
    pub(crate) fn bind_id(&self, unit: u32, id: u32) { unsafe { self.glActiveTexture(0x84C0 + unit); self.glBindTexture(0x0DE1, id); } }
    pub(crate) fn clear_depth(&self, z: f32) { unsafe { self.glDepthMask(1); self.glClearBufferfv(0x1801, 0, &z) } }
    /// Clear only a rectangle x, y, w, h of the bound target (y down).
    pub fn clear_rect(&self, r: [i32; 4], c: u32) { unsafe { self.glEnable(0x0C11); self.glScissor(r[0], self.fbo.get().2 - r[1] - r[3], r[2], r[3]); } self.clear(c); unsafe { self.glDisable(0x0C11) } }
    /// Set all fixed state a draw call depends on, so that no draw depends on what ran before it.
    pub fn state(&self, depth_test: bool, depth_write: bool, blend: Blend, cull_front: bool) { unsafe {
        let (depth_test, depth_write, blend) = if self.layer.get().is_some() { (true, true, Blend::Off) } else { (depth_test, depth_write, blend) }; // see `Layers`
        let sw = |on: bool, c: u32| if on { self.glEnable(c) } else { self.glDisable(c) };
        sw(depth_test, 0x0B71); self.glDepthMask(depth_write as u8); sw(cull_front, 0x0B44); self.glCullFace(0x0404); sw(blend != Blend::Off, 0x0BE2);
        match blend { Blend::Off => {}
            Blend::Alpha  => self.glBlendFuncSeparate(0x0302, 0x0303, 1, 0x0303), // alpha channel accumulates coverage: stays 1 on an opaque background (DESIGN.md 4.3)
            Blend::Premul => self.glBlendFuncSeparate(1, 0x0303, 1, 0x0303),
            Blend::Add    => self.glBlendFuncSeparate(0x0302, 1, 0, 1),
            Blend::Under  => self.glBlendFuncSeparate(0x0305, 1, 0x0305, 1) }
    } }
    #[track_caller] pub fn check(&self, what: &str) { let e = unsafe { self.glGetError() }; assert!(e == 0, "OpenGL error {} (0x{e:04X}) in {what} on {}", match e { 0x500 => "INVALID_ENUM", 0x501 => "INVALID_VALUE", 0x502 => "INVALID_OPERATION", 0x505 => "OUT_OF_MEMORY", 0x506 => "INVALID_FRAMEBUFFER_OPERATION", _ => "?" }, self.renderer); }
}

/// Types that may be copied to the GPU byte by byte.
/// # Safety
/// No padding, no pointers, any alignment up to 8.
pub unsafe trait Pod: Copy {}
unsafe impl Pod for u8 {} unsafe impl Pod for u32 {} unsafe impl Pod for i32 {} unsafe impl Pod for f32 {}
unsafe impl<T: Pod, const N: usize> Pod for [T; N] {}

pub struct Shader { gl: Rc<Gl>, id: u32, loc: RefCell<Vec<(&'static str, i32)>> }
impl Shader {
    /// Vertex + fragment shader, sources without the `#version` line.
    pub fn new(gl: &Rc<Gl>, vs: &str, fs: &str) -> Shader { Self::try_new(gl, vs, fs).unwrap_or_else(|e| panic!("{e}\n{}", listing(&[vs, fs]))) }
    /// The same, but gives the message of the compiler: to reload an edited shader and keep the old one when it is wrong. Line numbers are those of the source.
    pub fn try_new(gl: &Rc<Gl>, vs: &str, fs: &str) -> Result<Shader, String> { Self::build(gl, "#version 330 core\n#line 1\n", &[(0x8B31, vs), (0x8B30, fs)]) }
    /// Compute shader (GL 4.3). Panics when the context has none.
    pub fn compute(gl: &Rc<Gl>, cs: &str) -> Shader { gl.cf(); Self::build(gl, "#version 430 core\n#line 1\n", &[(0x91B9, cs)]).unwrap_or_else(|e| panic!("{e}\n{}", listing(&[cs]))) }
    fn build(gl: &Rc<Gl>, head: &str, parts: &[(u32, &str)]) -> Result<Shader, String> { unsafe {
        let id = gl.glCreateProgram(); let mut b = vec![0u8; 4096]; let mut n = 0; let mut ok = 0;
        for &(t, src) in parts {
            let full = format!("{head}{src}"); let c = CString::new(full.as_str()).expect("shader source contains a NUL byte"); let s = gl.glCreateShader(t);
            gl.glShaderSource(s, 1, &c.as_ptr(), null()); gl.glCompileShader(s); gl.glGetShaderiv(s, 0x8B81, &mut ok);
            if ok == 0 { gl.glGetShaderInfoLog(s, 4096, &mut n, b.as_mut_ptr()); gl.glDeleteShader(s); gl.glDeleteProgram(id); return Err(format!("{} shader on {}: {}", match t { 0x8B31 => "vertex", 0x8B30 => "fragment", _ => "compute" }, gl.renderer, String::from_utf8_lossy(&b[..n as usize]).trim_end())); }
            gl.glAttachShader(id, s); gl.glDeleteShader(s);
        }
        gl.glLinkProgram(id); gl.glGetProgramiv(id, 0x8B82, &mut ok);
        if ok == 0 { gl.glGetProgramInfoLog(id, 4096, &mut n, b.as_mut_ptr()); gl.glDeleteProgram(id); return Err(format!("shader link on {}: {}", gl.renderer, String::from_utf8_lossy(&b[..n as usize]).trim_end())); }
        Ok(Shader { gl: gl.clone(), id, loc: RefCell::new(vec![]) })
    } }
    pub fn bind(&self) -> &Self { unsafe { self.gl.glUseProgram(self.id) }; self }
    // A uniform the compiler optimized away has location -1, which GL ignores by definition.
    pub(crate) fn at(&self, n: &'static str) -> i32 { let mut l = self.loc.borrow_mut(); if let Some(x) = l.iter().find(|x| x.0 == n) { return x.1; } let c = CString::new(n).unwrap(); let i = unsafe { self.gl.glGetUniformLocation(self.id, c.as_ptr()) }; l.push((n, i)); i }
    pub fn i(&self, n: &'static str, v: i32) -> &Self { unsafe { self.gl.glUniform1i(self.at(n), v) }; self }
    pub fn i2(&self, n: &'static str, v: [i32; 2]) -> &Self { unsafe { self.gl.glUniform2i(self.at(n), v[0], v[1]) }; self }
    pub fn f(&self, n: &'static str, v: f32) -> &Self { unsafe { self.gl.glUniform1f(self.at(n), v) }; self }
    pub fn v2(&self, n: &'static str, v: [f32; 2]) -> &Self { unsafe { self.gl.glUniform2f(self.at(n), v[0], v[1]) }; self }
    pub fn v3(&self, n: &'static str, v: [f32; 3]) -> &Self { unsafe { self.gl.glUniform3f(self.at(n), v[0], v[1], v[2]) }; self }
    pub fn v4(&self, n: &'static str, v: [f32; 4]) -> &Self { unsafe { self.gl.glUniform4f(self.at(n), v[0], v[1], v[2], v[3]) }; self }
    pub fn v4s(&self, n: &'static str, v: &[[f32; 4]]) -> &Self { unsafe { self.gl.glUniform4fv(self.at(n), v.len() as i32, v.as_ptr() as _) }; self }
    pub fn m4(&self, n: &'static str, v: &[f32; 16]) -> &Self { unsafe { self.gl.glUniformMatrix4fv(self.at(n), 1, 0, v.as_ptr()) }; self }
    /// Run a compute shader on `images` (bound read-write to units 0,1,..; buffers: see `VBuf::storage`). What it wrote is visible to later draws.
    pub fn dispatch(&self, images: &[&Tex], groups: [u32; 3]) { let c = self.gl.cf(); self.bind(); unsafe { for (k, t) in images.iter().enumerate() { c.glBindImageTexture(k as u32, t.id, 0, 0, 0, 0x88BA, t.fmt.0 as u32); } c.glDispatchCompute(groups[0], groups[1], groups[2]); c.glMemoryBarrier(0x2229); } } // VERTEX_ATTRIB_ARRAY | TEXTURE_FETCH | SHADER_IMAGE_ACCESS | BUFFER_UPDATE | SHADER_STORAGE
}
fn listing(src: &[&str]) -> String { src.iter().map(|s| s.lines().enumerate().map(|(i, l)| format!("{:3} {l}\n", i + 1)).collect::<String>()).collect::<Vec<_>>().join("----\n") }
/// Vertex shader covering the whole viewport, for simulations and images made by a fragment shader: `in vec2 uv`, 0..1, y up. Draw with `Empty::strips(4, 1)`.
pub const FULL: &str = "out vec2 uv; void main(){ uv=vec2(gl_VertexID&1,gl_VertexID>>1); gl_Position=vec4(uv*2.-1.,0,1); }";
impl Drop for Shader { fn drop(&mut self) { unsafe { self.gl.glDeleteProgram(self.id) } } }

/// Attribute layout: number of 32-bit components, and whether the shader sees them as integers (`uvec`) or floats.
#[derive(Clone, Copy)] pub enum Attr { F(i32), U(i32) }

/// A growing vertex or instance buffer with its layout.
pub struct VBuf { gl: Rc<Gl>, vao: u32, /** GL name, for sharing with OpenCL or CUDA. `upload` keeps it but may reallocate the memory */ pub vbo: u32, cap: usize, stride: usize, /** elements uploaded */ pub n: usize }
impl VBuf {
    /// `per_instance`: data advance once per instance (shader builds the shape from `gl_VertexID`), otherwise once per vertex.
    pub fn new(gl: &Rc<Gl>, attrs: &[Attr], per_instance: bool) -> VBuf { unsafe {
        let (mut vao, mut vbo) = (0, 0); gl.glGenVertexArrays(1, &mut vao); gl.glBindVertexArray(vao); gl.glGenBuffers(1, &mut vbo); gl.glBindBuffer(0x8892, vbo);
        let stride: i32 = attrs.iter().map(|a| match a { Attr::F(n) | Attr::U(n) => n * 4 }).sum(); let mut o = 0;
        for (i, a) in attrs.iter().enumerate() { let i = i as u32; gl.glEnableVertexAttribArray(i); let n = match *a { Attr::F(n) => { gl.glVertexAttribPointer(i, n, 0x1406, 0, stride, o as _); n } Attr::U(n) => { gl.glVertexAttribIPointer(i, n, 0x1405, stride, o as _); n } }; o += n * 4; gl.glVertexAttribDivisor(i, per_instance as u32); }
        VBuf { gl: gl.clone(), vao, vbo, cap: 0, stride: stride as usize, n: 0 }
    } }
    /// Replace the content. Reallocates only when it must grow.
    pub fn upload<T: Pod>(&mut self, d: &[T]) { unsafe {
        assert_eq!(std::mem::size_of::<T>(), self.stride, "VBuf: element size differs from the attribute layout"); self.n = d.len(); if d.is_empty() { return; }
        self.gl.glBindBuffer(0x8892, self.vbo); if d.len() > self.cap { self.cap = d.len().next_power_of_two(); }
        self.gl.glBufferData(0x8892, (self.cap * self.stride) as isize, null(), 0x88E8); // orphan: never wait for a frame still in flight
        self.gl.glBufferSubData(0x8892, 0, std::mem::size_of_val(d) as isize, d.as_ptr() as _);
    } }
    /// Make room for `n` elements without data, to be written by a compute shader. The old content is lost.
    pub fn alloc(&mut self, n: usize) { self.n = n; self.cap = n; unsafe { self.gl.glBindBuffer(0x8892, self.vbo); self.gl.glBufferData(0x8892, (n * self.stride) as isize, null(), 0x88E8); } }
    /// Let the next compute shader read and write this as `layout(std430,binding=unit) buffer`. GL 4.3.
    pub fn storage(&self, unit: u32) { unsafe { self.gl.cf().glBindBufferBase(0x90D2, unit, self.vbo) } }
    /// Read back (slow, waits for the GPU).
    pub fn read<T: Pod>(&self) -> Vec<T> { assert_eq!(std::mem::size_of::<T>(), self.stride, "VBuf: element size differs from the attribute layout"); let mut v = Vec::with_capacity(self.n); if self.n > 0 { unsafe { self.gl.glBindBuffer(0x8892, self.vbo); self.gl.glGetBufferSubData(0x8892, 0, (self.n * self.stride) as isize, v.as_mut_ptr() as _); v.set_len(self.n); } } v }
    /// Draw every instance as a triangle strip of `nv` vertices.
    pub fn strips(&self, nv: i32) { if self.n > 0 { unsafe { self.gl.glBindVertexArray(self.vao); self.gl.glDrawArraysInstanced(5, 0, nv, self.n as i32); } } }
    /// Draw every instance as `nv` / 3 triangles made by the shader.
    pub fn solids(&self, nv: i32) { if self.n > 0 { unsafe { self.gl.glBindVertexArray(self.vao); self.gl.glDrawArraysInstanced(4, 0, nv, self.n as i32); } } }
    pub fn triangles_many(&self, k: usize) { if self.n > 0 && k > 0 { unsafe { self.gl.glBindVertexArray(self.vao); self.gl.glDrawArraysInstanced(4, 0, self.n as i32, k as i32); } } }
    pub fn triangles(&self) { if self.n > 0 { unsafe { self.gl.glBindVertexArray(self.vao); self.gl.glDrawArrays(4, 0, self.n as i32); } } }
    pub(crate) fn bind(&self) { unsafe { self.gl.glBindVertexArray(self.vao) } }
}
impl Drop for VBuf { fn drop(&mut self) { unsafe { self.gl.glDeleteBuffers(1, &self.vbo); self.gl.glDeleteVertexArrays(1, &self.vao); } } }

/// An instanced draw without any per-instance data: the shader uses only `gl_InstanceID`.
pub struct Empty(VBuf);
impl Empty { pub fn new(gl: &Rc<Gl>) -> Empty { Empty(VBuf::new(gl, &[], true)) } pub fn strips(&self, nv: i32, n: usize) { if n > 0 { self.0.bind(); unsafe { self.0.gl.glDrawArraysInstanced(5, 0, nv, n as i32) } } } }

type Fmt = (i32, u32, u32, bool); // internal format, format, type, linear filter
pub const RGBA8: Fmt = (0x8058, 0x1908, 0x1401, false); pub const R8: Fmt = (0x8229, 0x1903, 0x1401, true); pub const RGBA8L: Fmt = (0x8058, 0x1908, 0x1401, true); pub const R32F: Fmt = (0x822E, 0x1903, 0x1406, false); pub const RGBA32F: Fmt = (0x8814, 0x1908, 0x1406, false); pub const RGBA16F: Fmt = (0x881A, 0x1908, 0x1406, true); pub const DEPTH: Fmt = (0x8CAC, 0x1902, 0x1406, false);

/// 2D texture.
pub struct Tex { gl: Rc<Gl>, pub id: u32, pub w: i32, pub h: i32, fmt: Fmt }
impl Tex {
    pub fn new<T: Pod>(gl: &Rc<Gl>, w: i32, h: i32, fmt: Fmt, data: Option<&[T]>) -> Tex { unsafe {
        assert!(w > 0 && h > 0, "texture size {w}x{h}"); let mut id = 0; gl.glGenTextures(1, &mut id); gl.glActiveTexture(0x84C0); gl.glBindTexture(0x0DE1, id); gl.glPixelStorei(0x0CF5, 1);
        if let Some(d) = data { let need = w as usize * h as usize * Self::texel(fmt); assert_eq!(std::mem::size_of_val(d), need, "texture {w}x{h}: got {} bytes, need {need}", std::mem::size_of_val(d)); }
        gl.glTexImage2D(0x0DE1, 0, fmt.0, w, h, 0, fmt.1, fmt.2, data.map_or(null(), |d| d.as_ptr() as _)); let f = if fmt.3 { 0x2601 } else { 0x2600 };
        for (p, v) in [(0x2801, f), (0x2800, f), (0x2802, 0x812F), (0x2803, 0x812F)] { gl.glTexParameteri(0x0DE1, p, v); }
        gl.check("texture allocation"); Tex { gl: gl.clone(), id, w, h, fmt }
    } }
    /// Square float texture of `1 << levels - 1` texels with all smaller levels, each filled by `sh`, a fragment shader on `FULL`. It sees the level before as `T` (the first one: `src`) and its own number as `K`.
    pub(crate) fn pyramid(gl: &Rc<Gl>, levels: i32) -> Tex { let w = 1 << (levels - 1); let t = Tex::new::<f32>(gl, w, w, R32F, None); unsafe { for k in 1..levels { gl.glTexImage2D(0x0DE1, k, R32F.0, w >> k, w >> k, 0, R32F.1, R32F.2, null()); } gl.glTexParameteri(0x0DE1, 0x2801, 0x2700); gl.glTexParameteri(0x0DE1, 0x813D, levels - 1); } gl.check("pyramid"); t }
    pub(crate) fn fill_pyramid(&self, src: &Tex, sh: &Shader, quad: &Empty) { let gl = &self.gl; let old = gl.current_fbo(); let mut fbo = 0; let levels = 32 - (self.w as u32).leading_zeros() as i32; unsafe { gl.glGenFramebuffers(1, &mut fbo); for k in 0..levels { let w = self.w >> k; gl.bind_fbo(fbo, w, w); gl.glFramebufferTexture2D(0x8D40, 0x8CE0, 0x0DE1, self.id, k); let s = gl.glCheckFramebufferStatus(0x8D40); assert_eq!(s, 0x8CD5, "cannot draw into a float texture here: status 0x{s:04X}");
        if k == 0 { src.bind(0) } else { self.bind(0); gl.glTexParameteri(0x0DE1, 0x813C, k - 1); gl.glTexParameteri(0x0DE1, 0x813D, k - 1); } gl.state(false, false, Blend::Off, false); sh.bind().i("T", 0).i("K", k); quad.strips(4, 1); } self.bind(0); gl.glTexParameteri(0x0DE1, 0x813C, 0); gl.glTexParameteri(0x0DE1, 0x813D, levels - 1); gl.glDeleteFramebuffers(1, &fbo); } gl.bind_fbo(old.0, old.1, old.2); }
    /// Replace a rectangle of texels, rows in order. For simulations that draw pixels, and for parts of a large map.
    #[track_caller] pub fn update<T: Pod>(&self, x: i32, y: i32, w: i32, h: i32, d: &[T]) { assert!(x >= 0 && y >= 0 && w > 0 && h > 0 && x + w <= self.w && y + h <= self.h, "texture update {x},{y} {w}x{h} outside of {}x{}", self.w, self.h); let need = w as usize * h as usize * Self::texel(self.fmt); assert_eq!(std::mem::size_of_val(d), need, "texture update {w}x{h}: got {} bytes, need {need}", std::mem::size_of_val(d));
        self.bind(0); unsafe { self.gl.glPixelStorei(0x0CF5, 1); self.gl.glTexSubImage2D(0x0DE1, 0, x, y, w, h, self.fmt.1, self.fmt.2, d.as_ptr() as _); } }
    /// Draw into this texture with `f`, e.g. heights computed by a shader; then the target from before is bound again.
    pub fn draw_into(&self, f: impl FnOnce()) { let gl = &self.gl; let old = gl.current_fbo(); let mut fbo = 0; unsafe { gl.glGenFramebuffers(1, &mut fbo); gl.bind_fbo(fbo, self.w, self.h); gl.glFramebufferTexture2D(0x8D40, 0x8CE0, 0x0DE1, self.id, 0); let s = gl.glCheckFramebufferStatus(0x8D40); assert_eq!(s, 0x8CD5, "Tex::draw_into: cannot draw into this texture here, status 0x{s:04X}"); f(); gl.glDeleteFramebuffers(1, &fbo); } gl.bind_fbo(old.0, old.1, old.2); }
    /// Fill from the bound target of the same size: its depth for a depth texture, else its colour.
    pub(crate) fn copy(&self) { let (_, w, h) = self.gl.current_fbo(); assert_eq!((w, h), (self.w, self.h), "Tex::copy: target of another size"); self.bind(0); unsafe { self.gl.glCopyTexSubImage2D(0x0DE1, 0, 0, 0, 0, 0, w, h) } }
    fn texel(f: Fmt) -> usize { match f.1 { 0x1908 if f.2 == 0x1406 => 16, 0x1903 if f.2 == 0x1401 => 1, _ => 4 } }
    pub fn bind(&self, unit: u32) { unsafe { self.gl.glActiveTexture(0x84C0 + unit); self.gl.glBindTexture(0x0DE1, self.id); } }
}
impl Drop for Tex { fn drop(&mut self) { unsafe { self.gl.glDeleteTextures(1, &self.id) } } }

/// A long `vec4` array readable in every shader: `texelFetch(T, ivec2(i & 1023, i >> 10), 0)`. Grows as needed.
pub struct Array4 { pub tex: Tex, pub n: usize }
impl Array4 {
    pub const W: usize = 1024;
    pub fn new(gl: &Rc<Gl>, cap: usize) -> Array4 { let rows = cap.div_ceil(Self::W).max(1).next_power_of_two(); Array4 { tex: Tex::new::<f32>(gl, Self::W as i32, rows as i32, RGBA32F, None), n: 0 } }
    pub fn upload(&mut self, d: &[[f32; 4]]) { let w = Self::W;
        if d.len() > w * self.tex.h as usize { *self = Array4::new(&self.tex.gl.clone(), d.len()); } self.n = d.len(); self.tex.bind(0); let g = &self.tex.gl; let (rows, rest) = (d.len() / w, d.len() % w);
        unsafe { if rows > 0 { g.glTexSubImage2D(0x0DE1, 0, 0, 0, w as i32, rows as i32, 0x1908, 0x1406, d.as_ptr() as _); } if rest > 0 { g.glTexSubImage2D(0x0DE1, 0, 0, rows as i32, rest as i32, 1, 0x1908, 0x1406, d[rows * w..].as_ptr() as _); } }
    }
    /// Read back (slow, waits for the GPU): for saving results of a compute shader and for tests.
    pub fn read(&self) -> Vec<[f32; 4]> { let g = &self.tex.gl; let old = g.current_fbo(); let mut fbo = 0; let h = self.n.div_ceil(Self::W); let mut b = vec![[0f32; 4]; h * Self::W]; unsafe { g.glGenFramebuffers(1, &mut fbo); g.glBindFramebuffer(0x8D40, fbo); g.glFramebufferTexture2D(0x8D40, 0x8CE0, 0x0DE1, self.tex.id, 0); let s = g.glCheckFramebufferStatus(0x8D40); assert_eq!(s, 0x8CD5, "Array4::read: float texture is not readable here, status 0x{s:04X}"); g.glReadPixels(0, 0, Self::W as i32, h as i32, 0x1908, 0x1406, b.as_mut_ptr() as _); g.glDeleteFramebuffers(1, &fbo); } g.bind_fbo(old.0, old.1, old.2); b.truncate(self.n); b }
}

/// Offscreen image, optionally with depth.
pub struct Target { gl: Rc<Gl>, fbo: u32, pub color: Tex, pub depth: Option<Tex>, pub w: i32, pub h: i32 }
impl Target {
    pub fn new(gl: &Rc<Gl>, w: i32, h: i32, depth: bool) -> Target { Self::with(gl, Tex::new::<u8>(gl, w, h, RGBA8, None), depth) }
    /// Four floats per pixel, for simulations in fragment shaders: draw into one while reading the other, then `std::mem::swap`. Fill the start state with `color.update(..)`.
    pub fn float(gl: &Rc<Gl>, w: i32, h: i32) -> Target { Self::with(gl, Tex::new::<f32>(gl, w, h, RGBA32F, None), false) }
    pub(crate) fn with(gl: &Rc<Gl>, color: Tex, depth: bool) -> Target { unsafe { let (w, h) = (color.w, color.h);
        let dt = depth.then(|| Tex::new::<f32>(gl, w, h, DEPTH, None)); let mut fbo = 0; let old = gl.current_fbo();
        gl.glGenFramebuffers(1, &mut fbo); gl.glBindFramebuffer(0x8D40, fbo); gl.glFramebufferTexture2D(0x8D40, 0x8CE0, 0x0DE1, color.id, 0); if let Some(d) = &dt { gl.glFramebufferTexture2D(0x8D40, 0x8D00, 0x0DE1, d.id, 0); }
        let s = gl.glCheckFramebufferStatus(0x8D40); assert_eq!(s, 0x8CD5, "framebuffer {w}x{h} depth={depth} incomplete: status 0x{s:04X}"); gl.bind_fbo(old.0, old.1, old.2);
        Target { gl: gl.clone(), fbo, color, depth: dt, w, h }
    } }
    pub fn bind(&self) { self.gl.bind_fbo(self.fbo, self.w, self.h); }
    /// RGBA pixels, top row first.
    pub fn pixels(&self) -> Vec<[u8; 4]> { let old = self.gl.current_fbo(); self.bind(); let (w, h) = (self.w as usize, self.h as usize); let mut b = vec![[0u8; 4]; w * h];
        unsafe { self.gl.glPixelStorei(0x0D05, 1); self.gl.glReadPixels(0, 0, self.w, self.h, 0x1908, 0x1401, b.as_mut_ptr() as _); } self.gl.bind_fbo(old.0, old.1, old.2); (0..h).rev().flat_map(|y| b[y * w..(y + 1) * w].iter().copied()).collect() }
    /// Values of a float target, in the order of the texture (row 0 first).
    pub fn floats(&self) -> Vec<[f32; 4]> { let old = self.gl.current_fbo(); self.bind(); let mut b = vec![[0f32; 4]; self.w as usize * self.h as usize]; unsafe { self.gl.glReadPixels(0, 0, self.w, self.h, 0x1908, 0x1406, b.as_mut_ptr() as _); } self.gl.bind_fbo(old.0, old.1, old.2); b }
    /// Depth values 0..1, top row first.
    pub fn depths(&self) -> Vec<f32> { assert!(self.depth.is_some(), "Target::depths(): created without depth"); let old = self.gl.current_fbo(); self.bind(); let (w, h) = (self.w as usize, self.h as usize); let mut b = vec![0f32; w * h];
        unsafe { self.gl.glReadPixels(0, 0, self.w, self.h, 0x1902, 0x1406, b.as_mut_ptr() as _); } self.gl.bind_fbo(old.0, old.1, old.2); (0..h).rev().flat_map(|y| b[y * w..(y + 1) * w].iter().copied()).collect() }
}
impl Drop for Target { fn drop(&mut self) { unsafe { self.gl.glDeleteFramebuffers(1, &self.fbo) } } }

/// Many small pictures in one texture, drawn when first needed: thumbnails. Picture `i` lives in slot `i % slots`, so memory does not grow with the number of items.
pub struct Atlas { gl: Rc<Gl>, pub target: Target, /** size of a picture in pixels */ pub tile: [i32; 2], held: RefCell<Vec<usize>>, /** background */ pub color: u32 }
impl Atlas {
    /// Room for at least `slots` pictures; must be as many as are visible at once.
    pub fn new(gl: &Rc<Gl>, tile: [i32; 2], slots: usize, color: u32) -> Atlas { assert!(tile[0] > 0 && tile[1] > 0 && slots > 0, "Atlas: {slots} tiles of {tile:?}"); let mut m = 0; unsafe { gl.glGetIntegerv(0x0D33, &mut m) }; let cols = ((slots as f32 * tile[1] as f32 / tile[0] as f32).sqrt().ceil() as i32).min(m / tile[0]).max(1); let rows = (slots as i32 + cols - 1) / cols; assert!(cols * tile[0] <= m && rows * tile[1] <= m, "Atlas: {slots} tiles of {tile:?} do not fit into a {m}x{m} texture"); Atlas { gl: gl.clone(), target: Target::new(gl, cols * tile[0], rows * tile[1], true), tile, held: RefCell::new(vec![usize::MAX; (cols * rows) as usize]), color } }
    fn rect(&self, slot: usize) -> [i32; 4] { let c = self.target.w / self.tile[0]; let s = slot as i32; [s % c * self.tile[0], s / c * self.tile[1], self.tile[0], self.tile[1]] }
    /// Where picture `i` is, if it has been drawn.
    pub fn find(&self, i: usize) -> Option<[i32; 4]> { let h = self.held.borrow(); let s = i % h.len(); (h[s] == i).then(|| self.rect(s)) }
    /// Draw the missing pictures of a range; returns how many.
    #[track_caller] pub fn update(&self, want: std::ops::Range<usize>, mut draw: impl FnMut(usize, [i32; 4])) -> usize { let mut h = self.held.borrow_mut(); let m = h.len(); assert!(want.len() <= m, "Atlas: {} pictures visible, room for {m}", want.len()); let old = self.gl.current_fbo(); let mut n = 0; for i in want { if h[i % m] == i { continue; } if n == 0 { self.target.bind(); } let r = self.rect(i % m); self.gl.clear_rect(r, self.color); draw(i, r); h[i % m] = i; n += 1; } if n > 0 { self.gl.bind_fbo(old.0, old.1, old.2); } n }
    /// Forget all pictures, after the items or their look changed.
    pub fn clear(&self) { self.held.borrow_mut().fill(usize::MAX) }
}

/// GPU time of a frame. A ring of queries, so reading a result does not stall drawing.
pub struct GpuTimer { gl: Rc<Gl>, q: [u32; 4], head: usize, tail: usize, on: bool }
impl GpuTimer {
    pub fn new(gl: &Rc<Gl>) -> GpuTimer { let mut q = [0; 4]; unsafe { gl.glGenQueries(4, q.as_mut_ptr()) }; GpuTimer { gl: gl.clone(), q, head: 0, tail: 0, on: false } }
    pub fn begin(&mut self) { self.on = self.head - self.tail < 4; if self.on { unsafe { self.gl.glBeginQuery(0x88BF, self.q[self.head % 4]) } } } // all four still pending: skip this frame
    pub fn end(&mut self) { if self.on { unsafe { self.gl.glEndQuery(0x88BF) }; self.head += 1; self.on = false; } }
    fn take(&mut self) -> f32 { let mut ns = 0; unsafe { self.gl.glGetQueryObjectui64v(self.q[self.tail % 4], 0x8866, &mut ns) }; self.tail += 1; ns as f32 * 1e-6 }
    /// Latest finished result in ms, if any.
    pub fn poll(&mut self) -> Option<f32> { let mut r = None; while self.tail < self.head { let mut ok = 0; unsafe { self.gl.glGetQueryObjectiv(self.q[self.tail % 4], 0x8867, &mut ok) }; if ok == 0 { break; } r = Some(self.take()); } r }
    /// Wait for all pending results and return the last one in ms.
    pub fn wait(&mut self) -> f32 { assert!(self.tail < self.head, "GpuTimer::wait() without begin/end"); let mut r = 0.; while self.tail < self.head { r = self.take(); } r }
}
impl Drop for GpuTimer { fn drop(&mut self) { unsafe { self.gl.glDeleteQueries(4, self.q.as_ptr()) } } }

/// Uncompressed RGB PNG (stored deflate blocks), so that no image crate is needed. Alpha is dropped.
pub fn write_png(path: &str, w: i32, h: i32, px: &[[u8; 4]]) {
    assert_eq!(px.len(), (w * h) as usize, "write_png {path}: {} pixels for {w}x{h}", px.len());
    let mut raw = Vec::with_capacity(px.len() * 3 + h as usize); for row in px.chunks(w as usize) { raw.push(0); for p in row { raw.extend_from_slice(&p[..3]); } }
    let mut z = vec![0x78, 1]; let nb = raw.chunks(65535).len(); for (i, b) in raw.chunks(65535).enumerate() { z.push((i + 1 == nb) as u8); z.extend((b.len() as u16).to_le_bytes()); z.extend((!(b.len() as u16)).to_le_bytes()); z.extend(b); }
    let (mut a, mut b) = (1u32, 0u32); for c in raw.chunks(5552) { for &x in c { a += x as u32; b += a; } a %= 65521; b %= 65521; } z.extend((b << 16 | a).to_be_bytes());
    let table: [u32; 256] = std::array::from_fn(|n| (0..8).fold(n as u32, |c, _| if c & 1 != 0 { 0xEDB88320 ^ (c >> 1) } else { c >> 1 }));
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec(); let mut chunk = |t: &[u8], d: &[u8]| { out.extend((d.len() as u32).to_be_bytes()); let s = out.len(); out.extend(t); out.extend(d); let c = !out[s..].iter().fold(!0u32, |c, &x| table[((c ^ x as u32) & 255) as usize] ^ (c >> 8)); out.extend(c.to_be_bytes()); };
    let mut hd = vec![]; hd.extend(w.to_be_bytes()); hd.extend(h.to_be_bytes()); hd.extend([8, 2, 0, 0, 0]); chunk(b"IHDR", &hd); chunk(b"IDAT", &z); chunk(b"IEND", &[]);
    std::fs::write(path, out).unwrap_or_else(|e| panic!("write_png {path}: {e}"));
}
