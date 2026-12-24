//! Tree of bounding boxes (bounding volume hierarchy) over any objects: picking, selection and neighbour search without looking at everything.
//! It knows only boxes; the exact test is a closure. A few thousand objects do not need it: the plain loops in `view3d` are fast enough (DESIGN.md).
use crate::math::*;

/// `n` = 0: inner node, its left child follows directly and the right one is at `a`. Otherwise a leaf with `n` entries of `idx` from `a`.
#[derive(Clone, Copy)] struct Node { lo: V3, hi: V3, a: u32, n: u32 }
pub struct Bvh { node: Vec<Node>, idx: Vec<u32> }
const LEAF: usize = 4;
fn join(a: [V3; 2], b: [V3; 2]) -> [V3; 2] { [std::array::from_fn(|k| a[0][k].min(b[0][k])), std::array::from_fn(|k| a[1][k].max(b[1][k]))] }
const NONE: [V3; 2] = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
/// Box of a point with radius, for `GraphView` positions.
pub fn ball_box(p: [f32; 4], scale: f32) -> [V3; 2] { let r = p[3] * scale; [xyz(p).map(|x| x - r), xyz(p).map(|x| x + r)] }
/// Box around points, e.g. the corners of a triangle or the ends of a stick, enlarged by `r`.
pub fn hull_box(p: &[V3], r: f32) -> [V3; 2] { let b = p.iter().fold(NONE, |b, &p| join(b, [p, p])); [b[0].map(|x| x - r), b[1].map(|x| x + r)] }

impl Bvh {
    /// Tree over objects 0..n with boxes [low, high]. Splits at the median of the longest side.
    #[track_caller] pub fn new(n: usize, bounds: impl Fn(usize) -> [V3; 2]) -> Bvh {
        let b: Vec<[V3; 2]> = (0..n).map(bounds).collect(); if let Some(i) = b.iter().position(|b| !(0..3).all(|k| b[0][k] <= b[1][k] && b[0][k].is_finite() && b[1][k].is_finite())) { panic!("Bvh: box of object {i} is {:?}", b[i]); }
        let mut t = Bvh { node: Vec::with_capacity(n), idx: (0..n as u32).collect() }; if n > 0 { t.split(&b, 0, n); } t }
    fn split(&mut self, b: &[[V3; 2]], from: usize, to: usize) { let w = self.idx[from..to].iter().fold(NONE, |w, &i| join(w, b[i as usize])); let k = self.node.len(); self.node.push(Node { lo: w[0], hi: w[1], a: from as u32, n: (to - from) as u32 }); if to - from <= LEAF { return; }
        let c = |i: u32, k: usize| b[i as usize][0][k] + b[i as usize][1][k]; let e = self.idx[from..to].iter().fold(NONE, |w, &i| { let p = std::array::from_fn(|k| c(i, k)); join(w, [p, p]) }); let d = sub(e[1], e[0]); let ax = (0..3).max_by(|&i, &j| d[i].total_cmp(&d[j])).unwrap();
        let m = (to - from) / 2; self.idx[from..to].select_nth_unstable_by(m, |&i, &j| c(i, ax).total_cmp(&c(j, ax))); self.split(b, from, from + m); let r = self.node.len() as u32; self.split(b, from + m, to); self.node[k].a = r; self.node[k].n = 0; }
    /// New boxes for the same objects after they moved. Much cheaper than building; after large motions the tree gets slow (never wrong) and should be built again.
    pub fn refit(&mut self, bounds: impl Fn(usize) -> [V3; 2]) { for k in (0..self.node.len()).rev() { let q = self.node[k]; let w = if q.n > 0 { self.idx[q.a as usize..(q.a + q.n) as usize].iter().fold(NONE, |w, &i| join(w, bounds(i as usize))) } else { let (l, r) = (&self.node[k + 1], &self.node[q.a as usize]); join([l.lo, l.hi], [r.lo, r.hi]) }; self.node[k].lo = w[0]; self.node[k].hi = w[1]; } }
    /// Nearest hit along a ray: `hit` gives the distance to an object, or `None`.
    pub fn ray(&self, ro: V3, rd: V3, mut hit: impl FnMut(usize) -> Option<f32>) -> Option<(usize, f32)> {
        if self.node.is_empty() { return None; } let inv = rd.map(|x| 1. / x); let enter = |q: &Node| { let (mut a, mut b) = (0f32, f32::INFINITY); for k in 0..3 { let (s, t) = ((q.lo[k] - ro[k]) * inv[k], (q.hi[k] - ro[k]) * inv[k]); a = a.max(s.min(t)); b = b.min(s.max(t)); } if a <= b { a } else { f32::INFINITY } }; // min and max ignore the NaN of 0 * infinity
        let mut best: Option<(usize, f32)> = None; let mut far = f32::INFINITY; let mut stack = [(0u32, 0f32); 64]; stack[0] = (0, enter(&self.node[0])); let mut n = 1;
        while n > 0 { n -= 1; let (k, t) = stack[n]; if t >= far { continue; } let q = &self.node[k as usize];
            if q.n > 0 { for &i in &self.idx[q.a as usize..(q.a + q.n) as usize] { if let Some(t) = hit(i as usize) { if t < far { far = t; best = Some((i as usize, t)); } } } continue; }
            let (l, r) = ((k + 1, enter(&self.node[k as usize + 1])), (q.a, enter(&self.node[q.a as usize]))); let (near, away) = if l.1 <= r.1 { (l, r) } else { (r, l) }; stack[n] = away; stack[n + 1] = near; n += 2; }
        best }
    /// Every object in the nodes whose box passes `test(low, high)`. The box test may be generous; the exact test belongs to `f`.
    pub fn visit(&self, test: impl Fn(V3, V3) -> bool, mut f: impl FnMut(usize)) { let mut k = 0usize; let mut stack = [0u32; 64]; let mut n = 0; if self.node.is_empty() { return; } loop { let q = &self.node[k]; if test(q.lo, q.hi) { if q.n == 0 { stack[n] = q.a; n += 1; k += 1; continue; } for &i in &self.idx[q.a as usize..(q.a + q.n) as usize] { f(i as usize); } } if n == 0 { return; } n -= 1; k = stack[n] as usize; } }
    /// Points inside a shape given by a signed distance (see `sdf`), ascending. The distance must not be overestimated, which holds for everything in `sdf`.
    pub fn inside(&self, p: &[[f32; 4]], sdf: impl Fn(V3) -> f32) -> Vec<usize> { let mut v = vec![]; self.visit(|lo, hi| sdf(mul(add(lo, hi), 0.5)) <= norm(sub(hi, lo)) * 0.5, |i| if sdf(xyz(p[i])) < 0. { v.push(i) }); v.sort_unstable(); v }
}
