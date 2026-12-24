//! Tree of groups with transforms: parts that move together. It holds only places and names; what is drawn at node `i` belongs to the program, in its own array.
//! After `SimpleSimulationEngine/cpp/common_SDL/SDL2OGL/SceneGraph.h`, without objects and virtual functions.
use crate::{bind::Props, gizmo::Step, math::*};

/// Place of one node inside its parent: first scale, then turn (degrees around x, then y, then z), both around `pivot`, then the pivot goes to `pos`.
#[derive(Clone, Debug)] pub struct Node { /** without spaces, for `Binds` */ pub name: String, pub parent: Option<usize>, /** where the pivot is, in the parent */ pub pos: V3, pub turn: V3, pub scale: V3, /** fixed point of turning and scaling, in the node's own coordinates */ pub pivot: V3, /** set by `update` */ pub world: M4, /** rotation alone, set by `update` */ pub rot: Quat }
#[derive(Default)] pub struct Scene { pub nodes: Vec<Node>, /** parents before children, siblings by index: the rows of a tree view */ pub order: Vec<usize> }

/// Rotation by angles in degrees around the fixed axes x, then y, then z.
pub fn euler(a: V3) -> Quat { let q = |k: usize| { let mut e = [0.; 3]; e[k] = 1.; qaxis(e, a[k].to_radians()) }; qmul(q(2), qmul(q(1), q(0))) }
/// The angles of a rotation. When y is +-90 degrees only a combination of x and z is defined; then z = 0.
pub fn to_euler(q: Quat) -> V3 { let (x, y, z) = (qrot(q, [1., 0., 0.]), qrot(q, [0., 1., 0.]), qrot(q, [0., 0., 1.])); let r = if x[2].abs() < 0.99999 { [y[2].atan2(z[2]), (-x[2]).asin(), x[1].atan2(x[0])] } else { [(-z[1]).atan2(y[1]), (-x[2]).clamp(-1., 1.).asin(), 0.] }; r.map(f32::to_degrees) }

