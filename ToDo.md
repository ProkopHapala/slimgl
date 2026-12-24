---
type: ToDo
title: slimgl - what we plan to implement
description: Prioritized work list; each item says who needs it, where to take it from, and how we know it works
tags: [plan, gui, 3d, migration, publishing]
timestamp: 2026-12-24
---

# ToDo

- Why things are the way they are: [DESIGN.md](DESIGN.md)
- Sources of code and ideas, and the programs to migrate: [RELATED_PROJECTS.md](RELATED_PROJECTS.md)

**Rules for this list.** Something is added only if a program in RELATED_PROJECTS.md needs it. An item is ticked only after its check passed and the user has seen it; until then it says **implemented**. The order is a proposal, based on what blocks the most programs.

Short names: SSE = SimpleSimulationEngine/cpp, RSR = rusty_space_rocks, BoC = blood_of_civilization.

## Working now

Covered by `tests/checks.rs` or the examples; awaiting the user's judgement by hand.

- Window, input, clipboard, hidden runs with `--shot`
- 2D rectangles, rounded boxes, lines, SDF text, images
- GUI: windows, groups, rows, scroll areas, label, button, slider, number, text, check box, drop-down, list, table, canvas, picture; cache flag; debug overlay
- 3D: spheres, sticks, cones, arrows, labels, additive particles, lines, triangle meshes, camera, picking
- Optional compute shaders

## Milestone 1: comfortable to use

- [x] **Try all examples by hand** and list what feels wrong: mouse mapping, colours, sizes, speeds (user)
- [x] **Docked panels** (`Gui::dock`, `free_rect`; try `examples/truss.rs`): left, right, top, bottom, with a draggable edge, and the free rectangle in the middle for the 3D view. Can be pulled out and put back (user, 2026-12-24). Needed by `sc_editor`, `sc_dynamics`, `boc_pipedream`, `boc_app`, `boc_procedural2d` and four learn_Rust demos. Check: resizing the window rebuilds only panels whose size changed
- [x] **3D view inside a rectangle** (`Camera::viewport`) of the window, instead of only `Camera::shift_x`. Check: picking agrees with the drawing in an off-centre view
- [x] **Separator and coloured label** (`separator`, `colored`). Used in almost every program
- [x] **Tooltips** and a **progress bar** (`tip`, shown at once without delay; `progress`) (`boc_app`, `sc_editor`)
- [x] **Tab bar** (`tabs`) (`boc_app/src/widgets/tab_bar.rs`)
- [x] **Smooth outlines** of spheres and sticks (`GraphView::smooth`; cheaper than multisampling on both GPUs, DESIGN.md 5.2)
- [x] **UI scale** for high-DPI screens (`Gui::set_scale`, chosen by the program; try Ctrl and + or - in `examples/gui.rs`). Does not touch 3D labels and line widths
- [x] Text box: scroll text longer than the box (now cut); Tab moves to the next field
- [x] (`Camera::view`; keys 1, 2, 3 in the examples) Bring the camera's fixed views (top, side, front) from `sc_app/src/camera.rs`

## Milestone 2: GUI parts we know from C++

Reference: `SSE/common_SDL/SDL2OGL/GUI.{h,cpp}`.

- [ ] **Tree view** (implemented: a list with depth, `Gui::set_tree`): scene hierarchy, files (`TreeView`; assembly outliner in `sc_editor/src/assembly_ui.rs`)
- [ ] **Context menu and menu bar** (implemented: `Gui::popup` on `Ev::Context`, `Gui::menu`)
- [ ] **Key bindings** (implemented: `Keys`) that can be listed and changed (`Commander`, `CommandList`)
- [ ] **Binding widgets to parameters** (implemented: `gui.sync(widget, &mut variable)`, one line per parameter, no callbacks, no rebuilding) without writing an event branch for each (`GUIPanelWatcher`, `BoundGUI`). Design question: must not bring back callbacks or per-frame rebuilding
- [ ] **Table** (implemented: `Ev::Sort`, drag borders, ctrl/shift, `copy_rows`): sort by column, resize columns, several selected rows, copy as text
- [ ] **Console** (implemented: `prompt` + a list with `push_line`; no wrapping of long lines) with history (`Console.h`; `boc_app/src/panels/console.rs`), and a multi-line read-only text view for logs
- [ ] **File dialog** (implemented: `FileDialog`), built from tree and list; no extra crate
- Translucent cached images: **not wanted** (user, 2026-12-24). Translucent windows work with `Cache::Geom`

