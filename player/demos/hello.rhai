// two atoms, one bond, one slider: the same as examples/hello.rs
let gui = panel("Panel", 240);
let radius = gui.slider("radius", 0.5, 0.1, 1.0);
background(0xFFFFFF);
let cam = camera();
cam.zoom = 2;

let mol = graph();
mol.points([[0, 0xE04040], [1, 0x4070E0]]);   // number, colour
mol.sticks([[0, 1, 0.1, 0x909090]]);          // from, to, radius, colour

fn frame(s, t, dt) {
    let r = s.radius.value;
    s.mol.pos([[-1, 0, 0, r], [1, 0, 0, r]]); // x, y, z, radius
    s.mol.draw();
}
