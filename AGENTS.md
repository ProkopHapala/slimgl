# slimgl - rules for agents

Read first: `DESIGN.md` sections 2 (decisions) and 4 (GUI caching), then `ToDo.md` (what comes next). Before writing something new, look in `RELATED_PROJECTS.md` for existing code to port. This library exists because wgpu + winit + egui made our programs large and slow to build. Small, simple and fast wins over complete or pretty.

## Decisions by the user; do not reopen them without asking
- No Rust dependencies. A new crate needs a written reason and a measured cost.
- System SDL2 + OpenGL 3.3 core. Not Vulkan, not wgpu. Compute (GL 4.3) is optional; drawing must never need it.
- No TrueType: one SDF font atlas.
- Caching is explicit, per GUI node (`Cache`). No automatic guessing.
- The browser is not a goal now but must stay possible: rules in DESIGN.md section 3.
- No application is ported before the library is ready. Do not edit the other repos.
- Never run `cargo publish`. Publishing is permanent and only the user does it.

## Code
- KISS. No wrappers without a use, no widget without a real application needing it. Compact code, long lines are fine, short names for mathematics.
- Public functions take plain slices and arrays. No molecules, trusses or other domain types in `src/`; those belong in `examples/`.
- `src/math.rs` is only for camera and picking. Real numerics belong to `numtypes`/`numcore` in SurfMol.
- **Fail loudly.** Panic with the place, the violated condition and the values. No silent fallback, no swallowed error, no clamping that hides a bad value.
- No GL object creation and no needless allocation in the frame loop.
- Each draw sets the state it needs through `gl.state(..)`.
- 3D draw order: solid, then lines, then translucent.
- A new shape met by the ray calls `place(..)` in the vertex shader and `hidden()` first in the fragment shader (DESIGN.md 5.9).

## Checking
- `cargo test --release` after every change (one 3D check alone: `cargo test --release --test checks -- sheets`). `tests/checks.rs` prints real numbers; when one is wrong, find the cause. Do not loosen the limit.
- Look at the pictures too: `debug/checks/*.png`, and `cargo run --release --example truss -- --shot debug/examples/truss.png --frames 220`.
- Both GPUs: prefix with `__NV_PRIME_RENDER_OFFLOAD=1 __GLX_VENDOR_LIBRARY_NAME=nvidia` for NVIDIA. Without compute: `MESA_GL_VERSION_OVERRIDE=3.3`.
- Real mouse and keyboard without disturbing the desktop: start `Xvfb :97 -screen 0 1100x700x24 +extension GLX` and send events with libXtst.
- Before trusting a timing, look at `nvidia-smi`: the GPU may be shared.
- Generated files go to `debug/<name>/` (ignored by git).
- Do not call something done without showing the check that proves it. Tick an item in `ToDo.md` only after the user has seen it.
- After porting something, update its status in `RELATED_PROJECTS.md`.

## Files
| File | Content |
|---|---|
| `src/sys.rs` | SDL2: window, events, clipboard, offscreen runs |
| `src/gpu.rs` | GL loader, `Shader`, `VBuf`, `Tex`, `Array4`, `Target`, timer, PNG |
| `src/draw.rs` | 2D primitives, text, `Batch` |
| `src/gui.rs` | widgets, layout, caching, input |
| `src/view3d.rs` | `Camera`, `Material` (light on all shapes), `GraphView`, `Lines`, `Mesh`, picking |
| `src/field.rs` | `Field`: heatmap, contours, surface, ground coloured by a piece of GLSL (`painted`); colour ramps |
| `src/solid.rs` | `Solids`: quadrics and quartics drawn exactly |
| `src/round.rs` | `Rounds`: turned parts and bevelled bodies with exact round edges |
| `src/patch.rs` | `Patches`: quadratic Bezier triangles met by the ray, no mesh, also coloured by a piece of GLSL (`painted`); `sheet`: smooth surfaces of them with uneven knots |
| `src/nurbs.rs` | `Quads`: B-spline and NURBS surfaces met by the ray, no mesh |
| `src/map.rs` | `Map`: static height maps from above or at limited tilt, dense or sparse |
| `src/sdf.rs` | signed distances on CPU and in GLSL, ray marching |
| `src/bvh.rs` | `Bvh`: tree of boxes for picking and selecting |
| `src/gizmo.rs` | move, turn, scale handles |
| `src/scene.rs` | `Scene`: tree of groups with pivots |
| `src/bind.rs` | `Binds`: sliders and formulas tied to named numbers while the program runs; `Formula`: one formula alone |
| `src/curve.rs` | `Curve`: splines to edit and to travel along |
| `src/layers.rs` | `Layers`: transparency in the right order; `Edges`: smooth outlines; `Steady`: no flicker while moving; `Slabs`: hidden pixels of ray-traced things rejected early |
| `src/far.rs` | `Far`: thousands of copies of a complicated thing, from pictures with depth |
| `src/dome.rs` | `Dome`: everything far away in tiles of pictures with depth around the player, renewed a few strips per frame; `Dome::soft` for clouds |
| `src/files.rs` | file dialog made of ordinary widgets |
| `src/font.bin` | made by `probes/fontgen/sdf.py` |
| `player/` | separate crate, the only one with a dependency (Rhai): demos described by scripts, `demos/*.rhai`. `src/world.rs`: the engine, moves and draws objects without the script; `src/api.rs`: what scripts can call; test: `cargo test --release --manifest-path player/Cargo.toml`. DESIGN.md 13 |
