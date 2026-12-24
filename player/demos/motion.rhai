// velocities, spinning parts, trajectories, a thrown ball: the script runs once, the engine goes on
let gui = panel("Motion", 270);
gui.dock(270);
gui.slider("speed of time", 1, 0, 3);
gui.slider("rotor", 240, 0, 900);
gui.slider("arm", 40, -60, 80);
let eye = gui.choice("camera", ["free", "with the car", "behind the car"], 0);
clock("speed_of_time");
smooth();
let cam = camera();
cam.persp = true;
cam.look([0.4, -1, 0.6], [0, 0, 1]);
cam.fit([-6, -5, 0], [6, 5, 3]);
let floor = lines();
floor.grid([0, 0, 0], 8, 1, 0x303840);

// a car on a closed track: position, direction and leaning come from the curve
let track = [[-5, -3, 0.3], [0, -4, 0.3], [5, -3, 0.3], [4, 0, 1.4], [5, 3, 0.3], [0, 2.2, 0.3], [-5, 3, 0.3], [-4, 0, 0.3]];
floor.curve(track, true, 2, 0x586878);
let car = body();
car.material = lacquer();
car.solid("cushion", [-0.55, 0, 0.12], [0.55, 0, 0.12], 0.25, 0xC03028);
car.solid("cushion", [-0.3, 0, 0.32], [0.2, 0, 0.32], 0.18, 0x283038);
car.path(track, 3, true);
car.set("bank", 1);
for x in [-0.35, 0.35] { for y in [-0.27, 0.27] {   // wheels: parts of the car, spinning
    let w = body();
    w.torus([0, 0, 0], [0, 1, 0], 0.13, 0.05, 0x202428);
    for k in 0..3 { let a = PI() * k / 3; w.solid("cylinder", [-0.12 * cos(a), 0, -0.12 * sin(a)], [0.12 * cos(a), 0, 0.12 * sin(a)], 0.02, 0xC0C4C8); }
    w.on(car);
    w.pos = [x, y, 0];
    w.spin = [0, 900, 0];
} }

// a crane: each part hangs on the one before, one angle follows a slider, another a formula
let tower = body();
tower.solid("cylinder", [0, 0, 0], [0, 0, 1.6], 0.16, 0xD0A040);
tower.set("rz", "40 * sin(0.7 * t)");
let boom = body();
boom.solid("cylinder", [0, 0, 0], [1.6, 0, 0], 0.09, 0xD0A040);
boom.solid("ball", [0, 0, -0.18], [0, 0, 0.18], 0.18, 0x808890);
boom.on(tower);
boom.pos = [0, 0, 1.6];
boom.set("ry", "-arm");
let rotor = body();
rotor.solid("ball", [0, 0, -0.1], [0, 0, 0.1], 0.1, 0x808890);
for k in 0..3 { let a = 2.0 * PI() * k / 3; rotor.solid("ball", [0.35 * cos(a), 0.35 * sin(a), 0.0], [0.351 * cos(a), 0.351 * sin(a), 0.05], 0.3, 0x5090D0); }
rotor.on(boom);
rotor.pos = [1.7, 0, 0];
rotor.set("rz", "rotor * t");

// thrown again and again: velocity, gravity, start anew after 2 seconds
for k in 0..3 {
    let ball = body();
    ball.material = metal();
    ball.solid("ball", [0, 0, -0.12], [0, 0, 0.12], 0.12, [0xE0A030, 0x40A0E0, 0x60C060][k]);
    ball.pos = [-2.5, 0.8 * k - 0.8, 0.1];
    ball.velocity = [0.6 * k - 0.4, 0, 9.81];
    ball.gravity = [0, 0, -9.81];
    ball.repeat = 2;
    ball.trail(40, 2, 0xFFD080);
}

fn change(s) {
    if s.eye.index == 1 { s.cam.follow(s.car); } else if s.eye.index == 2 { s.cam.behind(s.car, [3, 0, 1.2]); } else { s.cam.follow(s.floor); }
}
