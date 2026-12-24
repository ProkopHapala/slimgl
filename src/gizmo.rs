//! Handles to move, turn and scale things with the mouse. Drawn with ordinary `Lines`; no state beyond position, rotation and what is grabbed.
use crate::{math::*, sys::{self, Event}, view3d::*};

#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum Tool { Move, Turn, Scale }
/// What one mouse motion did. `apply` gives the new place of a point.
#[derive(Clone, Copy, PartialEq, Debug)] pub struct Step { pub pivot: V3, pub shift: V3, pub turn: Quat, /** along the axes of the gizmo */ pub scale: V3, axes: Quat }
impl Step {
    /// Only the scaling, of a vector.
    pub fn stretch(&self, v: V3) -> V3 { let q = qrot(qconj(self.axes), v); qrot(self.axes, std::array::from_fn(|k| q[k] * self.scale[k])) }
    pub fn apply(&self, p: V3) -> V3 { add(add(self.pivot, self.shift), qrot(self.turn, self.stretch(sub(p, self.pivot)))) }
}

/// Handle 0, 1, 2 = x, y, z; 3 = the centre: free motion parallel to the screen, or scaling in all directions.
pub struct Gizmo { pub pos: V3, /** directions of the axes */ pub rot: Quat, pub tool: Tool, /** the mouse moves and turns only the handles, so that the next turn or scaling is around another point; steps do nothing */ pub pivot: bool, /** length in pixels */ pub px: f32, hot: Option<usize>, grab: Option<(usize, [f32; 2])> }
impl Default for Gizmo { fn default() -> Self { Self::new() } }
impl Gizmo {
    pub fn new() -> Gizmo { Gizmo { pos: [0.; 3], rot: [0., 0., 0., 1.], tool: Tool::Move, pivot: false, px: 80., hot: None, grab: None } }
    fn axis(&self, k: usize) -> V3 { let mut e = [0.; 3]; e[k] = 1.; qrot(self.rot, e) }
    fn len(&self, cam: &Camera) -> f32 { self.px * cam.pixel_at(self.pos) }
    fn ring(&self, k: usize, l: f32) -> impl Iterator<Item = V3> + '_ { let (x, y) = (self.axis((k + 1) % 3), self.axis((k + 2) % 3)); (0..=48).map(move |i| { let (s, c) = (i as f32 * std::f32::consts::TAU / 48.).sin_cos(); madd(madd(self.pos, x, l * c), y, l * s) }) }
    /// Handle under a pixel, within 8 pixels.
    pub fn hit(&self, cam: &Camera, x: f32, y: f32) -> Option<usize> {
        let l = self.len(cam); let c = cam.project(self.pos)?; if self.tool != Tool::Turn && (x - c[0]).abs().max((y - c[1]).abs()) < 9. { return Some(3); }
        let far = |a: V3, b: V3| { let (Some(a), Some(b)) = (cam.project(a), cam.project(b)) else { return f32::MAX }; let (d, m) = ([b[0] - a[0], b[1] - a[1]], [x - a[0], y - a[1]]); let t = ((d[0] * m[0] + d[1] * m[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-9)).clamp(0., 1.); (m[0] - d[0] * t).hypot(m[1] - d[1] * t) };
        let dist = |k: usize| if self.tool == Tool::Turn { let p: Vec<V3> = self.ring(k, l).collect(); p.windows(2).map(|s| far(s[0], s[1])).fold(f32::MAX, f32::min) } else { far(self.pos, madd(self.pos, self.axis(k), l)) }; (0..3).map(|k| (dist(k), k)).filter(|a| a.0 < 8.).min_by(|a, b| a.0.total_cmp(&b.0)).map(|a| a.1) }
    /// Offer an event before picking and camera. `Some` = used; apply the step to whatever is selected.
    pub fn handle(&mut self, e: &Event, cam: &Camera) -> Option<Step> {
        let none = Step { pivot: self.pos, shift: [0.; 3], turn: [0., 0., 0., 1.], scale: [1.; 3], axes: self.rot };
        match *e { Event::MouseDown { button: sys::LEFT, x, y, .. } => { self.hot = self.hit(cam, x, y); self.grab = self.hot.map(|k| (k, [x, y])); self.grab.map(|_| none) }
            Event::MouseUp { button: sys::LEFT, .. } => self.grab.take().map(|_| none),
            Event::MouseMove { x, y, .. } => { let Some((k, m)) = self.grab else { self.hot = self.hit(cam, x, y); return None }; self.grab = Some((k, [x, y])); let mut s = none; let (r0, r1) = (cam.ray(m[0], m[1]), cam.ray(x, y));
                match (self.tool, k) {
                    (Tool::Move, 3) => if let (Some(a), Some(b)) = (ray_plane(r0.0, r0.1, self.pos, cam.fwd()), ray_plane(r1.0, r1.1, self.pos, cam.fwd())) { s.shift = sub(b, a); }
                    (Tool::Scale, 3) => s.scale = [1.01f32.powf(x - m[0] - y + m[1]); 3],
                    (Tool::Turn, _) => { let n = self.axis(k); let side = dot(n, r1.1).abs(); let (a, b) = (ray_plane(r0.0, r0.1, self.pos, n), ray_plane(r1.0, r1.1, self.pos, n));
                        let angle = match (a, b) { (Some(a), Some(b)) if side > 0.2 => { let (a, b) = (sub(a, self.pos), sub(b, self.pos)); dot(n, cross(a, b)).atan2(dot(a, b)) } _ => { let t = cross(n, cam.fwd()); let u = [dot(t, cam.right()), dot(t, cam.up())]; -((x - m[0]) * u[0] - (y - m[1]) * u[1]) / self.px } }; // a ring seen from the side: follow the motion along it
                        s.turn = qaxis(n, angle); self.rot = qunit(qmul(s.turn, self.rot)); }
                    _ => { let a = self.axis(k); let (Some(t0), Some(t1)) = (along(self.pos, a, r0), along(self.pos, a, r1)) else { return Some(s) }; if self.tool == Tool::Move { s.shift = mul(a, t1 - t0); } else { let l = self.len(cam) * 0.1; s.scale[k] = t1.max(l) / t0.max(l); } } }
                self.pos = add(self.pos, s.shift); Some(if self.pivot { none } else { s }) }
            _ => None } }
    pub fn grabbed(&self) -> bool { self.grab.is_some() }
    /// Add the handles to `l` (with `on_top` set).
    pub fn draw(&self, l: &mut Lines, cam: &Camera) { let len = self.len(cam); let u = len / self.px; for k in 0..3 { let c = if self.hot == Some(k) { 0xFFFFE040 } else { [0xFFE04040, 0xFF40B040, 0xFF4070F0][k] }; if self.tool == Tool::Turn { let p: Vec<V3> = self.ring(k, len).collect(); l.polyline(&p, 3., c); continue; }
            let a = self.axis(k); let at = |s: f32| madd(self.pos, a, len + s * u); l.line(self.pos, at(-10.), 3., c); if self.tool == Tool::Scale { l.line(at(-10.), at(0.), 10., c); } else { for i in 0..12 { l.line(at(i as f32 - 12.), at(i as f32 - 11.), 11. - i as f32 * 0.9, c); } } }
        if self.tool != Tool::Turn { let c = if self.hot == Some(3) { 0xFFFFE040 } else { 0xFFC0C0C0 }; let r = mul(cam.right(), 6. * u); l.line(sub(self.pos, r), add(self.pos, r), 12., c); } }
}
/// Position along the line p + a t nearest to a ray; `None` if they are nearly parallel.
fn along(p: V3, a: V3, (ro, rd): (V3, V3)) -> Option<f32> { let w = sub(p, ro); let b = dot(a, rd); let den = 1. - b * b; (den > 1e-4).then(|| (b * dot(rd, w) - dot(a, w)) / den) }
