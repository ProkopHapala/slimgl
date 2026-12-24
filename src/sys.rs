//! Window, events and clipboard through hand-written SDL2 bindings (only the ~25 functions we use).
#![allow(non_snake_case)]
use crate::gpu::{Gl, GpuTimer, Target};
use std::{ffi::{c_char, c_int, c_void, CStr, CString}, ptr::{null, null_mut}, rc::Rc, time::Instant};

#[link(name = "SDL2")]
extern "C" {
    fn SDL_InitSubSystem(f: u32) -> c_int;
    fn SDL_QuitSubSystem(f: u32);
    fn SDL_GetError() -> *const c_char;
    fn SDL_CreateWindow(t: *const c_char, x: c_int, y: c_int, w: c_int, h: c_int, f: u32) -> *mut c_void;
    fn SDL_DestroyWindow(w: *mut c_void);
    fn SDL_SetWindowTitle(w: *mut c_void, t: *const c_char);
    fn SDL_GL_SetAttribute(a: c_int, v: c_int) -> c_int;
    fn SDL_GL_CreateContext(w: *mut c_void) -> *mut c_void;
    fn SDL_GL_DeleteContext(c: *mut c_void);
    pub(crate) fn SDL_GL_GetProcAddress(n: *const c_char) -> *mut c_void;
    fn SDL_GL_SwapWindow(w: *mut c_void);
    fn SDL_GL_SetSwapInterval(i: c_int) -> c_int;
    fn SDL_PollEvent(e: *mut RawEvent) -> c_int;
    fn SDL_WaitEvent(e: *mut RawEvent) -> c_int;
    fn SDL_StartTextInput();
    fn SDL_GetClipboardText() -> *mut c_char;
    fn SDL_SetClipboardText(t: *const c_char) -> c_int;
    fn SDL_free(p: *mut c_void);
}
const INIT_VIDEO: u32 = 0x20;
fn sdl_err() -> String { unsafe { CStr::from_ptr(SDL_GetError()).to_string_lossy().into_owned() } }

/// SDL_Event is a 56-byte union; fields are read at the byte offsets given in SDL_events.h.
#[repr(C, align(8))] struct RawEvent([u8; 56]);
impl RawEvent {
    fn i32(&self, o: usize) -> i32 { i32::from_ne_bytes(self.0[o..o + 4].try_into().unwrap()) }
    fn u16(&self, o: usize) -> u16 { u16::from_ne_bytes(self.0[o..o + 2].try_into().unwrap()) }
}

