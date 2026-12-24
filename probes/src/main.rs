// Throwaway probe: zero crates, system SDL2, GL 3.3 core. Tests size, SDF text, GUI cache granularity, shared position buffer for atoms/bonds/labels.
mod gl; use gl::*; use std::{ffi::{c_void, CStr, CString}, ptr::null, time::Instant};
const FONT: &[u8] = include_bytes!("font.bin"); // 16x6 cells of 16x32 texels, 8-bit SDF, spread 4 texels
const GUI_V: &str = "#version 330 core
layout(location=0) in vec4 r; layout(location=1) in uvec2 kc; uniform vec4 V; flat out uint k; out vec2 uv; out vec4 col;
void main(){ vec2 q=vec2(gl_VertexID&1,gl_VertexID>>1); k=kc.x; col=unpackUnorm4x8_(kc.y); uint g=kc.x-32u; uv=(vec2(g%16u,g/16u)+q)/vec2(16,6); vec2 p=r.xy+q*r.zw; gl_Position=vec4(p.x*V.x-1.,1.-p.y*V.y,0,1);}";
const GUI_F: &str = "#version 330 core
flat in uint k; in vec2 uv; in vec4 col; out vec4 o; uniform sampler2D T; uniform int mode;
void main(){ if(k==0u){o=col;return;} float d=texture(T,uv).r; float a;
 if(mode==0){ float w=max(fwidth(d),1e-4); a=clamp((d-0.5)/w+0.5,0.,1.); }
 else { vec2 dUV=vec2(dFdx(uv.x),dFdy(uv.y)); float px=max(length(dUV*vec2(256,192)),1.); float s=0.5/px*2.; a=smoothstep(0.5-s,0.5+s,d); } // SDFFont.h formula
 o=vec4(col.rgb,col.a*a);}";
