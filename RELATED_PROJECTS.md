---
type: Reference
title: slimgl - related projects
description: Where to take code or ideas from (C++, Rust, web, Python), and which programs should finally use slimgl
tags: [reuse, migration, cpp, rust, inventory]
timestamp: 2026-12-24
---

# Related projects

1. [Sources](#1-sources-of-code-and-ideas): what to take from where
2. [Programs to migrate](#2-programs-to-migrate): what should finally run on slimgl

RSR = rusty_space_rocks, BoC = blood_of_civilization. Paths are relative to `~/git/`. Inspected 2026-12-24 at: SurfMol 90011de, rusty_space_rocks 03ad149, learn_Rust 5f4da30, blood_of_civilization f2680fe, FireCore 576c17e4, SimpleSimulationEngine 8c5d11a7.

| Repo | Language | Role for slimgl |
|---|---|---|
| **SimpleSimulationEngine** | C++ | Main reference for the GUI, GL3 code, editors and games |
| **FireCore** | C++, JS, Python | Molecular views, gizmo, isosurfaces, position-texture design |
| **SurfMol** | Rust, wgpu | Molecule views to replace; the `numtypes` hierarchy |
| **rusty_space_rocks** | Rust, wgpu | Best existing Rust renderers and camera; spacecraft programs |
| **blood_of_civilization** | Rust, Bevy, eframe | Plots, colour maps, 2D diagrams; the largest migration |
| **learn_Rust** | Rust, mixed | Small demos: particles, OpenCL-GL sharing |

## 1. Sources of code and ideas

Status: **done** = slimgl has its own version, written with this as the model. **partly** = some of it. **open** = see ToDo.md. When porting, name the source file and function in a comment.

### 1.1 Rust

| Source | What | Status |
|---|---|---|
| `rusty_space_rocks/crates/sc_render/src/impostor.rs` | `SphereRenderer`; better than the original in SurfMol because it keeps its buffer | done: `GraphView` |
| `SurfMol/crates/libs/molrender/src/impostor.rs` | `ImpostorRenderer`, the original | done |
| `sc_render/src/line.rs`, `segment.rs` | lines; lines with a width in pixels | done: `Lines` |
| `sc_render/src/mesh.rs` | lit, optionally translucent triangles | done: `Mesh`, without index buffer |
| `SurfMol/crates/libs/molrender/src/surface_renderer.rs` | textured plane for the surface potential | done: `Field::draw3` |
| `rusty_space_rocks/crates/sc_types/src/render_types.rs` | plain records for the GPU, without a GPU dependency | idea used: plain slices |
| `sc_app/src/camera.rs` | camera: fit, fixed views, `screen_ray`, `world_to_screen`, tests | done: `Camera`, `Camera::view` |
| `SurfMol/crates/libs/molgui/src/gui/trackball.rs` | quaternion trackball | done: `Camera` |
| `sc_app/src/shell.rs`, `input.rs` | frame loop and input state | done: `Window` |
| `rusty_space_rocks/crates/sc_visual/src/gizmos.rs`, `molgui/src/gui/gizmos.rs` | axes, crosshair, ring; duplicates of each other | done: axes, box, grid, ring, cross |
| `sc_visual/src/picking.rs` | ray against sphere, segment, triangle, with tests | done |
| `sc_visual/src/solids.rs` | capsule and cone meshes | done: `Mesh::lathe`, `Solids` |
| `sc_visual/src/labels.rs` | choice of node, strain and value labels | stays there; drawn by `set_labels` |
| `molgui/src/gui/thumbnailer.rs` | many molecule thumbnails in one image | done, new code: `Atlas`, `Gui::tiles`, `Camera::align` |
| `molgui/src/gui/kekule_editor.rs` | 2D molecule drawing | stays in SurfMol; needs the pan and zoom canvas |
| `blood_of_civilization/crates/boc_plot/src/{color,field,map}.rs` | colour ramps, heatmap, contours | done, new code: `src/field.rs` |
| `blood_of_civilization/crates/boc_app/src/widgets/` | six small widgets: tab bar, colour bar, key-value grid, ... | open; shows what a large program needs |
| `blood_of_civilization/tools/stoy/src/runner.rs` | GL render targets, ping-pong, shader reload | done, new code: `examples/shader.rs` |
| `learn_Rust/examples/demo06_opencl_opengl_interop` | OpenCL writing into a GL buffer | done, new code: `probes/opencl` |
| `learn_Rust/examples/demo08_molecule_viewer` | small complete viewer, dragging with a spring | partly: `examples/molecules.rs` |
| `learn_Rust/examples/demo02_nbody` | particles | done: `examples/particles.rs` |

**Mathematics.** `SurfMol/crates/libs/{numtypes,numcore,pgraph,spacc}` is the established hierarchy. slimgl does not depend on it but accepts its vectors without copying; see DESIGN.md 2.1, including the warning about `Mat4f::ortho`.

**Stays outside slimgl** and only delivers slices: `sc_visual/src/{truss,sliders,design,equipment,sanim}.rs`, `sc_mesh`, all force fields and solvers.

### 1.2 C++

`SSE` = `SimpleSimulationEngine/cpp`, `FC` = `FireCore/cpp`. Many files exist in both; the better one is listed.

| Source | What | Status |
|---|---|---|
| `SSE/common_SDL/SDL2OGL/GUI.{h,cpp}` | **Main GUI reference**, newer than the FireCore copy | |
| - `GUIPanel`, `MultiPanel`, `CheckBoxList`, `DropDownList`, `ScisorBox` | one struct for label, button, slider, text; groups; clipping | done: `Item`, `group`, `list`, `choice`, `scroll` |
| - `TableView` + `FC/common/dataStructures/Table.h` | table over an array of structs, by offset and stride | done differently: `fill_table` asks for visible cells |
| - `TreeView`, context menu | tree with open and closed items, files | done, new code: `src/gui.rs` |
| - `Commander`, `CommandList` | key bindings that can be shown and changed | done: `Keys` |
| - `GUIPanelWatcher`, `BoundGUI` | widgets bound to parameters | done: `Gui::sync` |
| - `GUIAbstractPanel::tryRender` | one display list per panel | done and extended: `Cache` |
| `FC/common_SDL/SDL2OGL/EditorGizmo.h` | move, rotate, scale gizmo | done, new code: `src/gizmo.rs` |
| `FC/common_SDL/SDL2OGL/Console.h`, `SplineGUI.h` | console; spline editing | done: console, `Curve` |
| `FC/common_SDL/SDL2OGL/Plot2D.{h,cpp}` | 2D plots | done, new code: `Gui::plot` |
| `FC/common_SDL/SDL2OGL/TiledView.{h,cpp}` | large 2D map cached in tiles | replaced by `Field::relief` (fragment shader); maps beyond GPU memory: DESIGN.md 5.5 |
| `FC/common_SDL/SDL2OGL/{Draw3D,Draw3D_Molecular,MolecularDraw}.h`, `MolGUI.h` | list of drawing functions and views really used for molecules | read as a checklist |
| `FC/common_SDL/SDL2OGL/{MarchingCubes,DrawIso,Draw3D_Surf}.h` | isosurfaces, surfaces | done, new code: `Mesh::iso`, `Field::draw3` |
| `SSE/common_SDL/SDL2OGL/MeshBuilder2Draw.h` | how the mesh editor draws vertices, edges, faces, selection, numbers | read as a checklist |
| `SSE/common_SDL/SDL2OGL/{Draw2D,Draw3D,Draw3D_Surf}.h`, `SSE/common/geometry/UVfuncs.h` | drawing functions, parametric surfaces | general ones done: `Mesh::uv`, `Lines::{cell, cross}`, `DrawList::arc`, `color_of`; the quadric and quartic surfaces are `Solids` |
| `SSE/common_SDL/SDL2OGL/SceneGraph.h` | groups with transforms, `VarLink` between variables | done, new code: `Scene`, `Binds` (wanted by the user since 2026-12-24) |
| `SSE/common_SDL/SDL2OGL3/SDFFont.h` | making the distance-field font | done, with a corrected shader (DESIGN.md 9) |
| `SSE/common_SDL/SDL2OGL3/{GLInstances,TextRendererOGL3,MeshRenderOGL3}.h` | instances, text, meshes in GL 3 | done |
| `SSE/common_SDL/SDL2OGL3/{TerrainOGL3,DrawUV,DrawVegetation,HorizontOGL3}.h` | terrain, parametric surfaces, vegetation | terrain: `Field::relief`; parametric surfaces: `Mesh::uv`; vegetation and horizon: DESIGN.md 5.4, deferred |
| `SSE/common_SDL/SDL2OGL3/Michal/`, FireCore branches `render-rework`, `wasm-test` | the drawing code rewritten for GL ES 3 | reference for the browser |
| `SSE/common/maps/kBoxes.h`, `SSE/common/geometry/{raytrace,SDfuncs}.h` | bounding boxes, ray tests, SDFs | done, new code: `src/{bvh,sdf,solid}.rs`. **Bugs in `SDfuncs.h`, not copied:** a capped `SDF_Cylinder` counts everything beyond its far end as inside; `SDF_AABB` uses `maxComponent()`, which returns an index, not a value |

### 1.3 Web and Python

| Source | What | Status |
|---|---|---|
| `FireCore/web/common_js/MeshRenderer.js`, `Draw3D.js` | one position texture shared by atoms, bonds, labels, selection | done: the design of `GraphView` |
| `FireCore/web/common_js/{Selection,MeshBuilder,Buckets,SDfuncs}.js` | selection, mesh building, spatial buckets, SDFs | SDFs and selection done; mesh building stays outside |
| `FireCore/web/molgui_webgpu/` | WebGPU version | only if a second backend is ever wanted |
| `FireCore/pyBall/GUI/shaders/` | working GLSL for spheres and cylinders | done |
| `FireCore/pyBall/GUI/{MolBrowser,GLSL_GUI,NBody_glcl}.py` | browser of molecules; GUI for GLSL simulations | ideas |
| `ppafm/cpp/GLView.{h,cpp}`, `ppafm/web/` | small GL viewer called from Python; WebGL notes | ideas; not studied in detail |

### 1.4 Earlier analysis

- `rusty_space_rocks/BUILD_FOOTPRINT.md`, `rusty_space_rocks/NOTES/rustgui_shared_library.md`
- `SurfMol/notes/labbooks/rust_target_reduction.md`
- `blood_of_civilization/doc/AGENTS/notes/Memory_Issues/{alternative_gui,3d_renderer_alternatives,dependency_review}.md`, `blood_of_civilization/experiments/slim_probes/RESULTS.md`
- `blood_of_civilization/doc/TopicalAudit/RendererMigration.md`: plan for `boc_app` after Bevy
- `FireCore/doc/topical_audit/gui_audit.md`, `rusty_space_rocks/NOTES/tasks/visual_apps_port/cpp_gui_feature_analysis.md`: GUI features and known C++ bugs

### 1.5 Outside projects

Studied for ideas, not used: **microui** (tiny immediate GUI in C; incomplete, no 3D), **miniquad/macroquad** (small; hides the GL loader, no compute), **egui** (convenient, but rebuilds every frame and has a heavy font stack), **pymol-rs, viso** (molecule viewers on wgpu). Reasons in DESIGN.md section 2.

## 2. Programs to migrate

Nothing is migrated before the library is ready. The order is a proposal: first small programs that test the library, last the ones people work with every day. "Lines" is the size of the program's own source. "Missing" refers to items in [ToDo.md](ToDo.md); it comes from searching the sources, so the port itself will show more.

### 2.1 First: small, exercise the library

| Program | Now | Lines | Needs | Missing in slimgl |
|---|---|---|---|---|
| **SurfMol `rarff2d_view`** | wgpu, winit, egui | 656 | spheres, lines, 10 sliders, one window | colour ramp |
| **SurfMol `raff3d_view`** | wgpu, winit, egui | 732 | the same in 3D, dragging | colour ramp |
| **RSR `sc_anim_player`** | wgpu, winit, egui | 589 | spheres, segments, meshes, time bar | capsule and cone meshes |
| **RSR `sc_orbit_editor`** | wgpu, winit, egui | 380 | spheres, lines, dragging control points | tested support of very large distances |

Suggested first: `rarff2d_view`. It is self-contained, uses few widgets, and nothing depends on it.

### 2.2 Second: everyday tools of medium size

| Program | Now | Lines | Needs | Missing in slimgl |
|---|---|---|---|---|
| **RSR `sc_dynamics`** | wgpu, winit, egui | 1,826 | truss, labels, sliders, time plots drawn by hand | docked panels |
| **SurfMol `molbrowser`** | eframe, wgpu | 250 | grid of molecule thumbnails, scrolling | thumbnails, file list |
| **BoC `boc_procedural2d` interactive** | eframe | 776 | sliders, image of a GPU field | docked panels, texture update |
| **BoC `boc_fluid2d` examples** | minifb | 3 examples | drawing pixels | texture update |

### 2.3 Last: large and important

| Program | Now | Lines | Needs | Missing in slimgl |
|---|---|---|---|---|
| **SurfMol `editor`** | wgpu, winit, egui | 1,663 + `molgui` | molecule editing, Kekule editor, clipboard, several windows | gizmo, rectangle selection, pan and zoom canvas |
| **RSR `sc_editor`** | wgpu, winit, egui | 5,149 | sliders and numbers on about 80 source lines, outliner, picking, script | docked panels, tree, context menu |
| **BoC `boc_pipedream`** | eframe, egui_plot | 11,063 | large 2D diagrams, plots, SVG export | pan and zoom canvas, polygons and curves, plot, docked panels |
| **BoC `boc_app`** | Bevy, bevy_egui, egui_plot | 12,269 | terrain, overlays, tables, plots, console, tabs | nearly all of milestones 1 to 4 |

`boc_app` is a special case. Bevy is also its engine (scheduling, plugins, input), so leaving it is a project of its own, already studied in `RendererMigration.md`. `bevy_ecs` alone could stay. It brings the largest saving: 427 dependencies.

### 2.4 Libraries that slimgl replaces

They can be retired when the last program using them has moved:

| Crate | Replaced by | Remark |
|---|---|---|
| `SurfMol/crates/libs/molrender` | `view3d` | after the surface renderer is ported |
| `rusty_space_rocks/crates/sc_render` | `view3d` | |
| `rusty_space_rocks/crates/sc_app` | `sys`, `Camera` | |
| `SurfMol/crates/libs/molgui` | `gui`, `view3d` | the Kekule editor and thumbnail logic stay in SurfMol |
| `rusty_space_rocks/tools/visual_smoke` | `Window::offscreen`, `--shot` | the test scenes stay |
| `blood_of_civilization/crates/boc_plot` | partly | it writes images without a window, which must keep working without GL |

External crates that would disappear from these programs: `wgpu`, `winit`, `egui`, `egui-wgpu`, `egui-winit`, `eframe`, `egui_plot`, `glam`, `pollster`, `arboard`, and `bevy` if `boc_app` moves.

### 2.5 Optional

- **learn_Rust demos** 01, 02, 03, 10, 11 (eframe), 08, 09 (macroquad), 06 (glutin). Teaching material: convert one only when it is useful as a slimgl example. Demo 04 is about wgpu itself and stays.
- **BoC `tools/stoy`** (winit, glutin, glow): already OpenGL; would become simpler once slimgl has shader reload and float targets.

### 2.6 Not migrated

- **C++ programs** in SimpleSimulationEngine and FireCore (`MolGUIapp`, `spaceCraftEditor`, `LandCraft`, ...): they remain as they are and serve as reference. Their Rust successors use slimgl.
- **FireCore web and Python GUIs**: other languages.
- **Programs that only write plots to files** with `plotters` or `image` (`boc_chem`, `boc_economy`, `boc_geo`, `vibbug`): they need no window and no GPU.

### 2.7 How to migrate one program

1. Save reference pictures and measure the old version: size, clean build, frame time.
2. Move everything that is not drawing or GUI out of the program, so that it only delivers slices.
3. Write the slimgl version as a second binary beside the old one.
4. Compare the same scene; use `--shot` for pictures without a window.
5. The user tries it and decides. Only then is the old one removed.

If a program needs something general, add it to slimgl with a check. If it needs something special, keep it in the program.
