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

`cargo run --release --example <name>`

| Example | Shows |
|---|---|
| `hello` | the program above |
| `gui` | all widgets, a 100,000-row table, a plot kept as an image; F12 shows what is cached |
| `molecules` | `.xyz` viewer: styles, labels, atom table, picking, distances, dragging atoms |
| `browser` | thousands of molecules as thumbnails, filter, larger view (give it a folder of .xyz files) |
| `solids` | curved solids without triangles, ray marching, selecting among 100,000 points with a shape |
| `editor` | groups with pivots, handles, sliders and formulas typed while it runs, an editable curve, glass, smooth outlines |
| `map` | 16 million heights without triangles, flying over them |
| `shader` | reaction-diffusion in a fragment shader, reloaded when the file is edited |
| `scene` | small editor: gizmo, rectangle selection, isosurface, 3000 copies of a mesh, trails, menu, tree, console |
| `plot` | curves, log axes, heatmap with contours, the same field as a surface, a diagram to edit |
| `truss` | girder dynamics coloured by strain; pull it with the mouse |
| `particles` | 200,000 particles moved by a compute shader (or `--cpu`) |
| `bench` | cost of large moving scenes, runs hidden |

All except `bench` accept `--shot file.png --frames N --size WxH`: they run hidden, save the last frame and print frame times.

## Vector types

The interface uses plain arrays (`[f32; 3]`, `&[[f32; 4]]`). Your own `#[repr(C)]` vectors pass without copying through `bytemuck::cast_slice`.

## More

- [ToDo.md](ToDo.md): what we plan to implement
- [RELATED_PROJECTS.md](RELATED_PROJECTS.md): where code and ideas come from, and which programs will use slimgl
- [DESIGN.md](DESIGN.md): decisions and measurements
- `tests/checks.rs`: checks with real numbers (`cargo test --release`)
- `probes/`: throwaway programs behind the design measurements; `probes/opencl`: OpenCL writing into slimgl positions

The font atlas is derived from DejaVu Sans Mono.
