---
type: Design
title: slimgl - lightweight OpenGL graphics + GUI library for scientific visualization
description: Shared replacement for wgpu + winit + egui in SurfMol, rusty_space_rocks, blood_of_civilization and learn_Rust
tags: [opengl, gui, sdf, sdl2, molecules, truss, binary-size]
timestamp: 2026-12-24
---

# slimgl - design document

**Status 2026-12-24:** first working version: window, 2D, GUI with cache flag, 3D views, optional compute, four examples. No application uses it yet, by decision: finish the library first. ToDo.md lists what is missing.

One small Rust library for 3D scientific graphics (molecules, trusses, trajectories, surfaces) **and** GUI (buttons, sliders, text boxes, tables), sharing the same primitives, font and buffers. Goals, in order: small binary, fast compile, low overhead, simple code. Looking fancy is not a goal.

## 1. Why

| Release build, this machine | SurfMol `editor` (wgpu + winit + egui) | Probe (SDL2 + GL 3.3 + SDF text) |
|---|---|---|
| Crates compiled | 209 | 1 |
| Clean build | 107 s wall, 1139 s CPU | 6 s |
| Stripped binary | 16.5 MB | 0.48 MB + system `libSDL2.so` (1.7 MB, shared) |

The finished `examples/molecules.rs` (GUI, table, text editing, picking, 3D) is a 0.65 MB binary. The library and all five examples build from clean in 4.3 s. The gap is caused by dependencies: wgpu (Vulkan bindings, WGSL compiler), winit, and the egui font stack (`vello_cpu`, `skrifa`). Our own code is around 1% of those binaries.

Earlier analysis:
- `rusty_space_rocks/BUILD_FOOTPRINT.md`: section 2.1 anatomy of a binary, 2.2 the font rasterizer, 2.3 egui alternatives
- `SurfMol/notes/labbooks/rust_target_reduction.md`: per-crate sizes
- `blood_of_civilization/experiments/slim_probes/RESULTS.md`: miniquad 0.54 MB, macroquad 0.93, miniquad + egui 2.74, eframe 7.7
- `blood_of_civilization/doc/AGENTS/notes/Memory_Issues/{alternative_gui,3d_renderer_alternatives,dependency_review}.md`
- `rusty_space_rocks/NOTES/rustgui_shared_library.md`: share wgpu + egui as one `.so`. Not started; it would hide the bloat, not remove it. Its module list is still useful.

`alternative_gui.md` section 4 decided **against** an own GUI (estimate 10,000+ lines). This document reverses that. The estimate fits a general toolkit, while our C++ `GUI.h` + `GUI.cpp` is about 1,600 lines, and section 6.1 shows how few widget types the Rust apps use.

## 2. Decisions

| Topic | Choice | Reason |
|---|---|---|
| Window, input, clipboard | System **SDL2**, hand-written FFI | Already used in C++; X11, Wayland, Windows, text input; no Rust crates |
| Graphics API | **OpenGL 3.3 core** baseline | Runs on everything we use; close to WebGL2 |
| Compute | **Optional**, GL 4.3 | Section 3 |
| GL loader | Our own macro over `SDL_GL_GetProcAddress` | 28 lines in the probe, instead of `glow`/`glutin` |
| Font | One 8-bit **SDF atlas** in the binary | 48 KB for 95 ASCII glyphs; no TrueType code at run time |
| Shaders | GLSL written to the common subset of 3.30 and ES 3.00 | Keeps the browser possible |
| Dependencies | Zero by default | A new crate needs a written reason and a measured cost |
| Vector types | Plain arrays in the public API | Section 2.1 |

