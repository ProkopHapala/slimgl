//! Retained GUI. The tree is built once; interaction comes back as events (`for ev in gui.events()`), never as callbacks.
//!
//! Every node has an explicit [`Cache`] setting. A node that is not `Inherit` is a *unit*: it owns one buffer of primitives, and for
//! `Image` also a texture. Changing a widget rebuilds only its unit; moving or scrolling a unit rebuilds nothing.
use crate::{draw::*, field::Field, gpu::*, sys::{self, key, Event}};
use std::{collections::BTreeSet, fmt::Write, rc::Rc};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)] pub struct Id(u32);

/// How a node is stored between frames.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cache {
    /// Part of the nearest cached ancestor. Default for widgets and nested groups.
    Inherit,
    /// Own primitive buffer, redrawn from geometry each frame. Default for windows, scroll contents, canvases.
    Geom,
    /// Prerendered into an own texture and copied. For expensive or deeply nested content that changes rarely. Everything below it is in the image, except `Live` nodes.
    Image,
    /// Rebuilt at every draw, on top of enclosing images. For content that changes every frame anyway.
    Live,
}

/// Something the user did. Programmatic changes (`set_value`, ..) do not produce events.
#[derive(Clone, Debug, PartialEq)]
pub enum Ev { Click(Id), Value(Id, f64), Check(Id, bool), Text(Id, String), /** row or option clicked; in a `multi` list ask `is_selected` for the new state */ Select(Id, usize), /** table cell typed in */ Cell { id: Id, row: usize, col: usize, text: String }, /** a canvas was created or changed size: call `paint` again */ Paint(Id),
    /** entry of a menu or of [`Gui::popup`] */ Menu(Id, usize), /** right click in a list or table (the row is selected first): the place to call `popup` */ Context(Id),
    /** double click (or Enter) on a row of a list or table */ Open(Id, usize), /** header of a table clicked: the application sorts its rows */ Sort { id: Id, col: usize, down: bool }, /** Ctrl+C in a table, see `copy_rows` */ Copy(Id),
    /// Left button in a canvas, in its own coordinates (or pixels from its corner). The motion is reported until the button is released, also outside.
    Point { id: Id, at: [f64; 2], what: Press } }
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum Press { Down, Move, Up }

// One `Item` is a label, button, slider, number, checkbox or text box, depending on flags. Like GUIPanel in our C++ GUI.h.
pub const BUTTON: u32 = 1; pub const SLIDER: u32 = 2; pub const DRAG: u32 = 4; pub const TEXT: u32 = 8; pub const CHECK: u32 = 16; pub const INT: u32 = 32; pub const READONLY: u32 = 64; pub const SEP: u32 = 128; pub const PROMPT: u32 = 256;
#[derive(Clone, Debug)]
pub struct Item { pub flags: u32, pub label: String, pub value: f64, pub lo: f64, pub hi: f64, /** DRAG: change per pixel */ pub step: f64, /** decimals shown */ pub digits: usize, pub text: String, /** of the text; 0 = from the theme */ pub color: u32, /** lines entered before, of a prompt */ pub hist: Vec<String> }
impl Item { fn new(flags: u32, label: &str) -> Item { Item { flags, label: label.into(), value: 0., lo: f64::NEG_INFINITY, hi: f64::INFINITY, step: 0.01, digits: 3, text: String::new(), color: 0, hist: vec![] } } fn is(&self, f: u32) -> bool { self.flags & f != 0 }
    fn show(&self) -> String { if self.is(TEXT) { self.text.clone() } else if self.is(INT) { format!("{}", self.value) } else { format!("{:.*}", self.digits, self.value) } } }

struct Column { name: String, chars: usize, edit: bool }
#[derive(Clone)] struct Row { text: String, depth: usize, open: bool }
enum Kind {
    Group { title: String, row: bool, open: bool },
    Scroll { h: i32, fit: bool }, // its only child is the content group; `fit`: only as high as the content, at most h
    Item(Item),
    Choice { label: String, items: Vec<String>, sel: usize, /** shows only its label and keeps no selection */ menu: bool },
    List { items: Vec<Row>, /** indices of items not hidden in closed branches */ vis: Vec<usize>, sel: Vec<bool>, multi: bool, /** lines shown */ rows: usize, /** first line */ top: usize, /** `rows` follows from the free height */ fill: bool, /** items per line; more than 1 only with pictures */ cols: usize, tile: Option<Rc<Atlas>> },
    Table { cols: Vec<Column>, cells: Vec<String>, rows: usize, top: usize, n: usize, /** last row clicked */ sel: Option<usize>, more: BTreeSet<usize>, sort: Option<(usize, bool)> },
    Tabs { names: Vec<String>, sel: usize }, // one child group per tab, only the selected one is visible
    Canvas { h: i32, list: DrawList, world: Option<Box<World>> },
    Picture(Rc<Target>),
}
/// Canvas with its own coordinates: data stay on the GPU, moving and zooming change only uniforms and the axis labels.
struct World { /** left, bottom, right, top; may run backwards */ view: [f64; 4], home: [f64; 4], /** same scale in x and y */ equal: bool, axes: bool, /** axis shows powers of ten */ log: [bool; 2], data: Batch, top: Batch, field: Option<(Rc<Field>, [f64; 4])> }
struct Unit { batch: Batch, img: Option<Target>, /** primitives are out of date */ dirty: bool, /** pixels are out of date */ stale: bool, flash: u8 }
struct Node { kind: Kind, parent: Option<u32>, kids: Vec<u32>, r: [i32; 4], cache: Cache, visible: bool, unit: Option<Unit>, tip: String, /** changed by the user since the last `sync` */ touched: bool } // r = x,y relative to the parent, w,h

#[derive(Clone, Copy, PartialEq, Debug)] enum Grab { None, Move(u32, f32, f32), /** title of a docked window held, not yet pulled out */ Pull(u32, f32, f32), /** edge of docks[i] */ Edge(usize), /** canvas view moved from this mouse position */ Pan(u32, f32, f32), /** left button held in a canvas */ Point(u32), Slide(u32), Num(u32, f32, f64), Press(u32), Bar(u32), /** width of a table column: node, column, mouse x, characters */ Column(u32, usize, f32, usize), Select }
struct Edit { n: u32, cell: Option<(usize, usize)>, buf: String, cur: usize, anchor: usize, /** first visible character */ off: usize, bad: bool, /** position in the history of a prompt */ hist: usize }
/// Open drop-down or menu of node `n`: at the mouse, or below the node.
#[derive(Clone)] struct Popup { n: u32, items: Vec<String>, at: Option<[i32; 2]>, hover: Option<usize>, sel: Option<usize>, menu: bool }

/// Side of the screen a window is docked to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum Side { Left, Right, Top, Bottom }
struct Dock { n: u32, fill: i32, side: Side, /** wanted width or height; a small screen may give less */ size: i32, on: bool, /** x, y, w when floating */ float: [i32; 3] }

/// Work done by the last `draw`, for judging cache settings from evidence.
#[derive(Clone, Copy, Default, Debug, PartialEq)] pub struct Stats { /** units whose primitives were rebuilt */ pub rebuilt: u32, /** images rendered again */ pub images: u32, pub draws: u32, pub prims: u32 }

#[derive(Clone, Debug)]
pub struct Theme { pub bg: u32, pub title: u32, pub text: u32, pub item: u32, pub bar: u32, pub field: u32, pub on: u32, pub line: u32, pub hover: u32, pub error: u32 }
impl Default for Theme { fn default() -> Self { Theme { bg: 0xFF30343A, title: 0xFF46505E, text: 0xFFE8E8E8, item: 0xFF3E444D, bar: 0xFF3D7A56, field: 0xFF22252A, on: 0xFF4C7FB8, line: 0xFF5A626E, hover: 0xFFB0C4DE, error: 0xFF8A2A2A } } }

/// Row height, character width, padding (px).
const ROW: i32 = 18; const C: i32 = CH as i32; const PAD: i32 = 3; const LINE: i32 = 16; const BAR: i32 = 8; const DOCK_MIN: i32 = 60;

pub struct Gui { gl: Rc<Gl>, pub d2: Draw2, nodes: Vec<Node>, roots: Vec<u32>, events: Vec<Ev>, relayout: bool, redraw: bool, /** the last press of a button was on the GUI */ mine: bool, grab: Grab, hover: Option<u32>, popup: Option<Popup>, /** list or table that gets the arrow keys */ focus: Option<u32>, edit: Option<Edit>, mouse: [f32; 2], /** pixels */ screen: [i32; 2], /** the same in layout units, rounded up */ size: [i32; 2], scale: f32, mods: u16, docks: Vec<Dock>, free: [i32; 4], edge: Option<usize>, /** height of canvases with h = 0 in the window being laid out */ fill: i32, tip: Option<u32>, scratch: DrawList, over: DrawList, pub stats: Stats, pub theme: Theme,
    /// Outline units by cache mode (green Geom, blue Image, red Live; yellow = just rebuilt) and show counters.
    pub debug: bool }

impl Gui {
    pub fn new(gl: &Rc<Gl>) -> Gui { let (_, w, h) = gl.current_fbo(); Gui { gl: gl.clone(), d2: Draw2::new(gl), nodes: vec![], roots: vec![], events: vec![], relayout: false, redraw: true, mine: false, grab: Grab::None, hover: None, popup: None, focus: None, edit: None, mouse: [-1.; 2], screen: [w, h], size: [w, h], scale: 1., mods: 0, docks: vec![], free: [0, 0, w, h], edge: None, fill: 200, tip: None, scratch: DrawList::new(), over: DrawList::new(), stats: Stats::default(), theme: Theme::default(), debug: false } }
    /// Size of everything in the GUI, for high-DPI screens: 1.5 makes a row 27 px high. Sizes and positions given to the GUI, and those a canvas
    /// is painted with, are in units of `scale` pixels. The mouse, `rect` and `free_rect` are in real pixels.
    #[track_caller] pub fn set_scale(&mut self, s: f32) { assert!((0.5..=4.).contains(&s), "gui: scale {s} is not in 0.5..4"); if s == self.scale { return; } self.scale = s; self.fit_screen(); self.relayout = true; for n in &mut self.nodes { if let Some(u) = &mut n.unit { u.dirty = true; u.stale = true; } } }
    pub fn scale(&self) -> f32 { self.scale }
    /// Layout units to whole pixels.
    fn px(&self, x: i32) -> i32 { if self.scale == 1. { x } else { (x as f32 * self.scale).round() as i32 } }
    fn px_rect(&self, r: [i32; 4]) -> [i32; 4] { let (a, b) = (self.px(r[0]), self.px(r[1])); [a, b, self.px(r[0] + r[2]) - a, self.px(r[1] + r[3]) - b] }
    /// Pixel position of a node: rounded step by step from the window down, so it does not depend on which nodes are cached.
    fn px_origin(&self, mut n: u32) -> [i32; 2] { let mut o = [0; 2]; loop { let a = &self.nodes[n as usize]; o[0] += self.px(a.r[0]); o[1] += self.px(a.r[1]); match a.parent { Some(p) => n = p, None => return o } } }
    /// Pixel size of a node. Docked windows end exactly where the next one starts.
    fn px_size(&self, n: u32) -> [i32; 2] { let r = self.nodes[n as usize].r; if self.is_docked(Id(n)) { let q = self.px_rect(r); [q[2], q[3]] } else { [self.px(r[2]), self.px(r[3])] } }
    /// Convert overlay primitives, given in layout units on the screen and belonging to node `n`, to pixels.
    fn overlay_px(&self, d: &mut DrawList, from: usize, n: u32) { let (a, b) = (self.origin(n), self.px_origin(n)); d.place(from, a.map(|x| x as f32), self.scale, b.map(|x| x as f32)); }
    pub fn font(&self) -> &Rc<Tex> { &self.d2.font }

