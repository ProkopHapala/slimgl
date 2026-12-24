//! OpenCL writes directly into the positions of a `GraphView` (a GL texture) and into its colours (a vertex buffer). Nothing is copied through the CPU.
//! Kept outside slimgl, which needs only its public GL names: `Array4::tex.id` and `VBuf::vbo`. OpenCL is called without any crate.
//! Shared objects must be made again when the GL object is replaced: `Array4` when it grows, `VBuf` whenever its memory is reallocated.
//! __NV_PRIME_RENDER_OFFLOAD=1 __GLX_VENDOR_LIBRARY_NAME=nvidia cargo run --release
use slimgl::*;
use std::{ffi::{c_char, c_void, CString}, ptr::{null, null_mut}};
type P = *mut c_void;
#[link(name = "OpenCL")] extern "C" {
    fn clGetPlatformIDs(n: u32, p: *mut P, k: *mut u32) -> i32; fn clGetDeviceIDs(p: P, t: u64, n: u32, d: *mut P, k: *mut u32) -> i32; fn clGetDeviceInfo(d: P, i: u32, s: usize, v: P, r: *mut usize) -> i32; fn clCreateContext(p: *const isize, n: u32, d: *const P, f: *const c_void, u: P, e: *mut i32) -> P; fn clCreateCommandQueue(c: P, d: P, p: u64, e: *mut i32) -> P;
    fn clCreateProgramWithSource(c: P, n: u32, s: *const *const c_char, l: *const usize, e: *mut i32) -> P; fn clBuildProgram(p: P, n: u32, d: *const P, o: *const c_char, f: *const c_void, u: P) -> i32; fn clCreateKernel(p: P, n: *const c_char, e: *mut i32) -> P; fn clSetKernelArg(k: P, i: u32, s: usize, v: *const c_void) -> i32;
    fn clCreateFromGLTexture(c: P, f: u64, t: u32, l: i32, x: u32, e: *mut i32) -> P; fn clCreateFromGLBuffer(c: P, f: u64, b: u32, e: *mut i32) -> P; fn clEnqueueAcquireGLObjects(q: P, n: u32, o: *const P, w: u32, l: *const P, e: *mut P) -> i32; fn clEnqueueReleaseGLObjects(q: P, n: u32, o: *const P, w: u32, l: *const P, e: *mut P) -> i32; fn clEnqueueNDRangeKernel(q: P, k: P, d: u32, o: *const usize, g: *const usize, l: *const usize, w: u32, wl: *const P, e: *mut P) -> i32; fn clFinish(q: P) -> i32;
}
#[link(name = "GL")] extern "C" { fn glXGetCurrentContext() -> P; fn glXGetCurrentDisplay() -> P; }
#[track_caller] fn ok(e: i32, what: &str) { assert!(e == 0, "{what}: OpenCL error {e}"); }
const SRC: &str = "kernel void f(write_only image2d_t p, global uint2* c, float t, int n){ int2 g=(int2)(get_global_id(0),get_global_id(1)); int i=g.y*1024+g.x; if(i>=n) return; float a=i*0.01f, r=0.02f*sqrt((float)i); write_imagef(p,g,(float4)(r*cos(a+t),r*sin(a+t),0.3f*sin(r*3-t),0.06f)); c[i]=(uint2)(i,0xFF000000u|(uint)(i*255/n)<<16|0x8040u); }";

fn main() { unsafe {
    let mut win = Window::from_args("slimgl: OpenCL", 1000, 700); let gl = win.gl.clone(); let n = 20_000usize; let gui = Gui::new(&gl); let mut view = GraphView::new(&gl, gui.font()); view.set_pos(&vec![[0f32; 4]; n]); view.set_points(&(0..n).map(|i| [i as u32, 0]).collect::<Vec<_>>());
    let mut np = 0; let mut pl = [null_mut(); 8]; ok(clGetPlatformIDs(8, pl.as_mut_ptr(), &mut np), "platforms"); let mut found = None;
    for p in &pl[..np as usize] { let (mut d, mut k, mut e) = (null_mut(), 0, 0); if clGetDeviceIDs(*p, 4, 1, &mut d, &mut k) != 0 { continue; } let props = [0x1084, *p as isize, 0x2008, glXGetCurrentContext() as isize, 0x200A, glXGetCurrentDisplay() as isize, 0]; let c = clCreateContext(props.as_ptr(), 1, &d, null(), null_mut(), &mut e); let mut b = [0u8; 200]; let mut l = 0; clGetDeviceInfo(d, 0x102B, 200, b.as_mut_ptr() as _, &mut l); println!("{}: {}", String::from_utf8_lossy(&b[..l.max(1) - 1]), if e == 0 { "shares the GL context".into() } else { format!("no sharing, error {e}") }); if e == 0 { found = Some((c, d)); break; } }
    let (c, d) = found.unwrap_or_else(|| panic!("no OpenCL device can share the context of {}", gl.renderer)); let mut e = 0; let q = clCreateCommandQueue(c, d, 0, &mut e); ok(e, "queue"); let s = CString::new(SRC).unwrap(); let p = clCreateProgramWithSource(c, 1, &s.as_ptr(), null(), &mut e); ok(e, "program"); ok(clBuildProgram(p, 1, &d, null(), null(), null_mut()), "build"); let kn = CString::new("f").unwrap(); let k = clCreateKernel(p, kn.as_ptr(), &mut e); ok(e, "kernel");
    let tex = clCreateFromGLTexture(c, 2, 0x0DE1, 0, view.pos.tex.id, &mut e); ok(e, "position texture"); let buf = clCreateFromGLBuffer(c, 1, view.pts.vbo, &mut e); ok(e, "vertex buffer"); let obj = [tex, buf]; let ni = n as i32; let mut t = 0f32;
    let mut cam = Camera::new(); cam.resize(win.w, win.h); cam.zoom = 3.; cam.radius = 4.; cam.look([0.2, -0.6, 1.], [0., 1., 0.]);
    while win.pump(false) {
        for e in std::mem::take(&mut win.events) { if let Event::Resize(w, h) = e { cam.resize(w, h); } cam.handle(&e, 0); } t += 0.01;
        gl.glFinish(); ok(clEnqueueAcquireGLObjects(q, 2, obj.as_ptr(), 0, null(), null_mut()), "acquire"); for (i, (s, v)) in [(8, &obj[0] as *const P as *const c_void), (8, &obj[1] as *const P as _), (4, &t as *const f32 as _), (4, &ni as *const i32 as _)].into_iter().enumerate() { ok(clSetKernelArg(k, i as u32, s, v), "argument"); }
        ok(clEnqueueNDRangeKernel(q, k, 2, null(), [1024, n.div_ceil(1024)].as_ptr(), null(), 0, null(), null_mut()), "run"); ok(clEnqueueReleaseGLObjects(q, 2, obj.as_ptr(), 0, null(), null_mut()), "release"); ok(clFinish(q), "finish");
        win.begin(rgb(0x101418)); view.draw(&cam); win.swap();
    }
    if win.is_offscreen() { let r = view.pos.read(); let bad = r.iter().enumerate().map(|(i, p)| { let (a, r) = (i as f32 * 0.01, 0.02 * (i as f32).sqrt()); (p[0] - r * (a + t).cos()).abs().max((p[1] - r * (a + t).sin()).abs()) }).fold(0., f32::max); println!("{n} positions written by OpenCL differ from the CPU by at most {bad:.1e}"); assert!(bad < 1e-3); }
} }
