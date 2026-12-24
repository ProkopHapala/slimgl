//! The smallest complete program: two atoms, one bond, one slider. Same code as in README.md.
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
