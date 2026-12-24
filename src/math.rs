//! The few f32 helpers a camera and picking need, on plain arrays. NOT a general math library: serious numerics belong to
//! `numtypes`/`numcore` (SurfMol) or `sc_math` (rusty_space_rocks), whose `#[repr(C)]` types have the same memory layout.
pub type V3 = [f32; 3];
/// Quaternion x,y,z,w with w the scalar part, as in `numtypes::Vec4d` and `sc_math::Quatd`.
pub type Quat = [f32; 4];
/// Column-major (OpenGL order), column vectors: `clip = M * v`.
pub type M4 = [f32; 16];

#[inline(always)] pub fn add(a: V3, b: V3) -> V3 { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
#[inline(always)] pub fn sub(a: V3, b: V3) -> V3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
#[inline(always)] pub fn mul(a: V3, s: f32) -> V3 { [a[0] * s, a[1] * s, a[2] * s] }
/// a + b*s
#[inline(always)] pub fn madd(a: V3, b: V3, s: f32) -> V3 { [a[0] + b[0] * s, a[1] + b[1] * s, a[2] + b[2] * s] }
#[inline(always)] pub fn dot(a: V3, b: V3) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
#[inline(always)] pub fn cross(a: V3, b: V3) -> V3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
#[inline(always)] pub fn norm(a: V3) -> f32 { dot(a, a).sqrt() }
#[track_caller] pub fn unit(a: V3) -> V3 { let l = norm(a); assert!(l > 0. && l.is_finite(), "unit(): cannot normalize {a:?}, |a|={l}"); mul(a, 1. / l) }
#[inline(always)] pub fn xyz(a: [f32; 4]) -> V3 { [a[0], a[1], a[2]] }

/// Rotation `a` applied after rotation `b`.
pub fn qmul(a: Quat, b: Quat) -> Quat {
    [a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1], a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
     a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3], a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2]] }
/// Forward rotation q v q^-1 of a vector by a unit quaternion.
pub fn qrot(q: Quat, v: V3) -> V3 { let u = xyz(q); let t = mul(cross(u, v), 2.); add(madd(v, t, q[3]), cross(u, t)) }
pub fn qaxis(axis: V3, angle: f32) -> Quat { let (s, c) = (angle * 0.5).sin_cos(); let a = mul(unit(axis), s); [a[0], a[1], a[2], c] }
#[track_caller] pub fn qunit(q: Quat) -> Quat { let l = q.iter().map(|x| x * x).sum::<f32>().sqrt(); assert!(l > 1e-6 && l.is_finite(), "qunit(): bad quaternion {q:?}"); q.map(|x| x / l) }
/// Shortest rotation taking unit vector `a` to unit vector `b`; undefined axis (and panic) only for exactly opposite vectors.
pub fn qarc(a: V3, b: V3) -> Quat { let c = cross(a, b); qunit([c[0], c[1], c[2], 1. + dot(a, b)]) }

pub const M4_ID: M4 = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];
pub fn mmul(a: &M4, b: &M4) -> M4 { std::array::from_fn(|k| { let (c, r) = (k / 4, k % 4); (0..4).map(|i| a[i * 4 + r] * b[c * 4 + i]).sum() }) }
pub fn mvec(m: &M4, v: [f32; 4]) -> [f32; 4] { std::array::from_fn(|r| (0..4).map(|c| m[c * 4 + r] * v[c]).sum()) }
pub fn qconj(q: Quat) -> Quat { [-q[0], -q[1], -q[2], q[3]] }
/// Point moved by an affine matrix.
pub fn mpoint(m: &M4, p: V3) -> V3 { xyz(mvec(m, [p[0], p[1], p[2], 1.])) }
/// Direction or half axis: without the translation.
pub fn mdir(m: &M4, v: V3) -> V3 { xyz(mvec(m, [v[0], v[1], v[2], 0.])) }
/// Inverse of an affine matrix (last row 0 0 0 1).
#[track_caller] pub fn minv(m: &M4) -> M4 { let (a, b, c, o) = ([m[0], m[1], m[2]], [m[4], m[5], m[6]], [m[8], m[9], m[10]], [m[12], m[13], m[14]]); let d = dot(cross(a, b), c); assert!(d != 0. && d.is_finite(), "minv(): flat matrix, determinant {d}: {m:?}"); let r = [mul(cross(b, c), 1. / d), mul(cross(c, a), 1. / d), mul(cross(a, b), 1. / d)]; [r[0][0], r[1][0], r[2][0], 0., r[0][1], r[1][1], r[2][1], 0., r[0][2], r[1][2], r[2][2], 0., -dot(r[0], o), -dot(r[1], o), -dot(r[2], o), 1.] }
/// Rigid placement of a model: rotation, uniform scale, translation.
pub fn mplace(q: Quat, s: f32, t: V3) -> M4 { let (x, y, z) = (mul(qrot(q, [1., 0., 0.]), s), mul(qrot(q, [0., 1., 0.]), s), mul(qrot(q, [0., 0., 1.]), s)); [x[0], x[1], x[2], 0., y[0], y[1], y[2], 0., z[0], z[1], z[2], 0., t[0], t[1], t[2], 1.] }