    // ---- building the tree
    fn push(&mut self, parent: Option<Id>, kind: Kind, cache: Cache) -> Id {
        let parent = parent.map(|p| self.inner(p)); let id = self.nodes.len() as u32; if let Some(Id(p)) = parent { assert!(matches!(self.nodes[p as usize].kind, Kind::Group { .. }), "gui: the parent of a new node must be a window, group, row, tab page or scroll content"); self.nodes[p as usize].kids.push(id); self.mark_dirty(Id(p)); } else { self.roots.push(id); }
        self.nodes.push(Node { kind, parent: parent.map(|p| p.0), kids: vec![], r: [0; 4], cache, visible: true, unit: None, tip: String::new(), touched: false }); self.relayout = true; Id(id)
    }
    /// Untitled group inside a scroll area or tab bar.
    fn stack(&mut self, p: u32, cache: Cache, visible: bool) -> Id { let id = self.nodes.len() as u32; self.nodes[p as usize].kids.push(id); self.nodes.push(Node { kind: Kind::Group { title: String::new(), row: false, open: true }, parent: Some(p), kids: vec![], r: [0; 4], cache, visible, unit: None, tip: String::new(), touched: false }); Id(id) }
    /// Top-level movable panel at x, y of width `w`. The height follows from the content.
    pub fn window(&mut self, title: &str, x: i32, y: i32, w: i32) -> Id { let id = self.push(None, Kind::Group { title: title.into(), row: false, open: true }, Cache::Geom); self.node(id).r = [x, y, w, 0]; id }
    /// Nested collapsible section; without a title just a vertical stack.
    pub fn group(&mut self, p: Id, title: &str) -> Id { self.push(Some(p), Kind::Group { title: title.into(), row: false, open: true }, Cache::Inherit) }
    /// Children side by side, equal widths.
    pub fn row(&mut self, p: Id) -> Id { self.push(Some(p), Kind::Group { title: String::new(), row: true, open: true }, Cache::Inherit) }
    /// Scrollable area of height `h`; returns the group to put the content into. Scrolling only moves that group.
    pub fn scroll(&mut self, p: Id, h: i32) -> Id { let s = self.push(Some(p), Kind::Scroll { h, fit: false }, Cache::Inherit); self.stack(s.0, Cache::Geom, true) }
    /// Tab bar; returns it and one group per tab to put the content into. Clicking gives `Ev::Select`.
    #[track_caller] pub fn tabs(&mut self, p: Id, names: &[&str]) -> (Id, Vec<Id>) { assert!(!names.is_empty(), "gui: tab bar without tabs"); let t = self.push(Some(p), Kind::Tabs { names: names.iter().map(|s| s.to_string()).collect(), sel: 0 }, Cache::Inherit); let pages = (0..names.len()).map(|i| self.stack(t.0, Cache::Inherit, i == 0)).collect(); (t, pages) }
    /// Attach a window to a side of the screen, `size` pixels wide (left, right) or high (top, bottom). Windows docked earlier lie further out.
    /// The user can drag the edge, collapse it, pull it out by the title, and put it back with the button in the title. Content that is too high scrolls.
    #[track_caller] pub fn dock(&mut self, id: Id, side: Side, size: i32) {
        assert!(self.node(id).parent.is_none(), "gui: only windows can be docked"); assert!(size >= DOCK_MIN, "gui: docked size {size} is below {DOCK_MIN} px"); let n = id.0;
        if let Some(d) = self.docks.iter_mut().find(|d| d.n == n) { d.side = side; d.size = size; self.set_docked(id, true); return; }
        let s = self.nodes.len() as u32; let kids = std::mem::replace(&mut self.nodes[n as usize].kids, vec![s]); for &k in &kids { self.nodes[k as usize].parent = Some(s + 1); } // the content moves into a scroll area
        let new = |kind, parent, kids, cache| Node { kind, parent: Some(parent), kids, r: [0; 4], cache, visible: true, unit: None, tip: String::new(), touched: false };
        self.nodes.push(new(Kind::Scroll { h: ROW, fit: true }, n, vec![s + 1], Cache::Inherit)); self.nodes.push(new(Kind::Group { title: String::new(), row: false, open: true }, s, kids, Cache::Geom));
        let r = self.nodes[n as usize].r; self.docks.push(Dock { n, fill: 200, side, size, on: false, float: [r[0], r[1], r[2]] }); self.set_docked(id, true);
    }
    fn dock_of(&self, n: u32) -> Option<usize> { self.docks.iter().position(|d| d.n == n) }
    /// Put a window that was docked before back to its side, or let it float.
    #[track_caller] pub fn set_docked(&mut self, id: Id, on: bool) { let i = self.dock_of(id.0).unwrap_or_else(|| panic!("gui: {id:?} has no side, call dock() first")); let r = self.node(id).r; let d = &mut self.docks[i]; if d.on == on { self.relayout = true; return; } if on { d.float = [r[0], r[1], r[2]]; } let f = d.float; d.on = on; if !on { let q = &mut self.node(id).r; q[0] = f[0]; q[1] = f[1]; } self.edge = None; self.raise(id.0); self.mark_dirty(id); self.relayout = true; }
    pub fn is_docked(&self, id: Id) -> bool { self.dock_of(id.0).is_some_and(|i| self.docks[i].on) }
    /// Rectangle x, y, w, h left free by the docked windows, at least 1x1: the place for the 3D view.
    pub fn free_rect(&mut self) -> [i32; 4] { self.layout_all(); let [x, y, w, h] = self.px_rect(self.free); [x, y, w.min(self.screen[0] - x).max(1), h.min(self.screen[1] - y).max(1)] }
    /// Where the children of a window really are: inside its scroll area if it can be docked.
    fn inner(&self, id: Id) -> Id { if self.dock_of(id.0).is_some() { Id(self.nodes[self.nodes[id.0 as usize].kids[0] as usize].kids[0]) } else { id } }
    /// Bring a window to the front; docked ones stay below floating ones.
    fn raise(&mut self, n: u32) { self.roots.retain(|&r| r != n); self.roots.push(n); let docks = &self.docks; self.roots.sort_by_key(|&r| !docks.iter().any(|d| d.n == r && d.on)); }
    pub fn item(&mut self, p: Id, i: Item) -> Id { self.push(Some(p), Kind::Item(i), Cache::Inherit) }
    pub fn label(&mut self, p: Id, s: &str) -> Id { self.item(p, Item::new(0, s)) }
    /// Label in a colour, e.g. for warnings. Change it later with `edit_item(id, |i| i.color = ..)`.
    pub fn colored(&mut self, p: Id, s: &str, color: u32) -> Id { self.item(p, Item { color, ..Item::new(0, s) }) }
    /// Thin horizontal line between widgets.
    pub fn separator(&mut self, p: Id) -> Id { self.item(p, Item::new(SEP, "")) }
    /// Progress bar, 0..1, moved with `set_value`: a slider the user cannot change.
    pub fn progress(&mut self, p: Id, s: &str) -> Id { self.item(p, Item { hi: 1., lo: 0., digits: 2, ..Item::new(SLIDER | READONLY, s) }) }
    /// Text shown while the mouse is over the node (`\n` starts a new line). Works for groups and tables too; empty removes it.
    pub fn tip(&mut self, id: Id, s: &str) -> Id { self.node(id).tip = s.into(); id }
    pub fn button(&mut self, p: Id, s: &str) -> Id { self.item(p, Item::new(BUTTON, s)) }
    pub fn check(&mut self, p: Id, s: &str, on: bool) -> Id { self.item(p, Item { value: on as i32 as f64, ..Item::new(CHECK, s) }) }
    /// Drag the bar, or double-click / right-click to type a number.
    #[track_caller] pub fn slider(&mut self, p: Id, s: &str, v: f64, lo: f64, hi: f64) -> Id { assert!(lo < hi && (lo..=hi).contains(&v), "slider {s:?}: value {v} not in {lo}..{hi}"); self.item(p, Item { value: v, lo, hi, ..Item::new(SLIDER, s) }) }
    #[track_caller] pub fn int_slider(&mut self, p: Id, s: &str, v: i64, lo: i64, hi: i64) -> Id { let id = self.slider(p, s, v as f64, lo as f64, hi as f64); self.edit_item(id, |i| i.flags |= INT); id }
    /// Unbounded number changed by dragging, `step` per pixel, or by typing.
    pub fn number(&mut self, p: Id, s: &str, v: f64, step: f64) -> Id { self.item(p, Item { value: v, step, ..Item::new(DRAG, s) }) }
    pub fn text(&mut self, p: Id, s: &str, v: &str) -> Id { self.item(p, Item { text: v.into(), ..Item::new(TEXT, s) }) }
    #[track_caller] pub fn choice(&mut self, p: Id, s: &str, items: &[&str], sel: usize) -> Id { assert!(sel < items.len(), "choice {s:?}: selected {sel} of {}", items.len()); self.push(Some(p), Kind::Choice { label: s.into(), items: items.iter().map(|s| s.to_string()).collect(), sel, menu: false }, Cache::Inherit) }
    /// Button that opens a menu; gives `Ev::Menu`. Several in a `row` make a menu bar. An entry "-" is a line.
    pub fn menu(&mut self, p: Id, s: &str, items: &[&str]) -> Id { self.push(Some(p), Kind::Choice { label: s.into(), items: items.iter().map(|s| s.to_string()).collect(), sel: 0, menu: true }, Cache::Inherit) }
    /// Open a menu at the mouse; the answer is `Ev::Menu(id, entry)`. `id` may be any node, e.g. the list that sent `Ev::Context`.
    pub fn popup(&mut self, id: Id, items: &[&str]) { self.cancel(); self.popup = Some(Popup { n: id.0, items: items.iter().map(|s| s.to_string()).collect(), at: Some(self.mouse.map(|x| x as i32)), hover: None, sel: None, menu: true }); self.redraw = true; }
    /// Line for commands: Enter sends `Ev::Text` and clears it, up and down bring back earlier lines.
    pub fn prompt(&mut self, p: Id, s: &str) -> Id { self.item(p, Item::new(TEXT | PROMPT, s)) }
    /// List showing `rows` lines (0 = as many as fit in a docked window); `multi` toggles rows independently (check list). Also a tree (`set_tree`) and a log (`push_line`). Arrow keys work after a click.
    pub fn list(&mut self, p: Id, items: &[&str], rows: usize, multi: bool) -> Id { let id = self.push(Some(p), Kind::List { items: vec![], vis: vec![], sel: vec![], multi, rows: rows.max(1), top: 0, fill: rows == 0, cols: 1, tile: None }, Cache::Inherit); self.set_items(id, items); id }
    /// List shown as pictures with the text below, as many in a line as fit; `rows` = 0 fills the window. Events and selection as for `list`. Call `draw_tiles` every frame.
    pub fn tiles(&mut self, p: Id, items: &[&str], t: &Rc<Atlas>, rows: usize, multi: bool) -> Id { let k = Kind::List { items: vec![], vis: vec![], sel: vec![], multi, rows: rows.max(1), top: 0, fill: rows == 0, cols: 1, tile: Some(t.clone()) }; let id = self.push(Some(p), k, Cache::Geom); self.set_items(id, items); id }
    /// Items on screen now.
    pub fn tiles_shown(&mut self, id: Id) -> std::ops::Range<usize> { self.layout_all(); let Kind::List { vis, rows, top, cols, .. } = &self.node(id).kind else { panic!("gui: {id:?} is not a list") }; let n = vis.len(); (top * cols).min(n)..((top + rows) * cols).min(n) }
    /// Draw the pictures that are on screen and not in the atlas yet. `draw(i, r)` draws item `i` into the rectangle `r` of the bound target, e.g. with `cam.viewport(r)`. Before `Window::begin`.
    pub fn draw_tiles(&mut self, id: Id, draw: impl FnMut(usize, [i32; 4])) { let r = self.tiles_shown(id); if !self.shown(id.0) { return; } let Kind::List { tile: Some(t), .. } = &self.node(id).kind else { panic!("gui: {id:?} has no tiles") }; if t.clone().update(r, draw) > 0 { self.redraw_in(id); } }
    /// Replace all items; the selection is cleared.
    pub fn set_items(&mut self, id: Id, new: &[&str]) { self.set_rows(id, new.iter().map(|s| (0, *s))) }
    /// Items with their depth, each followed by its children. Branches that were closed stay closed if their text and depth are unchanged.
    pub fn set_tree(&mut self, id: Id, new: &[(usize, &str)]) { for (i, w) in new.windows(2).enumerate() { assert!(w[1].0 <= w[0].0 + 1, "gui: tree item {} {:?} has depth {}, its predecessor {}", i + 1, w[1].1, w[1].0, w[0].0); } self.set_rows(id, new.iter().copied()) }
    fn set_rows<'a>(&mut self, id: Id, new: impl Iterator<Item = (usize, &'a str)>) { let Kind::List { items, sel, .. } = &mut self.node(id).kind else { panic!("gui: {id:?} is not a list") }; let shut: std::collections::HashSet<(usize, String)> = items.drain(..).filter(|r| !r.open).map(|r| (r.depth, r.text)).collect(); items.extend(new.map(|(depth, s)| Row { text: s.into(), depth, open: shut.is_empty() || !shut.contains(&(depth, s.to_string())) })); sel.clear(); sel.resize(items.len(), false); self.unfold(id.0); }
    /// Recompute the visible items after opening, closing or replacing.
    fn unfold(&mut self, n: u32) { let Kind::List { items, vis, rows, top, cols, .. } = &mut self.nodes[n as usize].kind else { unreachable!() }; vis.clear(); let mut shut = usize::MAX; for (i, r) in items.iter().enumerate() { if r.depth > shut { continue; } shut = if r.open { usize::MAX } else { r.depth }; vis.push(i); } *top = (*top).min(vis.len().div_ceil(*cols).saturating_sub(*rows)); self.mark_dirty(Id(n)); }
    /// Append a line, dropping the oldest beyond `max`. Follows the end unless the user has scrolled up.
    pub fn push_line(&mut self, id: Id, s: &str, max: usize) { let Kind::List { items, vis, sel, rows, top, .. } = &mut self.node(id).kind else { panic!("gui: {id:?} is not a list") }; let end = *top + *rows >= vis.len(); for l in s.split('\n') { items.push(Row { text: l.into(), depth: 0, open: true }); sel.push(false); } let k = items.len().saturating_sub(max); items.drain(..k); sel.drain(..k); *vis = (0..items.len()).collect(); *top = if end { vis.len().saturating_sub(*rows) } else { top.saturating_sub(k) }; self.mark_dirty(id); }
    /// Table with columns (name, width in characters, editable). Fill it with [`Gui::fill_table`]. Drag a column border to resize; a click on a header gives `Ev::Sort`; ctrl and shift select several rows.
    pub fn table(&mut self, p: Id, cols: &[(&str, usize, bool)], rows: usize) -> Id { self.push(Some(p), Kind::Table { cols: cols.iter().map(|c| Column { name: c.0.into(), chars: c.1, edit: c.2 }).collect(), cells: vec![String::new(); cols.len() * rows], rows, top: 0, n: 0, sel: None, more: BTreeSet::new(), sort: None }, Cache::Inherit) }
    /// Free drawing area (plots, 2D editors). Fill it with [`Gui::paint`].
    pub fn canvas(&mut self, p: Id, h: i32) -> Id { self.push(Some(p), Kind::Canvas { h, list: DrawList::new(), world: None }, Cache::Geom) }
    /// Canvas for a drawing in its own coordinates: diagrams, maps, 2D editors. `view` = left, bottom, right, top (bottom > top if y points down). Record the
    /// drawing with [`Gui::draw_in`]. The right or middle button moves it, the wheel zooms at the mouse, a double click goes back to `view`. `h` = 0 in a docked window: fill the free height.
    pub fn space(&mut self, p: Id, h: i32, view: [f64; 4]) -> Id { let w = World { view, home: view, equal: true, axes: false, log: [false; 2], data: Batch::new(&self.gl), top: Batch::new(&self.gl), field: None }; let id = self.canvas(p, h); let Kind::Canvas { world, .. } = &mut self.node(id).kind else { unreachable!() }; *world = Some(Box::new(w)); self.set_view(id, view); id }
    /// The same with axes, grid and cursor values; x and y are scaled separately. The wheel over the labels of an axis zooms only that axis.
    pub fn plot(&mut self, p: Id, h: i32, view: [f64; 4]) -> Id { let id = self.space(p, h, view); let w = self.world(id); w.axes = true; w.equal = false; id }
    #[track_caller] fn world(&mut self, id: Id) -> &mut World { match &mut self.node(id).kind { Kind::Canvas { world: Some(w), .. } => w, _ => panic!("gui: {id:?} is not a plot or space") } }
    /// The data have the logarithm (base 10) of the real values on these axes (x, y): label them with the values.
    pub fn log_axes(&mut self, id: Id, x: bool, y: bool) { self.world(id).log = [x, y]; self.mark_dirty(id); }
    /// Record the drawing in the coordinates of a plot or space. Line widths, dots and notes are in pixels, everything else is scaled.
    pub fn draw_in(&mut self, id: Id, f: impl FnOnce(&mut DrawList)) { let mut d = std::mem::take(&mut self.scratch); d.clear(); f(&mut d); self.world(id).data.set(&d); self.scratch = d; self.redraw_in(id); }
    /// Show a field below the drawing, its corners at x0, y0, x1, y1. After changing the field call this again or `redraw_in`.
    pub fn set_field(&mut self, id: Id, f: Option<(&Rc<Field>, [f64; 4])>) { self.world(id).field = f.map(|(f, r)| (f.clone(), r)); self.redraw_in(id); }
    /// The drawing or field changed on the GPU, the axes did not.
    pub fn redraw_in(&mut self, id: Id) { if let Some(u) = &mut self.node(id).unit { u.stale = true; } self.stale_above(id.0); self.redraw = true; }
    /// Visible range left, bottom, right, top; also where a double click returns to.
    #[track_caller] pub fn set_view(&mut self, id: Id, v: [f64; 4]) { assert!(v.iter().all(|x| x.is_finite()) && v[0] != v[2] && v[1] != v[3], "gui: empty view {v:?}"); let w = self.world(id); if w.home != v || w.view != v { w.view = v; w.home = v; self.mark_dirty(id); } }
    pub fn view(&self, id: Id) -> [f64; 4] { let Kind::Canvas { world: Some(w), .. } = &self.nodes[id.0 as usize].kind else { panic!("gui: {id:?} is not a plot or space") }; self.seen(id.0, w) }
    /// Shows an offscreen image 1:1, e.g. a 3D view or a thumbnail. After rendering into it again call `mark_dirty`.
    pub fn picture(&mut self, p: Id, t: Rc<Target>) -> Id { self.push(Some(p), Kind::Picture(t), Cache::Geom) }
    /// The explicit cache flag of a node.
    pub fn cache(&mut self, id: Id, c: Cache) -> Id { assert!(c != Cache::Inherit || (self.node(id).parent.is_some() && !self.needs_unit(id.0)), "gui: windows, scroll contents, canvases and pictures cannot be Cache::Inherit"); self.mark_dirty(id); self.node(id).cache = c; self.node(id).unit = None; self.mark_dirty(id); self.relayout = true; id } // both the old and the new owner of its primitives
    fn needs_unit(&self, n: u32) -> bool { let a = &self.nodes[n as usize]; matches!(a.kind, Kind::Canvas { .. } | Kind::Picture(_) | Kind::List { tile: Some(_), .. }) || a.parent.is_none_or(|p| matches!(self.nodes[p as usize].kind, Kind::Scroll { .. })) }

    // ---- reading and changing nodes
    pub fn children(&self, id: Id) -> Vec<Id> { self.nodes[self.inner(id).0 as usize].kids.iter().map(|&k| Id(k)).collect() }
    fn node(&mut self, id: Id) -> &mut Node { &mut self.nodes[id.0 as usize] }
    /// Change any property of an item (label, range, digits, flags).
    pub fn edit_item(&mut self, id: Id, f: impl FnOnce(&mut Item)) { match &mut self.node(id).kind { Kind::Item(i) => f(i), _ => panic!("gui: {id:?} is not an item") } self.mark_dirty(id); }
    pub fn get(&self, id: Id) -> &Item { match &self.nodes[id.0 as usize].kind { Kind::Item(i) => i, _ => panic!("gui: {id:?} is not an item") } }
    pub fn value(&self, id: Id) -> f64 { self.get(id).value }
    pub fn checked(&self, id: Id) -> bool { self.get(id).value != 0. }
    /// Selected option, row of a table, or first selected row of a list.
    pub fn selected(&self, id: Id) -> Option<usize> { match &self.nodes[id.0 as usize].kind { Kind::Choice { sel, .. } | Kind::Tabs { sel, .. } => Some(*sel), Kind::Table { sel, .. } => *sel, Kind::List { sel, .. } => sel.iter().position(|&x| x), _ => panic!("gui: {id:?} has no selection") } }
    pub fn is_selected(&self, id: Id, i: usize) -> bool { match &self.nodes[id.0 as usize].kind { Kind::List { sel, .. } => sel[i], Kind::Table { more, .. } => more.contains(&i), _ => self.selected(id) == Some(i) } }
    /// All selected rows of a table or list, ascending.
    pub fn selection(&self, id: Id) -> Vec<usize> { match &self.nodes[id.0 as usize].kind { Kind::List { sel, .. } => (0..sel.len()).filter(|&i| sel[i]).collect(), Kind::Table { more, .. } => more.iter().copied().collect(), _ => panic!("gui: {id:?} is not a list or table") } }
    /// Put the selected rows of a table on the clipboard, columns separated by tabs; `cell` as in `fill_table`.
    pub fn copy_rows(&self, id: Id, mut cell: impl FnMut(usize, usize, &mut String)) { let Kind::Table { cols, more, .. } = &self.nodes[id.0 as usize].kind else { panic!("gui: {id:?} is not a table") }; let mut s = String::new(); for &r in more { for c in 0..cols.len() { if c > 0 { s.push('\t'); } cell(r, c, &mut s); } s.push('\n'); } sys::set_clipboard(&s); }
    /// Has the user changed it since the last `sync`?
    pub fn is_changed(&self, id: Id) -> bool { self.nodes[id.0 as usize].touched }
    /// As if the user had changed it: the next `sync` passes the value of the widget to the variable.
    pub fn set_changed(&mut self, id: Id) { self.node(id).touched = true; }
    /// Tie a widget to a variable: a change by the user goes into `v` (returns true), otherwise the widget shows `v`. Call it every frame for as many
    /// parameters as you like; nothing is rebuilt unless a shown value changes. For f64, f32, i32, usize, bool, String; usize also for `choice`.
    pub fn sync<T: Val>(&mut self, id: Id, v: &mut T) -> bool { let t = std::mem::take(&mut self.node(id).touched); if t { *v = T::get(self, id); } else { v.put(self, id); } t }
    /// Set the number. Rebuilds only if the displayed value changes, so it may be called every frame.
    pub fn set_value(&mut self, id: Id, v: f64) { let i = self.get(id); if i.value == v { return; } let same = !i.is(SLIDER | CHECK) && Item { value: v, ..i.clone() }.show() == i.show(); let Kind::Item(i) = &mut self.node(id).kind else { unreachable!() }; i.value = v; if !same { self.mark_dirty(id); } }
    pub fn set_label(&mut self, id: Id, s: &str) { if self.get(id).label != s { self.edit_item(id, |i| { i.label.clear(); i.label.push_str(s) }); } }
    pub fn set_text(&mut self, id: Id, s: &str) { if self.get(id).text != s { self.edit_item(id, |i| i.text = s.into()); } }
    /// Select a table or list row and scroll it into view.
    pub fn select(&mut self, id: Id, i: usize) { if matches!(self.node(id).kind, Kind::Tabs { .. }) { return self.open_tab(id.0, i); } match &mut self.node(id).kind { Kind::Choice { sel, items, .. } => { assert!(i < items.len(), "gui: select {i} of {}", items.len()); *sel = i } Kind::List { .. } => return self.pick(id.0, i, false), Kind::Table { sel, n, rows, top, more, .. } => { assert!(i < *n, "gui: select row {i} of {n}"); *sel = Some(i); more.clear(); more.insert(i); *top = show_row(*top, *rows, i) } _ => panic!("gui: {id:?} has no selection") } self.mark_dirty(id); }
    /// Select item `i` of a list, opening the branches above it and scrolling to it.
    fn pick(&mut self, n: u32, i: usize, toggle: bool) { let Kind::List { items, sel, multi, .. } = &mut self.nodes[n as usize].kind else { unreachable!() }; assert!(i < items.len(), "gui: select {i} of {}", items.len()); let on = !toggle || !*multi || !sel[i]; if !*multi { sel.fill(false); } sel[i] = on; let mut d = items[i].depth; let mut opened = false; for r in items[..i].iter_mut().rev() { if r.depth < d { d = r.depth; opened |= !r.open; r.open = true; } }
        if opened { self.unfold(n); } let Kind::List { vis, rows, top, cols, .. } = &mut self.nodes[n as usize].kind else { unreachable!() }; *top = show_row(*top, *rows, vis.binary_search(&i).unwrap() / *cols); self.mark_dirty(Id(n)); }
    fn open_tab(&mut self, n: u32, i: usize) { let Kind::Tabs { names, sel } = &mut self.nodes[n as usize].kind else { unreachable!() }; assert!(i < names.len(), "gui: select tab {i} of {}", names.len()); *sel = i; for k in 0..self.nodes[n as usize].kids.len() { let c = self.nodes[n as usize].kids[k]; self.nodes[c as usize].visible = k == i; } self.mark_dirty(Id(n)); self.relayout = true; }
    pub fn show(&mut self, id: Id, on: bool) { if self.node(id).visible != on { self.node(id).visible = on; self.relayout = true; self.owner_dirty(id.0); } }
    pub fn set_open(&mut self, id: Id, on: bool) { match &mut self.node(id).kind { Kind::Group { open, .. } => *open = on, _ => panic!("gui: {id:?} is not a group") } self.mark_dirty(id); self.relayout = true; }
    pub fn move_to(&mut self, id: Id, x: i32, y: i32) { assert!(self.node(id).parent.is_none(), "gui: only windows can be moved"); if let Some(i) = self.dock_of(id.0) { self.docks[i].float[0] = x; self.docks[i].float[1] = y; if self.docks[i].on { return; } } let n = self.node(id); n.r[0] = x; n.r[1] = y; self.redraw = true; }
    /// Rectangle x, y, w, h on the screen in pixels.
    pub fn rect(&mut self, id: Id) -> [i32; 4] { self.layout_all(); let (o, s) = (self.px_origin(id.0), self.px_size(id.0)); [o[0], o[1], s[0], s[1]] }
    /// Give a table its data: `cell(row, col, out)` is called only for the visible rows, so call this every frame and a table of any
    /// length costs the same. Rebuilds only if a visible cell changed.
    pub fn fill_table(&mut self, id: Id, nrow: usize, mut cell: impl FnMut(usize, usize, &mut String)) {
        let mut buf = String::new(); let mut changed = false; let Kind::Table { cols, cells, rows, top, n, sel, more, .. } = &mut self.node(id).kind else { panic!("gui: {id:?} is not a table") };
        if *n != nrow { *n = nrow; changed = true; if sel.is_some_and(|s| s >= nrow) { *sel = None; } more.split_off(&nrow); } let t = (*top).min(nrow.saturating_sub(*rows)); changed |= t != *top; *top = t; let nc = cols.len();
        for r in 0..*rows { for c in 0..nc { buf.clear(); if t + r < nrow { cell(t + r, c, &mut buf); } if cells[r * nc + c] != buf { cells[r * nc + c].clone_from(&buf); changed = true; } } }
        if changed { self.mark_dirty(id); }
    }
    /// Redraw a canvas: the closure gets an empty list and the size in pixels.
    pub fn paint(&mut self, id: Id, f: impl FnOnce(&mut DrawList, f32, f32)) { self.layout_all(); let [_, _, w, h] = self.node(id).r; let Kind::Canvas { list, .. } = &mut self.node(id).kind else { panic!("gui: {id:?} is not a canvas") }; list.clear(); f(list, w as f32, h as f32); self.mark_dirty(id); }

    /// The content of a node changed. Marks its unit, and every enclosing image, for update.
    pub fn mark_dirty(&mut self, id: Id) { let mut n = id.0; while self.nodes[n as usize].cache == Cache::Inherit { n = self.nodes[n as usize].parent.unwrap(); } if let Some(u) = &mut self.nodes[n as usize].unit { u.dirty = true; u.stale = true; } self.stale_above(n); self.redraw = true; }
    /// The set of nodes drawn around `n` changed (shown, hidden).
    fn owner_dirty(&mut self, n: u32) { self.mark_dirty(Id(n)); if let Some(p) = self.nodes[n as usize].parent { self.mark_dirty(Id(p)); } }
    fn stale_above(&mut self, mut n: u32) { while self.nodes[n as usize].cache != Cache::Live { let Some(p) = self.nodes[n as usize].parent else { return }; if let Some(u) = &mut self.nodes[p as usize].unit { u.stale = true; } n = p; } } // a Live node is not part of the images around it
    /// False if nothing changed since the last `draw`: the application may then sleep in `Window::pump(true)`.
    pub fn needs_redraw(&self) -> bool { !self.events.is_empty() || self.redraw || self.relayout || self.debug || self.nodes.iter().any(|n| n.visible && n.cache == Cache::Live) }
    pub fn events(&mut self) -> Vec<Ev> { self.layout_all(); std::mem::take(&mut self.events) }

    // ---- drawings with their own coordinates
    /// Part of the canvas used by the drawing: x0, y0, x1, y1 from its corner. The rest is for axis labels.
    fn inner_rect(&self, n: u32, w: &World) -> [i32; 4] { let r = self.nodes[n as usize].r; if w.axes { [8 * C, 4, (r[2] - 6).max(8 * C + 1), (r[3] - LINE - 2).max(5)] } else { [0, 0, r[2].max(1), r[3].max(1)] } }
    /// The view really shown: with `equal` the shorter side is extended.
    fn seen(&self, n: u32, w: &World) -> [f64; 4] { let mut v = w.view; if w.equal { let q = self.inner_rect(n, w); let (pw, ph) = ((q[2] - q[0]) as f64, (q[3] - q[1]) as f64); let s = ((v[2] - v[0]).abs() / pw).max((v[3] - v[1]).abs() / ph); for (k, p) in [(0, pw), (1, ph)] { let (c, d) = ((v[k] + v[k + 2]) * 0.5, s * p * 0.5 * (v[k + 2] - v[k]).signum()); v[k] = c - d; v[k + 2] = c + d; } } v }
    /// Coordinates of a point on the screen (layout units).
    fn in_canvas(&self, n: u32, x: f32, y: f32) -> [f64; 2] { let o = self.origin(n); let (x, y) = (x as f64 - o[0] as f64, y as f64 - o[1] as f64); let Kind::Canvas { world, .. } = &self.nodes[n as usize].kind else { unreachable!() }; let Some(w) = world else { return [x, y] }; let q = self.inner_rect(n, w).map(|x| x as f64); let v = self.seen(n, w); [v[0] + (x - q[0]) / (q[2] - q[0]) * (v[2] - v[0]), v[3] + (y - q[1]) / (q[3] - q[1]) * (v[1] - v[3])] }
    fn move_view(&mut self, n: u32, f: impl Fn(usize, f64) -> f64) { let Kind::Canvas { world: Some(w), .. } = &self.nodes[n as usize].kind else { unreachable!() }; let v = self.seen(n, w); let v: [f64; 4] = std::array::from_fn(|k| f(k & 1, v[k])); let ok = |a: f64, b: f64| (b - a).abs() > 1e-12 * a.abs().max(b.abs()) && (b - a).is_finite(); if ok(v[0], v[2]) && ok(v[1], v[3]) { self.world(Id(n)).view = v; self.mark_dirty(Id(n)); } } // stops where f64 has no more digits
    /// Pixels of the drawing area on the target, for a canvas whose corner is at `o`.
    fn inner_px(&self, n: u32, w: &World, o: [i32; 2]) -> [f32; 4] { let q = self.inner_rect(n, w); let s = self.px_size(n); [o[0] + self.px(q[0]), o[1] + self.px(q[1]), o[0] + self.px(q[2]).min(s[0]), o[1] + self.px(q[3]).min(s[1])].map(|x| x as f32) }
    fn axes(&self, n: u32, w: &World, d: &mut DrawList) {
        let q = self.inner_rect(n, w); let v = self.seen(n, w); let t = &self.theme; let [x0, y0, x1, y1] = q.map(|x| x as f32); d.rect(x0, y0, x1 - x0, y1 - y0, t.bg);
        for k in 0..2 { let (a, b) = (v[k], v[k + 2]); let len = if k == 0 { x1 - x0 } else { y1 - y0 }; let (first, step, num) = ticks(a, b, (len / if k == 0 { 80. } else { 34. }).max(2.) as usize, w.log[k]);
            for i in 0..num { let z = (first + i as f64) * step; let u = ((z - a) / (b - a)) as f32 * len; let s = tick_text(z, step, w.log[k]); let l = s.len() as f32 * CH;
                if k == 0 { let x = (x0 + u).round(); d.rect(x, y0, 1., y1 - y0, t.item); d.text((x - l * 0.5).round().min(self.nodes[n as usize].r[2] as f32 - l), y1 + 1., CH, t.hover, &s); } else { let y = (y1 - u).round(); d.rect(x0, y, x1 - x0, 1., t.item); d.text(x0 - l - 4., (y - CH).max(0.), CH, t.hover, &s); } } }
        d.frame(x0, y0, x1 - x0, y1 - y0, 1., t.line);
    }

    // ---- layout: stacks of rows, sizes in pixels, no constraint solver
    fn layout_all(&mut self) {
        if !self.relayout { return; } self.relayout = false; self.redraw = true; self.layout_docks();
        for i in 0..self.roots.len() { let n = self.roots[i]; if self.dock_of(n).is_none() { let w = self.nodes[n as usize].r[2]; self.layout(n, w); } }
        for n in 0..self.nodes.len() { let [_, _, w, h] = self.nodes[n].r; let c = self.nodes[n].cache; if c == Cache::Inherit { self.nodes[n].unit = None; continue; }
            let [w, h] = if w > 0 && h > 0 { self.px_size(n as u32) } else { [0, 0] }; let mut u = self.nodes[n].unit.take().unwrap_or_else(|| Unit { batch: Batch::new(&self.gl), img: None, dirty: true, stale: true, flash: 0 });
            if c == Cache::Image && w > 0 && h > 0 { if u.img.as_ref().is_none_or(|t| (t.w, t.h) != (w, h)) { u.img = Some(Target::new(&self.gl, w, h, false)); u.stale = true; } } else { u.img = None; } self.nodes[n].unit = Some(u); }
    }
    /// Docked windows take strips from the screen in order; what remains is `free`.
    fn layout_docks(&mut self) {
        let mut f = [0, 0, self.size[0], self.size[1]];
        for i in 0..self.docks.len() { let Dock { n, side, size, on, float, fill } = self.docks[i]; let k = n as usize; if !self.nodes[k].visible { continue; }
            let lr = matches!(side, Side::Left | Side::Right); let s = if self.open(n) { size.min(f[if lr { 2 } else { 3 }] - 2 * ROW).max(ROW) } else { ROW };
            let r = if !on { [float[0], float[1], float[2], self.size[1] - PAD] } else { match side { Side::Left => [f[0], f[1], s, f[3]], Side::Right => [f[0] + f[2] - s, f[1], s, f[3]], Side::Top => [f[0], f[1], f[2], s], Side::Bottom => [f[0], f[1] + f[3] - s, f[2], s] } };
            let sc = self.nodes[k].kids[0] as usize; if let Kind::Scroll { h, .. } = &mut self.nodes[sc].kind { *h = (r[3] - ROW - 2 * PAD).max(ROW); }
            if !on { self.layout(n, r[2]); continue; }
            match side { Side::Left => { f[0] += s; f[2] -= s } Side::Right => f[2] -= s, Side::Top => { f[1] += s; f[3] -= s } Side::Bottom => f[3] -= s }
            self.fill = fill; self.arrange(n, r[2]); let sc = self.nodes[k].kids[0]; let spare = (r[3] - ROW - 2 * PAD).max(ROW) - self.nodes[self.nodes[sc as usize].kids[0] as usize].r[3]; if spare != 0 && self.open(n) && self.has_fill(n) { self.fill = (fill + spare).max(4 * ROW); self.docks[i].fill = self.fill; self.arrange(n, r[2]); } self.fill = 200; self.set_size(n, r[2], r[3]); self.nodes[k].r = r; }
        self.free = [f[0], f[1], f[2].max(1), f[3].max(1)];
    }
    fn has_fill(&self, n: u32) -> bool { let a = &self.nodes[n as usize]; a.visible && (matches!(a.kind, Kind::Canvas { h: 0, .. } | Kind::List { fill: true, .. }) || a.kids.iter().any(|&k| self.has_fill(k))) }
    // A unit is rebuilt only if something in it moved or changed size; a moved unit only makes the images around it stale.
    fn set_size(&mut self, n: u32, w: i32, h: i32) { let a = &mut self.nodes[n as usize]; if (a.r[2], a.r[3]) != (w, h) { a.r[2] = w; a.r[3] = h; if matches!(a.kind, Kind::Canvas { .. }) { self.events.push(Ev::Paint(Id(n))); } self.mark_dirty(Id(n)); } }
    fn set_pos(&mut self, n: u32, x: i32, y: i32) { let a = &mut self.nodes[n as usize]; if (a.r[0], a.r[1]) != (x, y) { a.r[0] = x; a.r[1] = y; if a.cache == Cache::Inherit { self.mark_dirty(Id(n)) } else { self.stale_above(n) } } }
    fn layout(&mut self, n: u32, w: i32) -> i32 { let h = self.arrange(n, w); self.set_size(n, w, h); h }
    /// Place the children of `n` for width `w`; returns the height.
    fn arrange(&mut self, n: u32, w: i32) -> i32 {
        let k = n as usize; let kids = std::mem::take(&mut self.nodes[k].kids); let vis: Vec<u32> = kids.iter().copied().filter(|&c| self.nodes[c as usize].visible).collect();
        let (sc, free) = (self.scale, self.fill.max(4 * ROW)); if let Kind::List { vis, rows, top, cols, fill, tile, .. } = &mut self.nodes[k].kind { let [cw, lh] = cell(tile, sc); let c = if tile.is_some() { ((w - BAR) / cw).max(1) as usize } else { 1 }; let r = if *fill { ((free - 2) / lh).max(1) as usize } else { *rows }; if (c, r) != (*cols, *rows) { let first = *top * *cols; (*cols, *rows) = (c, r); *top = (first / c).min(vis.len().div_ceil(c).saturating_sub(r)); self.mark_dirty(Id(n)); } }
        let h = match &self.nodes[k].kind {
            Kind::Group { title, row, open } => { let (row, open, root) = (*row, *open, self.nodes[k].parent.is_none()); let t = if title.is_empty() { 0 } else { ROW }; let pad = if t > 0 || root { PAD } else { 0 };
                if !open { t } else if row { let m = vis.len() as i32; let mut h = 0; for (i, &c) in vis.iter().enumerate() { let i = i as i32; let (a, b) = (i * (w + PAD) / m, (i + 1) * (w + PAD) / m - PAD); let hc = self.layout(c, b - a); self.set_pos(c, a, 0); h = h.max(hc); } h }
                else { let mut y = t + pad; for &c in &vis { let hc = self.layout(c, w - 2 * pad); self.set_pos(c, pad, y); y += hc + 2; } (y - 2 + pad).max(t) } }
            Kind::Scroll { h, fit } => { let (max, fit, c) = (*h, *fit, kids[0]); let old = self.nodes[c as usize].r; let room = |bar: bool| if bar { w - BAR - 2 } else { w };
                let bar = old[3] > max; let mut hc = self.layout(c, room(bar)); if (hc > max) != bar { hc = self.layout(c, room(!bar)); } // the bar takes space only when needed; starting from the last state avoids a needless rebuild
                let h = if fit { hc.min(max) } else { max }; self.set_pos(c, 0, old[1].clamp((h - hc).min(0), 0)); if self.nodes[c as usize].r != old { self.mark_dirty(Id(n)); } h }
            Kind::Tabs { sel, .. } => { let c = kids[*sel]; let hc = self.layout(c, w); self.set_pos(c, 0, ROW + PAD); ROW + PAD + hc }
            Kind::Item(i) if i.is(SEP) => 5, Kind::Item(_) | Kind::Choice { .. } => ROW, Kind::List { fill: true, .. } => self.fill.max(4 * ROW), Kind::List { rows, tile, .. } => *rows as i32 * cell(tile, self.scale)[1] + 2, Kind::Table { rows, .. } => (*rows as i32 + 1) * LINE + 2, Kind::Canvas { h: 0, .. } => self.fill.max(4 * ROW), Kind::Canvas { h, .. } => *h, Kind::Picture(t) => (t.h as f32 / self.scale).ceil() as i32 };
        self.nodes[k].kids = kids; h
    }
    fn origin(&self, mut n: u32) -> [i32; 2] { let mut o = [0; 2]; loop { let a = &self.nodes[n as usize]; o[0] += a.r[0]; o[1] += a.r[1]; match a.parent { Some(p) => n = p, None => return o } } }
    fn open(&self, n: u32) -> bool { !matches!(self.nodes[n as usize].kind, Kind::Group { open: false, .. }) }

    // ---- drawing
    /// Primitives of node `n` and its `Inherit` descendants, in pixels, at pixel `o` relative to the unit.
    fn emit(&self, n: u32, o: [i32; 2], d: &mut DrawList) {
        let (x, y, from) = (0, 0, d.prims.len()); let a = &self.nodes[n as usize]; let t = &self.theme; let [_, _, w, h] = a.r; let (fx, fy, fw, fh) = (x as f32, y as f32, w as f32, h as f32); let ed = self.edit.as_ref().filter(|e| e.n == n); let tx = |i: i32| (x + i) as f32; let chars = |px: i32| (px / C).max(0) as usize;
        match &a.kind {
            Kind::Group { title, open, .. } => { if !title.is_empty() || a.cache != Cache::Inherit { let e = self.is_docked(Id(n)) as i32 as f32; d.rect(fx, fy, fw + e, fh + e, t.bg); } if !title.is_empty() { d.rect(fx, fy, fw, ROW as f32, t.title); d.text(tx(4), fy + 1., CH, t.text, if *open { "-" } else { "+" }); let dock = self.dock_of(n); d.text_max(tx(4 + 2 * C), fy + 1., CH, t.text, title, chars(w - if dock.is_some() { 6 } else { 4 } * C)); if a.parent.is_some() && *open { d.frame(fx, fy, fw, fh, 1., t.title); }
                if let Some(q) = dock.map(|i| &self.docks[i]) { if q.on { d.frame(fx, fy, fw, fh, 1., t.title); } if w > 6 * C { let (bx, by) = (tx(w - 15), fy + 4.); d.frame(bx, by, 10., 10., 1., t.text); if !q.on { let [u, v, p, r] = match q.side { Side::Left => [0., 0., 4., 10.], Side::Right => [6., 0., 4., 10.], Side::Top => [0., 0., 10., 4.], Side::Bottom => [0., 6., 10., 4.] }; d.rect(bx + u, by + v, p, r, t.text); } } } } } // button: float, or go back to the side shown
            Kind::Scroll { fit, .. } => { let c = &self.nodes[a.kids[0] as usize].r; if !fit { d.rect(fx, fy, fw, fh, t.field); } if c[3] > h { let (bh, by) = thumb(h, c[3], -c[1], h); d.rect(tx(w - BAR), fy + by as f32, BAR as f32, bh as f32, t.line); } }
            Kind::Item(i) => { let dy = fy + 1.; let nl = i.label.chars().count() as i32; let tc = if i.color != 0 { i.color } else { t.text };
                if i.is(SEP) { d.rect(fx, fy + 2., fw, 1., t.line); }
                else if i.is(BUTTON) { d.round(fx, fy, fw, fh, 4., t.title); d.text_max((x + (w - nl * C).max(0) / 2) as f32, dy, CH, tc, &i.label, chars(w)); }
                else if i.is(CHECK) { let on = i.value != 0.; d.rect(tx(2), fy + 3., 12., 12., t.field); d.frame(tx(2), fy + 3., 12., 12., 1., t.line); if on { d.rect(tx(5), fy + 6., 6., 6., t.hover); } d.text_max(tx(18), dy, CH, tc, &i.label, chars(w - 18)); }
                else if i.is(SLIDER | DRAG | TEXT) {
                    let f0 = if i.is(TEXT) && nl > 0 { (nl + 1) * C + 2 } else { 0 }; d.rect(tx(f0), fy, (w - f0) as f32, fh, if ed.is_some_and(|e| e.bad) { t.error } else if i.is(TEXT) || ed.is_some() { t.field } else { t.item });
                    if i.is(SLIDER) && ed.is_none() { d.rect(fx, fy, (((i.value - i.lo) / (i.hi - i.lo)) as f32 * fw).clamp(0., fw).round(), fh, t.bar); }
                    let s = ed.map_or_else(|| i.show(), |e| e.visible(self.edit_x(e)[2]).into()); let ns = s.chars().count() as i32; let col = if i.is(READONLY) { t.hover } else { t.text };
                    if i.is(TEXT) { d.text_max(tx(2), dy, CH, tc, &i.label, nl as usize); d.text_max(tx(f0 + 3), dy, CH, col, &s, chars(w - f0 - 4)); } else { d.text_max(tx(w - 3 - ns * C), dy, CH, col, &s, ns as usize); d.text_max(tx(3), dy, CH, tc, &i.label, chars(w - 6 - (ns + 1) * C)); } }
                else { d.text_max(tx(2), dy, CH, tc, &i.label, chars(w - 2)); } }
            Kind::Tabs { names, sel } => { let m = names.len() as i32; for (i, s) in names.iter().enumerate() { let (a, b) = (i as i32 * w / m, (i as i32 + 1) * w / m - 1); let on = i == *sel; d.rect(tx(a), fy, (b - a) as f32, fh.min(ROW as f32), if on { t.title } else { t.field }); let ns = s.chars().count() as i32; d.text_max(tx(a + (b - a - ns * C).max(0) / 2), fy + 1., CH, if on { t.text } else { t.hover }, s, chars(b - a)); } d.rect(fx, fy + ROW as f32, fw, 1., t.title); }
            Kind::Choice { label, menu: true, .. } => { d.rect(fx, fy, fw, fh, t.item); d.text_max(tx(4), fy + 1., CH, t.text, label, chars(w - 4)); }
            Kind::Choice { label, items, sel, .. } => { let nl = label.chars().count() as i32; let f0 = if nl > 0 { (nl + 1) * C + 2 } else { 0 }; d.text(tx(2), fy + 1., CH, t.text, label); d.rect(tx(f0), fy, (w - f0) as f32, fh, t.item); d.text_max(tx(f0 + 3), fy + 1., CH, t.text, &items[*sel], chars(w - f0 - 3 - 2 * C)); d.text(tx(w - C - 3), fy + 1., CH, t.hover, "v"); }
            Kind::List { items, vis, sel, rows, top, cols, tile: Some(a), .. } => { d.rect(fx, fy, fw, fh, t.field); let [cw, lh] = cell(&Some(a.clone()), self.scale); for (k, &i) in vis.iter().enumerate().skip(top * cols).take(rows * cols) { let (cx, cy) = (tx((k % cols) as i32 * cw), fy + 1. + ((k / cols - top) as i32 * lh) as f32); if sel[i] { d.rect(cx + 1., cy, cw as f32 - 2., lh as f32 - 2., t.on); } let m = chars(cw - 4); let l = (items[i].text.chars().count().min(m) as i32 * C) as f32; d.text_max(cx + ((cw as f32 - l) * 0.5).floor(), cy + (lh - LINE) as f32 - 1., CH, t.text, &items[i].text, m); }
                let all = vis.len().div_ceil(*cols); if all > *rows { let (bh, by) = thumb(*rows as i32, all as i32, *top as i32, h); d.rect(tx(w - BAR), fy + by as f32, BAR as f32, bh as f32, t.line); } }
            Kind::List { items, vis, sel, rows, top, .. } => { d.rect(fx, fy, fw, fh, t.field); let bar = vis.len() > *rows; let tree = items.iter().any(|r| r.depth > 0); for r in 0..*rows { if top + r >= vis.len() { break; } let i = vis[top + r]; let yy = fy + 1. + (r as i32 * LINE) as f32; if sel[i] { d.rect(fx, yy, fw, LINE as f32, t.on); } let x0 = 3 + if tree { (items[i].depth as i32 * 2 + 2) * C } else { 0 }; if tree && branch(items, i) { d.text(tx(x0 - 2 * C), yy, CH, t.hover, if items[i].open { "-" } else { "+" }); } d.text_max(tx(x0), yy, CH, t.text, &items[i].text, chars(w - x0 - if bar { BAR } else { 0 })); } if bar { let (bh, by) = thumb(*rows as i32, vis.len() as i32, *top as i32, h); d.rect(tx(w - BAR), fy + by as f32, BAR as f32, bh as f32, t.line); } }
            Kind::Table { cols, cells, rows, top, n: nr, more, sort, .. } => { d.rect(fx, fy, fw, fh, t.field); d.rect(fx, fy, fw, LINE as f32, t.title); let nc = cols.len(); let mut cx = 3;
                for s in more.range(*top..top + rows) { { d.rect(fx, fy + ((s - top + 1) as i32 * LINE) as f32, fw, LINE as f32, t.on); } }
                for (c, k) in cols.iter().enumerate() { let m = k.chars.min(chars(w - cx)); d.text_max(tx(cx), fy, CH, t.text, &k.name, m); if let Some((_, down)) = sort.filter(|s| s.0 == c) { d.text_max(tx(cx + (m as i32 - 1).max(0) * C), fy, CH, t.hover, if down { "v" } else { "^" }, m); }
                    for r in 0..*rows { let yy = fy + ((r as i32 + 1) * LINE) as f32; let e = ed.filter(|e| e.cell == Some((top + r, c))); if let Some(e) = e { d.rect(tx(cx - 1), yy, (m as i32 * C) as f32, LINE as f32, if e.bad { t.error } else { t.bg }); } d.text_max(tx(cx), yy, CH, t.text, e.map_or(cells[r * nc + c].as_str(), |e| e.visible(k.chars)), m); }
                    cx += (k.chars as i32 + 1) * C; if c + 1 < nc && cx < w { d.rect(tx(cx - 5), fy, 1., fh, t.line); } }
                if nr > rows { let (bh, by) = thumb(*rows as i32, *nr as i32, *top as i32, h - LINE); d.rect(tx(w - BAR), fy + (LINE + by) as f32, BAR as f32, bh as f32, t.line); } }
            Kind::Canvas { list, world, .. } => { d.rect(fx, fy, fw, fh, t.field); assert!(o == [0, 0], "canvas is always its own unit"); match world { None => d.prims.extend_from_slice(&list.prims), Some(w) => if w.axes { self.axes(n, w, d) } } }
            Kind::Picture(_) => {}
        }
        d.place(from, [0.; 2], self.scale, o.map(|x| x as f32));
        if self.open(n) { for &c in &a.kids { let b = &self.nodes[c as usize]; if b.visible && b.cache == Cache::Inherit { self.emit(c, [o[0] + self.px(b.r[0]), o[1] + self.px(b.r[1])], d); } } }
    }
    /// Bring unit buffers and images up to date, innermost first.
    fn refresh(&mut self, n: u32) {
        let k = n as usize; if !self.nodes[k].visible { return; } if self.open(n) { for i in 0..self.nodes[k].kids.len() { let c = self.nodes[k].kids[i]; self.refresh(c); } }
        let live = self.nodes[k].cache == Cache::Live; let Some(u) = &self.nodes[k].unit else { return };
        if u.dirty || live { let mut d = std::mem::take(&mut self.scratch); d.clear(); self.emit(n, [0; 2], &mut d); let u = self.nodes[k].unit.as_mut().unwrap(); u.batch.set(&d); u.dirty = false; u.flash = 12; if let Kind::Canvas { list, world: Some(w), .. } = &mut self.nodes[k].kind { d.clear(); d.prims.extend_from_slice(&list.prims); d.place(0, [0.; 2], self.scale, [0.; 2]); w.top.set(&d); } self.scratch = d; self.stats.rebuilt += 1; }
        let u = self.nodes[k].unit.as_mut().unwrap(); if !u.stale { return; } u.stale = false; let Some(img) = &u.img else { return }; let old = self.gl.current_fbo(); let (w, h) = (img.w as f32, img.h as f32); img.bind(); self.gl.clear(0xFF000000); // opaque: alpha stays 1, so the copy needs no blending
        self.compose(n, [0; 2], [0., 0., w, h], Pass::IntoImage, true); self.gl.bind_fbo(old.0, old.1, old.2); self.stats.images += 1;
    }
    /// Draw unit `n` and the units below it at pixel `o`.
    fn compose(&mut self, n: u32, o: [i32; 2], mut clip: [f32; 4], pass: Pass, is_image_root: bool) {
        let a = &self.nodes[n as usize]; if !a.visible { return; } let f = [o[0] as f32, o[1] as f32]; let mut next = pass;
        if a.unit.is_some() || matches!(a.kind, Kind::Scroll { .. }) { let wh = self.px_size(n); let r = [f[0], f[1], f[0] + wh[0] as f32, f[1] + wh[1] as f32]; clip = [clip[0].max(r[0]), clip[1].max(r[1]), clip[2].min(r[2]), clip[3].min(r[3])]; if clip[0] >= clip[2] || clip[1] >= clip[3] { return; } }
        if let Some(u) = &a.unit { let live = a.cache == Cache::Live;
            if pass == Pass::IntoImage && live { return; }
            if pass != Pass::LiveOnly || live { self.stats.draws += 1; next = if pass == Pass::LiveOnly { Pass::Screen } else { pass };
                match (&u.img, &a.kind) { (Some(t), _) if !is_image_root => { self.d2.image(&t.color, f, clip, true); if pass == Pass::IntoImage { return; } next = Pass::LiveOnly; } (_, Kind::Picture(t)) => self.d2.image(&t.color, f, clip, true), _ => { self.stats.prims += u.batch.len() as u32; self.d2.draw(&u.batch, f, clip);
                        if let Kind::List { vis, rows, top, cols, tile: Some(t), .. } = &a.kind { let [cw, lh] = cell(&Some(t.clone()), self.scale); for (k, &i) in vis.iter().enumerate().skip(top * cols).take(rows * cols) { if let Some(r) = t.find(i) { let at = [(k % cols) as i32 * cw + 3, (k / cols - top) as i32 * lh + 3].map(|x| self.px(x)); self.stats.draws += 1; self.d2.part(&t.target.color, r, [f[0] + at[0] as f32, f[1] + at[1] as f32], clip); } } }
                        if let Kind::Canvas { world: Some(w), .. } = &a.kind { let q = self.inner_px(n, w, o); let v = self.seen(n, w); let s = [((q[2] - q[0]) as f64 / (v[2] - v[0])), ((q[3] - q[1]) as f64 / (v[1] - v[3]))]; let c = [clip[0].max(q[0]), clip[1].max(q[1]), clip[2].min(q[2]), clip[3].min(q[3])]; self.stats.prims += (w.data.len() + w.top.len()) as u32; self.stats.draws += 2;
                            if let Some((g, r)) = &w.field { g.draw([(q[0] as f64 + (r[0] - v[0]) * s[0]) as f32, (q[1] as f64 + (r[1] - v[3]) * s[1]) as f32, ((r[2] - r[0]) * s[0]) as f32, ((r[3] - r[1]) * s[1]) as f32], c); }
                            self.d2.draw_scaled(&w.data, [v[0] as f32, v[3] as f32], s.map(|x| x as f32), self.scale, [q[0], q[1]], c); self.d2.draw(&w.top, f, clip); } } } } }
        if self.open(n) { for i in 0..self.nodes[n as usize].kids.len() { let c = self.nodes[n as usize].kids[i]; let r = self.nodes[c as usize].r; self.compose(c, [o[0] + self.px(r[0]), o[1] + self.px(r[1])], clip, next, false); } }
    }
    fn fit_screen(&mut self) { self.size = self.screen.map(|x| (x as f32 / self.scale).ceil() as i32); }
    fn resize(&mut self, w: i32, h: i32) { if self.screen != [w, h] { self.screen = [w, h]; self.fit_screen(); self.redraw = true; self.relayout |= !self.docks.is_empty(); } }
    /// Update what changed and draw everything into the bound target.
    pub fn draw(&mut self) {
        let (_, w, h) = self.gl.current_fbo(); self.resize(w, h); self.layout_all(); self.stats = Stats::default(); self.redraw = false;
        for i in 0..self.roots.len() { let n = self.roots[i]; self.refresh(n); }
        for i in 0..self.roots.len() { let n = self.roots[i]; let r = self.nodes[n as usize].r; self.compose(n, [self.px(r[0]), self.px(r[1])], NO_CLIP, Pass::Screen, false); }
        let mut d = std::mem::take(&mut self.over); d.clear(); self.overlay(&mut d); if self.debug { self.debug_overlay(&mut d); } if !d.prims.is_empty() { self.d2.once(&d); } self.over = d;
    }
    /// Hover, text cursor and open drop-down: cheap things that change often, kept out of all caches.
    fn overlay(&self, d: &mut DrawList) {
        let t = &self.theme; if let Some(i) = self.edge { let [x, y, w, h] = self.edge_rect(i).map(|x| x as f32); d.rect(x + 1., y + 1., w - 2., h - 2., t.hover); self.overlay_px(d, 0, self.docks[i].n); }
        if let (Some(n), Grab::None | Grab::Press(_)) = (self.hover, self.grab) { if self.shown(n) { let o = self.origin(n); let r = self.nodes[n as usize].r; let k = d.prims.len(); d.frame(o[0] as f32, o[1] as f32, r[2] as f32, r[3] as f32, 1., t.hover); self.overlay_px(d, k, n); } }
        if let Some(n) = self.at(self.mouse[0], self.mouse[1]).filter(|_| self.popup.is_none()) { if let Kind::Canvas { world: Some(w), .. } = &self.nodes[n as usize].kind { let q = self.inner_rect(n, w); let o = self.origin(n); if w.axes && inside(q, self.mouse[0] as i32 - o[0], self.mouse[1] as i32 - o[1]) { let v = self.seen(n, w); let p = self.in_canvas(n, self.mouse[0], self.mouse[1]); let f = |k: usize| tick_text(p[k], ((v[k + 2] - v[k]) / 500.).abs(), w.log[k]); let s = format!("{}, {}", f(0), f(1)); let k = d.prims.len(); let l = s.len() as f32 * CH + 6.; let (x, y) = ((o[0] + q[2]) as f32 - l - 2., (o[1] + q[1] + 2) as f32); d.rect(x, y, l, LINE as f32, 0xC0000000); d.text(x + 3., y, CH, t.text, &s); self.overlay_px(d, k, n); } } }
        if let Some(e) = &self.edit { let k = d.prims.len(); let [x, y, m] = self.edit_x(e); let see = |i: usize| i.clamp(e.off, e.off + m as usize) - e.off; let (a, b) = (see(e.cur.min(e.anchor)), see(e.cur.max(e.anchor))); if b > a { d.rect((x + a as i32 * C) as f32, y as f32, ((b - a) as i32 * C) as f32, LINE as f32, 0x604C7FB8); } d.rect((x + see(e.cur) as i32 * C) as f32 - 1., y as f32, 2., LINE as f32, t.hover); self.overlay_px(d, k, e.n); }
        if let (Some(n), Grab::None, None, None) = (self.tip.filter(|&n| self.shown(n)), self.grab, &self.popup, &self.edit) { let k = d.prims.len(); let a = &self.nodes[n as usize]; let o = self.origin(n); let m = a.tip.lines().map(|l| l.chars().count()).max().unwrap_or(0) as i32; let (w, h) = (m * C + 8, a.tip.lines().count() as i32 * LINE + 4); // below the node, or above it at the bottom of the screen
            let y = if o[1] + a.r[3] + 2 + h <= self.size[1] { o[1] + a.r[3] + 2 } else { (o[1] - h - 2).max(0) }; let x = (o[0] + 8).min(self.size[0] - w).max(0); d.rect((x - 1) as f32, (y - 1) as f32, (w + 2) as f32, (h + 2) as f32, t.line); d.rect(x as f32, y as f32, w as f32, h as f32, t.field); for (i, l) in a.tip.lines().enumerate() { d.text((x + 4) as f32, (y + 2 + i as i32 * LINE) as f32, CH, t.text, l); } self.overlay_px(d, k, n); }
        if let Some(p) = &self.popup { let k = d.prims.len(); let [x, y, w, h] = self.popup_rect(p); d.rect((x - 1) as f32, (y - 1) as f32, (w + 2) as f32, (h + 2) as f32, t.hover); d.rect(x as f32, y as f32, w as f32, h as f32, t.item);
            for (i, s) in p.items.iter().enumerate() { let yy = (y + i as i32 * ROW) as f32; if s == "-" { d.rect(x as f32, yy + 8., w as f32, 1., t.line); continue; } if Some(i) == p.hover { d.rect(x as f32, yy, w as f32, ROW as f32, t.on); } d.text_max((x + 3) as f32, yy + 1., CH, if Some(i) == p.sel { t.hover } else { t.text }, s, ((w - 3) / C) as usize); } self.overlay_px(d, k, p.n); }
    }
    fn debug_overlay(&mut self, d: &mut DrawList) {
        for n in 0..self.nodes.len() { let (o, s) = (self.px_origin(n as u32), self.px_size(n as u32)); let shown = self.shown(n as u32); let a = &mut self.nodes[n]; let c = match a.cache { Cache::Inherit => continue, Cache::Geom => 0xFF40E060, Cache::Image => 0xFF50A0FF, Cache::Live => 0xFFFF5040 }; let Some(u) = &mut a.unit else { continue }; if !shown { continue; }
            d.frame(o[0] as f32, o[1] as f32, s[0] as f32, s[1] as f32, 2., if u.flash > 0 { 0xFFFFE040 } else { c }); u.flash = u.flash.saturating_sub(1); }
        let k = d.prims.len(); let mut s = String::new(); let q = self.stats; write!(s, "rebuilt {} images {} draws {} prims {}", q.rebuilt, q.images, q.draws, q.prims).unwrap(); let y = self.size[1] as f32 - 18.; d.rect(0., y, s.len() as f32 * CH + 8., 18., 0xC0000000); d.text(4., y + 1., CH, 0xFFFFFFFF, &s); d.place(k, [0.; 2], self.scale, [0.; 2]);
    }
    fn shown(&self, mut n: u32) -> bool { if !self.nodes[n as usize].visible { return false; } while let Some(p) = self.nodes[n as usize].parent { if !self.open(p) || !self.nodes[p as usize].visible { return false; } n = p; } true }

    // ---- input
    fn hit(&self, n: u32, o: [i32; 2], x: i32, y: i32) -> Option<u32> { let a = &self.nodes[n as usize]; if !a.visible || x < o[0] || y < o[1] || x >= o[0] + a.r[2] || y >= o[1] + a.r[3] { return None; } if self.open(n) { for &c in a.kids.iter().rev() { let r = self.nodes[c as usize].r; if let Some(h) = self.hit(c, [o[0] + r[0], o[1] + r[1]], x, y) { return Some(h); } } } Some(n) }
    /// Deepest node under a pixel.
    fn at(&self, x: f32, y: f32) -> Option<u32> { self.roots.iter().rev().find_map(|&n| { let r = self.nodes[n as usize].r; self.hit(n, [r[0], r[1]], x as i32, y as i32) }) }
    /// Strip to grab for resizing a docked window, half inside and half outside.
    fn edge_rect(&self, i: usize) -> [i32; 4] { let d = &self.docks[i]; let [x, y, w, h] = self.nodes[d.n as usize].r; match d.side { Side::Left => [x + w - 3, y, 6, h], Side::Right => [x - 3, y, 6, h], Side::Top => [x, y + h - 3, w, 6], Side::Bottom => [x, y - 3, w, 6] } }
    fn edge_at(&self, x: f32, y: f32) -> Option<usize> { let (x, y) = (x as i32, y as i32); if self.roots.iter().any(|&n| { let r = self.nodes[n as usize].r; !self.is_docked(Id(n)) && self.hit(n, [r[0], r[1]], x, y).is_some() }) { return None; } // under a floating window
        (0..self.docks.len()).find(|&i| { let d = &self.docks[i]; let r = self.edge_rect(i); d.on && self.open(d.n) && self.nodes[d.n as usize].visible && (r[0]..r[0] + r[2]).contains(&x) && (r[1]..r[1] + r[3]).contains(&y) }) }
    fn drag_edge(&mut self, i: usize, x: f32, y: f32) { let d = &self.docks[i]; let [a, b, w, h] = self.nodes[d.n as usize].r; let (x, y) = (x as i32, y as i32); let (s, max) = match d.side { Side::Left => (x - a, w + self.free[2]), Side::Right => (a + w - x, w + self.free[2]), Side::Top => (y - b, h + self.free[3]), Side::Bottom => (b + h - y, h + self.free[3]) }; let s = s.min(max - 2 * ROW).max(DOCK_MIN); if s != d.size { self.docks[i].size = s; self.relayout = true; } }
    /// Is this pixel over the GUI?
    pub fn covers(&self, x: f32, y: f32) -> bool { let (x, y) = (x / self.scale, y / self.scale); self.popup.is_some() || self.at(x, y).is_some() || self.edge_at(x, y).is_some() }
    fn popup_rect(&self, p: &Popup) -> [i32; 4] { let h = p.items.len() as i32 * ROW; let m = p.items.iter().map(|s| s.chars().count()).max().unwrap_or(0) as i32 * C + 8;
        let (x, w, below, above) = match (p.at, &self.nodes[p.n as usize].kind) { (Some(q), _) => (q[0], m, q[1], q[1]), (None, Kind::Choice { label, menu, .. }) => { let o = self.origin(p.n); let w = self.nodes[p.n as usize].r[2]; let nl = label.chars().count() as i32; let f0 = if nl > 0 && !*menu { (nl + 1) * C + 2 } else { 0 }; (o[0] + f0, if *menu { m.max(w) } else { w - f0 }, o[1] + ROW, o[1]) } _ => unreachable!() };
        [x.min(self.size[0] - w).max(0), if below + h > self.size[1] && above >= h { above - h } else { below }, w, h] }
    /// Screen x of the first character of the edited text, y, and the number of characters that fit.
    fn edit_x(&self, e: &Edit) -> [i32; 3] { let o = self.origin(e.n); let r = self.nodes[e.n as usize].r; match (&self.nodes[e.n as usize].kind, e.cell) {
        (Kind::Item(i), _) if i.is(TEXT) => { let nl = i.label.chars().count() as i32; let f0 = if nl > 0 { (nl + 1) * C + 2 } else { 0 }; [o[0] + f0 + 3, o[1] + 1, (r[2] - f0 - 4) / C] }
        (Kind::Item(_), _) => { let m = (r[2] - 6) / C; [o[0] + r[2] - 3 - (e.buf.len() as i32).min(m) * C, o[1] + 1, m] }
        (Kind::Table { cols, top, .. }, Some((row, col))) => { let cx: i32 = 3 + cols[..col].iter().map(|c| (c.chars as i32 + 1) * C).sum::<i32>(); [o[0] + cx, o[1] + (row as i32 - *top as i32 + 1) * LINE, cols[col].chars as i32] }
        _ => unreachable!("text editing on a node without text") } }
    fn begin_edit(&mut self, n: u32, cell: Option<(usize, usize)>) { let buf: String = match (&self.nodes[n as usize].kind, cell) { (Kind::Item(i), _) => i.show(), (Kind::Table { cells, cols, top, .. }, Some((r, c))) => cells[(r - top) * cols.len() + c].clone(), _ => unreachable!() }; let buf: String = buf.chars().map(|c| if c.is_ascii() { c } else { '?' }).collect(); self.edit = Some(Edit { n, cell, cur: buf.len(), anchor: 0, off: 0, buf, bad: false, hist: usize::MAX }); self.touch(); }
    /// Finish typing. An unreadable or out-of-range number stays open and turns red; it is never silently replaced.
    fn commit(&mut self) -> bool {
        let Some(mut e) = self.edit.take() else { return true }; let id = Id(e.n); self.mark_dirty(id);
        let ev = match &mut self.nodes[e.n as usize].kind { Kind::Item(i) if i.is(PROMPT) => return true, // a command runs only with Enter
            Kind::Item(i) if i.is(TEXT) => { if i.text == e.buf { return true; } i.text.clone_from(&e.buf); Ev::Text(id, e.buf) }
            Kind::Item(i) => match e.buf.trim().parse::<f64>() { Ok(v) if v.is_finite() && v >= i.lo && v <= i.hi && (!i.is(INT) || v.fract() == 0.) => { if v == i.value { return true; } i.value = v; Ev::Value(id, v) } _ => { e.bad = true; self.edit = Some(e); return false; } },
            Kind::Table { .. } => { let (row, col) = e.cell.unwrap(); Ev::Cell { id, row, col, text: e.buf } } _ => unreachable!() };
        self.nodes[id.0 as usize].touched = true; self.events.push(ev); true
    }
    fn cancel(&mut self) { if let Some(e) = self.edit.take() { self.mark_dirty(Id(e.n)); } }
    fn change(&mut self, n: u32, v: f64) { let Kind::Item(i) = &mut self.nodes[n as usize].kind else { unreachable!() }; let v = if i.is(INT) { v.round() } else { v }.clamp(i.lo, i.hi); if v != i.value { i.value = v; self.nodes[n as usize].touched = true; self.events.push(Ev::Value(Id(n), v)); self.mark_dirty(Id(n)); } } // the mouse may leave the slider: its range is the limit
    fn slide(&mut self, n: u32, x: f32) { let o = self.origin(n)[0] as f32; let w = self.nodes[n as usize].r[2] as f32; let Kind::Item(i) = &self.nodes[n as usize].kind else { unreachable!() }; let v = i.lo + (i.hi - i.lo) * ((x - o) / w).clamp(0., 1.) as f64; self.change(n, v); }
    fn scroll_by(&mut self, n: u32, d: i32) { match &mut self.nodes[n as usize].kind { Kind::List { top, vis, rows, cols, .. } => { let t = (*top as i32 + d).clamp(0, vis.len().div_ceil(*cols).saturating_sub(*rows) as i32) as usize; if t == *top { return; } *top = t; } Kind::Table { top, n: nr, rows, .. } => { let t = (*top as i32 + d).clamp(0, nr.saturating_sub(*rows) as i32) as usize; if t == *top { return; } *top = t; }
        Kind::Scroll { .. } => { let h = self.nodes[n as usize].r[3]; let c = self.nodes[n as usize].kids[0]; let r = &mut self.nodes[c as usize].r; let y = (r[1] - d * ROW).clamp((h - r[3]).min(0), 0); if y == r[1] { return; } r[1] = y; self.stale_above(c); } _ => return } self.mark_dirty(Id(n)); }
    fn drag_bar(&mut self, n: u32, y: f32) { let y = y as i32 - self.origin(n)[1]; let [_, _, _, h] = self.nodes[n as usize].r; let (cur, want) = match &self.nodes[n as usize].kind { Kind::List { vis, rows, top, cols, .. } => (*top as i32, (y as i64 * vis.len().div_ceil(*cols) as i64 / h as i64) as i32 - *rows as i32 / 2), Kind::Table { n: nr, rows, top, .. } => (*top as i32, ((y - LINE) as i64 * *nr as i64 / (h - LINE) as i64) as i32 - *rows as i32 / 2), Kind::Scroll { .. } => { let c = &self.nodes[self.nodes[n as usize].kids[0] as usize].r; (-c[1] / ROW, (y * c[3] / h - h / 2) / ROW) } _ => return }; self.scroll_by(n, want - cur); }

    /// Offer an event to the GUI. Returns true if it was used; then the application should ignore it.
    pub fn handle(&mut self, e: &Event) -> bool {
        self.layout_all(); let k = self.scale; // from here on in layout units
        match e {
            Event::Resize(w, h) => { self.resize(*w, *h); self.redraw = true; false }
            Event::MouseMove { x, y, buttons, .. } => { let (x, y) = (*x / k, *y / k); self.mouse = [x, y]; if *buttons != 0 && !self.mine && self.grab == Grab::None && self.popup.is_none() { return false; } /* a drag that began outside stays outside */
                if let Some(p) = &self.popup { let [px, py, w, hh] = self.popup_rect(p); let inside = x as i32 >= px && (x as i32) < px + w && y as i32 >= py && (y as i32) < py + hh; let q = inside.then(|| ((y as i32 - py) / ROW) as usize); if q != p.hover { self.popup.as_mut().unwrap().hover = q; self.redraw = true; } return true; }
                match self.grab { Grab::Move(n, dx, dy) => { let r = &mut self.nodes[n as usize].r; r[0] = (x - dx) as i32; r[1] = (y - dy) as i32; self.redraw = true; }
                    Grab::Column(n, c, x0, k) => { let Kind::Table { cols, .. } = &mut self.nodes[n as usize].kind else { unreachable!() }; let m = (k as i32 + ((x - x0) / CH).round() as i32).max(1) as usize; if cols[c].chars != m { cols[c].chars = m; self.mark_dirty(Id(n)); } }
                    Grab::Edge(i) => self.drag_edge(i, x, y),
                    Grab::Pan(n, x0, y0) => { let (a, b) = (self.in_canvas(n, x0, y0), self.in_canvas(n, x, y)); self.move_view(n, |k, v| v + a[k] - b[k]); self.grab = Grab::Pan(n, x, y); }
                    Grab::Point(n) => { let at = self.in_canvas(n, x, y); self.events.push(Ev::Point { id: Id(n), at, what: Press::Move }); }
                    Grab::Pull(n, x0, y0) => if (x - x0).abs().max((y - y0).abs()) > ROW as f32 { let i = self.dock_of(n).unwrap(); let r = self.nodes[n as usize].r; let fw = self.docks[i].float[2]; let mut dx = x0 as i32 - r[0]; if dx >= fw { dx = fw / 2; } let dy = (y0 as i32 - r[1]).min(ROW / 2); self.set_docked(Id(n), false); self.move_to(Id(n), x as i32 - dx, y as i32 - dy); self.grab = Grab::Move(n, dx as f32, dy as f32); }
                    Grab::Slide(n) => self.slide(n, x), Grab::Num(n, x0, v0) => { let Kind::Item(i) = &self.nodes[n as usize].kind else { unreachable!() }; let v = v0 + (x - x0) as f64 * i.step; self.change(n, v); }
                    Grab::Bar(n) => self.drag_bar(n, y), Grab::Select => { if let Some(mut e) = self.edit.take() { e.cur = self.char_at(&e, x); self.edit = Some(e); self.touch(); } }
                    _ => { let edge = self.edge_at(x, y); if self.at(x, y).is_some_and(|n| matches!(self.nodes[n as usize].kind, Kind::Canvas { world: Some(_), .. })) { self.redraw = true; } /* cursor values */ let h = self.at(x, y).filter(|&n| edge.is_none() && self.interactive(n)); let mut tip = self.at(x, y); while let Some(k) = tip { if !self.nodes[k as usize].tip.is_empty() { break; } tip = self.nodes[k as usize].parent; } if edge.is_some() { tip = None; }
                        if (h, edge, tip) != (self.hover, self.edge, self.tip) { self.hover = h; self.edge = edge; self.tip = tip; self.redraw = true; } return self.grab != Grab::None || edge.is_some() || self.at(x, y).is_some() || (*buttons != 0 && self.mine); } } true }
            Event::MouseDown { button, x, y, clicks } => { self.mine = self.press(*button, *x / k, *y / k, *clicks); self.mine }
            Event::MouseUp { button, x, y } => { let g = self.grab; if (*button == sys::LEFT) == matches!(g, Grab::Pan(..)) || g == Grab::None { return false; } self.grab = Grab::None; if let Grab::Point(n) = g { let at = self.in_canvas(n, *x / k, *y / k); self.events.push(Ev::Point { id: Id(n), at, what: Press::Up }); } self.redraw = true; if let Grab::Press(n) = g { if self.at(*x / k, *y / k) == Some(n) { self.events.push(Ev::Click(Id(n))); } } true }
            Event::Wheel { dy, x, y } => { let (mx, my) = (*x / k, *y / k); let mut n = self.at(mx, my); if let Some(c) = n { if let Kind::Canvas { world: Some(w), .. } = &self.nodes[c as usize].kind { let q = self.inner_rect(c, w); let o = self.origin(c); let a = self.in_canvas(c, mx, my); let z = 0.85f64.powf(*dy as f64); let on = [mx as i32 - o[0] >= q[0], my as i32 - o[1] < q[3]]; self.move_view(c, |k, v| if on[k] { a[k] + (v - a[k]) * z } else { v }); return true; } }
                let any = n.is_some(); while let Some(k) = n { if matches!(self.nodes[k as usize].kind, Kind::List { .. } | Kind::Table { .. } | Kind::Scroll { .. }) { self.cancel(); let m = if matches!(self.nodes[k as usize].kind, Kind::List { tile: Some(_), .. }) { 1 } else { 2 }; self.scroll_by(k, -(*dy as i32) * m); break; } n = self.nodes[k as usize].parent; } any }
            Event::KeyDown { key, mods, .. } => { self.mods = *mods; self.key(*key, *mods) }
            Event::KeyUp { mods, .. } => { self.mods = *mods; false }
            Event::Text(s) => { let Some(e) = &mut self.edit else { return false }; e.insert(s); self.touch(); true }
            Event::Quit => false,
        }
    }
    fn interactive(&self, n: u32) -> bool { match &self.nodes[n as usize].kind { Kind::Item(i) => i.is(BUTTON | SLIDER | DRAG | TEXT | CHECK) && !i.is(READONLY), Kind::Choice { .. } => true, _ => false } }
    fn char_at(&self, e: &Edit, x: f32) -> usize { let [x0, _, _] = self.edit_x(e); (e.off as f32 + (x - x0 as f32) / CH).round().clamp(0., e.buf.len() as f32) as usize }
    /// The edited text or its cursor changed: keep the cursor visible.
    fn touch(&mut self) { if let Some(mut e) = self.edit.take() { let m = self.edit_x(&e)[2].max(1) as usize; e.off = e.off.min(e.cur).max(e.cur.saturating_sub(m)).min(e.buf.len().saturating_sub(m)); self.mark_dirty(Id(e.n)); self.edit = Some(e); } }
    /// Move typing to the next (or previous) field of the same window that takes text or a number, around the end to the start.
    fn next_field(&mut self, n: u32, back: bool) {
        let mut root = n; while let Some(p) = self.nodes[root as usize].parent { root = p; } let mut v = vec![]; let mut todo = vec![root]; while let Some(k) = todo.pop() { let a = &self.nodes[k as usize]; if matches!(&a.kind, Kind::Item(i) if i.is(SLIDER | DRAG | TEXT) && !i.is(READONLY)) && self.shown(k) { v.push(k); } todo.extend(a.kids.iter().rev()); }
        let i = v.iter().position(|&k| k == n).expect("the edited field is shown"); let k = v[(i + if back { v.len() - 1 } else { 1 }) % v.len()]; self.reveal(k); self.begin_edit(k, None);
    }
    /// Scroll the areas around `n` so that it is visible.
    fn reveal(&mut self, n: u32) { let h = self.nodes[n as usize].r[3]; let (mut k, mut y) = (n, 0); while let Some(p) = self.nodes[k as usize].parent { if matches!(self.nodes[p as usize].kind, Kind::Scroll { .. }) { let see = self.nodes[p as usize].r[3]; let c = self.nodes[k as usize].r[1]; let to = c.min(see - h - y).max(-y); if to != c { self.set_pos(k, self.nodes[k as usize].r[0], to); self.mark_dirty(Id(p)); } } y += self.nodes[k as usize].r[1]; k = p; } }
    fn press(&mut self, button: u8, x: f32, y: f32, clicks: u8) -> bool {
        self.redraw = true;
        if let Some(p) = self.popup.take() { if let Some(i) = p.hover.filter(|&i| p.items[i] != "-") { let n = p.n; if p.menu { self.events.push(Ev::Menu(Id(n), i)); return true; } let a = &mut self.nodes[n as usize]; let Kind::Choice { sel, .. } = &mut a.kind else { unreachable!() }; if *sel != i { *sel = i; a.touched = true; self.events.push(Ev::Select(Id(n), i)); self.mark_dirty(Id(n)); } } return true; }
        if let (sys::LEFT, Some(i)) = (button, self.edge_at(x, y)) { if !self.commit() { self.cancel(); } self.grab = Grab::Edge(i); self.edge = Some(i); return true; }
        let Some(n) = self.at(x, y) else { self.focus = None; if !self.commit() { self.cancel(); } return false }; // clicking elsewhere drops an unreadable number
        if let Some(mut e) = self.edit.take() { let hit = e.n == n && { let [x0, y0, m] = self.edit_x(&e); (x0..x0 + m * C).contains(&(x as i32)) && (y0..y0 + LINE).contains(&(y as i32)) }; if hit { e.cur = self.char_at(&e, x); e.anchor = if clicks > 1 { 0 } else { e.cur }; if clicks > 1 { e.cur = e.buf.len(); } self.edit = Some(e); self.touch(); self.grab = Grab::Select; return true; } self.edit = Some(e); if !self.commit() { self.cancel(); } }
        let mut root = n; while let Some(p) = self.nodes[root as usize].parent { root = p; } self.raise(root); let dock = self.dock_of(n).map(|i| self.docks[i].on);
        let o = self.origin(n); let (lx, ly) = (x as i32 - o[0], y as i32 - o[1]); let w = self.nodes[n as usize].r[2]; let left = button == sys::LEFT; let id = Id(n);
        match &mut self.nodes[n as usize].kind {
            Kind::Group { title, open, .. } => { if left { if dock.is_some() && w > 6 * C && ly < ROW && lx >= w - 3 * C { self.set_docked(id, dock == Some(false)); } else if !title.is_empty() && (ly < ROW && (lx < 3 * C || clicks == 2) || dock == Some(true) && !*open) { *open = !*open; self.mark_dirty(id); self.relayout = true; }
                else if dock == Some(true) { self.grab = Grab::Pull(n, x, y); } else if n == root { let r = self.nodes[root as usize].r; self.grab = Grab::Move(root, x - r[0] as f32, y - r[1] as f32); } } }
            Kind::Item(i) if i.is(READONLY) => {}
            Kind::Item(i) if i.is(CHECK) => if left { i.value = 1. - i.value; let on = i.value != 0.; self.nodes[n as usize].touched = true; self.events.push(Ev::Check(id, on)); self.mark_dirty(id); },
            Kind::Item(i) if i.is(BUTTON) => if left { self.grab = Grab::Press(n) },
            Kind::Item(i) if i.is(TEXT) => { self.begin_edit(n, None); self.grab = Grab::Select; if let Some(e) = &mut self.edit { e.off = 0; } if let Some(mut e) = self.edit.take() { e.cur = self.char_at(&e, x); e.anchor = e.cur; self.edit = Some(e); self.touch(); } }
            Kind::Item(i) if i.is(SLIDER | DRAG) => { if !left || clicks == 2 { self.grab = Grab::None; self.begin_edit(n, None); } else if i.is(SLIDER) { self.grab = Grab::Slide(n); self.slide(n, x); } else { self.grab = Grab::Num(n, x, i.value); } }
            Kind::Canvas { world: Some(w), .. } if left && clicks == 2 && w.view != w.home => { w.view = w.home; self.mark_dirty(id); }
            Kind::Canvas { world: Some(_), .. } if !left => self.grab = Grab::Pan(n, x, y),
            Kind::Canvas { .. } if left => { let at = self.in_canvas(n, x, y); self.events.push(Ev::Point { id, at, what: Press::Down }); self.grab = Grab::Point(n); }
            Kind::Item(_) | Kind::Canvas { .. } | Kind::Picture(_) => {}
            Kind::Choice { items, sel, menu, .. } => self.popup = Some(Popup { n, items: items.clone(), at: None, hover: None, sel: (!*menu).then_some(*sel), menu: *menu }),
            Kind::Tabs { names, sel } => if left && ly < ROW { let m = names.len() as i32; let i = (0..m).rfind(|i| i * w / m <= lx).unwrap() as usize; if i != *sel { self.events.push(Ev::Select(id, i)); self.open_tab(n, i); } },
            Kind::Scroll { .. } => if lx >= w - BAR { self.grab = Grab::Bar(n); self.drag_bar(n, y); },
            Kind::List { items, vis, rows, top, cols, tile, .. } => { let [cw, lh] = cell(tile, self.scale); let c = if tile.is_some() { (lx / cw) as usize } else { 0 }; let i = if c < *cols { (*top + ((ly - 1).max(0) / lh) as usize) * *cols + c } else { usize::MAX }; if lx >= w - BAR && vis.len().div_ceil(*cols) > *rows { self.grab = Grab::Bar(n); self.drag_bar(n, y); }
                else if i < vis.len() { self.focus = Some(n); let i = vis[i]; if branch(items, i) && (clicks == 2 || lx < 3 + (items[i].depth as i32 * 2 + 2) * C) { items[i].open = !items[i].open; self.unfold(n); } else if clicks == 2 && left { self.pick(n, i, false); self.events.push(Ev::Open(id, i)); } else if left || !self.is_selected(id, i) { self.pick(n, i, true); self.events.push(Ev::Select(id, i)); } if !left { self.events.push(Ev::Context(id)); } } }
            Kind::Table { cols, rows, top, n: nr, sel, more, sort, .. } => { if lx >= w - BAR && *nr > *rows { self.grab = Grab::Bar(n); self.drag_bar(n, y); } else if ly < LINE { let mut cx = 3; for (c, k) in cols.iter().enumerate() { let e = cx + (k.chars as i32 + 1) * C; if (lx - e + 5).abs() <= 3 { self.grab = Grab::Column(n, c, x, k.chars); break; } if lx < e { let down = *sort == Some((c, false)); *sort = Some((c, down)); self.events.push(Ev::Sort { id, col: c, down }); self.mark_dirty(id); break; } cx = e; } } else { self.focus = Some(n); let i = *top + ((ly - LINE) / LINE) as usize; if i < *nr && i < *top + *rows { let mut cx = 3; let mut col = None; for (c, k) in cols.iter().enumerate() { let e = cx + (k.chars as i32 + 1) * C; if lx < e { col = k.edit.then_some(c); break; } cx = e; } if left || !more.contains(&i) { let (ctrl, shift) = (self.mods & key::CTRL != 0, self.mods & key::SHIFT != 0); if !ctrl { more.clear(); } let from = if shift { sel.unwrap_or(i) } else { i }; if ctrl && more.contains(&i) { more.remove(&i); } else { more.extend(from.min(i)..=from.max(i)); } if !shift || sel.is_none() { if *sel != Some(i) { self.events.push(Ev::Select(id, i)); } *sel = Some(i); } } self.mark_dirty(id); if !left { self.events.push(Ev::Context(id)); } if clicks == 2 && left { if let Some(c) = col { self.begin_edit(n, Some((i, c))); } else { self.events.push(Ev::Open(id, i)); } } } } }
        }
        true
    }
    /// Arrow keys in the list or table clicked last. Left and right close and open branches.
    fn list_key(&mut self, n: u32, k: i32, mods: u16) -> bool { let id = Id(n); if let (Kind::Table { more, .. }, true) = (&self.nodes[n as usize].kind, k == b'c' as i32 && mods & key::CTRL != 0) { if !more.is_empty() { self.events.push(Ev::Copy(id)); } return true; }
        let cur = self.selected(id); let (len, page, at, line) = match &self.nodes[n as usize].kind { Kind::List { vis, rows, multi: false, cols, .. } => (vis.len(), *rows * *cols, cur.and_then(|i| vis.binary_search(&i).ok()), *cols), Kind::Table { n, rows, .. } => (*n, *rows, cur, 1), _ => return false }; let (Some(at), true) = (at, len > 0) else { return false };
        if k == key::RETURN || k == key::KP_ENTER { self.events.push(Ev::Open(id, cur.unwrap())); return true; }
        let to = match k { key::LEFT if line > 1 => at.saturating_sub(1), key::RIGHT if line > 1 => at + 1, key::UP => if at >= line { at - line } else { at }, key::DOWN => if at + line < len { at + line } else { at }, key::PAGEUP => at.saturating_sub(page), key::PAGEDOWN => at + page, key::HOME => 0, key::END => len, key::LEFT | key::RIGHT => { let Kind::List { items, vis, .. } = &mut self.nodes[n as usize].kind else { return false }; let i = vis[at]; let open = k == key::RIGHT; if !branch(items, i) || items[i].open == open { return true; } items[i].open = open; self.unfold(n); return true; } _ => return false }.min(len - 1);
        if to != at { let i = match &self.nodes[n as usize].kind { Kind::List { vis, .. } => vis[to], _ => to }; self.select(id, i); self.events.push(Ev::Select(id, i)); } true }
    fn key(&mut self, k: i32, mods: u16) -> bool {
        if self.edit.is_none() && self.popup.is_none() { if let Some(n) = self.focus.filter(|&n| self.shown(n)) { return self.list_key(n, k, mods); } }
        if self.popup.is_some() && k == key::ESCAPE { self.popup = None; self.redraw = true; return true; }
        let Some(e) = &mut self.edit else { return false }; let ctrl = mods & key::CTRL != 0; let shift = mods & key::SHIFT != 0; let n = e.buf.len(); let to = |e: &mut Edit, p: usize| { e.cur = p; if !shift { e.anchor = p; } };
        match k {
            key::RETURN | key::KP_ENTER => { let n = e.n; match &mut self.nodes[n as usize].kind { Kind::Item(i) if i.is(PROMPT) => if !e.buf.is_empty() { let s = std::mem::take(&mut e.buf); if i.hist.last() != Some(&s) { i.hist.push(s.clone()); } self.events.push(Ev::Text(Id(n), s)); self.begin_edit(n, None); }, _ => { self.commit(); } } }
            key::UP | key::DOWN => { let Kind::Item(i) = &self.nodes[e.n as usize].kind else { return true }; if i.hist.is_empty() { return true; } let m = i.hist.len(); e.hist = if k == key::UP { e.hist.min(m).saturating_sub(1) } else { e.hist.saturating_add(1).min(m) }; e.buf = i.hist.get(e.hist).cloned().unwrap_or_default(); e.cur = e.buf.len(); e.anchor = e.cur; } key::TAB => { let (k, cell) = (e.n, e.cell); if self.commit() && cell.is_none() { self.next_field(k, shift); } } key::ESCAPE => self.cancel(),
            key::LEFT => { let p = e.cur.saturating_sub(1); to(e, p) } key::RIGHT => { let p = (e.cur + 1).min(n); to(e, p) } key::HOME => to(e, 0), key::END => to(e, n),
            key::BACKSPACE => { if e.cur == e.anchor { e.anchor = e.cur.saturating_sub(1); } e.insert(""); } key::DELETE => { if e.cur == e.anchor { e.anchor = (e.cur + 1).min(n); } e.insert(""); }
            _ if ctrl => match k as u8 { b'a' => { e.anchor = 0; e.cur = n; } b'c' | b'x' => { let (a, b) = (e.cur.min(e.anchor), e.cur.max(e.anchor)); if b > a { sys::set_clipboard(&e.buf[a..b]); if k as u8 == b'x' { e.insert(""); } } } b'v' => { let s = sys::clipboard(); e.insert(&s); } _ => return false },
            _ => return true, // the letter itself follows as Event::Text; keep it from triggering application shortcuts
        }
        self.touch(); self.redraw = true; true
    }
}
#[derive(Clone, Copy, PartialEq)] enum Pass { Screen, IntoImage, LiveOnly }
impl Edit { /** the part shown in a field of `m` characters */ fn visible(&self, m: impl TryInto<usize>) -> &str { let m = m.try_into().unwrap_or(0); &self.buf[self.off.min(self.buf.len())..(self.off + m).min(self.buf.len())] } /** Replace the selection. The atlas is ASCII, so other characters become `?` visibly; control characters are dropped. */ fn insert(&mut self, s: &str) { let (a, b) = (self.cur.min(self.anchor), self.cur.max(self.anchor)); let t: String = s.chars().filter(|c| !c.is_control()).map(|c| if c.is_ascii() { c } else { '?' }).collect(); self.buf.replace_range(a..b, &t); self.cur = a + t.len(); self.anchor = self.cur; self.bad = false; } }
/// Scroll bar thumb (height, position) for `see` of `all` units starting at `top`, on a track of `h` pixels.
/// Width and height of one item of a list, with its caption and frame.
fn cell(t: &Option<Rc<Atlas>>, scale: f32) -> [i32; 2] { t.as_ref().map_or([1, LINE], |t| { let f = |x: i32| (x as f32 / scale).ceil() as i32; [f(t.tile[0]) + 6, f(t.tile[1]) + 6 + LINE] }) }
fn thumb(see: i32, all: i32, top: i32, h: i32) -> (i32, i32) { let bh = (h as i64 * see as i64 / all as i64).max(12) as i32; (bh, ((h - bh) as i64 * top as i64 / (all - see).max(1) as i64) as i32) }
fn show_row(top: usize, rows: usize, i: usize) -> usize { if i < top { i } else if i >= top + rows { i + 1 - rows } else { top } }

