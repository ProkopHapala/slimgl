// the engine against formulas; run by tests/demos.rs
let gui = panel("test", 200);
gui.slider("k", 2, 0, 5);
fn near(what, p, q, eps) { for k in 0..3 { if abs(p[k] - q[k]) > eps { throw `${what}: ${p} instead of ${q}`; } } }
let free = group(); free.pos = [1, 2, 3]; free.velocity = [0.5, 0, 1]; free.gravity = [0, 0, -9.81];
let wheel = group(); wheel.pos = [0, 0, 1]; wheel.spin = [0, 0, 90];
let rim = group(); rim.on(wheel); rim.pos = [2, 0, 0];
let tied = group(); tied.set("x", "k * sin(t) + 1"); tied.set("rz", "90");
let loops = group(); loops.velocity = [1, 0, 0]; loops.repeat = 0.5;
let ring = []; for i in 0..24 { let a = 2.0 * PI() * i / 24; ring.push([10 * cos(a), 10 * sin(a), 0]); }
let car = group(); car.path(ring, 5, true);
let plane = group(); plane.velocity = [3, 0, 0];
let shot = group(); shot.launch(plane, [0, 0, -1], 0.5, 9); shot.gravity = [0, 0, -2];
let push = group(); push.turn = [0, 0, 90]; push.thrust = [4, 0, 0];
let count = 0;
fn change(s) { s.count += 1; if s.count > 1 { throw "change ran although nothing was used"; } }
fn frame(s, t, dt) {   // t: the time of the picture before this one, the same as in the places
    if t == 0 { return; }
    near("free fall", s.free.place, [1 + 0.5 * t, 2, 3 + t - 4.905 * t * t], 2e-3);
    let a = t * PI() / 2; near("part on a wheel", s.rim.place, if t == 0 { s.rim.place } else { [2 * cos(a), 2 * sin(a), 1] }, 2e-3);
    if t > 0 { near("formula", s.tied.place, [2 * sin(t) + 1, 0, 0], 1e-4); near("formula for the angle", s.tied.nose, [0, 1, 0], 1e-4); }
    if t > 0 { let b = 0.5 * t; near("path", s.car.place, [10 * cos(b), 10 * sin(b), 0], 0.02); near("nose along the path", s.car.nose, [-sin(b), cos(b), 0], 0.02); }
    let u = t % 0.5; if u > 0.02 && u < 0.48 { near("repeat", s.loops.place, [u, 0, 0], 2e-3); }
    if t > 0 && t < 0.48 { near("on its carrier", s.shot.place, [3 * t, 0, -1], 1e-3); } else if t > 0.6 { let w = t - 0.5; near("released", s.shot.place, [3 * t, 0, -1 - w * w], 3e-3); }
    near("thrust", s.push.place, [0, 2 * t * t, 0], 2e-3);
}
