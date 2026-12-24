//! File dialog made of ordinary widgets: folders and files in a table, a line for the name.
use crate::gui::*;
use std::{fmt::Write, path::{Path, PathBuf}};

pub struct FileDialog { /** the window; closed until `open` */ pub win: Id, path: Id, table: Id, name: Id, msg: Id, ok: Id, cancel: Id, /** folder shown */ pub dir: PathBuf, ext: Vec<String>, /** name, is a folder, bytes */ items: Vec<(String, bool, u64)>, sort: (usize, bool) }
impl FileDialog {
    /// `ext`: only files ending in one of these are listed, e.g. `&[".xyz", ".mol"]`; empty = all.
    pub fn new(g: &mut Gui, title: &str, dir: &Path, ext: &[&str]) -> FileDialog { let win = g.window(title, 120, 60, 420); let path = g.text(win, "", ""); let table = g.table(win, &[("name", 36, false), ("size", 11, false)], 16); let name = g.text(win, "name", ""); let msg = g.colored(win, "", 0xFFFF9070); let r = g.row(win); let (ok, cancel) = (g.button(r, "OK"), g.button(r, "Cancel")); g.show(win, false); FileDialog { win, path, table, name, msg, ok, cancel, dir: dir.into(), ext: ext.iter().map(|s| s.to_string()).collect(), items: vec![], sort: (0, false) } }
    /// Show it, with a proposed file name or "".
    pub fn open(&mut self, g: &mut Gui, name: &str) { g.set_text(self.name, name); let d = self.dir.clone(); self.enter(g, &d); g.show(self.win, true); }
    /// Go to a folder. If it cannot be read, say so and stay.
    fn enter(&mut self, g: &mut Gui, d: &Path) {
        let read = || -> std::io::Result<(PathBuf, Vec<_>)> { let d = d.canonicalize()?; let mut v = vec![]; for e in d.read_dir()? { let e = e?; let n = e.file_name().to_string_lossy().into_owned(); if n.starts_with('.') { continue; } let Ok(m) = e.path().metadata() else { v.push((n + "  (broken link)", false, 0)); continue }; if m.is_dir() || self.ext.is_empty() || self.ext.iter().any(|x| n.ends_with(x.as_str())) { v.push((n, m.is_dir(), m.len())); } } Ok((d, v)) };
        match read() { Ok((d, v)) => { g.set_label(self.msg, ""); g.set_text(self.path, &d.to_string_lossy()); self.items = v; if d.parent().is_some() { self.items.push(("..".into(), true, 0)); } self.dir = d; self.order(); } Err(e) => { g.set_label(self.msg, &format!("{}: {e}", d.display())); g.set_text(self.path, &self.dir.to_string_lossy()); } } }
    fn order(&mut self) { let (c, down) = self.sort; self.items.sort_by(|a, b| (b.0 == "..").cmp(&(a.0 == "..")).then(b.1.cmp(&a.1)).then_with(|| { let o = if c == 1 { a.2.cmp(&b.2) } else { a.0.to_lowercase().cmp(&b.0.to_lowercase()) }; if down { o.reverse() } else { o } })); }
    /// Call every frame with the events; returns the file when one is chosen. It need not exist: check that when saving or loading.
    pub fn run(&mut self, g: &mut Gui, ev: &[Ev]) -> Option<PathBuf> {
        let mut out = None; for e in ev { match e {
            Ev::Select(i, k) if *i == self.table && !self.items[*k].1 => { let n = self.items[*k].0.clone(); g.set_text(self.name, &n) }
            Ev::Open(i, k) if *i == self.table => { let (n, folder, _) = self.items[*k].clone(); let p = self.dir.join(n); if folder { self.enter(g, &p) } else { out = Some(p) } }
            Ev::Text(i, s) if *i == self.path => { let p = PathBuf::from(s); self.enter(g, &p) }
            Ev::Sort { id, col, down } if *id == self.table => { self.sort = (*col, *down); self.order(); }
            Ev::Click(i) if *i == self.ok => { let n = &g.get(self.name).text; if n.is_empty() { g.set_label(self.msg, "no file name"); } else { out = Some(self.dir.join(n)); } }
            Ev::Click(i) if *i == self.cancel => g.show(self.win, false), _ => {} } }
        let it = &self.items; g.fill_table(self.table, it.len(), |r, c, s| { let (n, folder, len) = &it[r]; if c == 0 { s.push_str(n); if *folder { s.push('/') } } else if !folder { if *len < 100_000 { write!(s, "{len:9}") } else { write!(s, "{:7.1} M", *len as f64 * 1e-6) }.unwrap() } });
        if out.is_some() { g.show(self.win, false); } out }
}