## Milestone 3: 2D plots and fields

- [ ] **Plot** (implemented: `Gui::plot`, `draw_in`, `log_axes`, `DrawList::legend`; `examples/plot.rs`) with axes, ticks, legend, zoom, cursor values, log scale (`Plot2D.{h,cpp}`; replaces `egui_plot`)
- [ ] **Colour ramps** (implemented: `field::ramp`, `colorbar`) in one place (`boc_plot/src/color.rs`; `rdbu`, `field_color` in the SurfMol viewers), and a colour bar
- [ ] **Heatmap** (implemented: `Field`, `Gui::set_field`) from a float texture with the ramp in the shader, so that changing the range uploads nothing
- [ ] **Contour lines** (implemented in the shader of `Field`, no geometry) (`boc_plot/src/map.rs`, `DrawIso.h`)
- [ ] **Pan and zoom canvas** (implemented: `Gui::space`; a plot is the same thing with axes) for large 2D scenes (`boc_pipedream/src/canvas.rs`, `TiledView`, Kekule editor): zooming must not rebuild primitives
- [ ] (implemented: `polygon`, `bezier`, `dashed`) Filled polygons, Bezier curves, dashed 2D lines (needed by `boc_pipedream`)
- [ ] (implemented: `Tex::update`) Update part of a texture, for simulations that draw pixels (`boc_fluid2d`)

## Milestone 4: 3D parts