fn inside(q: [i32; 4], x: i32, y: i32) -> bool { x >= q[0] && x < q[2] && y >= q[1] && y < q[3] }
/// Round numbers in a..b, about `n` of them: index of the first, step (1, 2 or 5 times a power of ten), count. On a logarithmic axis whole decades if there are enough.
pub fn ticks(a: f64, b: f64, n: usize, log: bool) -> (f64, f64, usize) { let (lo, hi) = (a.min(b), a.max(b)); let raw = (hi - lo) / n as f64; let p = 10f64.powf(raw.log10().floor()); let mut s = p * [1., 2., 5., 10.].into_iter().find(|m| m * p >= raw * 0.999).unwrap(); if log && s < 1. && hi - lo > 2. { s = 1.; } let first = (lo / s - 1e-9).ceil(); (first, s, ((hi / s + 1e-9).floor() - first + 1.).max(0.) as usize) }
/// Number with as many digits as the step between ticks needs, at most about 8 characters.
pub fn tick_text(z: f64, step: f64, log: bool) -> String { if log { let v = 10f64.powf(z); return if z.abs() < 4. && step < 1. { format!("{v:.3}") } else if step >= 1. { format!("1e{z:.0}") } else { format!("{v:.2e}") }; } let m = z.abs().max(step); if m >= 1e6 || step < 1e-5 { let d = (m.log10().floor() - step.log10().floor()).clamp(0., 3.) as usize; return format!("{:.*e}", d, if z.abs() < step * 1e-6 { 0. } else { z }); } let s = format!("{:.*}", (-(step * 1.001).log10().floor()).max(0.) as usize, z); if s.trim_start_matches(['-', '0', '.']).is_empty() { s.trim_start_matches('-').into() } else { s } }
fn branch(r: &[Row], i: usize) -> bool { r.get(i + 1).is_some_and(|n| n.depth > r[i].depth) }
/// Types that [`Gui::sync`] can tie to a widget.
pub trait Val { fn get(g: &Gui, id: Id) -> Self; fn put(&self, g: &mut Gui, id: Id); }
macro_rules! val { ($($t:ty),*) => { $(impl Val for $t { fn get(g: &Gui, id: Id) -> $t { g.value(id) as $t } fn put(&self, g: &mut Gui, id: Id) { g.set_value(id, *self as f64) } })* } }
val!(f64, f32, i32);
impl Val for usize { fn get(g: &Gui, id: Id) -> usize { if let Kind::Item(i) = &g.nodes[id.0 as usize].kind { i.value as usize } else { g.selected(id).expect("nothing selected") } } fn put(&self, g: &mut Gui, id: Id) { if let Kind::Item(_) = &g.nodes[id.0 as usize].kind { g.set_value(id, *self as f64) } else if g.selected(id) != Some(*self) { g.select(id, *self) } } }
impl Val for bool { fn get(g: &Gui, id: Id) -> bool { g.checked(id) } fn put(&self, g: &mut Gui, id: Id) { g.set_value(id, *self as i32 as f64) } }
impl Val for String { fn get(g: &Gui, id: Id) -> String { g.get(id).text.clone() } fn put(&self, g: &mut Gui, id: Id) { g.set_text(id, self) } }