impl Scene {
    pub fn new() -> Scene { Scene::default() }
    #[track_caller] pub fn add(&mut self, name: &str, parent: Option<usize>, pos: V3) -> usize { let i = self.nodes.len(); assert!(!name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'), "Scene: name {name:?}: only letters, digits and _"); assert!(self.nodes.iter().all(|n| n.name != name), "Scene: two nodes called {name:?}"); assert!(parent.is_none_or(|p| p < i), "Scene: node {name:?}: no parent {parent:?}"); self.nodes.push(Node { name: name.into(), parent, pos, turn: [0.; 3], scale: [1.; 3], pivot: [0.; 3], world: M4_ID, rot: [0., 0., 0., 1.] }); self.sort(); i }
    fn sort(&mut self) { self.order.clear(); let mut todo: Vec<usize> = (0..self.nodes.len()).rev().filter(|&i| self.nodes[i].parent.is_none()).collect(); while let Some(i) = todo.pop() { self.order.push(i); todo.extend((0..self.nodes.len()).rev().filter(|&k| self.nodes[k].parent == Some(i))); } assert_eq!(self.order.len(), self.nodes.len(), "Scene: parents form a circle"); }
    /// Compute `world` of all nodes. Call after changes, before drawing.
    pub fn update(&mut self) { for &i in &self.order { let n = &self.nodes[i]; let (m, r) = n.parent.map_or((M4_ID, [0., 0., 0., 1.]), |p| (self.nodes[p].world, self.nodes[p].rot)); let q = euler(n.turn); let a: [V3; 3] = std::array::from_fn(|k| { let mut e = [0.; 3]; e[k] = n.scale[k]; qrot(q, e) }); let o: V3 = std::array::from_fn(|r| n.pos[r] - (0..3).map(|k| a[k][r] * n.pivot[k]).sum::<f32>());
        let l = [a[0][0], a[0][1], a[0][2], 0., a[1][0], a[1][1], a[1][2], 0., a[2][0], a[2][1], a[2][2], 0., o[0], o[1], o[2], 1.]; self.nodes[i].world = mmul(&m, &l); self.nodes[i].rot = qunit(qmul(r, q)); } }
    /// The pivot in the world: the place for a gizmo.
    pub fn pivot(&self, i: usize) -> V3 { mpoint(&self.nodes[i].world, self.nodes[i].pivot) }
    /// Choose another fixed point, given in the world. Nothing moves.
    pub fn set_pivot(&mut self, i: usize, p: V3) { let n = &self.nodes[i]; let own = mpoint(&minv(&n.world), p); let pos = n.parent.map_or(p, |k| mpoint(&minv(&self.nodes[k].world), p)); self.nodes[i].pivot = own; self.nodes[i].pos = pos; self.update(); }
    fn under(&self, i: usize, sel: &[usize]) -> bool { let mut p = self.nodes[i].parent; while let Some(k) = p { if sel.contains(&k) { return true; } p = self.nodes[k].parent; } false }
    /// Move, turn or scale nodes by one step of a gizmo. Children follow, also when they are in `sel` themselves. Scaling acts along the node's own axes, so a node never becomes skewed.
    pub fn apply(&mut self, s: &Step, sel: &[usize]) { for &i in sel { if self.under(i, sel) { continue; } let (inv, r) = self.nodes[i].parent.map_or((M4_ID, [0., 0., 0., 1.]), |p| (minv(&self.nodes[p].world), self.nodes[p].rot)); let to = mpoint(&inv, s.apply(self.pivot(i))); let own = self.nodes[i].rot; let n = &mut self.nodes[i]; n.pos = to; if s.turn != [0., 0., 0., 1.] { n.turn = to_euler(qunit(qmul(qconj(r), qmul(s.turn, own)))); } for k in 0..3 { let mut e = [0.; 3]; e[k] = 1.; n.scale[k] *= norm(s.stretch(qrot(own, e))); } } self.update(); }
    /// Hang a node under another parent without moving it. The new parent must not be scaled differently along its axes: panics if the place cannot be kept.
    #[track_caller] pub fn set_parent(&mut self, i: usize, parent: Option<usize>) { assert!(parent != Some(i) && parent.is_none_or(|p| !self.under(p, &[i])), "Scene: {:?} cannot hang under its own part", self.nodes[i].name); let (old, p) = (self.nodes[i].world, self.pivot(i)); let (inv, r) = parent.map_or((M4_ID, [0., 0., 0., 1.]), |p| (minv(&self.nodes[p].world), self.nodes[p].rot)); let own = self.nodes[i].rot; let pivot = self.nodes[i].pivot; let n = &mut self.nodes[i]; n.parent = parent; n.pos = mpoint(&inv, p); n.turn = to_euler(qunit(qmul(qconj(r), own)));
        for k in 0..3 { let mut e = pivot; e[k] += 1.; n.scale[k] = norm(sub(mpoint(&inv, mpoint(&old, e)), n.pos)); } self.sort(); self.update(); let new = &self.nodes[i].world; let size = old[..12].iter().fold(1e-9f32, |a, x| a.max(x.abs())); let off = (0..12).map(|k| (new[k] - old[k]).abs()).fold(0., f32::max) / size; assert!(off < 1e-2, "Scene: {:?} would be skewed under its new parent (by {off:.3}), whose scales differ along the axes", self.nodes[i].name); }
    /// Rows for `Gui::set_tree`; row k is node `order[k]`.
    pub fn rows(&self) -> Vec<(usize, &str)> { self.order.iter().map(|&i| { let (mut d, mut p) = (0, self.nodes[i].parent); while let Some(k) = p { d += 1; p = self.nodes[k].parent; } (d, self.nodes[i].name.as_str()) }).collect() }
}
/// Names of the numbers of a node: `arm.x`, `arm.rz` (degrees), `arm.sy`.
pub const PARTS: [&str; 9] = ["x", "y", "z", "rx", "ry", "rz", "sx", "sy", "sz"];
impl Props for Scene {
    fn find(&self, name: &str) -> Option<usize> { let (a, b) = name.split_once('.')?; Some(self.nodes.iter().position(|n| n.name == a)? * 9 + PARTS.iter().position(|p| *p == b)?) }
    fn get(&self, i: usize) -> f64 { let n = &self.nodes[i / 9]; [n.pos, n.turn, n.scale][i % 9 / 3][i % 3] as f64 }
    fn set(&mut self, i: usize, v: f64) { let n = &mut self.nodes[i / 9]; [&mut n.pos, &mut n.turn, &mut n.scale][i % 9 / 3][i % 3] = v as f32; }
}