- [ ] **Gizmo** (implemented: `Gizmo`; `examples/scene.rs`): move, rotate, scale (`EditorGizmo.h`)
- [ ] **Rectangle selection** (implemented: `pick_rect`, `GraphView::set_outlined`) and highlighted selection as an outline or shell
- [ ] **Isosurface** (implemented: `Mesh::iso`, by marching tetrahedra, which need no tables) by marching cubes (`MarchingCubes.h`, `DrawIso.h`)
- [ ] **Textured surface / height field** (implemented: `Field::draw3`): surface potential (`molrender/src/surface_renderer.rs`), terrain (`boc_app/src/adapter/geo/terrain.rs`, `TerrainOGL3.h`)
- [ ] **Indexed and instanced meshes** (instances implemented: `Mesh::draw_many`; indices left out until a measurement asks for them): one ship or tree drawn many times (`GLInstances.h`, `GLInstancedMesh.h`)
- [ ] (implemented: `Mesh::lathe`, `Lines::ring`) Capsules, cones, rings (`sc_visual/src/{solids,gizmos}.rs`), and the per-vertex ring markers
- [ ] (implemented: `Lines::trail`, `Trails`) Trajectories with fading, and one polyline per atom from a history texture
- [ ] **Molecule thumbnails** (implemented: `Atlas`, `Gui::tiles`, `Camera::align`; `examples/browser.rs`): many small views in one texture (`molgui/src/gui/thumbnailer.rs`)
- [ ] (implemented: `Camera::fly`) First-person / fly camera (planned in SurfMol `ARCHITECTURE.md`)
- [ ] (implemented, check `far`) Far scenes: check positions from orbital mechanics (1e11 m) with `set_pos_f64` and a moving origin
- [ ] **Ray marching** of an SDF (implemented: `March`, functions in `sdf`; `examples/solids.rs`)
- [ ] **Quadrics and quartics** without triangles (implemented: `Solids`): ellipsoid, cylinder, cone, dish, saddle, waist, torus, rounded box, drop. Outlines are still hard edges
- [ ] **Selecting by signed distance** (implemented: `sdf::select`, `Bvh::inside`)
- [ ] (implemented: `Lines::{cell, cross}`, `Mesh::{uv, block}`, `DrawList::arc`, `color_of`) Parts of `Draw2D`, `Draw3D`, `Draw3D_Surf`, `MeshBuilder2` of general use. Editing with topology (bevel, extrude, bridge) belongs to `sc_mesh`
- [ ] **Transparency in the right order** (implemented: `Layers`, for meshes, solids, ray marching, spheres, sticks, fields; sticks show only their near side)
- [ ] **Smooth outlines of solids, ray-marched shapes and meshes** (implemented: `Edges`)
- [ ] **Curves to edit** (implemented: `Curve`; `examples/editor.rs`)
- [ ] **Handles with a movable pivot** (implemented: `Gizmo::pivot`, `Scene::set_pivot`)
- [ ] **Groups that move together** (implemented: `Scene`). Not there: removing a node, instancing a group
- [ ] **Controls tied to numbers without coding** (implemented: `Binds`, `Props`)
- [ ] **Large height maps without triangles** (implemented: `Field::relief`; `examples/map.rs`). Maps larger than the memory of the GPU: DESIGN.md 5.5, deferred
- [ ] **Far things from prerendered views with depth** (implemented: `Far`; `examples/forest.rs`; DESIGN.md 5.4): 20,000 trees of 5040 parts in 9 ms on NVIDIA. Not there: clouds, large things that change
- [ ] **The whole distance as a dome of pictures, renewed little by little** (implemented: `Dome`, `Camera::sun`, `Camera::sees`; `examples/panorama.rs`; check `domes`; DESIGN.md 5.10): three pictures per tile from a triangle of eyes. With a rich distance 4.8 ms instead of 30 on NVIDIA. Volumetric clouds: `Dome::soft`, check `mists`, `examples/flight.rs`, DESIGN.md 5.11
- [ ] Flight: even out the frames (strips of different cost), drifting clouds
- [ ] Materials for molecules and all shapes (implemented: `gl.material`, `Material`; check `materials`; `examples/molecules.rs`; DESIGN.md 5.14)
- [ ] One player for all demos, scripts in Rhai: separate crate `player/`, DESIGN.md 13 (implemented: a script describes a world once, the engine moves it; 13 demos in `player/demos`, check `cargo test --release --manifest-path player/Cargo.toml`)
- [ ] Player: what `flight` needs, so that it can be a script: domes, clouds, trees, smoke, keys, `Steady`; DESIGN.md 13.6
- [ ] Darkening of cavities between atoms, from the depth picture
- [ ] Smooth while moving (implemented: `Steady`; check `steady`; DESIGN.md 5.13), materials and rockets (`Patches::painted`; `examples/flight.rs`). Ideas: real scene in the mirror, shadow of the plane on itself, targets for the rockets
- [ ] Ground coloured by formulas (implemented: `Field::painted`, `Field::reach`; check `relief`; `examples/flight.rs`; DESIGN.md 5.12). Times to be repeated on a quiet NVIDIA card
- [ ] `Far`: smaller pictures as means of the larger ones, against glittering of distant copies
- [ ] **Static maps from above and at limited tilt** (implemented: `Map`; `examples/world.rs`): no search along the ray, dense or sparse, tiles may be added and removed at any time
- [ ] **Quadratic Bezier triangles** (implemented: `Patches`; `examples/shapes.rs`), also through corners with given normals
- [ ] **Technical shapes** (implemented: `Rounds`, `turned`, `beveled`; `examples/shapes.rs`): flat faces, cylinders, cones, spheres and parts of tori, every corner with its own rounding
- [ ] **Smooth sheets of quadratic triangles with uneven knots** (implemented: `sheet`; "quadratic triangles" in `examples/nurbs.rs`; DESIGN.md 5.8), heights by one square root per pixel
- [ ] **Hidden pixels of ray-traced things rejected early** (implemented: `Slabs`; DESIGN.md 5.9; timings in `examples/bench.rs`): 2.3 to 3 times faster when 12 things lie behind each other
- [ ] **B-spline and NURBS surfaces** met by the ray (implemented: `spline`, `Quads`; `examples/nurbs.rs`; DESIGN.md 5.7). Trimming only when a program needs it
- [ ] **Bounding boxes for picking and selecting** (implemented: `Bvh`). Measured per ray, tree against plain loop: 1000 spheres 0.3 / 2 us, 10,000: 0.4 / 21 us, 200,000: 1.1 / 418 us. Original condition: **only after a measurement** shows that the plain loop is too slow (`common/maps/kBoxes.h`, `FireCore/web/common_js/Buckets.js`)