/// Key codes (SDL_Keycode). Printable keys are their lower-case ASCII code, e.g. `b'a' as i32`.
pub mod key {
    const S: i32 = 1 << 30;
    pub const BACKSPACE: i32 = 8; pub const TAB: i32 = 9; pub const RETURN: i32 = 13; pub const ESCAPE: i32 = 27; pub const SPACE: i32 = 32; pub const DELETE: i32 = 127;
    pub const F1: i32 = 58 | S; pub const F12: i32 = 69 | S; pub const HOME: i32 = 74 | S; pub const PAGEUP: i32 = 75 | S; pub const END: i32 = 77 | S; pub const PAGEDOWN: i32 = 78 | S;
    pub const RIGHT: i32 = 79 | S; pub const LEFT: i32 = 80 | S; pub const DOWN: i32 = 81 | S; pub const UP: i32 = 82 | S; pub const KP_ENTER: i32 = 88 | S;
    pub const SHIFT: u16 = 0x0003; pub const CTRL: u16 = 0x00C0; pub const ALT: u16 = 0x0300;
}
/// Key bindings as data, so that a program can list, show and change them. In the main loop: `match keys.hit(&e) { Some(SAVE) => .. }` with the numbers returned by `add`.
#[derive(Clone, Debug, Default)] pub struct Keys { /** action, key code, modifiers */ pub list: Vec<(String, i32, u16)> }
impl Keys {
    fn norm(m: u16) -> u16 { [key::SHIFT, key::CTRL, key::ALT].into_iter().filter(|g| m & g != 0).sum() }
    fn find(&self, k: i32, m: u16) -> Option<usize> { self.list.iter().position(|b| b.1 == k && b.2 == Self::norm(m)) }
    #[track_caller] pub fn add(&mut self, action: &str, k: i32, mods: u16) -> usize { if let Some(i) = self.find(k, mods) { panic!("key {} is used for both {:?} and {action:?}", self.text(i), self.list[i].0); } self.list.push((action.into(), k, Self::norm(mods))); self.list.len() - 1 }
    pub fn hit(&self, e: &Event) -> Option<usize> { if let Event::KeyDown { key, mods, .. } = e { self.find(*key, *mods) } else { None } }
    /// Use the key of this event for action `i`. False if it is only a modifier, or taken by another action.
    pub fn rebind(&mut self, i: usize, e: &Event) -> bool { let Event::KeyDown { key, mods, .. } = e else { return false }; if (224 | 1 << 30..=231 | 1 << 30).contains(key) || self.find(*key, *mods).is_some_and(|j| j != i) { return false; } self.list[i].1 = *key; self.list[i].2 = Self::norm(*mods); true }
    /// For example `Ctrl+Shift+S`.
    pub fn text(&self, i: usize) -> String { let (_, k, m) = self.list[i]; let mut s = String::new(); for (g, n) in [(key::CTRL, "Ctrl+"), (key::ALT, "Alt+"), (key::SHIFT, "Shift+")] { if m & g != 0 { s += n; } } match k { key::SPACE => s += "Space", 33..=126 => s.push((k as u8 as char).to_ascii_uppercase()), key::RETURN => s += "Enter", key::ESCAPE => s += "Esc", key::TAB => s += "Tab", key::BACKSPACE => s += "Backspace", key::DELETE => s += "Del", key::LEFT => s += "Left", key::RIGHT => s += "Right", key::UP => s += "Up", key::DOWN => s += "Down", key::HOME => s += "Home", key::END => s += "End", key::PAGEUP => s += "PgUp", key::PAGEDOWN => s += "PgDn", _ if (key::F1..=key::F12).contains(&k) => s += &format!("F{}", k - key::F1 + 1), _ => s += &format!("#{k}") } s }
}
pub const LEFT: u8 = 1; pub const MIDDLE: u8 = 2; pub const RIGHT: u8 = 3;

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Quit, Resize(i32, i32),
    KeyDown { key: i32, mods: u16, repeat: bool }, KeyUp { key: i32, mods: u16 }, Text(String),
    MouseMove { x: f32, y: f32, dx: f32, dy: f32, buttons: u32 }, // bit 0 left, 1 middle, 2 right
    MouseDown { button: u8, x: f32, y: f32, clicks: u8 }, MouseUp { button: u8, x: f32, y: f32 },
    Wheel { dy: f32, x: f32, y: f32 },
}

/// Owns the SDL window + GL context. Lives inside `Gl`, so it is destroyed only after the last GL object.
pub(crate) struct Context { win: *mut c_void, ctx: *mut c_void }
impl Drop for Context { fn drop(&mut self) { unsafe { SDL_GL_DeleteContext(self.ctx); SDL_DestroyWindow(self.win); SDL_QuitSubSystem(INIT_VIDEO); } } }

pub struct Window {
    pub gl: Rc<Gl>, pub w: i32, pub h: i32,
    pub events: Vec<Event>, pub mouse: [f32; 2],
    /// Number of finished frames.
    pub frame: usize,
    /// CPU time (ms) of the last frame between `begin` and `swap`, and GPU time (ms) of a recent frame.
    pub cpu_ms: f32, pub gpu_ms: f32,
    win: *mut c_void, t0: Instant, timer: GpuTimer, off: Option<Offscreen>,
}
struct Offscreen { target: Target, frames: usize, file: Option<String>, cpu: Vec<f32>, gpu: Vec<f32> }