const COMMON: &str = "#version 330 core
uniform mat4 M; uniform samplerBuffer P; const vec3 R=vec3(1,0,0),U=vec3(0,1,0);\n";
const SPH_V: &str = "out vec2 q; flat out vec4 c; flat out vec3 col; void main(){ c=texelFetch(P,gl_InstanceID); q=vec2(gl_VertexID&1,gl_VertexID>>1)*2.-1.; col=gl_InstanceID%3==0?vec3(.9,.2,.2):vec3(.75); gl_Position=M*vec4(c.xyz+vec3(q*c.w,0),1);}";
const SPH_F: &str = "in vec2 q; flat in vec4 c; flat in vec3 col; out vec4 o; void main(){ float r2=dot(q,q); if(r2>1.) discard; vec3 n=vec3(q,sqrt(1.-r2)); vec4 h=M*vec4(c.xyz+n*c.w,1); gl_FragDepth=h.z/h.w*.5+.5; o=vec4(col*(.3+.7*max(dot(n,normalize(vec3(.3,.5,.8))),0.)),1);}";
const BND_V: &str = "layout(location=0) in ivec2 ij; out float s; void main(){ vec3 a=texelFetch(P,ij.x).xyz,b=texelFetch(P,ij.y).xyz; vec2 q=vec2(gl_VertexID&1,gl_VertexID>>1); vec3 d=normalize(vec3(-(b-a).y,(b-a).x,0)+1e-6); s=q.y*2.-1.; gl_Position=M*vec4(mix(a,b,q.x)+d*s*.12,1);}";
const BND_F: &str = "in float s; out vec4 o; void main(){ o=vec4(vec3(.45)*(.4+.6*sqrt(1.-s*s)),1);}";
const LAB_V: &str = "layout(location=0) in ivec4 l; out vec2 uv; void main(){ vec4 p=texelFetch(P,l.x); vec2 q=vec2(gl_VertexID&1,gl_VertexID>>1); int g=l.z-32; uv=(vec2(g%16,g/16)+vec2(q.x,1.-q.y))/vec2(16,6); gl_Position=M*vec4(p.xyz+vec3((float(l.y)-l.w*.5+q.x)*.32,(q.y-.5)*.64,p.w*1.05),1);}";
const LAB_F: &str = "in vec2 uv; out vec4 o; uniform sampler2D T; void main(){ float d=texture(T,uv).r; float a=clamp((d-.5)/max(fwidth(d),1e-4)+.5,0.,1.); if(a<.02) discard; o=vec4(0,0,0,a);}";
const BLIT_V: &str = "#version 330 core
uniform vec4 r; uniform vec4 V; out vec2 uv; void main(){ vec2 q=vec2(gl_VertexID&1,gl_VertexID>>1); uv=vec2(q.x,1.-q.y); vec2 p=r.xy+q*r.zw; gl_Position=vec4(p.x*V.x-1.,1.-p.y*V.y,0,1);}";
const BLIT_F: &str = "#version 330 core
in vec2 uv; uniform sampler2D T; out vec4 o; void main(){ o=texture(T,uv);}";
#[repr(C)] #[derive(Clone, Copy)] struct Prim { r: [f32; 4], k: u32, c: u32 }
fn bytes<T>(v: &[T]) -> (isize, *const c_void) { (std::mem::size_of_val(v) as isize, v.as_ptr() as _) }
unsafe fn prog(g: &Gl, vs: &str, fs: &str) -> u32 { let p = g.glCreateProgram(); for (t, s) in [(0x8B31, vs), (0x8B30, fs)] { let s = s.replace("unpackUnorm4x8_(kc.y)", "vec4(kc.y>>16&255u,kc.y>>8&255u,kc.y&255u,kc.y>>24)/255."); let c = CString::new(s).unwrap(); let h = g.glCreateShader(t); g.glShaderSource(h, 1, &c.as_ptr(), null()); g.glCompileShader(h); let mut ok = 0; g.glGetShaderiv(h, 0x8B81, &mut ok); if ok == 0 { let mut b = vec![0u8; 2048]; g.glGetShaderInfoLog(h, 2048, &mut 0, b.as_mut_ptr()); panic!("shader compile failed:\n{}\n{}", c.to_str().unwrap(), String::from_utf8_lossy(&b)); } g.glAttachShader(p, h); } g.glLinkProgram(p); let mut ok = 0; g.glGetProgramiv(p, 0x8B82, &mut ok); assert!(ok != 0, "link failed"); p }
unsafe fn loc(g: &Gl, p: u32, n: &str) -> i32 { let c = CString::new(n).unwrap(); g.glGetUniformLocation(p, c.as_ptr()) }
unsafe fn buf(g: &Gl, t: u32, s: isize, d: *const c_void) -> u32 { let mut b = 0; g.glGenBuffers(1, &mut b); g.glBindBuffer(t, b); g.glBufferData(t, s, d, 0x88E8); b }
unsafe fn tex(g: &Gl, w: i32, h: i32, ifmt: i32, fmt: u32, d: *const c_void) -> u32 { let mut t = 0; g.glGenTextures(1, &mut t); g.glBindTexture(0x0DE1, t); g.glPixelStorei(0x0CF5, 1); g.glTexImage2D(0x0DE1, 0, ifmt, w, h, 0, fmt, 0x1401, d); for (p, v) in [(0x2801, 0x2601), (0x2800, 0x2601), (0x2802, 0x812F), (0x2803, 0x812F)] { g.glTexParameteri(0x0DE1, p, v); } t }
unsafe fn fbo(g: &Gl, t: u32) -> u32 { let mut f = 0; g.glGenFramebuffers(1, &mut f); g.glBindFramebuffer(0x8D40, f); g.glFramebufferTexture2D(0x8D40, 0x8CE0, 0x0DE1, t, 0); assert_eq!(g.glCheckFramebufferStatus(0x8D40), 0x8CD5); f }
fn rect(v: &mut Vec<Prim>, x: f32, y: f32, w: f32, h: f32, c: u32) { v.push(Prim { r: [x, y, w, h], k: 0, c }); }
fn text(v: &mut Vec<Prim>, x: f32, y: f32, s: f32, c: u32, t: &str) { for (i, b) in t.bytes().enumerate() { if b > 32 { v.push(Prim { r: [x + i as f32 * s, y, s, s * 2.], k: b as u32, c }); } } }
const NP: usize = 20; const NR: usize = 10; const PW: f32 = 240.; const PH: f32 = 176.; const CAP: usize = 512; // 20 panels x 10 sliders
fn panel(v: &mut Vec<Prim>, x: f32, y: f32, ip: usize, t: f32) { v.clear(); rect(v, x, y, PW, PH, 0xFFA0A0A0); text(v, x + 2., y, 8., 0xFF000000, "Panel"); for i in 0..NR { let yy = y + 16. + i as f32 * 16.; let f = ((t + i as f32 + ip as f32) * 0.37).sin() * 0.5 + 0.5; rect(v, x, yy, PW * f, 15., 0xFF40C040); text(v, x + 2., yy, 8., 0xFF000000, &format!("param_{i:02}: {:.4}", f * 10.)); } assert!(v.len() <= CAP); }
fn main() { unsafe {
    let t0 = Instant::now(); assert_eq!(SDL_Init(0x20), 0, "SDL_Init: {:?}", CStr::from_ptr(SDL_GetError()));
    for (a, v) in [(17, 3), (18, 3), (21, 1), (6, 24)] { SDL_GL_SetAttribute(a, v); }
    let (w, h) = (1280i32, 800i32); let show = std::env::args().any(|a| a == "--show"); let ti = CString::new("probe").unwrap(); let win = SDL_CreateWindow(ti.as_ptr(), 100, 100, w, h, 2 | if show { 4 } else { 8 }); let cx = SDL_GL_CreateContext(win); assert!(!cx.is_null(), "GL context: {:?}", CStr::from_ptr(SDL_GetError())); let g = &Gl::load(); SDL_GL_SetSwapInterval(0);
    println!("GL {:?} {:?}  startup {:.1} ms", CStr::from_ptr(g.glGetString(0x1F01)), CStr::from_ptr(g.glGetString(0x1F02)), t0.elapsed().as_secs_f64() * 1e3);
    let target = tex(g, w, h, 0x8058, 0x1908, null()); let mut dep = 0; g.glGenTextures(1, &mut dep); g.glBindTexture(0x0DE1, dep); g.glTexImage2D(0x0DE1, 0, 0x8CAC, w, h, 0, 0x1902, 0x1406, null()); let main_fb = fbo(g, target); g.glFramebufferTexture2D(0x8D40, 0x8D00, 0x0DE1, dep, 0); assert_eq!(g.glCheckFramebufferStatus(0x8D40), 0x8CD5); g.glViewport(0, 0, w, h);
    let font = tex(g, 256, 192, 0x8229, 0x1903, FONT.as_ptr() as _); let gp = prog(g, GUI_V, GUI_F); let (uv, um) = (loc(g, gp, "V"), loc(g, gp, "mode")); let bp = prog(g, BLIT_V, BLIT_F);
    let mut vao = 0; g.glGenVertexArrays(1, &mut vao); g.glBindVertexArray(vao); let vb = buf(g, 0x8892, (NP * CAP * 24) as isize, null());
    g.glEnableVertexAttribArray(0); g.glVertexAttribPointer(0, 4, 0x1406, 0, 24, null()); g.glVertexAttribDivisor(0, 1); g.glEnableVertexAttribArray(1); g.glVertexAttribIPointer(1, 2, 0x1405, 24, 16 as _); g.glVertexAttribDivisor(1, 1);
    let pos = |ip: usize| ((ip % 5) as f32 * 252. + 10., (ip / 5) as f32 * 196. + 8.);
    let mut v: Vec<Prim> = Vec::with_capacity(CAP); let mut q = 0; g.glGenQueries(1, &mut q);
    let ptex: Vec<(u32, u32)> = (0..NP).map(|_| { let t = tex(g, PW as i32, PH as i32, 0x8058, 0x1908, null()); (t, fbo(g, t)) }).collect();
    let gui_state = || { g.glUseProgram(gp); g.glBindVertexArray(vao); g.glBindBuffer(0x8892, vb); g.glBindTexture(0x0DE1, font); g.glDisable(0x0B71); g.glEnable(0x0BE2); g.glBlendFunc(0x0302, 0x0303); g.glUniform1i(um, 0); g.glUniform4f(uv, 2. / w as f32, 2. / h as f32, 0., 0.); };
    // each panel owns a fixed slot of CAP prims; unused prims are zero-size quads
    let up = |v: &mut Vec<Prim>, ip: usize| { let n = v.len(); v.resize(CAP, Prim { r: [0.; 4], k: 0, c: 0 }); let (s, p) = bytes(v); g.glBufferSubData(0x8892, (ip * CAP * 24) as isize, s, p); n };
    gui_state(); let mut np = 0; for ip in 0..NP { let (x, y) = pos(ip); panel(&mut v, x, y, ip, 0.); np += up(&mut v, ip); }
    println!("GUI: {NP} panels, {} sliders, {np} primitives (rect+glyph), slot buffer {} KB, panel textures {} KB", NP * NR, NP * CAP * 24 / 1024, NP * (PW * PH) as usize * 4 / 1024);
    let rtex = |v: &mut Vec<Prim>, ip: usize, t: f32| { panel(v, 0., 0., ip, t); let n = up(v, 0); g.glBindFramebuffer(0x8D40, ptex[ip].1); g.glViewport(0, 0, PW as i32, PH as i32); g.glUniform4f(uv, 2. / PW, 2. / PH, 0., 0.); g.glDrawArraysInstanced(5, 0, 4, n as i32); g.glBindFramebuffer(0x8D40, main_fb); g.glViewport(0, 0, w, h); };
    let names = ["A rebuild all panels every frame ", "B cached buffer, 1 panel dirty   ", "C cached buffer, nothing dirty   ", "D panel textures, 1 panel dirty  ", "E panel textures, nothing dirty  "];
    for (m, nm) in names.iter().enumerate() { if m == 3 { gui_state(); for ip in 0..NP { rtex(&mut v, ip, 0.); } } if m < 3 { gui_state(); for ip in 0..NP { let (x, y) = pos(ip); panel(&mut v, x, y, ip, 0.); up(&mut v, ip); } }
        let (mut cpu, mut gpu) = (vec![], vec![]); for f in 0..400 { g.glBindFramebuffer(0x8D40, main_fb); g.glClearColor(0.2, 0.2, 0.25, 1.); g.glClear(0x4100); g.glFinish(); let t = Instant::now(); g.glBeginQuery(0x88BF, q); let ft = f as f32 * 0.1; gui_state();
            match m { 0 => for ip in 0..NP { let (x, y) = pos(ip); panel(&mut v, x, y, ip, ft); up(&mut v, ip); }, 1 => { let ip = f % NP; let (x, y) = pos(ip); panel(&mut v, x, y, ip, ft); up(&mut v, ip); } 3 => rtex(&mut v, f % NP, ft), _ => {} }
            if m < 3 { g.glDrawArraysInstanced(5, 0, 4, (NP * CAP) as i32); } else { g.glUseProgram(bp); g.glUniform4f(loc(g, bp, "V"), 2. / w as f32, 2. / h as f32, 0., 0.); let lr = loc(g, bp, "r"); for ip in 0..NP { let (x, y) = pos(ip); g.glBindTexture(0x0DE1, ptex[ip].0); g.glUniform4f(lr, x, y, PW, PH); g.glDrawArrays(5, 0, 4); } }
            g.glEndQuery(0x88BF); let c = t.elapsed().as_secs_f64() * 1e6; let mut ns = 0; g.glGetQueryObjectui64v(q, 0x8866, &mut ns); if f >= 100 { cpu.push(c); gpu.push(ns as f64 * 1e-3); } }
        cpu.sort_by(f64::total_cmp); gpu.sort_by(f64::total_cmp); println!("{nm} CPU {:7.1} us   GPU {:7.1} us  (median of 300)", cpu[150], gpu[150]); }
    let shot = |n: &str| { let mut b = vec![0u8; (w * h * 3) as usize]; g.glPixelStorei(0x0D05, 1); g.glReadPixels(0, 0, w, h, 0x1907, 0x1401, b.as_mut_ptr() as _); let mut o = format!("P6\n{w} {h}\n255\n").into_bytes(); for r in b.chunks((w * 3) as usize).rev() { o.extend(r); } std::fs::write(n, o).unwrap(); };
    let out = std::env::args().nth(1).expect("usage: probe <outdir> [--show]");
    gui_state(); g.glClear(0x4100); for ip in 0..NP { let (x, y) = pos(ip); panel(&mut v, x, y, ip, 0.); up(&mut v, ip); } g.glDrawArraysInstanced(5, 0, 4, (NP * CAP) as i32); shot(&format!("{out}/gui.ppm"));
    g.glClearColor(1., 1., 1., 1.); g.glClear(0x4100); for mode in 0..2 { v.clear(); let mut y = 10.; for s in [6., 8., 12., 24., 60.] { text(&mut v, 10. + 640. * mode as f32, y, s, 0xFF000000, if s > 30. { "Rag8%@" } else { "Energy: -12.345 eV {C6H6}" }); y += s * 2.2 + 6.; } let n = up(&mut v, 0); g.glUniform1i(um, mode); g.glDrawArraysInstanced(5, 0, 4, n as i32); } shot(&format!("{out}/sdf.ppm"));
    // 3D: one position buffer; bonds and labels hold only atom indices
    for nx in [12usize, 320] { let na = nx * nx; let mut p = vec![[0f32; 4]; na]; let (mut b, mut l) = (vec![], vec![]); for i in 0..na { let (x, y) = (i % nx, i / nx); if x + 1 < nx { b.push([i as i32, i as i32 + 1]); } if y + 1 < nx { b.push([i as i32, (i + nx) as i32]); } let s = i.to_string(); for (k, c) in s.bytes().enumerate() { l.push([i as i32, k as i32, c as i32, s.len() as i32]); } }
        let pb = buf(g, 0x8C2A, (na * 16) as isize, null()); let mut pt = 0; g.glGenTextures(1, &mut pt); g.glActiveTexture(0x84C1); g.glBindTexture(0x8C2A, pt); g.glTexBuffer(0x8C2A, 0x8814, pb); g.glActiveTexture(0x84C0); g.glBindTexture(0x0DE1, font);
        let mk = |n: i32, s: isize, d: *const c_void| { let mut a = 0; g.glGenVertexArrays(1, &mut a); g.glBindVertexArray(a); buf(g, 0x8892, s, d); g.glEnableVertexAttribArray(0); g.glVertexAttribIPointer(0, n, 0x1404, 0, null()); g.glVertexAttribDivisor(0, 1); a }; let (bs, bd) = bytes(&b); let (ls, ld) = bytes(&l); let (va_b, va_l) = (mk(2, bs, bd), mk(4, ls, ld));
        let ps: Vec<u32> = [(SPH_V, SPH_F), (BND_V, BND_F), (LAB_V, LAB_F)].iter().map(|(a, f)| prog(g, &format!("{COMMON}{a}"), &format!("{COMMON}{f}"))).collect(); let sc = 2. / (nx as f32 * 1.4); let asp = h as f32 / w as f32; let m = [sc * asp, 0., 0., 0., 0., sc, 0., 0., 0., 0., -0.05, 0., 0., 0., 0., 1.];
        for &pr in &ps { g.glUseProgram(pr); g.glUniformMatrix4fv(loc(g, pr, "M"), 1, 0, m.as_ptr()); g.glUniform1i(loc(g, pr, "P"), 1); }
        let (mut cpu, mut gpu) = (vec![], vec![]); for f in 0..200 { g.glEnable(0x0B71); g.glClear(0x4100); g.glFinish(); let t = Instant::now(); g.glBeginQuery(0x88BF, q); for (i, a) in p.iter_mut().enumerate() { let (x, y) = ((i % nx) as f32, (i / nx) as f32); let c = nx as f32 * 0.5 - 0.5; *a = [(x - c) * 1.4, (y - c) * 1.4, (x * 0.7 + y * 0.4 + f as f32 * 0.1).sin() * 0.6, 0.45]; }
            g.glBindBuffer(0x8C2A, pb); let (s, d) = bytes(&p); g.glBufferData(0x8C2A, s, null(), 0x88E0); g.glBufferSubData(0x8C2A, 0, s, d);
            for (k, (va, n)) in [(vao, na), (va_b, b.len()), (va_l, l.len())].iter().enumerate() { if k == 2 { g.glEnable(0x0BE2); } else { g.glDisable(0x0BE2); } g.glUseProgram(ps[k]); g.glBindVertexArray(*va); g.glDrawArraysInstanced(5, 0, 4, *n as i32); }
            g.glEndQuery(0x88BF); let c = t.elapsed().as_secs_f64() * 1e6; let mut ns = 0; g.glGetQueryObjectui64v(q, 0x8866, &mut ns); if f >= 50 { cpu.push(c); gpu.push(ns as f64 * 1e-3); } }
        cpu.sort_by(f64::total_cmp); gpu.sort_by(f64::total_cmp); println!("3D: {na} atoms, {} bonds, {} label glyphs, all atoms moving: CPU {:.0} us (incl. computing+uploading {} KB positions)  GPU {:.0} us", b.len(), l.len(), cpu[75], na * 16 / 1024, gpu[75]); if nx == 12 { shot(&format!("{out}/mol.ppm")); } }
    assert_eq!(g.glGetError(), 0, "GL error"); if show { SDL_GL_SwapWindow(win); } SDL_Quit();
} }