## Milestone 5: GPU simulation

- [ ] (implemented: `VBuf::{alloc, storage, read}`) Storage buffers for compute
- [ ] **OpenCL writes directly into slimgl positions** (implemented: `probes/opencl`, works on NVIDIA) (`learn_Rust/examples/demo06_opencl_opengl_interop`). Must stay optional, without adding `ocl` to slimgl: expose the raw GL ids and show it in an example outside the crate
- [ ] (implemented: `Shader::try_new`, `examples/shader.rs`) Shader reload while the program runs, showing errors in the window (`BoC/tools/stoy/src/runner.rs`)
- [ ] (implemented: `Target::float`, `gpu::FULL`) Ping-pong render targets in float format, for simulations in fragment shaders

## Milestone 6: publish on crates.io

Details in DESIGN.md section 11. Only the user publishes, because a published version can never be deleted.

- [x] Licence: MIT (decided by the user on 2026-12-24)
- [ ] (implemented: `LICENSE-font`) Add the DejaVu font notice to the package
- [ ] Confirm the origin of `examples/data/adenine-thymine.xyz`, or replace it (user). It is identical to `FireCore/cpp/common_resources/xyz/adenine-thymine.xyz`, committed there by the user on 2025-10-09
- [ ] (implemented: https://github.com/ProkopHapala/slimgl) GitHub repository, `repository` in `Cargo.toml`
- [ ] **Screenshots in the README**, made by the demos themselves (`--shot`); first of these, because people choose a graphics library by its pictures
- [ ] **Automatic build and tests on GitHub** for every push (needs a software GL driver such as llvmpipe)
- [ ] Every public item documented
- [ ] **Try linking on Windows and macOS** (nobody has yet); read `gl_VertexID`, `texelFetch` and depth rules again for macOS GL 4.1
- [ ] `cargo publish --dry-run`, then publish (user)

## Size of programs

Measured 2026-12-24, DESIGN.md section 10. Unused modules cost nothing, so there is nothing to remove now.

- [ ] (implemented) Smaller release settings (`lto = "fat"`, `panic = "abort"`, `opt-level = 2`): 9 % less, no loss of speed seen in `bench`
- [ ] Print the size of `hello` and `editor` in the checks on GitHub, so that growth is noticed

## Milestone 7: migrate programs

Not before the library is ready; decided by the user on 2026-12-24. The list, order and what blocks each one are in [RELATED_PROJECTS.md](RELATED_PROJECTS.md#2-programs-to-migrate). For every program:

- [ ] The same scene side by side with the old version
- [ ] Binary size, clean build time and frame time, before and after
- [ ] The old version is kept until the user agrees to remove it

## Later, or only if needed

- Browser: WebGL2 through Emscripten. Keep the rules in DESIGN.md section 3 until then
- Accented letters and Greek: larger atlas and a character lookup
- Bold text; icons in the atlas
- Several windows in one program
- Touch input, gamepad

## Will not do

Vulkan or wgpu, TrueType at run time, a layout engine like CSS, themes and animations, a scene graph with domain objects, physics or molecular mechanics inside `src/`.

## Open questions for the user

1. **One math library or two?** `numtypes` (SurfMol) and `sc_math` (rusty_space_rocks) overlap. slimgl works with both, but the programs would profit from one.
2. **Where do shared things that are not graphics go**, e.g. element colours and radii, `.xyz` reading? Not into slimgl; perhaps into `moltopo`.
3. **`boc_app`**: leaving Bevy is a decision of its own. Does slimgl become the target of that plan?
4. **Two bugs in the C++ GUI** (DESIGN.md section 9): typed decimals are lost (`GUI.cpp:260`), and magnified SDF text is blurred (`SDFFont.h`). Fix them there?