impl Window {
    /// Visible, resizable window with vsync.
    pub fn new(title: &str, w: i32, h: i32) -> Window { Self::create(title, w, h, None) }
    /// Hidden window; frames go to an offscreen target. After `frames` frames `pump` returns false.
    pub fn offscreen(w: i32, h: i32, frames: usize) -> Window { Self::create("", w, h, Some((frames, None))) }
    /// Like `new`, but the command line may ask for an automatic run: `--shot out.png` (hidden, saves the last frame, prints
    /// median frame times), `--frames N` (default 60), `--size WxH`.
    pub fn from_args(title: &str, w: i32, h: i32) -> Window {
        let a: Vec<String> = std::env::args().collect();
        let opt = |n: &str| a.iter().position(|s| s == n).map(|i| a.get(i + 1).unwrap_or_else(|| panic!("option {n} needs a value")).clone());
        let (w, h) = opt("--size").map_or((w, h), |s| { let (x, y) = s.split_once('x').unwrap_or_else(|| panic!("--size expects WxH, got {s:?}")); (x.parse().expect("--size width"), y.parse().expect("--size height")) });
        let frames = opt("--frames").map_or(60, |s| s.parse().unwrap_or_else(|e| panic!("--frames {s:?}: {e}")));
        Self::create(title, w, h, opt("--shot").map(|f| (frames, Some(f))))
    }
    fn create(title: &str, w: i32, h: i32, off: Option<(usize, Option<String>)>) -> Window { unsafe {
        assert!(w > 0 && h > 0, "window size {w}x{h}");
        assert_eq!(SDL_InitSubSystem(INIT_VIDEO), 0, "SDL_Init failed: {}", sdl_err());
        for (a, v) in [(21, 1), (6, 24), (5, 1)] { SDL_GL_SetAttribute(a, v); } // core profile, 24-bit depth, double buffer
        let t = CString::new(title).expect("window title contains a NUL byte");
        let flags = 2 | 0x20 | if off.is_some() { 8 } else { 4 }; // OPENGL | RESIZABLE | HIDDEN or SHOWN
        let win = SDL_CreateWindow(t.as_ptr(), 0x2FFF0000, 0x2FFF0000, w, h, flags); assert!(!win.is_null(), "SDL_CreateWindow failed: {}", sdl_err());
        let mut ctx = null_mut();
        for (ma, mi) in [(4, 3), (3, 3)] { SDL_GL_SetAttribute(17, ma); SDL_GL_SetAttribute(18, mi); ctx = SDL_GL_CreateContext(win); if !ctx.is_null() { break; } } // 4.3 adds compute; 3.3 is all rendering needs
        assert!(!ctx.is_null(), "no OpenGL 3.3 core context: {}", sdl_err());
        let gl = Rc::new(Gl::load(Context { win, ctx }, w, h));
        SDL_GL_SetSwapInterval(off.is_none() as c_int); SDL_StartTextInput();
        let off = off.map(|(frames, file)| Offscreen { target: Target::new(&gl, w, h, true), frames, file, cpu: vec![], gpu: vec![] });
        Window { timer: GpuTimer::new(&gl), gl, w, h, events: vec![], mouse: [0.; 2], frame: 0, cpu_ms: 0., gpu_ms: 0., win, t0: Instant::now(), off }
    } }
    pub fn set_title(&self, t: &str) { let t = CString::new(t).expect("window title contains a NUL byte"); unsafe { SDL_SetWindowTitle(self.win, t.as_ptr()) } }
    pub fn is_offscreen(&self) -> bool { self.off.is_some() }

