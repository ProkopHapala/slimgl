// B-spline and NURBS surfaces without a mesh: drag the points, change degrees, weights and knots
let gui = panel("NURBS", 280);
gui.dock(280);
let du = gui.int_slider("degree along u", 3, 1, 3);
let dv = gui.int_slider("degree along v", 3, 1, 3);
let clamped = gui.check("reach the outer points", true);
let weight = gui.slider("weight of the selected point", 1, 0.1, 8);
gui.check("control points", true);
gui.separator();
let belly = gui.slider("vase: belly", 1.1, 0.3, 1.6);
let neck = gui.slider("vase: neck", 0.35, 0.1, 1);
let sharp = gui.slider("vase: weight of belly", 1, 0.1, 8);
gui.separator();
let clear = gui.slider("glass", 0.35, 0.05, 1);
smooth();
let cam = camera();
cam.persp = true;
cam.look([0.3, -1, 0.7], [0, 0, 1]);
cam.fit([-5.2, -2.4, 0], [5.2, 2.4, 2.6]);
let floor = lines();
floor.grid([0, 0, 0], 8, 1, 0x303840);

let n = 7; let p = []; let net = [];
for j in 0..n { for i in 0..n {
    let x = i - 3.0; let y = j - 3.0;
    p.push([x * 0.8, y * 0.8, if i == 3 && j == 3 { 2.6 } else { 1 + 0.5 * sin(x * 0.9) * cos(y * 0.8) }]);
    if i + 1 < n { net.push([j * n + i, j * n + i + 1]); }
    if j + 1 < n { net.push([j * n + i, j * n + i + n]); }
} }
let pts = handles(p, net);
pts.selected = 24;
pts.set("show", "control_points");
let sheet = body(); let vase = body(); let glasses = body();
vase.pos = [-4.4, 0, 0];
glasses.pos = [4.4, 0, 0];

// a profile (distance, height, weight) turned around z: 9 points of degree 2 are an exact circle
fn turn(b, prof, deg, k, color) {
    let ring = [[1, 0], [1, 1], [0, 1], [-1, 1], [-1, 0], [-1, -1], [0, -1], [1, -1], [1, 0]]; let rows = [];
    for q in prof { let r = []; for i in 0..9 { r.push([q[0] * ring[i][0], q[0] * ring[i][1], q[1], q[2] * if i % 2 == 1 { sqrt(0.5) } else { 1.0 }]); } rows.push(r); }
    b.spline(rows, [2, deg], [0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 4], k, color);
}
fn change(s) {
    let n = s.n; let rows = [];
    for j in 0..n { let r = []; for i in 0..n { let k = j * n + i; let q = s.pts.point(k); r.push([q[0], q[1], q[2], if k == s.pts.selected { s.weight.value } else { 1 }]); } rows.push(r); }
    let u = s.du.value.to_int(); let v = s.dv.value.to_int();
    s.sheet.clear();
    s.sheet.spline(rows, [u, v], knots(n, u, s.clamped.on), knots(n, v, s.clamped.on), 0xC08848);
    s.vase.clear();
    turn(s.vase, [[0, 0, 1], [0.7, 0, 1], [s.belly.value, 0.7, s.sharp.value], [s.neck.value, 1.5, 1], [s.neck.value, 1.9, 1], [0.6, 2.3, 1]], 3, knots(6, 3, true), 0x5890C8);
    let h = sqrt(0.5); let a = min(s.clear.value, 0.99); let ring = [[1, 0], [1, 1], [0, 1], [-1, 1], [-1, 0], [-1, -1], [0, -1], [1, -1], [1, 0]]; let tube = [];
    for i in 0..9 { tube.push([0.85 + 0.35 * ring[i][0], 0.35 + 0.35 * ring[i][1], if i % 2 == 1 { h } else { 1.0 }]); }
    s.glasses.clear();
    turn(s.glasses, tube, 2, [0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 4], glass(0x60C090, a));
    turn(s.glasses, [[0, 0, 1], [0.5, 0, h], [0.5, 0.5, 1], [0.5, 1, h], [0, 1, 1]], 2, [0, 0, 0, 1, 1, 2, 2, 2], glass(0xD07060, a));
}