Rejected: Vulkan (complexity), wgpu (size), miniquad (small and good, but hides the GL loader and has no compute, so we would maintain a fork; reconsider if the browser becomes the main target), microui (incomplete by its author's account, no 3D).

### 2.1 Mathematics: plain arrays at the boundary, no `glam`, no dependency on `numtypes`

What exists already:

| Where | What |
|---|---|
| SurfMol `crates/libs`, refactored 2026-08-25 (commit c1c84c7) | **The established hierarchy.** `numtypes` (vectors, matrices, aligned arrays, graph layouts; only `bytemuck`) -> `numcore` (eigenvalues, Cholesky, fast sin/cos), `pgraph`, `spacc` -> `moltopo`, `molff`, ... Described in `crates/libs/README.md` |
| rusty_space_rocks `sc_math` | A second, separate set of the same kind of types (+ `serde`), ported from the C++ headers |
| `glam` 0.29 | Used only in the cameras and gizmos of both repos, never in numerics. Marked "under review" in `SurfMol/CODEMAP.md` |

Why not `glam`: the numeric crates need guaranteed `#[repr(C)]` layouts, f64 first, a Vec4 that doubles as a quaternion, Vec2 as a complex number, and Vec6 as a box or symmetric tensor (`sc_math` README, `doc/TopicalAudit/math_types.md`). Size was the reason for dropping **`nalgebra`**, not `glam`: about 30 MB of build artifacts for two lines of code (`rust_target_reduction.md`). `glam` is 15 MB there.

Decision for slimgl:
- Public functions take slices of plain arrays: `&[[f32; 4]]`, `[f32; 3]`. `numtypes::Vec4f`, `sc_math::Vec3f` and C arrays have the same memory layout, so `bytemuck::cast_slice(&pos)` passes them without copying. `GraphView::set_pos_f64` takes `&[[f64; 3]]`, i.e. `Vec3d`, and converts relative to an origin.
- `src/math.rs` holds only what a camera and picking need (about 20 short functions). It must not grow into a third vector library.
- Reason: a crate on crates.io may not depend on unpublished crates. Using `numtypes` would force us to publish it first and freeze its interface. If `numtypes` is published some day, it can become an optional feature.
- **Trap:** `numtypes::Mat4f::ortho` and `look_at` target Vulkan/wgpu: depth 0..1 and row vectors. OpenGL needs depth -1..1. Do not use them with slimgl; use `Camera::view_proj`.
- Conventions agree with both libraries: quaternion x,y,z,w with w scalar, forward rotation `q v q^-1`.

## 3. Compute shaders, integrated GPUs and WASM

**Integrated GPUs are fine.** `probes/src/bin/caps.rs` ran a real 4.3 compute dispatch correctly on both GPUs here (Intel ADL GT2, which offers GL 4.6, and GTX 1650).

| Platform | Graphics | Compute |
|---|---|---|
| Linux, Windows, reasonably recent GPU | yes | yes (GL 4.3) |
| Very old integrated GPUs (roughly before Haswell; from memory, not checked) | yes | maybe not |
| macOS | yes, OpenGL stops at 4.1 | **no** |
| Browser, WebGL2 | yes, with the rules below | **no**; WebGL2 is based on ES 3.0, compute came in ES 3.1 |
| Browser, WebGPU | needs a second backend and WGSL shaders | yes |

So: ask for a 4.3 context, otherwise take 3.3, and expose `gpu.has_compute()`. Creating a compute program without support must **panic with a clear message**, never silently fall back. Rendering must never depend on compute. For heavy simulation we already have OpenCL, and `learn_Rust/examples/demo06_opencl_opengl_interop` shows OpenCL writing directly into a GL buffer.

**Rules that keep WebGL2 possible:**
- No texture buffers. Store positions in an ordinary RGBA32F 2D texture and read with `texelFetch`. Measured for 102,400 atoms: the same GPU time within 3%, and 40-90 us more CPU for upload.
- No geometry shaders, no `glLineWidth` above 1, no storage buffers outside the compute module.
- `gl_VertexID`, instancing, `texelFetch` and `gl_FragDepth` are all available.

The Rust route would be the `wasm32-unknown-emscripten` target, since Emscripten supplies SDL2 and GL ES 3. **Not tested**, and the toolchain is not installed here. The FireCore branches `render-rework` and `wasm-test` already moved the C++ drawing code to GL ES 3 and are the best reference.

## 4. How GUI caching works, with measurements

### 4.1 Why an image can win or lose

- **Geometry:** the GPU shades every layer: background, slider bar, then each glyph quad. Cost = area x number of layers, plus a font lookup per glyph pixel. Glyph quads cover only the text area, and each pixel needs just one texture read.
- **Image:** every panel pixel is read once from memory and written. The cost is constant whatever the content.

Neither is free, because both write every pixel of the panel. An SDF glyph pixel is not expensive either: the distance is **precomputed** in the texture, so it is one read plus a few operations.

### 4.2 Results

GPU time in us to redraw 6 panels of 400x384 px (90% of a 1280x800 window). Source: `probes/src/bin/cache.rs`.

| Content per panel | Intel: geometry | Intel: image | NVIDIA: geometry | NVIDIA: image |
|---|---|---|---|---|
| Background only | 45 | 60 | 25 | 27 |
| 100 chars | 52 | 58 | 25 | 24 |
| 300 chars | 66 | 58 | 34 | 24 |
| 1200 chars (full) | 126 | 59 | 75 | 27 |
| 1200 chars, 8 stacked layers | 464 | 60 | 233 | 33 |
| Expensive shader (64-step fractal) | 465 | 57 | 204 | 25 |

**Correction:** the first probe suggested that images are about 2x slower than geometry. That was misleading: it drew images with blending on and text-damaged alpha (4.3), and always ran the modes in the same order. Prerendered images are equal or faster except for nearly empty panels.

**Granularity** (Intel, 1200 chars):

| Cached unit | us |
|---|---|
| Whole screen, panel, or text row, opaque | 56-59 |
| Single glyph images, blended | 80 with correct alpha, 410 with damaged alpha |
| No image, SDF geometry | 126 |

From row to whole screen the drawing cost is the same, so granularity should follow **how often things change**, not drawing speed. Per-letter images make no sense, because the SDF atlas already is that cache.

**Refreshing** one cached panel costs the same as drawing its geometry once: about 20 us for 1200 chars (Intel). With `f` = fraction of frames in which the panel changes:

    image cost    = copy + f * geometry
    geometry cost = geometry
    use an image when  geometry * (1 - f) > copy        (copy is about 10 us per 400x384 panel on Intel)

**Scale:** the largest ordinary case here is 0.13 ms of a 16.7 ms frame. For simple panels the choice hardly matters. It matters for deep nesting, plots, heatmaps, molecule thumbnails and large tables. Not redrawing at all when nothing changed saves more than either.

### 4.3 Alpha rule

Drawing antialiased text into an image with ordinary blending leaves alpha < 1 at glyph edges. The image is then wrong when blended (the background shows through) and slow on Intel, which has to do real blending:

| 1200 chars, blended image, Intel | us |
|---|---|
| Naive alpha | 405 |
| Alpha kept at 1 | 105 |
| Blending off | 58 |

Rule: an opaque node keeps alpha = 1 and is copied with **blending off**. Translucent nodes would use premultiplied alpha; not implemented yet, all cached images are opaque.

### 4.4 The cache flag

Every node in the GUI tree (window, panel, nested panel, widget) has one explicit setting:

```rust
pub enum Cache {
    Inherit, // default for widgets: part of the nearest cached ancestor
    Geom,    // default for top-level panels: own primitive buffer
    Image,   // prerendered into its own texture
    Live,    // rebuilt every frame: cursor, hover, drag preview, fast-changing values
}
gui.cache(plot, Cache::Image);
```

Behaviour:
- `node.mark_dirty()` walks up to the nearest `Geom`/`Image` ancestor and rebuilds only that one. Enclosing `Image` ancestors are then recomposed using copies of their unchanged children.
- **Moving a node never makes it dirty.** Every node that is not `Inherit` owns one small primitive buffer (a "unit"), drawn with an offset and a clip rectangle as uniforms. Scrolling works the same way.
- Resizing makes a unit dirty, and so does anything moving inside it. A new layout compares old and new rectangles, so other units are not touched. A canvas whose size changed asks for new content with `Ev::Paint`.
- Changing the UI scale makes everything dirty. Layout stays in units of `scale` pixels; only primitives, node positions and the mouse are converted. Positions are rounded to whole pixels at every node, not per cached unit: otherwise a scale like 1.25 gave different pixels for different cache settings. Images are drawn 1:1 at whole-pixel positions, so text stays sharp.
- A `Live` child of an `Image` parent is drawn on top, not into the image.
- `Image` inside `Image` works to any depth: every image node has its own texture, and inner ones are updated first.
- `Geom` and `Image` give **identical pixels**; `tests/checks.rs` compares them exactly. This needs `gl_FragCoord` in the shader: interpolated coordinates round differently at different screen positions and gave differences of 1/255.
- A debug overlay (`gui.debug`, F12 in the GUI example) colours nodes by cache mode and flashes on rebuild, with counts of rebuilds, images, draws and primitives. The flag can then be set from evidence.

The first plan was one shared buffer with node indices and a texture atlas. One buffer and texture per unit is much simpler, removes the nesting limit, and costs only some tens of draw calls.

No automatic mode at first. The overlay will show whether one is needed.

**Memory:** 4 bytes per pixel, so 0.6 MB per 400x384 panel, against roughly 10-50 KB as geometry.

### 4.5 What the C++ does today

`GUIAbstractPanel::tryRender` compiles a **display list** (drawing commands, not pixels) per top-level panel. `MultiPanel` bakes its children into one list. That equals `Geom`, and is a good default. To improve:
- `moveBy` sets `redraw`, so dragging rebuilds the panel on every mouse move.
- Changing one slider rebuilds the whole `MultiPanel`. Acceptable, about 10 us of CPU in the probe.
- There is no image option for expensive content.
- The whole window is redrawn continuously, even when idle.

## 5. Architecture

```
app      your program
gui      nodes, widgets, layout, cache flag        view3d   GraphView, meshes, camera, gizmos, picking
draw     DrawList: rect, round box, line, glyph; Batch; images; font atlas
gpu      GL loader, shader, buffer, texture, framebuffer, optional compute, screenshot
sys      SDL2: window, input, clipboard, timer
```

One crate, with modules that depend only downwards. Domain crates (forcefields, truss solver) must not depend on it: they hand over plain slices. No domain types inside slimgl.

### 5.1 DrawList, replacing display lists

| Old GL | slimgl |
|---|---|
| `glNewList` ... `glEndList` | fill a `DrawList`, then `batch.set(&list)` |
| `glCallList(id)` | `d2.draw(&batch, offset, clip)` |
| `glDeleteLists` | drop the `Batch` |
| immediate mode | `d2.once(&list)` |
| the same in 3D | `Lines`, `Mesh`: record, `upload()`, `draw(&camera)` |

No GL objects are created in the frame loop; buffers are reallocated only when they must grow.

**Draw order in 3D:** solid objects, then `Lines`, then translucent meshes. Soft line edges that wrote depth cut gaps into girders drawn later.

### 5.2 GraphView: molecules, trusses, trajectories

Positions live in **one** texture (`xyz` + radius). Everything else stores **indices**:

| Layer | Per-instance data | Drawn as |
|---|---|---|
| Points | index, colour | ray-traced sphere, SDF marker or sprite |
| Bonds, sticks | `i, j`, colour, radius | ray-traced tube, cone or flat line |
| Labels | index, character, offset | SDF glyphs |
| Vectors (forces, velocities) | index + second texture | arrows |
| Selection | index list | enlarged translucent shell or outline |

Moving atoms = upload positions only. `examples/bench.rs`: 103,823 atoms, 304,842 sticks, 511,828 label characters, 1280x800, everything moving every frame. Milliseconds, median:

| Drawn | Intel ADL GT2: GPU | CPU | GTX 1650: GPU | CPU |
|---|---|---|---|---|
| Spheres | 3.9 | 2.1 | 1.1 | 0.5 |
| Ray-traced sticks | 7.3 | 2.5 | 4.1 | 1.2 |
| Flat sticks, 1.5 px | 3.1 | 1.5 | 1.1 | 0.7 |
| Spheres + ray-traced sticks | 8.0 | 2.6 | 4.5 | 1.9 |
| The same in perspective | 8.7 | 2.5 | 4.7 | 2.0 |
| Spheres + sticks + labels | 9.6 | 2.6 | 5.2 | 1.8 |

The GTX was about 20% busy with other programs. Spheres and sticks are exact ray intersections; depth agrees with rays computed on the CPU to 1e-4 of the depth range.

**Smooth outlines** (`GraphView::smooth`, on by default). The solid pass stops half a pixel inside the exact silhouette, then a thin fringe with falling coverage is blended along it, without writing depth. Only edges are drawn. Same bench, GPU ms:

| Drawn | Intel: hard | fringe | 4x multisampling | GTX 1650: hard | fringe | 4x multisampling |
|---|---|---|---|---|---|---|
| Spheres | 0.9 | 1.6 | 2.0 | 1.1 | 1.4 | 2.6 |
| Ray-traced sticks | 7.3 | 12.1 | 18.8 | 4.2-5.5 | 5.5 | 5.5 |
| Spheres + sticks | 8.1 | 13.4 | 20.6 | 4.9 | 6.5 | 7.4 |

The multisampling numbers are a lower limit: ray-traced edges would need coverage from the shader as well. Against a 4x larger reference the rms error at edges falls from 56 to 15 (orthographic) and from 55 to 19 (perspective), of 255. Still hard: open flat ends of sticks, seams where two bodies meet, triangle meshes. Draw other solid objects before a `GraphView`. The first bench line of the table above (3.9 ms for spheres on Intel) includes the GPU waking up; warmed up it is 0.9.

A compute shader can move points directly inside the position texture (`examples/particles.rs`), so nothing is copied.

This is **not a new idea for us**: `FireCore/web/common_js/MeshRenderer.js` already does it with `uPosTex`. Port that design.

### 5.3 Where to use SDFs and trees

- **SDF textures:** text, icons, point markers, rounded boxes, outlines.
- **Exact ray intersection in the fragment shader:** spheres, tubes, cones. Cheaper and more exact than marching an SDF.
- **SDF ray marching:** optional, for smooth or implicit surfaces.
- **KD-tree / BVH:** a separate CPU module for mouse picking, neighbour search and culling. Not needed for drawing. Start with a plain loop over atoms and add a tree when a measurement asks for it.

### 5.4 Far things from prerendered views (`Far`, idea of the user)

**Aim:** forests, cities, clouds and distant terrain that are too expensive for every frame. They are drawn rarely into textures, and each frame only combines those.

**The question was the error.** A thing seen from another angle than its picture shows ghosts when colours are mixed, and hidden parts are missing. Measured first, before building anything: three objects 480 pixels large, percentage of pixels that are clearly wrong (more than 30 of 255 in a colour). For scale: the true picture shifted by one pixel gives 4 % (mountain), 13 % (city of boxes), 18 % (tree of 5000 leaves).

| angle to the pictures | 3 pictures, colours mixed | 1 picture with depth | 3 pictures with depth |
|---|---|---|---|
| 1 degree | 6 / 18 / 16 | 4 / 8 / 13 | 1.8 / 4.6 / 9 |
| 5 degrees | 27 / 69 / 38 | 15 / 22 / 28 | 1.9 / 5.3 / 11 |
| 12 degrees | 57 / 105 / 44 | 33 / 42 / 48 | 1.9 / 7.4 / 12 |

With depth, and three pictures around the direction of view, the error hardly grows with the angle: what one picture cannot see behind an edge, another one can. So for copies of one thing no renewal is needed at all. (For a whole landscape around the player it is: section 5.10.) **13 x 13 pictures cover all directions once and for all, and serve any number of copies.**

**How it works.**
1. `render` draws the thing from `n` x `n` directions, the corners of a grid on an octahedron unfolded into a square. Colour and depth go into one texture, and again at 1/2, 1/4 and 1/8 of the size for copies further away.
2. Each copy is one square facing the eye. The vertex shader finds the three directions around the present one and their weights.
3. The fragment shader follows the ray through each picture texel by texel. In front of a texel and then below its height is a sure hit. Passing behind an edge means that this picture knows nothing.
4. The nearest sure hit wins, unless pictures of more weight looked straight through that place. Without this vote outlines grow by a pixel. If nobody is sure, the edge passed most closely is taken.
5. True depth is written, so copies cut correctly into each other and into the ground, and `Slabs` works.

**Time** at 1280x800, Intel / NVIDIA GTX 1650 (`examples/forest.rs`): 30 trees of 5040 ellipsoids drawn directly 28 / 8.4 ms, from pictures 1.2 / 0.7 ms; 20,000 trees (100 million ellipsoids) 14 / 9 ms; 60,000 trees 41 / 25 ms. All pictures of one tree take 0.2-0.5 s, once. Memory `12 n^2 size^2` bytes: 33 MB for 13 x 13 pictures of 128 pixels.

**Limits.**
- Sharp only up to `size` pixels on the screen; nearer copies become coarse and should be drawn directly.
- Loose things with deep gaps need more pictures, because the eye looks through gaps that no picture sees into. Hard case of 600 loose rings and discs at 480 pixels: 7 x 7 21 %, 13 x 13 12.6 %, 17 x 17 9.8 %, 21 x 21 9.4 % wrong, one pixel aside 11.9 %.
- The light is in the pictures, so it turns with a copy. That is right for the light of `shade`, which is fixed to the camera, as long as copies are turned around the vertical axis.
- Very distant copies glitter a little when moving, as direct drawing does: every pixel shows one leaf, not their mean.
- `Slabs` gains next to nothing here, since the shader is cheap.

**Deferred:** clouds (no single depth: mean depth weighted by opacity, premultiplied colour).

### 5.5 Maps larger than the memory of the GPU (deferred)

Seen from above or at limited tilt this is solved by `Map` as far as memory reaches: only tiles that exist take space, and the program may exchange them while running. What remains is loading by itself, and coarse levels for places where fine tiles are missing.

One float texture reaches 8192 x 8192 in 256 MB (its maxima add 85 MB). Beyond that: tiles of 512 x 512 in an `Atlas`-like texture, a small index texture from tile to slot, and coarser levels where tiles are missing. `Field::relief` walks a pyramid already, so only its lookup would change. To be done when a program needs it.

### 5.6 Surfaces met by the ray, without a mesh

A pixel solves for its own point. Nothing is triangulated and only a few numbers per part are uploaded, so changing a shape costs microseconds. Outlines are exact at any zoom. All of these write true depth and work inside `Layers`.

| | what it is | how the ray finds it |
|---|---|---|
| `Map` | static heights over a plane, seen from above or at limited tilt | one read from above; tilted: a few secant steps between bounds |
| `Field::relief` | heights in any view, also nearly flat ones | walk down a pyramid of maxima, then the exact bilinear cell |
| `Solids` | whole ellipsoids, tori, saddles, ... | polynomial of degree 2 or 4 |
| `Rounds` | a line or an arc turned around an axis | degree 2 (cylinder, cone, sphere, disc) or 4 (torus) |
| `Patches` | quadratic Bezier triangle, also smooth sheets of them, see 5.8 | heights over a plane: degree 2; else Newton if at most one hit is possible, else degree 4 |
| `Quads` | B-spline and NURBS surfaces, see 5.7 | Newton in nearly flat pieces |

**Limited tilt.** The height under the ray minus the height of the ray falls steadily as long as the ground is less steep than the ray, so there is exactly one solution and no search is needed. `Map::tilt(camera)` returns the steepest ground divided by the steepness of the ray: below 1 the picture is exact, above 1 hidden parts may show and `relief` is the right tool.

**Static on the GPU, dynamic set of tiles** (decision of the user). Colour, shading and coarser levels are computed once, when a tile is put in. The shader finds a tile itself through a hash table kept in a small texture. The CPU touches that table only when a tile is added or removed, never per frame. Coordinates of tiles are whole numbers; `origin` should be moved near the camera, because 32 bits have 7 digits.

**Time** at 640x480 for 2048x2048 heights (median, Intel / NVIDIA GTX 1650): from above about 0.2 / 0.3 ms, tilted 0.5 / 0.4 ms, `relief` tilted 2-6 / 1.8 ms, triangles 43 / 9 ms. Times on Intel vary by a factor of 2 between runs.

**Rounding.** `turned` takes an outline of points (along the axis, distance from it, rounding) and replaces each corner by the arc that touches both lines. `beveled` takes corners as balls: edges become parts of cylinders, or of cones where the radii differ, and faces become flat triangles touching the balls. Only convex edges are rounded; a concave edge stays sharp. A rounding that does not fit panics.

**Torus.** Centred on its axis the quartic is `(p.p + R^2 - r^2)^2 = 4 R^2 (p.p - (p.a)^2)`. It becomes biquadratic (two square roots) only for special rays, so the general polynomial is solved between its extremes, as for `Solids`. An arc whose centre lies beyond the axis (pointed nose of a bullet) uses the same formula; its second, mirrored sheet is rejected.

**Seams between Bezier triangles.** Three things made single-pixel holes. They are recorded here because any other patch type will meet them:
1. Two solutions with the same parameter are a double root, and rounding removes its change of sign. Extremes that almost touch zero are therefore tried too, and Newton decides.
2. A root exactly on the common edge may fall just outside 0..1 for both neighbours. The search range is therefore wider than the patch, by at least the largest margin of no. 3 (0.02); with 0.001 tiny triangles seen at 3 degrees still had holes.
3. The GPU places corners to 1/256 pixel, so the rays of two neighbours differ. The margin at the edge is that shift expressed in the parameters of the patch: invisible from the front, larger from the side.

### 5.7 B-spline and NURBS surfaces (`Quads`)

`spline` turns a grid of control points (degree 1-3 in each direction, any knots, weights) into bicubic Bezier patches, `Quad`. `Quads` halves these until each piece is nearly flat and draws the pieces; no mesh is built.

**Idea of the user:** real patches are mostly nearly flat, so the ray meets them once, rarely twice. Optimize for that, and use bisection to get there. This is what works:

1. **Bisection on the CPU, once per change.** A piece is halved until the directions along u and along v each stay within 14 degrees. For cusps, where this never happens, it stops at 1/64 of the patch.
2. **Exact pixel rays.** Two planes through the ray come from the position of the pixel alone, not from an interpolated point. Applied to the weighted control points they leave two numbers per point, so weights cost nothing, and neighbouring pieces see exactly the same ray (no. 3 of the seams in 5.6 cannot happen).
3. **Seen steeply: one hit.** All normals of a piece lie in a known cone. If no ray through its box can be at right angles to one of them, there is at most one hit, and Newton from the middle finds it.
4. **Seen from the side: up to two hits.** The plane through the ray and the normal cuts the piece along a curve. The height above the ray is taken at five places on it, two parabolas are fitted, and their roots are the starts for Newton.
5. **Two shaders for the same data.** The vertex shader decides for a whole piece whether 3 applies. The small shader is about 4 times faster than the one that also contains 4, even where 4 is not used, so this halved the time.

**What did not work,** so that nobody tries again: Newton from both ends of a piece (bounces between two close hits); more steps, wider margins, larger boxes; walking along u or v (fails in sheared pieces); testing the hull of the control points per pixel (correct, but no faster because the boxes are tight already).

**Checked:** 18 kinds of B-splines with uneven knots against the textbook recursion: 2e-6. Sphere and torus against the exact shapes: 4e-6 orthographic, 4e-4 perspective. No holes in 360 views. 32 random, partly crumpled patches: 6 of 135,000 rays wrong. A glass sphere shows two surfaces in 99.8 % of its pixels.

**Time** at 640x480 (Intel / NVIDIA GTX 1650): sphere 1.9 / 1.0 ms, sheet of 81 patches 1.2 / 0.7 ms, of 2209 patches 1.4 / 0.6 ms. Changing a surface: 1.5-2.5 us per piece on the CPU. Drawing times on Intel vary by a factor of 2 between runs. Glass costs several times more, because `Layers` draws once per layer.

**Not done:** trimming (holes cut by curves; an inside test in u, v from a small signed distance texture would reuse the text shader), picking on the CPU, textures. To be added when a program needs them.

### 5.8 Smooth surfaces of quadratic triangles with uneven knots (`sheet`)

**Idea of the user:** what makes NURBS useful is mostly the "non-uniform" part, not the cubic part. Quadratic triangles have an exact solution, so build uneven splines from them. Curvature jumps at the seams, as it does where a line meets a circle, and that looks good in practice.

**Why triangles and not quadratic squares.** A square patch of degree 2 along u and v contains the term u^2 v^2. A ray can meet it 8 times and there is no formula. A quadratic triangle is met at most 4 times.

**Construction.** Control points form a grid, with one point in each cell of the knots (at its middle), as in a B-spline of degree 2.
1. At each corner of the grid the four surrounding points are interpolated bilinearly. This gives the point of the surface and its two slopes there.
2. Each cell is cut along both diagonals into four triangles. All their control points follow from the corners: the middle of an edge lies on the tangent planes of both its ends, and the centre is the mean of the four points halfway to it.
3. Tangent planes then agree across every edge, for any widths of the cells. Checked in double precision: the points required to be equal differ by 2e-15.

Knots are given as for `spline` with degree 2, so the two can be exchanged. Repeated knots at the ends make the surface reach the outer points; a repeated knot inside makes a sharp fold. The surface is close to the B-spline of the same points but not identical.

**One equation of degree 2 for heights.** If all quadratic terms point along one direction n, which holds for every spline of heights over a plane, then u and v grow evenly along the ray and only the height is quadratic. The ray then needs one square root: no Newton, no quartic. `Patches::set` recognizes such triangles itself. A free surface, where the points also move sideways, needs the general solver.

**Why Newton remains in the general solver.** Two equations of degree 2 in u and v become one of degree 4. Its roots are themselves found by iteration between the extremes, so the formula is not cheaper than Newton, and it loses digits at double roots. Newton is used where one hit is certain and the patch is bent little: the seen area per u, v varies by less than a factor of 2. In stronger bent ones it sometimes settled on a solution outside of the triangle, which left holes inside of it. The quartic gives the starts elsewhere.

**Time** in ms at 640x480, the same control points, Intel / NVIDIA GTX 1650 (times vary by a factor of up to 2 between runs):

| | one square root | Newton + quartic | always quartic | `Quads`, degree 2 |
|---|---|---|---|---|
| heights, 324 triangles, from above | 0.8-1.0 / 0.06-0.09 | 1.3 / 0.18 | 1.1 / 0.38 | 1.2 / 0.4-0.6 |
| heights, 324 triangles, from the side | 0.15 / 0.06-0.09 | 0.5 / 0.29 | 0.7 / 0.38 | 1.8-2.4 / 0.6-0.9 |
| heights, 8836 triangles, from the side | 0.6-0.7 / 0.25 | 0.9 / 0.42 | 1.4 / 0.44 | 1.7-2.4 / 0.5 |
| free surface, 324 triangles, from the side | - | 0.4-0.6 / 0.2 | 1.0 / 0.26 | 2.0-2.6 / 0.6 |

With thousands of small triangles the corners cost more than the pixels, so the solver matters less.

**With the other shapes.** Lines, circles, cones, quadrics and these triangles all have degree 2, and share depth, light and glass. But only parabolic arcs are exact here. An exact circle needs weights. The general equation would stay of degree 4 with them. Weights are not implemented: exact arcs already come from `Rounds` and `Solids`. A triangle joined to them touches the tangent planes at its corners, but between the corners it follows a parabola, not the circle.

**Checked** on both GPUs and with GL 3.3: heights, turned heights and free surfaces of 196 and 8836 triangles with uneven knots. Tangent planes at common edges differ by at most 0.04 degrees, drawn points are at most 4e-4 off a triangulation of the same surface, no holes in 60 views each.

**What did not work:** the quartic whenever Newton ends outside (twice the time, wrong layers in glass); bringing Newton back into the triangle (more holes); two shaders for the general solver, as in 5.7. Here drawing everything twice cost more than the smaller shader saved (8836 triangles on Intel: 1.7 instead of 0.9 ms).

### 5.9 Hidden pixels of ray-traced things (`Slabs`)

A shape met by the ray is a box whose shader finds the point and then writes its depth. The graphics card normally skips hidden pixels *before* the shader, but here it learns the depth only afterwards, so it computes everything. Writing the depth costs almost nothing in itself; the lost rejection costs up to 5x.

**How it works.** The scene is drawn in a few slabs from near to far, always from the same buffers. The vertex shader drops parts that belong to another slab, so nothing is sorted or uploaded. After each slab the depth is copied into a texture. The box is placed at the depth of its nearest corner, so one read at the start of the fragment shader tells whether the part can be visible at all. Inside `Layers` the same test rejects glass behind solid things.

```rust
slabs.draw(&cam, || { solids.draw(&cam); rounds.draw(&cam); });   // slabs = Slabs::new(&gl, 4)
```

The slabs divide the ball `cam.center`, `cam.radius`, so these should fit the scene. Things that do not support slabs panic there, because they would be drawn several times. Draw them before; what is drawn before hides things from the second slab on.

**Time** in ms at 1280x800, 40 randomly turned tori per layer (`examples/bench.rs`), Intel / NVIDIA GTX 1650:

| | at once | 2 slabs | 4 slabs | 8 slabs |
|---|---|---|---|---|
| 1 layer (nothing hidden) | 2.1 / 0.6 | 2.3 / 0.7 | 2.5 / 0.8 | 3.1 / 1.1-1.6 |
| 3 layers | 6.3 / 2.1-3.0 | 4.9 / 1.7-2.2 | 3.9 / 1.5-1.7 | 4.5 / 1.8-2.0 |
| 12 layers | 25 / 8.5 | 15 / 5.0 | 10.0 / 3.7 | 8.2 / 3.3 |

So 4 slabs are a good start, and scenes where little is hidden should be drawn directly.

**Checked:** solids, rounds, patches, spline pieces and a marched ball cutting through each other, 24 views, 1, 4 and 9 slabs, both GPUs and GL 3.3: not one depth differs from drawing at once. At most 4 pixels per view change colour, where two parts have exactly the same depth and the first one drawn wins.

**What did not work:** `depth_greater` (GL_ARB_conservative_depth), the official way to tell the card that the depth only grows: no gain on either card.

### 5.10 The whole distance as a dome of pictures (`Dome`, idea of the user)

**Aim:** everything far away (hills, forests, houses together) is drawn into tiles around the player and renewed little by little, because a slow player hardly changes the view of far things. Turning the head costs nothing: the tiles cover all directions. The sky above is computed, no tile is spent on it.

**Difference to `Far`:** `Far` holds one thing from all sides, for any number of copies, forever. `Dome` holds the whole scene from where the player is, and is renewed. They work together: the trees in the dome are `Far` copies.

**How it works.**
1. A ring of `around` x `bands` tiles between two elevations. A tile has four corners: a picture is a rectangle, and a triangle would leave half of it unused.
2. **The triangle of eyes.** Seen from one tile only the two coordinates (u, v) of the eye across its direction matter; moving towards the tile changes little. In this plane lies a lattice of triangles with side `step`, fixed in the world. A tile has a picture from each corner of the triangle around the eye, weighted by barycentric coordinates. Where the eye crosses an edge, the weight of the opposite corner is zero, so the exchange cannot be seen, on any path. Every tile has its own lattice.
3. A fourth picture is prepared for the corner the eye is going to. If the guess is wrong, the picture is late, not wrong: the other corners carry on.
4. Along the direction of the tile a picture serves for +-1.3 `step`, then its corner is drawn again.
5. The ray of a pixel is followed texel by texel through the three pictures, as in `Far`, and those that are sure vote with their weights. Colours are never mixed without depth: at 5 degrees that would leave 27-69 % of the pixels wrong (5.4). Where all are hidden behind an edge, the background beside the edge is taken.
6. The nearest depth of every block of 8 x 8 texels lets the ray leap over empty blocks: same picture, a quarter faster.
7. A picture is drawn in 4 strips, `budget` strips per frame, into a spare place, and taken into use when it is finished. If a visible tile has none of its three pictures (start, jump, much too fast), it is drawn at once.
8. The true depth of what was found is written, so nearer things may be drawn before or after, and a cloud dome is hidden by mountains.

`turn` = 4 degrees is how far things at the distance `near` shift along one side of a triangle; `step` = `turn * near`. 6 degrees saves a third of the renewals but was worse than one pixel aside after a jump.

An earlier version had two pictures on a line, one behind the player and one ahead. It needed half the renewals and half the memory, but assumed a straight way.

**The light must stand still in the world:** `Camera::sun`. The usual light of `shade` moves with the camera, so every picture would have its own.

**Error** (check `domes`: boxes, ellipsoids and hills from 125 m on; forward, sideways, back, turning, rising, winding, jumping): 0.7-1.0 % of the pixels clearly wrong, at worst 1.2 %. The true picture shifted by one pixel gives 1.3-1.5 %. An exchange of pictures changes at most 0.07 % of the pixels.

**Time** (`examples/panorama.rs`, dome from 500 m on, `step` 35 m, everything nearer drawn directly, 1280x800, NVIDIA GTX 1650, median ms). What matters is how rich the *distance* is:

| trees beyond 800 m | directly | dome, standing | dome, 5 m/s | dome, 30 m/s, budget 4 |
|---|---|---|---|---|
| x 1 | 5.9 | 4.0 | 4.2 | |
| x 4 | 14.0 | 4.0 | 5.0 | |
| x 10 | 30.3 | 4.0 | 4.8 | 18.6 |

Intel: x 1 19.6 directly, 9.5 at 5 m/s; x 4 35.3 and 9.9. If the forest is made denser everywhere, also near by, the gain is only about 2 (1.2 million trees: 22.6 against 12.0), since the near half is drawn directly in both cases. (The first numbers published here for "standing" were too good: the eye stood exactly where the pictures were taken.)

**Law:** direct = near + far. Dome = near + constant (looking up pictures) + far * share of the distance renewed per frame, which grows with speed / `near`. The peaks are single strips; smaller ones by `parts = 8`.

**Limits.**
- About 4 strips per frame are needed at 30 m/s with `near` 500 m, 0.6 at 5 m/s. With too small a budget whole tiles are drawn at once: peaks.
- The scene must be cut into pieces which are left out when a strip does not see them (`Camera::sees`). Without that every strip costs as much as a whole view.
- Things that move are frozen until their tile is renewed. Draw them directly.
- Memory: 4 pictures of 8 bytes per pixel for each tile, 238 MB in the example.

**Is it new?** Read for comparison:
- Regan and Pose 1994 (as cited by Decoret): shells of environment maps around the user, further ones renewed more rarely.
- Chen and Williams 1993 (as cited by Schaufler): environment maps at fixed points, frames between them interpolated.
- Schaufler and Stuerzlinger 1996: a tree of boxes, each with one flat picture, drawn again when the angle error becomes too large.
- Sillion, Drettakis, Bodelet 1997: a city; near part in 3D, distance as one picture turned into a coarse mesh by its depth, one for each cell of the streets.
- Decoret and others 1999: several such layers per cell, made in advance, and renewed while running if there is time left.
- Debevec 1998 (as described by Buehler and others 2001): the three nearest of a triangulated set of photographs are mixed, per polygon of an object. This is the triangle of eyes, but for given photographs, not renewed.

The parts are known. Not found in these: a lattice of eyes for each tile of a panorama, drawn on demand and little by little while walking, and mixed by depth per pixel. A short search is no proof.

### 5.11 Clouds in the dome (`Dome::soft`) and the flight simulator

Clouds are where the dome pays most: far, slow against the eye, and dear in every pixel. A picture of them holds premultiplied colour, opacity and the *mean* depth, weighted by opacity. They have no edges to vote about, so each ray takes four steps towards the mean depth in each picture, and the three colours are mixed by their barycentric weights alone. About a third of the resolution is enough.

Check `mists` (60 puffs of fog, integrated exactly, winding way): mean error 0.12 of 255, direct drawing three pixels aside 0.39; an exchange of pictures changes a pixel by at most 1.

`examples/flight.rs`: an island of 40 km with 400,000 trees, 30 towns and volumetric clouds. Each frame:
1. ground dome from 6 km on, near ground, planes: into a picture with depth;
2. air in front of them, sea and sky, computed from that depth;
3. cloud dome from 3 km on;
4. near cloud, marched every frame at half resolution, enlarged with regard to depth so that the plane keeps sharp edges.

The near and the far cloud overlap softly (one fades out while the other fades in): optical depths add up, so no seam is seen.

With the first, simple landscape of flat triangles, median / 95 % in ms at 150 m/s, 1280x800:

| | NVIDIA GTX 1650 | Intel |
|---|---|---|
| everything directly, at four places | 20-48 / 24-83 | 63-72 / 78 |
| domes, at the same places | 5.0-8.6 / 11-18 | 22-24 / 30 |

Error against direct drawing at these places: 0.5-1.7 % of the pixels over 30 of 255; direct drawing one pixel aside 2.2-4.1 %. Of the time with domes most is now what is still drawn every frame, above all the near cloud: at full resolution it cost 18 of 22 ms.

**Found on the way.**
- Clouds and ground are in different domes, so the cloud picture must know the ground: the march stops at a hill. The mean depth of several clouds in a row is too coarse to sort them against a mountain.
- `turn` 6 degrees; at 9 the edges of the tiles showed near the horizon, where one mean depth stands for several clouds.
- The `budget` must suffice (tiles * 2.1 * speed / step / 60 * 4 parts per frame), else corners are missing and tiles disagree.

**Limits.** Single frames still take up to 2-3 times the median, when several strips near the horizon follow each other. The clouds stand still; drifting ones would only change the speed of the eye against them. The plane stays below 2350 m, since the ground dome begins 32 degrees below the horizon.

### 5.12 Ground coloured by formulas (`Field::painted`), planes of sheets

`Field::painted(glsl, picture)` gives the surface of `relief` a function `vec3 paint(vec3 p, vec3 n, float px)`: point, normal and size of a pixel there. It returns the colour, or discards. `reach` ends the ground at a distance, for the near part in front of a dome. The far side of the box may lie beyond the end of the view: its corners no longer have a depth of their own, only the hit has. The normal of the ground always points up, also at ridges, where the smooth normal turns away from the eye (this gave black dots).

In `examples/flight.rs`, following the articles of Inigo Quilez, code written anew:
- **Shape:** 2048 x 2048 heights, 25 m apart. Mountains are a sum of octaves of noise, each divided by 1 + the square of the slope so far. This looks like erosion.
- **Material** from height, slope and noise: grass, meadow, rock in layers, snow, beach, fields with hedges and furrows, streets. Thin lines are widened to a pixel and made fainter.
- **Small relief** only in the normal, 8 octaves from 90 m down. Octaves finer than two pixels are left out, so nothing flickers and far ground costs less.
- **Light:** sun, sky and light thrown back. Shadows of mountains, forest, towns and openness to the sky are made once, 1024 x 1024.
- **Shadows of clouds:** density added up along the sun into one picture, looked up where the way to the sun crosses the lower side of the clouds. It is applied together with the haze, so one lookup serves ground, trees, houses, sea and planes, and the pictures of the dome need no renewal.
- **Sea:** colour from its depth, waves in the normal.

The planes are quadratic triangles (`sheet`): wings with NACA airfoils of four digits, a Sears-Haack body, engines turned over the lip. They keep their places to each other, so the patches never change: camera and sun are turned into the frame of the plane instead.

Median in ms at 150 m/s, 1280x800, at the same four places. The NVIDIA card was shared with other programs, best of three runs; to be repeated on a quiet card.

| | NVIDIA GTX 1650 | Intel |
|---|---|---|
| everything directly | 15-49 | 36-94 |
| domes | 9-11 | 19-34 |

### 5.13 Smooth while moving (`Steady`), materials, rockets

**Jitter.** Rays through the middle of each pixel show a thin thing in one frame and miss it in the next. `Edges` smooths one picture and cannot know what was missed. `Steady` (temporal antialiasing) looks through 16 different points of the pixel in turn. It follows each point back into the previous picture by its depth and both cameras, and averages: 15 % new, 85 % old. The old colour is limited to the spread of the 3 x 3 new ones around it, else moving things leave trails. Things that move with the camera get a camera of their own, and are marked by alpha below one half. Set `shift_x`, `shift_y` of the camera to `offset`, draw, then call `draw` before the GUI.

Check `steady`, thin bars and a wheel, against the mean of 64 shifted pictures. Mean error / its change from frame to frame, in means over 4 x 4 pixels:

| plain | `Edges` | `Steady` |
|---|---|---|
| 0.96 / 1.30 | 0.63 / 0.74 | 0.73 / 0.60 |

`Steady` flickers least, but `Edges` is as exact or better in a single picture: the tips of bars thinner than a pixel are partly lost, because the limit removes what the newest frame missed.

**What did not work:** a softer limit (trails: error 1.1-5); a weight of 5 % for the new picture; the limit as a box of the 9 colours; weighting the new pixels by distance; `Edges` before `Steady`.

**Limit:** smoke and clouds in front of the ground are carried along with the ground behind them, and a flying rocket with the plane. The limit on colours hides this, at the price of less smoothing there.

**Materials** in `examples/flight.rs` through `Patches::painted(glsl)`: `vec4 paint(vec3 p, vec3 n, vec4 c, float px)`. The alpha of a patch is the number of its material: lacquer (a dull colour under a clear mirror), bare metal, glass, dull plastic, glowing. Sunlight by GGX with Schlick's Fresnel term, light from everywhere by Karis' fit. The mirror shows a formula, not the scene: sky, a band of clouds, ground. No shadow of the plane on itself.

**Rockets:** the same sheets, 4 per plane; smoke is a list of soft balls, at most 4000, thinner where something solid is inside.

### 5.14 Materials for molecules and all other shapes (`Material`)

**Before:** every shape (spheres, sticks, `Solids`, `Rounds`, `Patches`, `Quads`, `Mesh`, `Field`, `March`) calls the same `shade(n)`: one dull light. The materials of the flight example live in that example only.

**Now:** one function `lit(colour, normal, ray)` in the common shader code instead of `shade`, for all of them.
- `gl.material.set(Some(Material { rough, metal, coat }))` before drawing, like the states of `Layers` and `Slabs`; `None` is the light of today, with exactly the same pixels. No new argument in any `draw`, no new data per atom.
- Same formulas as in 5.13: GGX, Schlick, Karis' fit, an optional clear coat.
- **What the mirror shows.** A molecule has no sky. Without `cam.sun` a studio moves with the camera: a large soft lamp above on the left, a weak one on the right, light ceiling, dark floor. With `cam.sun` it is a plain sky and ground.
- Different materials in one molecule (a metal atom in an organic ligand): two `GraphView`, one for each material. A number per atom only if this turns out to be awkward.

**Not included:** shadows between atoms. For large molecules these help the eye more than any gloss (darkening of cavities as in QuteMol). A separate step, from the depth picture.

**Checked** (`materials`), Intel, NVIDIA and GL 3.3: `None` changes no pixel. Balls drawn by `GraphView`, `Solids`, `Rounds` and `March` agree within 10 of 255, as do plates by `Quads`, `Patches` and `Mesh`. The lamp appears within a pixel of its place. At most as much light comes back as goes in. 100,000 balls: Intel 1.3-2.2 ms dull, 5.2 with a material; NVIDIA 0.7 and 1.2-1.4.

`examples/molecules.rs` has the choice dull, plastic, lacquer, metal. The flight keeps its own painter, because its mirror shows clouds and fields.

## 6. Existing code to reuse

The full inventory (Rust, C++, web, Python), with the status of each part, is in [RELATED_PROJECTS.md](RELATED_PROJECTS.md), together with the programs that should finally use slimgl.

### 6.1 Widgets the Rust apps really use

Source lines mentioning each, over SurfMol, rusty_space_rocks and blood_of_civilization:

| Widget | Uses | slimgl |
|---|---|---|
| Slider | 115 | `Item` flag `SLIDER` |
| Drag value | 52+ | `Item` flag `DRAG`, no bar |
| Collapsible section | 21 | nested panel, open/closed |
| Combo box | 20 | `choice` |
| Text edit | 9 | `Item` flag `TEXT` |
| Plot | 6 | custom-draw panel, `Cache::Image` |
| Scroll area | 6 | node clip rectangle + offset |

Labels, buttons, checkboxes and selectable rows are common too, and are `Item` flags or lists.

## 7. GUI widgets

Like the C++: **one `Item` struct** is a label, button, slider, number, checkbox or text box, depending on its flags `BUTTON | SLIDER | DRAG | TEXT | CHECK | INT | READONLY`. Only containers and lists are separate kinds.

Others: `tabs` (one group per tab), windows and `group` (nested, collapsible), `row`, `scroll`, `choice` (drop-down), `list` (also as check list), `table`, `canvas` (free drawing: plots, 2D editors), `picture` (an offscreen 3D view or thumbnail).

- **Tables are virtual:** the application calls `fill_table(id, nrow, |row, col, out| ..)` every frame and only the visible cells are formatted. 100,000 rows cost the same as 20, no data are copied into the GUI, and nothing is rebuilt unless a visible cell changed.
- **Bad input is refused, not repaired:** an unreadable or out-of-range number stays open and turns red on Enter. Clicking elsewhere drops it and keeps the old value.
- **Retained tree**, not rebuilt each frame. egui's immediate style is convenient but rebuilds everything, which defeats caching.
- **No callbacks into app state.** Interaction returns events: `for ev in gui.events() { match ev { Ev::Value(id, v) => .. } }`. This avoids Rust borrowing problems; C++ used `std::function`.
- **Layout:** stack in rows or columns using multiples of the character size. Monospace font, so text width = number of characters. No constraint solver.
- **Few kinds, more uses:** a tree is a list whose rows have a depth; a log is a list one appends to; menus and context menus are the drop-down's popup; a console is log + prompt; the file dialog is a window of ordinary widgets.
- **`sync`** ties widgets to variables: the user's change goes into the variable, otherwise the widget shows the variable. Called every frame; costs a comparison, rebuilds only when the shown text changes.
- **Drawings with their own coordinates** (`space`, and `plot` = the same with axes): the data are one `DrawList` in user coordinates, kept on the GPU. The vertex shader applies the view, so moving and zooming rebuild only the axis labels. Line widths, dots and notes stay in pixels. 300,000 antialiased segments take 17 ms on Intel when drawn every frame: give such a plot `Cache::Image`, then it is drawn only when zoomed (0.35 ms for the whole `examples/plot.rs`).
- **Fields:** one float texture (`Field`) serves heatmap, contours, coloured plane and height surface. Ramp, range and contours are evaluated per pixel; changing them uploads nothing.
- **Solids** (`solid.rs`): a cube stretched, turned and sheared by any matrix, holding one implicit form. Because of the matrix a diagonal polynomial is enough for every quadric; quartics add torus, drop, rounded box. Along a ray it is a polynomial of degree 4 in one variable, solved between the roots of its derivatives. Iteration must run until converged: with a fixed 12 steps the depth was wrong by 0.005.
- **Ray marching** (`March`): for shapes that are combined, melted or animated. Cost grows with the number of shapes at every step, so keep the box small. It stops 0.05 pixel from the surface; at 0.2 outlines grew visibly in the check.
- **Tiles:** a list whose items have a picture. The pictures lie in an `Atlas` with a fixed number of slots, item `i` in slot `i % slots`, so 10,000 molecules need no more memory than those on screen. One costs 0.33 ms on Intel, 0.07 ms on NVIDIA, once.
- **`Bvh`** knows only boxes; the exact test is a closure. `refit` after motion is about 25 times cheaper than building.
- **Transparency** (`Layers`, depth peeling): nearest surface first, then the nearest behind it, `n` times. Chosen because it needs no sorting and works for surfaces that only the fragment shader knows. The rule that makes it exact: a shader must compute the same depth in every pass, so solids list all their surfaces along the ray and take the first one behind the last layer. Ray marching starts again from the last layer and must first get clearly away from it. Checked against surfaces sorted on the CPU: 0.2% of pixels differ, all on outlines. Cost = everything translucent drawn `n` times, plus one full-screen pass per layer.
- **Smooth outlines** (`Edges`, after FXAA): one pass over the finished 3D picture, whatever is in it. Error at edges falls from 55 to 23 of 255 (`GraphView`'s own fringes reach 15). It cannot recover things thinner than a pixel and slightly softens 3D labels.
- **`Scene`** holds only names and places; drawing and picking stay in the program. Angles are stored in degrees, not as a quaternion, so that sliders and formulas can set them.
- **`Binds`:** text such as `wheel.rz = 90 * speed * t`. Names are looked up once. A program needs three small functions (`Props`) to offer its numbers. A slider goes both ways; a formula wins over everything else.
- **`Field::relief`:** a ray crosses the grid with a pyramid of maxima, then meets one bilinear cell exactly. 2048 x 2048 at 640x480 on Intel: 2.6 ms, as triangles 41 ms. 4096 x 4096 at 1200x800: 5.2 ms Intel, 3.1 ms GTX 1650. For small fields `draw3` is equally good.
- **Trails:** positions of the last frames sit in a ring texture (one row per frame). A new frame uploads one row; the shader builds the fading lines.
- **Copies of a mesh** (`draw_many`): position, scale and rotation come from an `Array4`, like atoms of a `GraphView`.
- **Docking:** `gui.dock(window, Side::Left, 280)`; the sides are chosen by the program. The user can drag the edge, collapse it to a strip, pull it out by the title and put it back with the title button. No free drag-and-drop docking, splitting or tabs (decided 2026-12-24). `gui.free_rect()` is what remains for the 3D view: `cam.viewport(gui.free_rect())`.
- **Text editing:** single line, printable ASCII, cursor, selection, copy/paste. Other characters show as `?`. Accented letters or Greek need a larger atlas plus a character lookup. Text longer than its box scrolls with the cursor. Tab and Shift+Tab go to the next field of the window (not between table cells) and scroll it into view.
- **Redraw on demand:** sleep in `SDL_WaitEvent` unless something is dirty or the simulation runs.

## 8. Font

`probes/fontgen/sdf.py` builds the atlas offline: 95 glyphs, 16x32 texels each, 8-bit, 256x192 = 48 KB. Shader:

```glsl
float d = texture(uFont, uv).r;
float a = clamp((d - 0.5) / max(fwidth(d), 1e-4) + 0.5, 0., 1.);   // 3D labels
float a = clamp((d - 0.5) * 0.5 * glyphWidthPx + 0.5, 0., 1.);     // 2D: the scale is known, no derivative needed
```

In the probe this was crisp from about 8 px character width up to 60 px, with slightly rounded corners at the largest size. At 6 px strokes become thin: add a small bias there, or treat 8 px as the minimum. Multi-channel SDF would sharpen corners, but is not needed now.

## 9. Bugs found on the way

Nothing was changed in those repos.

- **`SDFFont.h` blurs magnified text.** Its smoothing is `1/pxSize` with `pxSize` at least 1, so any magnified text gets a band wider than the whole distance range. The formula, copied into the probe, turned large text into a grey smear. Use the shader above.
- **`GUIPanel::onKeyDown` ignores typed decimals** (`GUI.cpp:260`, in both C++ repos). The result of `std::stof` is discarded, and an uninitialised `f` is stored as the value.

## 10. State

Done and checked by `tests/checks.rs` on Intel and NVIDIA, on GL 4.6 and with the context limited to GL 3.3: `sys`, `gpu`, `draw`, `gui`, `view3d`, compute. Checked by hand on a virtual display with real mouse and key events: typing, sliders, dragging windows, wheel, drop-down, rotation.

What comes next is in [ToDo.md](ToDo.md).

Known gaps: without `Edges`, triangle meshes, solids and flat stick ends have hard edges; cached GUI images are always opaque; the UI scale is not read from the system; one window per program tested; Windows, macOS and WASM not tried; translucent things need `Layers` for the right order; the keyboard reaches only text and number fields (Tab), not buttons or lists.

**Budget:** full GUI + 3D app below 1.5 MB before domain code (now 0.65), clean build below 15 s (now 4.3 s with all examples).

**What a program consists of** (2026-12-24, `hello` 698 KB, `editor` 851 KB; an empty Rust program is already 362 KB):

| part of the code of `hello` | KB |
|---|---|
| Rust: printing the call stack after a panic | 179 |
| Rust: numbers, text, sorting, rest | 137 |
| `gui` | 84 |
| `gpu`, `view3d`, `sys`, `draw` | 59 |

The font adds 48 KB. Modules a program does not use are left out by the linker. Copies made by generics (monomorphization) are 22-26 KB in total, mostly inside Rust's own library, so replacing them by pointers would gain almost nothing.

| settings | `hello` | `editor` |
|---|---|---|
| before (`lto = "thin"`, `opt-level = 3`) | 698 | 851 |
| `lto = "fat"`, `panic = "abort"` | 647 | 779 |
| the same, `opt-level = 2` (used now) | 634 | 766 |
| the same, `opt-level = "s"` | 581 | 683 |
| Rust's library linked dynamically | 310 | 457 |

Times in `bench` are the same for all but the last (not measured), but it mostly copies data and waits for the GPU; loops such as isosurfaces may suffer from `"s"`. Dynamic linking needs exactly the same compiler version on every machine. These settings are read only from the `Cargo.toml` of the final program, not from the library.

**Main risk:** growing into a general toolkit. A widget is added only when a real application needs it.

## 11. Publishing on crates.io

`cargo package` already succeeds: 19 files, 76 KB compressed, no dependencies. The name `slimgl` was free on 2026-12-24. **Publishing is permanent**: a version can be hidden ("yanked") but never deleted, so only the owner does it, deliberately.

Before that:
1. Licence: MIT, decided by the user on 2026-12-24.
2. The font atlas is derived from DejaVu Sans Mono. Its licence is permissive but asks for its copyright notice to be included: done, `LICENSE-font`.
3. `examples/data/adenine-thymine.xyz` comes from `SurfMol/data`: confirm its origin or replace it.
4. Repository: https://github.com/ProkopHapala/slimgl
5. Users need the SDL2 development package (`libsdl2-dev`); on Windows and macOS linking must be tried and described.

Then: log in at crates.io with GitHub, create a token, `cargo login`, `cargo publish --dry-run`, `cargo publish`. Later changes that break the interface need 0.2.0, 0.3.0 and so on.

Publishing is not needed for our own repos: `slimgl = { git = "https://github.com/..." }` or `{ path = "../slimgl" }` works at once. It is needed only if a crate that uses slimgl is itself to be published.

Decided by the user on 2026-12-24: the name `slimgl`; the browser stays possible but is not a goal now; no application is ported before the library is ready.

## 12. Reproducing the measurements

```
cd ~/git/slimgl
cargo test --release                        # unit tests + tests/checks.rs, images in debug/checks/
cargo run --release --example bench         # table 5.2
cargo run --release --example truss -- --shot debug/examples/truss.png --frames 220

# the design-stage probes:
cd ~/git/slimgl/probes
mkdir -p out
cargo run --release --bin probe -- out      # GUI, SDF text, molecule images (.ppm) + timings
cargo run --release --bin cache             # table 4.2
cargo run --release --bin cache_alpha       # table 4.3, naive alpha + refresh cost
cargo run --release --bin cache_alpha keep1 # table 4.3, alpha kept at 1
cargo run --release --bin caps              # compute, position texture
# NVIDIA: prefix with __NV_PRIME_RENDER_OFFLOAD=1 __GLX_VENDOR_LIBRARY_NAME=nvidia
```

Measured 2026-12-24 on Intel ADL GT2 (Mesa 23.2.1) and GTX 1650 (driver 530.41, lightly used by Chrome at the time). Medians; values vary by about 10% between runs. The first GUI table printed by `probe` has the flaw described in 4.2: use `cache` instead.

Commits inspected: SurfMol 90011de, rusty_space_rocks 03ad149, learn_Rust 5f4da30, blood_of_civilization f2680fe, FireCore 576c17e4, SimpleSimulationEngine 8c5d11a7.

## 13. One player for all demos, described by scripts (Rhai)

**Idea of the user:** 20 examples are 20 programs. Instead, one program, the player, runs demos written as `.rhai` files. A script is a **description of a world**: it runs once, at the start, creates objects and gives them velocities, trajectories and formulas. Then the engine moves and draws them; no script runs. So the speed of the script does not matter, and scenes as rich as `flight` can be described too.

### 13.1 Three ways to make something happen

| | When it runs | For |
|---|---|---|
| the script itself | once | creating everything |
| `fn change(s)` (optional) | only when a control was used, a handle dragged, an atom clicked | new geometry from sliders, choices |
| `fn frame(s, t, dt)` (optional) | every frame | the exception: what the engine cannot do; a demo should not need it |

`s` holds all variables of the script, because functions in Rhai do not see them.

### 13.2 What the engine does with an object

```rust
let gui = panel("Hello", 240);
gui.slider("radius", 0.5, 0.1, 1);
let mol = graph();
mol.pos([[-1, 0, 0, 1], [1, 0, 0, 1]]);
mol.points([[0, 0xE04040], [1, 0x4070E0]]);
mol.set("ball", "radius");            // a formula: controls by name, t = time
mol.velocity = [0.1, 0, 0];           // and so on without the script
```

- **Motion:** `velocity`, `gravity` (acceleration in the world), `thrust` (along its own axes), `spin`, `path(points, speed, closed)` with `bank`, `along` (nose follows the velocity), `repeat` (start again after some seconds), `on(other)` (part of another object), `trail`.
- **Formulas** as text for any number of an object: `x y z rx ry rz ball stick rough metal coat height contours alpha show u0..u31`. Compiled once, `Formula` in `src/bind.rs`; names are `t` and the controls.
- **Everything per pixel or per cell is GLSL as text:** distance functions, heights of a map, colours of ground and sky, simulations. Heights are computed on the GPU straight into the map.
- **Moving costs nothing:** an object is drawn by a camera moved the opposite way (as the planes of `flight`). So everything can move, whatever it is made of, and the library does not change.
- When nothing moves, nothing is drawn.

### 13.3 The player

Window, events, camera (F: fly), GUI, smoothing, `--shot`, `--frames`, list of demos. Saving the script loads it again; camera and controls keep their values, unless the script gives them new ones. Errors appear in the window with their line; if the new text cannot be loaded, the version before keeps running. With `--shot` an error ends the program.

It is a **separate crate**, `player/`, and only it depends on Rhai: whoever uses slimgl does not get it. Rhai 1.26 has 18 crates and adds 1.7 MB and 24 s to the first build; a script compiles in 0.07 ms, a normal example in 10 s.

### 13.4 Which demos

| | Demos |
|---|---|
| scripts | `hello`, `materials`, `motion`, `shapes`, `solids`, `nurbs`, `plot`, `gui`, `map`, `world`, `molecules`, `shader`, `air` |
| need more in the engine first | `flight`, `panorama`, `forest` (domes, clouds, many copies), `particles`, `truss` (simulation), `scene`, `editor`, `browser` |
| stays | `bench`; `hello`, which shows how to use the library |

A Rust example is removed only when the script can do all that it does.

### 13.5 Alternatives

- **All Rust demos in one program:** no dependency, but nothing can be changed without a build.
- **Lua:** C code, and unknown in our projects. Rhai is used in SurfMol, `boc_script` and `sc_rhai`.
- **Plain data (JSON, RON):** enough for simple scenes, but no loops or formulas to place 12 balls in a ring.

### 13.6 State

Done: the engine (`player/src/world.rs`), the functions for scripts (`api.rs`) and the 13 scripts of the first row. They load in 2-110 ms, most of it compiling shaders. `air` (three jets of smooth sheets on a closed curve, four rockets released with the speed of their plane, an island, sea and sky) has no `frame` and takes 4.8 ms per picture on Intel, 2.0 on NVIDIA, 0.1 ms of the processor.

**Checked** by `player/tests/demos.rs`: velocity, gravity, thrust, spin, part on a part, formula, path, repeat and release from a carrier agree with their formulas (`tests/engine.rhai`); an object moved by the engine looks like one built at that place (6 bytes of the picture differ); wrong scripts stop and name the line; every demo runs. The check found three errors on the way: a whole time step lost at each restart, the same at the release of a rocket, and a wrong direction near a heading of 180 degrees. By hand, with simulated mouse and keys: loading again, sliders, picking, dragging, flying; at rest about 1 % of one processor. `hello.rhai` gives the picture of `examples/hello.rs` exactly.

**Less than the Rust examples:** `solids` without selecting among 100,000 points, `plot` without the diagram, `molecules` without dragging atoms and the table, `nurbs` without its moving sheet, `gui` without a table to edit. So these Rust examples stay.

**For `flight`:** domes and clouds as objects of the engine, many copies (`Far`: trees), smoke, control by keys, `Steady`. Then the whole flight is a script.

**Trackball** (reported by the user as working only sometimes): on the old ball, 40 pixels sideways turned the view by 8.4 degrees near its rim, but by 1.5 at the edge of a wide window. `Camera::drag` now rolls a ball under the hand, 8.0 degrees everywhere; only motion around the middle, outside the ball, still rolls the picture. A drag now belongs to whoever got the press: turning goes on above a panel, and a drag begun on a panel does not turn (`Gui::handle`). Behind an object the mouse turns the view around it and the wheel changes the distance. Check `trackball`.

### 13.7 Risk

The list of functions for scripts grows into a second library to maintain. Rule: a function enters only when a demo needs it.