#[cfg(test)]
mod tests {
    use super::*;
    fn near(a: V3, b: V3) { assert!(norm(sub(a, b)) < 1e-5, "{a:?} != {b:?}"); }
    #[test] fn rotations() {
        near(qrot(qaxis([0., 0., 1.], std::f32::consts::FRAC_PI_2), [1., 0., 0.]), [0., 1., 0.]); // right-hand rule, same as sc_math
        let (a, b) = (unit([1., 2., 3.]), unit([-2., 0.5, 1.])); near(qrot(qarc(a, b), a), b);
        let (p, q) = (qaxis([1., 1., 0.], 0.7), qaxis([0., 1., 3.], -1.2)); near(qrot(qmul(p, q), a), qrot(p, qrot(q, a)));
        let m = mplace(p, 2., [1., 2., 3.]); near(xyz(mvec(&m, [a[0], a[1], a[2], 1.])), add(mul(qrot(p, a), 2.), [1., 2., 3.]));
        let k = mplace(q, 0.5, [0., 1., 0.]); let v = [b[0], b[1], b[2], 1.]; near(xyz(mvec(&mmul(&m, &k), v)), xyz(mvec(&m, mvec(&k, v))));
    }
}

/// Two unit vectors that form a right-handed frame with the unit vector `z`.
pub fn across(z: V3) -> [V3; 2] { let x = unit(cross(z, if z[2].abs() < 0.8 { [0., 0., 1.] } else { [1., 0., 0.] })); [x, cross(z, x)] }
/// Mean of points and their main directions, the longest first, right-handed. Jacobi rotations of the 3x3 covariance.
#[track_caller] pub fn principal(p: &[[f32; 4]]) -> (V3, [V3; 3]) { assert!(!p.is_empty(), "principal(): no points"); let n = 1. / p.len() as f32; let c = mul(p.iter().fold([0.; 3], |s, q| add(s, xyz(*q))), n); let mut a = [[0f32; 3]; 3]; for q in p { let d = sub(xyz(*q), c); for i in 0..3 { for j in 0..3 { a[i][j] += d[i] * d[j] * n; } } }
    let mut v = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]]; for _ in 0..8 { for (i, j) in [(0, 1), (0, 2), (1, 2)] { if a[i][j].abs() < 1e-30 { continue; } let t = 0.5 * (2. * a[i][j]).atan2(a[j][j] - a[i][i]); let (s, k) = t.sin_cos(); for r in a.iter_mut() { (r[i], r[j]) = (k * r[i] - s * r[j], s * r[i] + k * r[j]); } let (x, y) = (a[i], a[j]); a[i] = std::array::from_fn(|q| k * x[q] - s * y[q]); a[j] = std::array::from_fn(|q| s * x[q] + k * y[q]); let (x, y) = (v[i], v[j]); v[i] = std::array::from_fn(|q| k * x[q] - s * y[q]); v[j] = std::array::from_fn(|q| s * x[q] + k * y[q]); } }
    let mut o = [0, 1, 2]; o.sort_by(|&i, &j| a[j][j].total_cmp(&a[i][i])); let (x, y) = (unit(v[o[0]]), unit(v[o[1]])); (c, [x, y, cross(x, y)]) }
