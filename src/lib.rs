//! slimgl: tiny OpenGL 3.3 graphics + GUI library for scientific visualization. System SDL2, no Rust dependencies.
//!
//! Layers, each depending only on those above it:
//! - [`math`]   plain-array vector helpers (`[f32;3]`, quaternion `[f32;4]` = x,y,z,w, column-major `[f32;16]`)
//! - [`sys`]    SDL2 window, events, clipboard
//! - [`gpu`]    GL loader, shader, instance buffer, texture, render target, timer, optional compute, PNG
//! - [`draw`]   2D primitives and text (`DrawList`), stored on the GPU as `Batch` (the modern display list)
//! - [`gui`]    retained widgets with an explicit cache flag per node
//! - [`view3d`] camera, `GraphView` (spheres, sticks, labels, arrows sharing one position texture), lines, meshes, picking
//!
//! All public functions take plain slices. `#[repr(C)]` vectors of the same layout (e.g. `numtypes::Vec4f`) can be passed with
//! `bytemuck::cast_slice` at no cost. Colours are `0xAARRGGBB`; use [`rgb`] for an opaque `0xRRGGBB`.
pub mod math;
pub mod sys;
pub mod gpu;
pub mod draw;
pub mod gui;
pub mod view3d;
pub mod gizmo;
pub mod bvh;
pub mod sdf;
pub mod solid;
pub mod round;
pub mod patch;
pub mod nurbs;
pub mod dome;
pub mod far;
pub mod layers;
pub mod scene;
pub mod bind;
pub mod curve;
pub mod field;
pub mod map;
pub mod files;

pub use bind::{Binds, Formula, Props};
pub use bvh::Bvh;
pub use curve::Curve;
pub use draw::{Batch, Draw2, DrawList};
pub use field::Field;
pub use files::FileDialog;
pub use gizmo::{Gizmo, Step, Tool};
pub use gpu::{Atlas, Gl, Shader, Target, Tex, VBuf};
pub use gui::{Cache, Ev, Gui, Id, Side};
pub use dome::Dome;
pub use far::Far;
pub use layers::{Edges, Layers, Slabs, Steady};
pub use scene::Scene;
pub use sdf::March;
pub use map::Map;
pub use nurbs::{Quad, Quads};
pub use patch::{sheet, Patch, Patches};
pub use round::{Piece, Rounds};
pub use solid::{Form, Solid, Solids};
pub use sys::{Event, Keys, Window};
pub use view3d::{Camera, GraphView, Lines, Material, Mesh, PointStyle, Stick, Trails, View};

/// Opaque colour from `0xRRGGBB`.
#[inline(always)] pub const fn rgb(c: u32) -> u32 { c | 0xFF00_0000 }
/// Replace alpha (0-255).
#[inline(always)] pub const fn alpha(c: u32, a: u32) -> u32 { (c & 0x00FF_FFFF) | (a << 24) }
/// Distinct colour for each index: steps of the golden angle around the colour circle. For groups, clusters, curves.
pub fn color_of(i: usize) -> u32 { let h = (i as f32 * 0.618_034).fract() * 6.; let f = |k: f32| { let x = (h + k) % 6.; 0.95 - 0.6 * (x.min(4. - x).clamp(0., 1.)) }; rgbf(f(5.), f(3.), f(1.)) }
/// Colour from floats in 0..1. Values outside are saturated, as in any 8-bit colour.
#[inline(always)] pub fn rgbf(r: f32, g: f32, b: f32) -> u32 { let f = |x: f32| (x.clamp(0., 1.) * 255. + 0.5) as u32; 0xFF00_0000 | f(r) << 16 | f(g) << 8 | f(b) }