    /// Collect events into `self.events`. With `wait` it sleeps until something happens (idle GUI uses no CPU). Returns false on quit.
    pub fn pump(&mut self, wait: bool) -> bool {
        self.events.clear();
        if let Some(o) = &self.off { return self.frame < o.frames; } // automatic runs ignore the real mouse and keyboard
        let mut e = RawEvent([0; 56]);
        unsafe { if wait { assert_eq!(SDL_WaitEvent(&mut e), 1, "SDL_WaitEvent: {}", sdl_err()); self.translate(&e); } while SDL_PollEvent(&mut e) != 0 { self.translate(&e); } }
        !self.events.contains(&Event::Quit)
    }
    fn translate(&mut self, e: &RawEvent) {
        let ev = match e.i32(0) {
            0x100 => Event::Quit,
            0x200 if e.0[12] == 6 => { self.w = e.i32(16); self.h = e.i32(20); Event::Resize(self.w, self.h) } // SDL_WINDOWEVENT_SIZE_CHANGED
            0x300 => Event::KeyDown { key: e.i32(20), mods: e.u16(24), repeat: e.0[13] != 0 },
            0x301 => Event::KeyUp { key: e.i32(20), mods: e.u16(24) },
            0x303 => Event::Text(CStr::from_bytes_until_nul(&e.0[12..44]).expect("SDL text event without terminator").to_string_lossy().into_owned()),
            0x400 => { self.mouse = [e.i32(20) as f32, e.i32(24) as f32]; Event::MouseMove { x: self.mouse[0], y: self.mouse[1], dx: e.i32(28) as f32, dy: e.i32(32) as f32, buttons: e.i32(16) as u32 } }
            0x401 => Event::MouseDown { button: e.0[16], x: e.i32(20) as f32, y: e.i32(24) as f32, clicks: e.0[18] },
            0x402 => Event::MouseUp { button: e.0[16], x: e.i32(20) as f32, y: e.i32(24) as f32 },
            0x403 => Event::Wheel { dy: e.i32(20) as f32, x: self.mouse[0], y: self.mouse[1] },
            _ => return, // other SDL events (joystick, audio, ...) are of no interest
        };
        self.events.push(ev);
    }

    /// Start a frame: bind the window (or the offscreen target) and clear it.
    pub fn begin(&mut self, color: u32) {
        self.t0 = Instant::now();
        match &self.off { Some(o) => o.target.bind(), None => self.gl.bind_fbo(0, self.w, self.h) }
        self.timer.begin(); self.gl.clear(color);
    }
    /// Finish the frame, check for GL errors and show it.
    pub fn swap(&mut self) {
        self.timer.end(); self.gl.check("frame"); self.cpu_ms = self.t0.elapsed().as_secs_f32() * 1e3; self.frame += 1;
        let Some(o) = &mut self.off else { if let Some(t) = self.timer.poll() { self.gpu_ms = t; } unsafe { SDL_GL_SwapWindow(self.win) }; return };
        self.gpu_ms = self.timer.wait(); o.cpu.push(self.cpu_ms); o.gpu.push(self.gpu_ms); // waiting is fine here and gives exact times
        if self.frame == o.frames { if let Some(f) = &o.file {
            crate::gpu::write_png(f, o.target.w, o.target.h, &o.target.pixels());
            let med = |v: &mut Vec<f32>| { v.sort_by(f32::total_cmp); v[v.len() / 2] };
            println!("saved {f}  {}x{}  {} frames, median CPU {:.3} ms, GPU {:.3} ms  [{}]", o.target.w, o.target.h, o.frames, med(&mut o.cpu), med(&mut o.gpu), self.gl.renderer);
        } }
    }
    /// The offscreen target, for tests that read pixels back.
    pub fn target(&self) -> &Target { &self.off.as_ref().expect("Window::target() needs an offscreen window").target }
}

pub fn clipboard() -> String { unsafe { let p = SDL_GetClipboardText(); if p.is_null() { panic!("SDL_GetClipboardText: {}", sdl_err()); } let s = CStr::from_ptr(p).to_string_lossy().into_owned(); SDL_free(p as _); s } }
pub fn set_clipboard(s: &str) { let c = CString::new(s).expect("clipboard text contains a NUL byte"); unsafe { assert_eq!(SDL_SetClipboardText(c.as_ptr()), 0, "SDL_SetClipboardText: {}", sdl_err()); } }
#[allow(unused)] const _: *const c_void = null();
