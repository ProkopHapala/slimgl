//! Smooth curves through or near points one can drag: paths, orbits, hull profiles. Editing = move `p` with a `Gizmo`, find points with `pick_point`, find a place on the curve with `pick`.
//! After `FireCore/cpp/common_SDL/SDL2OGL/SplineGUI.h` and `CubicBSpline.h`.
use crate::{math::*, view3d::*};

#[derive(Clone, Debug)] pub struct Curve { pub p: Vec<V3>, /** B-spline: smoother, passes only near the points. Otherwise through all of them (Catmull-Rom) */ pub near: bool, pub closed: bool }
impl Curve {
    pub fn new(p: &[V3]) -> Curve { Curve { p: p.to_vec(), near: false, closed: false } }
    /// Number of segments = the end of the parameter `t`; point i is at t = i.
    pub fn len(&self) -> usize { if self.closed { self.p.len() } else { self.p.len().saturating_sub(1) } }
    pub fn is_empty(&self) -> bool { self.len() == 0 }
    /// Control point, continued beyond open ends so that the curve starts and ends exactly in the end points.
    fn cp(&self, i: isize) -> V3 { let n = self.p.len() as isize; if self.closed { self.p[i.rem_euclid(n) as usize] } else if i < 0 { sub(mul(self.p[0], 2.), self.p[1]) } else if i >= n { sub(mul(self.p[n as usize - 1], 2.), self.p[n as usize - 2]) } else { self.p[i as usize] } }
    /// Position and derivative dp/dt at `t` in 0..len.
    #[track_caller] pub fn at(&self, t: f32) -> (V3, V3) { let n = self.len(); assert!(self.p.len() >= 2 && t >= 0. && t <= n as f32, "Curve::at({t}): {} points, {n} segments", self.p.len()); let i = (t as usize).min(n - 1); let u = t - i as f32; let (u2, u3) = (u * u, u * u * u);
        let (b, d) = if self.near { ([(1. - u).powi(3), 3. * u3 - 6. * u2 + 4., -3. * u3 + 3. * u2 + 3. * u + 1., u3].map(|x| x / 6.), [-(1. - u) * (1. - u), 3. * u2 - 4. * u, -3. * u2 + 2. * u + 1., u2].map(|x| x * 0.5)) } else { ([-u3 + 2. * u2 - u, 3. * u3 - 5. * u2 + 2., -3. * u3 + 4. * u2 + u, u3 - u2].map(|x| x * 0.5), [-3. * u2 + 4. * u - 1., 9. * u2 - 10. * u, -9. * u2 + 8. * u + 1., 3. * u2 - 2. * u].map(|x| x * 0.5)) };
        (0..4).fold(([0.; 3], [0.; 3]), |s, k| { let c = self.cp(i as isize + k as isize - 1); (madd(s.0, c, b[k]), madd(s.1, c, d[k])) }) }
    /// `m` points per segment, for `Lines::polyline`.
    pub fn points(&self, m: usize) -> Vec<V3> { let n = self.len() * m; (0..=n).map(|i| self.at(i as f32 / m as f32).0).collect() }
    /// Length of the curve up to every point of `points(m)`; for `t_at`.
    pub fn lengths(&self, m: usize) -> Vec<f32> { let p = self.points(m); let mut s = 0.; std::iter::once(0.).chain(p.windows(2).map(|w| { s += norm(sub(w[1], w[0])); s })).collect() }
    /// Parameter at the distance `s` along the curve: motion with a steady speed. `l` = `lengths(m)`.
    #[track_caller] pub fn t_at(&self, l: &[f32], s: f32) -> f32 { let n = l.len() - 1; assert!(s >= 0. && s <= l[n], "Curve::t_at: distance {s}, the curve is {} long", l[n]); let i = l.partition_point(|&x| x <= s).clamp(1, n) - 1; let d = l[i + 1] - l[i]; ((i as f32 + if d > 0. { (s - l[i]) / d } else { 0. }) * self.len() as f32 / n as f32).min(self.len() as f32) }
    /// Parameter of the place under a pixel, within `px` pixels.
    pub fn pick(&self, cam: &Camera, x: f32, y: f32, px: f32) -> Option<f32> { let m = 32; let q: Vec<Option<V3>> = self.points(m).iter().map(|p| cam.project(*p)).collect(); let mut best = (px, None); for (i, w) in q.windows(2).enumerate() { let (Some(a), Some(b)) = (w[0], w[1]) else { continue }; let d = [b[0] - a[0], b[1] - a[1]]; let e = [x - a[0], y - a[1]]; let u = ((d[0] * e[0] + d[1] * e[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-9)).clamp(0., 1.); let r = (e[0] - d[0] * u).hypot(e[1] - d[1] * u); if r < best.0 { best = (r, Some((i as f32 + u) / m as f32)); } } best.1 }
    /// New control point on the curve at `t`; returns its index. The curve changes a little near it.
    pub fn insert(&mut self, t: f32) -> usize { let i = (t as usize).min(self.len() - 1) + 1; let q = self.at(t).0; self.p.insert(i, q); i }
}
