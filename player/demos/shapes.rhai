// technical shapes without triangles: turned, bevelled, curved; drag the points of the green one
let gui = panel("Shapes", 280);
gui.dock(280);
let nose = gui.slider("nose rounding", 0.05, 0.01, 0.25);
let shoulder = gui.slider("shoulder", 1.2, 0.05, 1.8);
let throat = gui.slider("throat", 0.14, 0.1, 0.3);
let rim = gui.slider("rim", 0.02, 0.005, 0.03);
gui.separator();
let bevel = gui.slider("bevel", 0.15, 0.02, 0.4);
let taper = gui.slider("smaller on top", 0.5, 0.2, 1);
gui.separator();
let sheet = gui.slider("sheet", 0.5, -1, 1.5);
let floor = lines();
floor.grid([0, 0, 0], 8, 1, 0x303840);
smooth();
let cam = camera();
cam.persp = true;
cam.look([0.25, -1, 0.45], [0, 0, 1]);
cam.fit([-6, -2, 0], [6, 4, 3.6]);
cam.zoom = cam.zoom * 0.85;

// what never changes: cartridges, an artillery shell, a bolt
let fixed = body();
let up = [0, 0, 1];
for k in 0..4 {
    let o = [-2.9 + 0.45 * k, -1.3, 0];
    fixed.turned(o, up, [[0, 0, 0], [0, 0.16, 0.015], [0.05, 0.16, 0.01], [0.09, 0.13, 0.01], [0.13, 0.155, 0.02], [0.75, 0.15, 0.06], [0.85, 0.09, 0.06], [1, 0.09, 0]], 0xC8A050);
    fixed.turned(o, up, [[1, 0.085, 0], [1.12, 0.085, 0.8], [1.45, 0, 0.02]], 0xB06840);
}
fixed.turned([-2.3, 0.9, 0], up, [[0, 0, 0], [0, 0.36, 0.06], [0.22, 0.42, 0.1], [0.3, 0.42, 0.02], [0.34, 0.45, 0.02], [0.42, 0.45, 0.02], [0.46, 0.42, 0.02], [1.2, 0.42, 2.5], [2.3, 0.08, 0.02], [2.35, 0.08, 0.02], [2.45, 0, 0.04]], 0x68784C);
let hex = [];
for i in 0..12 { let a = PI() * (i % 6) / 3; hex.push([0.7 + 0.42 * cos(a), -1.2 + 0.42 * sin(a), if i < 6 { 0.06 } else { 0.4 }, 0.04]); }
let sides = [[5, 4, 3, 2, 1, 0], [6, 7, 8, 9, 10, 11]];
for i in 0..6 { sides.push([i, (i + 1) % 6, 6 + (i + 1) % 6, 6 + i]); }
fixed.bevel(hex, sides, 0x8890A0);
fixed.turned([0.7, -1.2, 0.4], up, [[0, 0.2, 0], [1.1, 0.2, 0.05], [1.1, 0, 0]], 0x8890A0);

let made = body();    // what the sliders change
let pts = handles([[2.9, -1, 0.6], [5.7, -1, 0.6], [4.3, 1.4, 0.9], [4.3, -1.5, 1.9], [5.4, 0.4, 0.9], [3.2, 0.4, 0.9]], [[0, 3], [3, 1], [1, 4], [4, 2], [2, 5], [5, 0]]);
pts.selected = 3;

fn change(s) {
    let b = s.made;
    b.clear();
    // rocket: nozzle with a thick wall, body, nose; every corner has its own rounding
    let o = [-4.6, 0, 0.3]; let up = [0, 0, 1]; let r = s.rim.value; let t = s.throat.value;
    b.turned(o, up, [[0, 0.42, r], [0.45, t, 0.08], [0.6, t + 0.12, 0.02], [0.6, t + 0.2, 0.02], [0.45, t + 0.08, 0.06], [0, 0.5, r], [0, 0.42, r]], 0x8890A0);
    b.turned(o, up, [[0.55, 0, 0], [0.55, 0.55, 0.06], [2.3, 0.55, s.shoulder.value], [3.5, 0, s.nose.value]], 0xD8DCE2);
    for k in 0..3 {
        let a = 2.0 * PI() * k / 3; let q = [];
        for w in [[0.5, 0.65, 0.04], [1.05, 0.3, 0.02], [0.5, 1.4, 0.03]] { q.push([o[0] + w[0] * cos(a), o[1] + w[0] * sin(a), o[2] + w[1], w[2]]); }
        b.bevel(q, [[0, 1, 2], [0, 2, 1]], 0xC05040);
    }
    // bevelled box, smaller balls on top
    let q = []; let e = s.bevel.value;
    for z in 0..2 { for y in [-1, 1] { for x in [-1, 1] { let w = if z == 1 { 0.55 } else { 0.8 }; q.push([0.7 + x * w, 1.4 + y * w, if z == 1 { 1.4 } else { 0.4 }, if z == 1 { e * s.taper.value } else { e }]); } } }
    b.bevel(q, [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5], [0, 5, 4], [1, 3, 7], [1, 7, 5], [3, 2, 6], [3, 6, 7], [2, 0, 4], [2, 4, 6]], 0x5088C0);
    // curved triangles: one by its six points, a sheet from normals at the corners
    let p = s.pts;
    b.patch([p.point(0), p.point(1), p.point(2)], [p.point(3), p.point(4), p.point(5)], 0x50A868);
    let h = 0.4 * s.sheet.value;
    let at = |i, j| { let x = i * 0.5; let y = j * 0.5; [[x - 1.8, y + 3.2, 1.2 + h * (sin(x * 1.9) + cos(y * 1.7))], [-h * 1.9 * cos(x * 1.9), h * 1.7 * sin(y * 1.7), 1]] };
    for j in 0..6 { for i in 0..14 {
        let c = [at.call(i, j), at.call(i + 1, j), at.call(i + 1, j + 1), at.call(i, j + 1)];
        for t in [[0, 1, 2], [0, 2, 3]] { b.smooth_patch([c[t[0]][0], c[t[1]][0], c[t[2]][0]], [c[t[0]][1], c[t[1]][1], c[t[2]][1]], 0xB08850); }
    } }
}
