//! Reader of .xyz files shared by the molecule examples.
use slimgl::math::*;

pub struct Mol { pub name: String, pub elem: Vec<&'static Element>, pub p: Vec<[f32; 4]>, pub bonds: Vec<[usize; 2]>, pub hbonds: Vec<[usize; 2]> } // p = xyz + van der Waals radius
pub struct Element { pub s: &'static str, pub color: u32, pub rcov: f32, pub rvdw: f32 }
const fn el(s: &'static str, color: u32, rcov: f32, rvdw: f32) -> Element { Element { s, color, rcov, rvdw } }
// colours and radii [A] from SurfMol/data/ElementTypes.dat; its R_vdW is the UFF half-minimum distance
pub static ELEMENTS: [Element; 14] = [el("H", 0xF0F0F0, 0.354, 1.443), el("B", 0x00FF00, 0.838, 2.0415), el("C", 0x707070, 0.757, 1.9255), el("N", 0x3050F8, 0.700, 1.830), el("O", 0xFF0D0D, 0.658, 1.750), el("F", 0x1FF01F, 0.668, 1.682), el("Na", 0xAB5CF2, 1.539, 1.4915), el("Mg", 0x228B22, 1.421, 1.5105), el("Al", 0x808090, 1.244, 2.2495), el("Si", 0xDAA520, 1.117, 2.1475), el("P", 0xFFA500, 1.101, 2.0735), el("S", 0xFFC832, 1.064, 2.0175), el("Cl", 0x1FF01F, 1.044, 1.9735), el("Br", 0xA03010, 1.149, 2.000)];

/// Read one structure; the error says what is wrong and where.
pub fn load(txt: &str, name: &str) -> Result<Mol, String> {
    let l0 = txt.lines().next().ok_or(format!("{name}: empty file"))?; let n: usize = l0.trim().parse().map_err(|e| format!("{name}: line 1 must be the number of atoms: {e}"))?; let (mut elem, mut p) = (vec![], vec![]);
    for (i, l) in txt.lines().skip(2).take(n).enumerate() { let w: Vec<&str> = l.split_whitespace().collect(); if w.len() < 4 { return Err(format!("{name} line {}: expected 'element x y z', got {l:?}", i + 3)); } let e = ELEMENTS.iter().find(|e| e.s == w[0]).ok_or(format!("{name} line {}: element {:?} is not in the small table of this example", i + 3, w[0]))?; let f = |k: usize| w[k].parse::<f32>().map_err(|x| format!("{name} line {}: {:?}: {x}", i + 3, w[k])); elem.push(e); p.push([f(1)?, f(2)?, f(3)?, e.rvdw]); }
    if p.len() != n || n == 0 { return Err(format!("{name}: header says {n} atoms, file has {}", p.len())); } Ok(bonded(name, elem, p))
}
/// Bonds from distances.
pub fn bonded(name: &str, elem: Vec<&'static Element>, p: Vec<[f32; 4]>) -> Mol {
    let n = p.len(); let d = |i: usize, j: usize| norm(sub(xyz(p[i]), xyz(p[j]))); let (mut bonds, mut hbonds) = (vec![], vec![]);
    for i in 0..n { for j in 0..i { if d(i, j) < 1.25 * (elem[i].rcov + elem[j].rcov) { bonds.push([j, i]); } } }
    let polar = |i: usize| matches!(elem[i].s, "N" | "O"); for b in &bonds { for (h, a) in [(b[0], b[1]), (b[1], b[0])] { if elem[h].s == "H" && polar(a) { for k in 0..n { if polar(k) && k != a && d(h, k) < 2.4 && dot(sub(xyz(p[h]), xyz(p[a])), sub(xyz(p[k]), xyz(p[h]))) > 0.5 * d(h, a) * d(h, k) { /* donor-H...acceptor straighter than 120 degrees */ hbonds.push([h, k]); } } } } }
    Mol { name: name.into(), elem, p, bonds, hbonds }
}
