---
type: Project
title: slimgl
description: Tiny OpenGL graphics + GUI library for scientific visualization
tags: [opengl, gui, sdl2, molecules, truss, particles]
timestamp: 2026-12-24
---

# slimgl

A small Rust library for scientific 3D graphics **and** GUI. It needs system SDL2 and OpenGL 3.3, and no other Rust crates. The example programs are about 0.65 MB and build in seconds.

- **3D:** ray-traced spheres, sticks and arrows with exact depth, labels, lines, meshes, additive particles. Positions live in one texture, so moving 100,000 atoms is a single upload.
- **GUI:** floating and docked windows, groups, sliders, numbers, text, check boxes, drop-downs, lists, virtual tables of any length, free canvases, plots and zoomable drawings.
- **Explicit caching:** every GUI node is `Inherit`, `Geom`, `Image` or `Live`. You decide what is kept as an image.
- **Crisp text** from about 8 px width up, from one 48 KB distance-field font (ASCII only).
- **Optional compute shaders** when the driver has OpenGL 4.3.

Early version: the interface will change. Tested on Linux only (Intel and NVIDIA).

```rust
use slimgl::*;

fn main() {
    let mut win = Window::from_args("hello", 800, 600);
    let mut gui = Gui::new(&win.gl);
    let panel = gui.window("Panel", 10, 10, 240);
    let radius = gui.slider(panel, "radius", 0.5, 0.1, 1.0);

    let mut cam = Camera::new();
    cam.zoom = 2.0;
    let mut view = GraphView::new(&win.gl, gui.font());
    view.set_points(&[[0, rgb(0xE04040)], [1, rgb(0x4070E0)]]); // index, colour
    view.set_sticks(&[Stick::new(0, 1, 0.1, rgb(0x909090))]);

    while win.pump(!gui.needs_redraw()) { // sleeps when nothing happens
        for e in std::mem::take(&mut win.events) {
            if !gui.handle(&e) { cam.handle(&e, 0); }
        }
        for ev in gui.events() { println!("{ev:?}"); }
        let r = gui.value(radius) as f32;
        view.set_pos(&[[-1.0, 0.0, 0.0, r], [1.0, 0.0, 0.0, r]]); // x, y, z, radius
        cam.resize(win.w, win.h);
        win.begin(rgb(0xFFFFFF));
        view.draw(&cam);
        gui.draw();
        win.swap();
    }
}
```

## Install

Debian/Ubuntu: `sudo apt install libsdl2-dev`

## Examples

Run from this folder, for example `cargo run --release --example shapes`:

| Example | Shows |
|---|---|
| `cargo run --release --example hello` | the program above |
| `cargo run --release --example gui` | all widgets, a 100,000-row table, a plot kept as an image; F12 shows what is cached |
| `cargo run --release --example molecules` | `.xyz` viewer: styles, plastic, lacquer or metal, labels, atom table, picking, distances, dragging atoms |
| `cargo run --release --example browser` | thousands of molecules as thumbnails, filter, larger view (give it a folder of .xyz files) |
| `cargo run --release --example solids` | curved solids without triangles, ray marching, selecting among 100,000 points with a shape |
| `cargo run --release --example shapes` | rocket, cartridges, shell, bolt and bevelled box with exact round edges; curved triangles edited by their control points |
| `cargo run --release --example nurbs` | B-spline and NURBS surfaces without a mesh: drag points, change weights, degrees and knots, compare with quadratic triangles, glass |
| `cargo run --release --example forest` | 20,000 trees of 5040 parts each, from pictures with depth made once |
| `cargo run --release --example panorama` | 300,000 trees, houses and mountains around a walking player: everything beyond 500 m from a dome of pictures, renewed little by little; computed sky |
| `cargo run --release --example flight` | flight over an island with mountains, fields, 400,000 trees, towns and volumetric clouds, in planes of metal, lacquer and glass with real airfoils and rockets; far ground and far clouds come from two domes of pictures |
| `cargo run --release --example editor` | groups with pivots, handles, sliders and formulas typed while it runs, an editable curve, glass, smooth outlines |
| `cargo run --release --example map` | 16 million heights without triangles, flying over them |
| `cargo run --release --example world` | islands scattered over 1000 x 1000 km at one height per metre, from above or tilted |
| `cargo run --release --example shader` | reaction-diffusion in a fragment shader, reloaded when the file is edited |
| `cargo run --release --example scene` | small editor: gizmo, rectangle selection, isosurface, 3000 copies of a mesh, trails, menu, tree, console |
| `cargo run --release --example plot` | curves, log axes, heatmap with contours, the same field as a surface, a diagram to edit |
| `cargo run --release --example truss` | girder dynamics coloured by strain; pull it with the mouse |
| `cargo run --release --example particles` | 200,000 particles moved by a compute shader (or `--cpu`) |
| `cargo run --release --example bench` | cost of large moving scenes, runs hidden |

All except `bench` accept `--shot file.png --frames N --size WxH`: they run hidden, save the last frame and print frame times.

### Demos as scripts

`player/` runs demos written in [Rhai](https://rhai.rs). A script runs once and describes a world: objects, velocities, trajectories, formulas, sliders. The engine moves and draws it. Save the script and the running scene changes; the sliders keep their values. It is a separate crate, the library itself has no dependencies.

```
cargo run --release --manifest-path player/Cargo.toml
```

## Vector types

The interface uses plain arrays (`[f32; 3]`, `&[[f32; 4]]`). Your own `#[repr(C)]` vectors pass without copying through `bytemuck::cast_slice`.

## More

- [ToDo.md](ToDo.md): what we plan to implement
- [RELATED_PROJECTS.md](RELATED_PROJECTS.md): where code and ideas come from, and which programs will use slimgl
- [DESIGN.md](DESIGN.md): decisions and measurements
- `tests/checks.rs`: checks with real numbers (`cargo test --release`)
- `probes/`: throwaway programs behind the design measurements; `probes/opencl`: OpenCL writing into slimgl positions

## Licence

MIT, see [LICENSE](LICENSE). The font atlas is derived from DejaVu Sans Mono, see [LICENSE-font](LICENSE-font).
