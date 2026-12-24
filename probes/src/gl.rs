#![allow(non_snake_case, non_camel_case_types, dead_code)]
use std::ffi::{c_char, c_int, c_void, CString};
#[link(name = "SDL2")]
extern "C" {
    pub fn SDL_Init(f: u32) -> c_int; pub fn SDL_Quit(); pub fn SDL_GetError() -> *const c_char;
    pub fn SDL_CreateWindow(t: *const c_char, x: c_int, y: c_int, w: c_int, h: c_int, f: u32) -> *mut c_void;
    pub fn SDL_GL_SetAttribute(a: c_int, v: c_int) -> c_int; pub fn SDL_GL_CreateContext(w: *mut c_void) -> *mut c_void;
    pub fn SDL_GL_GetProcAddress(n: *const c_char) -> *mut c_void; pub fn SDL_GL_SwapWindow(w: *mut c_void); pub fn SDL_GL_SetSwapInterval(i: c_int) -> c_int;
    pub fn SDL_PollEvent(e: *mut [u64; 7]) -> c_int;
}
macro_rules! gl { ($($n:ident($($a:ident:$t:ty),*) $(-> $r:ty)?;)*) => {
    pub struct Gl { $($n: unsafe extern "system" fn($($t),*) $(-> $r)?),* }
    impl Gl {
        pub unsafe fn load() -> Gl { Gl { $($n: { let c = CString::new(stringify!($n)).unwrap(); let p = SDL_GL_GetProcAddress(c.as_ptr()); assert!(!p.is_null(), "GL entry point {} missing", stringify!($n)); std::mem::transmute::<*mut c_void, _>(p) }),* } }
        $(#[inline(always)] pub unsafe fn $n(&self, $($a:$t),*) $(-> $r)? { (self.$n)($($a),*) })*
    } } }
gl! {
    glGetString(n:u32) -> *const c_char; glGetError() -> u32; glEnable(c:u32); glDisable(c:u32); glBlendFunc(a:u32,b:u32); glViewport(x:i32,y:i32,w:i32,h:i32); glClearColor(r:f32,g:f32,b:f32,a:f32); glClear(m:u32); glFinish();
    glCreateShader(t:u32) -> u32; glShaderSource(s:u32,n:i32,p:*const *const c_char,l:*const i32); glCompileShader(s:u32); glGetShaderiv(s:u32,p:u32,v:*mut i32); glGetShaderInfoLog(s:u32,n:i32,l:*mut i32,b:*mut u8);
    glCreateProgram() -> u32; glAttachShader(p:u32,s:u32); glLinkProgram(p:u32); glGetProgramiv(p:u32,q:u32,v:*mut i32); glUseProgram(p:u32); glGetUniformLocation(p:u32,n:*const c_char) -> i32;
    glUniform1i(l:i32,v:i32); glUniform1f(l:i32,v:f32); glUniform4f(l:i32,a:f32,b:f32,c:f32,d:f32); glUniformMatrix4fv(l:i32,n:i32,t:u8,v:*const f32);
    glGenBuffers(n:i32,b:*mut u32); glBindBuffer(t:u32,b:u32); glBufferData(t:u32,s:isize,d:*const c_void,u:u32); glBufferSubData(t:u32,o:isize,s:isize,d:*const c_void);
    glGenVertexArrays(n:i32,v:*mut u32); glBindVertexArray(v:u32); glEnableVertexAttribArray(i:u32); glVertexAttribPointer(i:u32,n:i32,t:u32,z:u8,s:i32,o:*const c_void); glVertexAttribIPointer(i:u32,n:i32,t:u32,s:i32,o:*const c_void); glVertexAttribDivisor(i:u32,d:u32);
    glDrawArraysInstanced(m:u32,f:i32,n:i32,k:i32); glDrawArrays(m:u32,f:i32,n:i32);
    glGenTextures(n:i32,t:*mut u32); glActiveTexture(t:u32); glBindTexture(t:u32,x:u32); glTexImage2D(t:u32,l:i32,i:i32,w:i32,h:i32,b:i32,f:u32,y:u32,d:*const c_void); glTexParameteri(t:u32,p:u32,v:i32); glTexBuffer(t:u32,f:u32,b:u32); glPixelStorei(p:u32,v:i32);
    glGenFramebuffers(n:i32,f:*mut u32); glBindFramebuffer(t:u32,f:u32); glFramebufferTexture2D(t:u32,a:u32,x:u32,e:u32,l:i32); glCheckFramebufferStatus(t:u32) -> u32; glReadPixels(x:i32,y:i32,w:i32,h:i32,f:u32,t:u32,d:*mut c_void);
    glGenQueries(n:i32,q:*mut u32); glBeginQuery(t:u32,q:u32); glEndQuery(t:u32); glGetQueryObjectui64v(q:u32,p:u32,v:*mut u64);
}
