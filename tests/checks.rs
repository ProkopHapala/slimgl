//! Diagnostic checks on a real GL context (harness = false: SDL wants the main thread). Prints the numbers; asserts invariants.
//! Run: cargo test --release --test checks. Writes images to debug/checks/.
use slimgl::{gui::*, math::*, sys::{self, key}, view3d::*, *};
use std::rc::Rc;

fn main() {
    let (w, h) = (640, 480); let mut win = Window::offscreen(w, h, 1); println!("GL {}.{} {}  compute: {}", win.gl.version.0, win.gl.version.1, win.gl.renderer, win.gl.has_compute());
    std::fs::create_dir_all("debug/checks").unwrap();
    cache(&mut win); input(&mut win); scroll_and_live(&mut win); dock(&mut win); widgets(&mut win); scaled(&mut win); views(); plots(&mut win); surface(&mut win); depth(&mut win); offcentre(&mut win); inside(&mut win); smooth(&mut win); labels(&mut win); compute(&win); win.gl.check("end of checks"); println!("all checks passed");
}
fn save(win: &Window, n: &str) { let t = win.target(); gpu::write_png(&format!("debug/checks/{n}.png"), t.w, t.h, &t.pixels()); }
fn frame(win: &mut Window, gui: &mut Gui) -> Vec<[u8; 4]> { win.target().bind(); win.gl.clear(0xFF101418); gui.draw(); win.gl.check("gui"); win.target().pixels() }
fn click(g: &mut Gui, x: f32, y: f32, clicks: u8) { g.handle(&Event::MouseMove { x, y, dx: 0., dy: 0., buttons: 0 }); g.handle(&Event::MouseDown { button: sys::LEFT, x, y, clicks }); g.handle(&Event::MouseUp { button: sys::LEFT, x, y }); }
fn press(g: &mut Gui, k: i32) { g.handle(&Event::KeyDown { key: k, mods: 0, repeat: false }); }
fn mid(g: &mut Gui, id: Id) -> [f32; 2] { let r = g.rect(id); [r[0] as f32 + r[2] as f32 * 0.5, r[1] as f32 + r[3] as f32 * 0.5] }

/// A window with one of everything; `nest` puts another cached group inside.
fn build(gl: &Rc<Gl>, c: Cache, nest: Cache) -> (Gui, Id, Id, Id) {
    let mut g = Gui::new(gl); let win = g.window("Panel", 40, 30, 300); let s = g.slider(win, "stiffness", 0.37, 0., 1.); g.check(win, "show bonds", true); g.button(win, "Relax"); g.text(win, "name", "benzene");
    let sub = g.group(win, "nested"); g.number(sub, "dt", 0.05, 0.01); g.choice(sub, "style", &["balls", "sticks"], 1); g.cache(sub, nest);
    let t = g.table(win, &[("i", 6, false), ("E [eV]", 10, true)], 5); g.fill_table(t, 1000, |r, c, s| *s = if c == 0 { r.to_string() } else { format!("{:.4}", r as f64 * -0.1) });
    let cv = g.canvas(win, 60); g.paint(cv, |d, w, h| { d.polyline((0..60).map(|i| { let x = i as f32 / 59.; [x * w, h * (0.5 - 0.4 * (x * 12.).sin())] }), 1.5, 0xFFFFC040); d.disc(w * 0.5, h * 0.5, 9., 0xFF40C0FF); });
    g.cache(win, c); (g, win, s, sub)
}

fn cache(win: &mut Window) {
    let gl = win.gl.clone(); let mut reference = vec![];
    for (c, n) in [(Cache::Geom, Cache::Inherit), (Cache::Image, Cache::Inherit), (Cache::Geom, Cache::Image), (Cache::Image, Cache::Image), (Cache::Image, Cache::Geom), (Cache::Live, Cache::Inherit)] {
        let (mut g, w, s, sub) = build(&gl, c, n); let px = frame(win, &mut g); if reference.is_empty() { save(win, "gui"); reference = px.clone(); }
        let bad = diff(&px, &reference); frame(win, &mut g); let idle = g.stats;
        g.set_value(s, 0.8); frame(win, &mut g); let val = g.stats; let id = g.nodes_in(sub); g.set_value(id, 1.5); frame(win, &mut g); let inner = g.stats;
        // drag the title bar
        g.handle(&Event::MouseDown { button: sys::LEFT, x: 120., y: 38., clicks: 1 }); for k in 1..=10 { g.handle(&Event::MouseMove { x: 120. + k as f32 * 7., y: 38. + k as f32 * 3., dx: 7., dy: 3., buttons: 1 }); } let moved = frame(win, &mut g); let drag = g.stats; g.handle(&Event::MouseUp { button: sys::LEFT, x: 190., y: 68. });
        assert_eq!(&g.rect(w)[..2], &[110, 60]); let (mut fresh, _, s2, sub2) = build(&gl, Cache::Geom, Cache::Inherit); fresh.set_value(s2, 0.8); let i2 = fresh.nodes_in(sub2); fresh.set_value(i2, 1.5); fresh.move_to(w, 110, 60); let f = frame(win, &mut fresh); let badm = diff(&moved, &f);
        println!("cache {c:?}/{n:?}: differing pixels {bad} (after changes + drag {badm}); rebuilt/images: idle {}/{} slider {}/{} nested {}/{} drag {}/{}", idle.rebuilt, idle.images, val.rebuilt, val.images, inner.rebuilt, inner.images, drag.rebuilt, drag.images);
        assert_eq!((bad, badm), (0, 0), "cache modes must give identical pixels"); if c != Cache::Live { assert_eq!((idle.rebuilt, idle.images, drag.rebuilt, drag.images), (0, 0, 0, 0), "idle and dragging must not rebuild"); assert_eq!((val.rebuilt, inner.rebuilt), (1, 1), "one change rebuilds one unit"); }
    }
}
/// Number of differing pixels; prints the first few.
fn diff(a: &[[u8; 4]], b: &[[u8; 4]]) -> usize { let v: Vec<usize> = (0..a.len()).filter(|&i| a[i] != b[i]).collect(); for &i in v.iter().take(6) { println!("   pixel x={} y={}: {:?} instead of {:?}", i % 640, i / 640, a[i], b[i]); } v.len() }
trait FirstKid { fn nodes_in(&self, g: Id) -> Id; }
impl FirstKid for Gui { fn nodes_in(&self, g: Id) -> Id { self.children(g)[0] } }

fn input(win: &mut Window) {
    let mut g = Gui::new(&win.gl); let p = g.window("in", 0, 0, 200); let s = g.slider(p, "x", 0., 0., 10.); let n = g.int_slider(p, "n", 3, 1, 9); let t = g.text(p, "t", "ab"); let b = g.button(p, "go"); let k = g.check(p, "c", false); let c = g.choice(p, "m", &["one", "two", "three"], 0); let tb = g.table(p, &[("a", 5, false), ("b", 8, true)], 4); g.fill_table(tb, 50, |r, c, s| *s = format!("{}", r * (c + 1)));
    let m = mid(&mut g, s); click(&mut g, m[0], m[1], 1); let e = g.events(); println!("slider click in the middle -> {e:?}"); assert!(matches!(e[..], [Ev::Value(i, v)] if i == s && (v - 5.).abs() < 0.05));
    click(&mut g, m[0], m[1], 2); press(&mut g, key::BACKSPACE); g.handle(&Event::Text("7.25".into())); press(&mut g, key::RETURN); assert_eq!(g.events(), [Ev::Value(s, 7.25)]);
    // decimals typed into the C++ GUI were ignored (GUI.cpp:260); a number out of range must be refused, not clamped
    click(&mut g, m[0], m[1], 2); g.handle(&Event::Text("99".into())); press(&mut g, key::RETURN); frame(win, &mut g); save(win, "bad_number"); assert_eq!((g.events().len(), g.value(s)), (0, 7.25)); press(&mut g, key::ESCAPE);
    let m = mid(&mut g, n); click(&mut g, m[0], m[1], 2); g.handle(&Event::Text("2.5".into())); press(&mut g, key::RETURN); assert_eq!(g.events(), []); press(&mut g, key::ESCAPE); click(&mut g, 196., m[1], 1); assert_eq!(g.events(), [Ev::Value(n, 9.)]);
    let m = mid(&mut g, t); click(&mut g, m[0], m[1], 1); g.handle(&Event::Text("c".into())); press(&mut g, key::HOME); g.handle(&Event::Text("_".into())); press(&mut g, key::RETURN); assert_eq!(g.events(), [Ev::Text(t, "_abc".into())]);
    let m = mid(&mut g, b); click(&mut g, m[0], m[1], 1); let m = mid(&mut g, k); click(&mut g, m[0], m[1], 1); assert_eq!(g.events(), [Ev::Click(b), Ev::Check(k, true)]);
    let m = mid(&mut g, c); click(&mut g, m[0], m[1], 1); frame(win, &mut g); save(win, "popup"); click(&mut g, m[0], m[1] + 2. * 18., 1); assert_eq!(g.events(), [Ev::Select(c, 1)]);
    let r = g.rect(tb); let (x, y) = ((r[0] + 60) as f32, (r[1] + 16 * 2 + 8) as f32); g.handle(&Event::Wheel { dy: -5., x, y }); g.fill_table(tb, 50, |r, c, s| *s = format!("{}", r * (c + 1))); click(&mut g, x, y, 1); click(&mut g, x, y, 2); g.handle(&Event::Text("zz".into())); press(&mut g, key::RETURN);
    let e = g.events(); println!("table scrolled by 10 rows, second visible row edited -> {e:?}"); assert_eq!(e, [Ev::Select(tb, 11), Ev::Cell { id: tb, row: 11, col: 1, text: "zz".into() }]);
    assert!(!g.handle(&Event::MouseDown { button: sys::LEFT, x: 500., y: 400., clicks: 1 }), "a click beside the GUI belongs to the application");
}

fn scroll_and_live(win: &mut Window) {
    let mut g = Gui::new(&win.gl); let p = g.window("scroll", 10, 10, 220); let c = g.scroll(p, 100); let mut last = c; for i in 0..40 { last = g.slider(c, &format!("p{i:02}"), i as f64, 0., 40.); } let fps = g.label(p, "live"); g.cache(fps, Cache::Live); g.cache(p, Cache::Image); frame(win, &mut g);
    g.handle(&Event::Wheel { dy: -4., x: 60., y: 60. }); let y = g.rect(last)[1]; frame(win, &mut g); save(win, "scroll"); println!("scrolling by 8 rows inside an Image window: rebuilt {} (window with its scrollbar thumb + Live label; not the 40 sliders), images {}; last slider at y={y}", g.stats.rebuilt, g.stats.images); assert_eq!((g.stats.rebuilt, g.stats.images), (2, 1));
    g.edit_item(fps, |i| i.label = "changed".into()); frame(win, &mut g); assert_eq!((g.stats.rebuilt, g.stats.images), (1, 0), "a Live node must not touch the image around it"); assert!(g.needs_redraw());
}

/// Docked windows: free rectangle, dragging an edge, collapsing, pulling out and putting back, and what each of them rebuilds.
fn dock(win: &mut Window) {
    let mut g = Gui::new(&win.gl); let mk = |g: &mut Gui, n: &str| { let p = g.window(n, 50, 60, 200); let mut s = vec![]; for i in 0..40 { s.push(g.slider(p, &format!("{n}{i}"), i as f64, 0., 40.)); } (p, s) };
    let (l, ls) = mk(&mut g, "left"); let (r, _) = mk(&mut g, "right"); let b = g.window("bottom", 0, 0, 300); let cv = g.canvas(b, 40); let f = g.window("float", 300, 100, 120); g.button(f, "x"); g.dock(l, Side::Left, 180); g.dock(r, Side::Right, 150); g.dock(b, Side::Bottom, 80); let late = g.label(l, "added after docking");
    assert_eq!(g.free_rect(), [180, 0, 310, 400]); assert_eq!((g.rect(l), g.rect(r), g.rect(b)), ([0, 0, 180, 480], [490, 0, 150, 480], [180, 400, 310, 80])); assert_eq!(g.children(l).last(), Some(&late)); assert_eq!(g.events(), [Ev::Paint(cv)]); g.paint(cv, |d, w, h| d.line(0., 0., w, h, 2., 0xFFFFC040)); frame(win, &mut g); save(win, "dock");
    frame(win, &mut g); assert_eq!((g.stats.rebuilt, g.needs_redraw()), (0, false)); let mv = |g: &mut Gui, x: f32, y: f32| { g.handle(&Event::MouseMove { x, y, dx: 0., dy: 0., buttons: 1 }); }; let down = |g: &mut Gui, x: f32, y: f32| { mv(g, x, y); g.handle(&Event::MouseDown { button: sys::LEFT, x, y, clicks: 1 }) }; let up = |g: &mut Gui, x: f32, y: f32| { g.handle(&Event::MouseUp { button: sys::LEFT, x, y }); };
    // drag the edge of the left window: the right one and the floating one must not be rebuilt
    assert!(g.covers(181., 200.) && !g.covers(190., 200.)); down(&mut g, 180., 200.); mv(&mut g, 230., 200.); up(&mut g, 230., 200.); assert_eq!((g.free_rect(), g.events()), ([230, 0, 260, 400], vec![Ev::Paint(cv)])); frame(win, &mut g); let edge = g.stats.rebuilt; println!("dock: edge dragged by 50 px, rebuilt {edge} (left window + its content, bottom window + its content + canvas)"); assert_eq!(edge, 5);
    // only the height of the screen changes: side windows keep their content
    g.handle(&Event::Resize(640, 460)); g.free_rect(); let t = Target::new(&win.gl, 640, 460, true); t.bind(); win.gl.clear(0xFF101418); g.draw(); println!("dock: screen 20 px lower, rebuilt {} (frames and scroll bars of left and right; contents and bottom only moved)", g.stats.rebuilt); assert_eq!(g.stats.rebuilt, 2); g.handle(&Event::Resize(640, 480));
    // pixels after all these partial updates = pixels of the same layout rebuilt from nothing
    g.handle(&Event::Wheel { dy: -6., x: 60., y: 200. }); mv(&mut g, 350., 300.); let px = frame(win, &mut g); for i in [l, r, b, f] { for c in [Cache::Image, Cache::Geom] { g.cache(i, c); } } for i in [l, r, b] { let c = g.children(i); for k in c { g.mark_dirty(k); } } let bad = diff(&frame(win, &mut g), &px); println!("dock: partial update against full rebuild: {bad} pixels differ, {} units rebuilt", g.stats.rebuilt); assert_eq!(bad, 0);
    let y0 = g.rect(ls[0])[1]; assert!(y0 < 0, "wheel over a docked window did not scroll it: first slider at y={y0}");
    // collapse to a strip and open again; pull out by the title; put back with the button
    click(&mut g, 8., 8., 1); assert_eq!(g.free_rect(), [18, 0, 472, 400]); frame(win, &mut g); save(win, "dock_closed"); click(&mut g, 8., 300., 1); assert_eq!(g.free_rect(), [230, 0, 260, 400]);
    down(&mut g, 100., 8.); mv(&mut g, 105., 10.); assert!(g.is_docked(l)); mv(&mut g, 300., 90.); assert!(!g.is_docked(l)); mv(&mut g, 310., 95.); up(&mut g, 310., 95.); let q = g.rect(l); assert_eq!((g.free_rect(), q[0], q[1], q[2]), ([0, 0, 490, 400], 210, 87, 200)); frame(win, &mut g); save(win, "dock_out");
    click(&mut g, (q[0] + q[2] - 8) as f32, (q[1] + 8) as f32, 1); assert!(g.is_docked(l)); assert_eq!(g.free_rect(), [230, 0, 260, 400]); g.show(r, false); assert_eq!(g.free_rect(), [230, 0, 410, 400]); g.handle(&Event::Resize(30, 20)); let q = g.free_rect(); assert!(q[2] >= 1 && q[3] >= 1, "{q:?}"); win.gl.check("dock");
}

/// Tabs, tooltip, separator, coloured label, progress bar, long text, Tab key.
fn widgets(win: &mut Window) {
    let mut g = Gui::new(&win.gl); let p = g.window("widgets", 20, 20, 240); let (tb, pg) = g.tabs(p, &["Atoms", "Bonds", "A long tab name"]); let s = g.slider(pg[0], "radius", 0.5, 0., 1.); let t = g.text(pg[0], "file", ""); let b = g.button(pg[1], "Rebuild"); g.number(pg[1], "cutoff", 1.8, 0.01); g.check(pg[1], "auto", true); g.separator(p); let w = g.colored(p, "not converged", 0xFFFF7050); let pr = g.progress(p, "relaxing"); g.set_value(pr, 0.4);
    let sc = g.scroll(p, 60); let v: Vec<Id> = (0..12).map(|i| g.number(sc, &format!("k{i}"), i as f64, 0.1)).collect(); g.tip(b, "Find all bonds again\nfrom the distances"); g.tip(w, "largest force 0.3 eV/A"); frame(win, &mut g); let h0 = g.rect(p)[3]; frame(win, &mut g); assert_eq!(g.stats.rebuilt, 0);
    // tabs: only the selected page is shown and reachable
    let r = g.rect(tb); click(&mut g, r[0] as f32 + 100., r[1] as f32 + 5., 1); assert_eq!((g.events(), g.selected(tb)), (vec![Ev::Select(tb, 1)], Some(1))); assert_eq!(g.rect(p)[3], h0 + 20); let m = mid(&mut g, b); click(&mut g, m[0], m[1], 1); assert_eq!(g.events(), [Ev::Click(b)]); frame(win, &mut g); save(win, "widgets"); g.select(tb, 0); assert_eq!((g.rect(p)[3], g.events()), (h0, vec![]));
    let m = mid(&mut g, pr); click(&mut g, m[0], m[1], 1); assert_eq!((g.value(pr), g.events()), (0.4, vec![]), "a progress bar is not for the user");
    // tooltip: drawn on top, so nothing is rebuilt and nothing remains
    let a = frame(win, &mut g); let m = mid(&mut g, w); g.handle(&Event::MouseMove { x: m[0], y: m[1], dx: 0., dy: 0., buttons: 0 }); assert!(g.needs_redraw()); let q = frame(win, &mut g); assert_eq!(g.stats.rebuilt, 0); save(win, "tooltip"); let n = (0..a.len()).filter(|&i| a[i] != q[i]).count(); g.handle(&Event::MouseMove { x: 600., y: 450., dx: 0., dy: 0., buttons: 0 }); let e = frame(win, &mut g); println!("tooltip: {n} pixels, {} left after the mouse moved away", (0..a.len()).filter(|&i| a[i] != e[i]).count()); assert!(n > 1000 && a == e);
    // text longer than the box: the cursor stays visible, a click hits the character under it
    let long = "/home/user/very/long/path/to/some/molecule/file_0123456789.xyz"; let m = mid(&mut g, t); click(&mut g, m[0], m[1], 1); g.handle(&Event::Text(long.into())); frame(win, &mut g); save(win, "long_text"); let r = g.rect(t); let c = draw::CH as i32; let f0 = 5 * c + 2; let fits = (r[2] - f0 - 4) / c; click(&mut g, (r[0] + f0 + 3 + (fits - 4) * c) as f32, m[1], 1); g.handle(&Event::Text("#".into())); press(&mut g, key::HOME); g.handle(&Event::Text(">".into())); press(&mut g, key::RETURN);
    let e = g.events(); println!("long text: {e:?}"); let Ev::Text(_, got) = &e[0] else { panic!("{e:?}") }; let at = got.find('#').unwrap(); assert!(got.starts_with(">/home") && got.replace(['#', '>'], "") == long && got.len() - at - 1 == 4, "clicked 4 characters before the end, inserted at {at} of {}", got.len());
    // Tab: next field, committing the typed number; back with shift; scrolls hidden fields into view; an unreadable number stays
    let m = mid(&mut g, s); click(&mut g, m[0], m[1], 2); g.events(); g.handle(&Event::Text("0.25".into())); press(&mut g, key::TAB); g.handle(&Event::Text("x.xyz".into())); press(&mut g, key::TAB); assert_eq!(g.events(), [Ev::Value(s, 0.25), Ev::Text(t, "x.xyz".into())]);
    for i in 0..12 { g.handle(&Event::Text(format!("{}", 100 + i))); press(&mut g, key::TAB); let a = g.rect(v[(i + 1).min(11)]); let top = g.rect(p)[1] + g.rect(p)[3] - 63; assert!(i == 11 || (a[1] >= top && a[1] + 18 <= top + 60), "field {i} not scrolled into view: {a:?}, area starts at {top}"); } let e = g.events(); assert_eq!(e.len(), 12); assert_eq!(e[11], Ev::Value(v[11], 111.));
    g.handle(&Event::Text("oops".into())); press(&mut g, key::TAB); assert_eq!((g.value(s), g.events()), (0.25, vec![]), "Tab went around to the first field; bad text must stay there"); press(&mut g, key::ESCAPE); let m = mid(&mut g, s); click(&mut g, m[0], m[1], 2); g.handle(&Event::KeyDown { key: key::TAB, mods: 1, repeat: false }); g.handle(&Event::Text("7".into())); press(&mut g, key::RETURN); let e = g.events(); assert_eq!(e.last(), Some(&Ev::Value(v[11], 7.)), "shift+Tab from the first field goes to the last one");
}

/// UI scale: cached images and geometry still give the same pixels, clicks hit what is drawn, docked windows fill the screen.
fn scaled(win: &mut Window) {
    let gl = win.gl.clone(); for s in [1.25, 1.5, 2., 0.75] { let mut refr = vec![]; for (c, n) in [(Cache::Geom, Cache::Inherit), (Cache::Image, Cache::Inherit), (Cache::Geom, Cache::Image), (Cache::Image, Cache::Image), (Cache::Image, Cache::Geom), (Cache::Live, Cache::Inherit)] {
            let (mut g, w, sl, _) = build(&gl, c, n); let sc = g.scroll(w, 50); for i in 0..9 { g.slider(sc, "s", i as f64, 0., 9.); } g.move_to(w, 13, 7); frame(win, &mut g); g.set_scale(s); let r = g.rect(sl); let y = g.rect(sc)[1] as f32 + 5.; g.handle(&Event::Wheel { dy: -1., x: 60. * s, y }); let px = frame(win, &mut g); if refr.is_empty() { save(win, &format!("scale_{s}")); refr = px.clone(); } let bad = diff(&px, &refr); assert_eq!(bad, 0, "scale {s}, {c:?}/{n:?}"); assert!(matches!(g.events()[..], [Ev::Paint(_)])); frame(win, &mut g); if c != Cache::Live { assert_eq!((g.stats.rebuilt, g.needs_redraw()), (0, false)); }
            click(&mut g, r[0] as f32 + r[2] as f32 * 0.25, r[1] as f32 + r[3] as f32 * 0.5, 1); assert!(matches!(g.events()[..], [Ev::Value(i, v)] if i == sl && (v - 0.25).abs() < 0.01), "scale {s}: click at a quarter of the slider gave {}", g.value(sl)); }
        let mut g = Gui::new(&gl); let l = g.window("l", 0, 0, 100); g.dock(l, Side::Left, 101); let r = g.window("r", 0, 0, 100); g.dock(r, Side::Right, 77); g.set_scale(s); let (f, a, b) = (g.free_rect(), g.rect(l), g.rect(r)); assert!(a[0] == 0 && f[0] == a[2] && f[0] + f[2] == b[0] && b[0] + b[2] >= 640 && f[3] == 480 && a[3] >= 480, "scale {s}: gaps between {a:?} {f:?} {b:?}"); }
    println!("scale 1.25, 1.5, 2, 0.75: identical pixels in 6 cache settings, clicks agree");
}

/// Plot and pan/zoom canvas: what is drawn at a point is found by clicking there, at any zoom and scale; zooming leaves the data alone; heatmap against CPU colours.
fn plots(win: &mut Window) {
    use slimgl::field::*; let gl = win.gl.clone(); let f = Rc::new(Field::new(&gl, 7, 5)); let v: Vec<f32> = (0..35).map(|i| (i * 11 % 35) as f32 / 34.).collect(); f.set(&v); f.set_smooth(false); f.set_ramp(HEAT);
    let mk = |c: Cache, s: f32| { let mut g = Gui::new(&gl); let p = g.window("plots", 5, 5, 480); let a = g.plot(p, 200, [100., -2., 107., 3.]); g.set_field(a, Some((&f, [100., -2., 107., 3.]))); g.draw_in(a, |d| { d.dot(103.25, 1.5, 4., 0xFF00FF00); d.note(103.25, 1.5, 0., 0., 8., 0xFFFFFFFF, "note"); }); let b = g.space(p, 150, [0., 100., 100., 0.]); g.draw_in(b, |d| { d.polygon(&[[10., 10.], [60., 10.], [60., 60.], [35., 25.], [10., 60.]], 0xFFFF00FF); d.rect(70., 20., 10., 10., 0xFF00FFFF); }); g.cache(a, c); g.cache(b, c); g.set_scale(s); (g, a, b) };
    for s in [1., 1.25] { let mut refr = vec![]; for c in [Cache::Geom, Cache::Image] { let (mut g, a, b) = mk(c, s); g.events(); let mut px = frame(win, &mut g); if c == Cache::Geom && s == 1. { save(win, "plot"); }
            // heatmap colours at the texel centres and the dot, found by asking the plot for the coordinates of pixels
            let mut bad = 0; let r = g.rect(a); let mut seen = 0; for y in (r[1]..r[1] + r[3]).step_by(3) { for x in (r[0]..r[0] + r[2]).step_by(3) { g.handle(&Event::MouseDown { button: sys::LEFT, x: x as f32 + 0.5, y: y as f32 + 0.5, clicks: 1 }); g.handle(&Event::MouseUp { button: sys::LEFT, x: x as f32 + 0.5, y: y as f32 + 0.5 }); let e = g.events(); let Ev::Point { at, what: Press::Down, .. } = e[0] else { panic!("{e:?}") }; let q = [at[0] - 100., at[1] + 2.]; let fr = q.map(|u| (u - u.round()).abs()); if q[0] < 0. || q[1] < 0. || q[0] >= 7. || q[1] >= 5. || fr[0].min(fr[1]) < 0.1 || ((q[0] - 3.25).abs() < 0.7 && (q[1] - 3.5).abs() < 0.7) { continue; } seen += 1; let want = ramp(HEAT, v[q[1] as usize * 7 + q[0] as usize]); let got = px[(y * 640 + x) as usize]; if (0..3).any(|k| (got[k] as i32 - (want >> (16 - 8 * k) & 255) as i32).abs() > 9) { bad += 1; } } }
            // concave polygon: its area in pixels
            let q = g.view(b); let rb = g.rect(b); let scale = rb[3] as f64 / (q[1] - q[3]).abs(); let n = px.iter().filter(|p| p[..3] == [255, 0, 255]).count() as f64 / scale / scale; let sq = px.iter().filter(|p| p[..3] == [0, 255, 255]).count() as f64 / scale / scale; println!("plot {c:?} scale {s}: {seen} heatmap pixels, {bad} wrong; concave polygon area {n:.0} (exact 1625), square {sq:.1} (100)"); assert!(seen > 1000 && bad == 0 && (n - 1625.).abs() < 25. && (sq - 100.).abs() < 5.);
            // wheel at a point keeps that point; right drag moves by the same distance; only the axes are rebuilt
            let m = [r[0] as f32 + 250., r[1] as f32 + 90.]; let at = |g: &mut Gui, m: [f32; 2]| { g.handle(&Event::MouseDown { button: sys::LEFT, x: m[0], y: m[1], clicks: 1 }); g.handle(&Event::MouseUp { button: sys::LEFT, x: m[0], y: m[1] }); let e = g.events(); let Ev::Point { at, .. } = e[0] else { panic!() }; at }; let p0 = at(&mut g, m); frame(win, &mut g); g.handle(&Event::Wheel { dy: 5., x: m[0], y: m[1] }); let p1 = at(&mut g, m); g.handle(&Event::MouseDown { button: sys::RIGHT, x: m[0], y: m[1], clicks: 1 }); g.handle(&Event::MouseMove { x: m[0] + 40., y: m[1] - 30., dx: 0., dy: 0., buttons: 4 }); g.handle(&Event::MouseUp { button: sys::RIGHT, x: m[0] + 40., y: m[1] - 30. }); let p2 = at(&mut g, [m[0] + 40., m[1] - 30.]); let e = (0..2).map(|k| (p1[k] - p0[k]).abs().max((p2[k] - p0[k]).abs())).fold(0., f64::max); assert!(e < 1e-9, "zoom and pan moved the point under the mouse by {e}: {p0:?} {p1:?} {p2:?}");
            px = frame(win, &mut g); assert_eq!(g.stats.rebuilt, 1); if refr.is_empty() { refr = px.clone(); save(win, &format!("plot_zoomed_{s}")); } let bad = diff(&px, &refr); assert!(bad == 0, "plot {c:?} scale {s}: {bad} pixels differ from Geom");
            click(&mut g, m[0], m[1], 2); assert_eq!(g.view(a), [100., -2., 107., 3.], "a double click returns to the first view"); } }
    for (a, b, n, want) in [(0., 1., 5, "0.0 0.2 0.4 0.6 0.8 1.0"), (-0.03, 0.07, 5, "-0.02 0.00 0.02 0.04 0.06"), (1e7, 3e7, 4, "1.0e7 1.5e7 2.0e7 2.5e7 3.0e7"), (5., -5., 3, "-5 0 5")] { let (f, s, k) = ticks(a, b, n, false); let t: Vec<String> = (0..k).map(|i| tick_text((f + i as f64) * s, s, false)).collect(); println!("ticks {a}..{b}: {}", t.join(" ")); assert_eq!(t.join(" "), want); }
}

/// Height surface: every visible point must lie at the interpolated value of the field.
fn surface(win: &mut Window) {
    let gl = win.gl.clone(); let n = 40; let f = Field::new(&gl, n, n); let g = |x: f32, y: f32| (x * 5.).sin() * (y * 4.).cos(); f.set(&(0..n * n).map(|i| g(((i % n) as f32 + 0.5) / n as f32, ((i / n) as f32 + 0.5) / n as f32)).collect::<Vec<_>>()); f.set_range(-1., 1.); f.set_contours(0.25, 1.5, 0xFF000000); let mut cam = Camera::new(); cam.resize(640, 480); cam.fit(&[[0., 0., -1., 0.], [4., 4., 1., 0.]]); cam.look([-0.4, -0.8, 1.], [0., 0., 1.]);
    for persp in [false, true] { cam.persp = persp; win.target().bind(); gl.clear(0xFFFFFFFF); f.draw3(&cam, [0.; 3], [4., 0., 0.], [0., 4., 0.], 0.7, 1.); save(win, if persp { "surface_persp" } else { "surface" }); let d = win.target().depths(); let (mut hits, mut worst) = (0, 0f32);
        for y in (0..480).step_by(4) { for x in (0..640).step_by(4) { let z = d[y * 640 + x]; if z == 1. { continue; } let (ro, rd) = cam.ray(x as f32 + 0.5, y as f32 + 0.5); let (mut a, mut b) = (0f32, 100f32); for _ in 0..40 { let m = 0.5 * (a + b); if cam.project(madd(ro, rd, m)).is_none_or(|q| q[2] < z) { a = m } else { b = m } } let q = madd(ro, rd, a); let (u, v) = (q[0] / 4., q[1] / 4.); if !(0.04..0.96).contains(&u) || !(0.04..0.96).contains(&v) { continue; } hits += 1; worst = worst.max((q[2] - 0.7 * g(u, v)).abs()); } }
        println!("surface persp={persp}: {hits} pixels, height off by at most {worst:.4} (of 1.4)"); assert!(hits > 2000 && worst < 0.01); }
}

/// Fixed views: the named axes must lie to the right and up on the screen.
fn views() { let mut c = Camera::new(); for (v, b, r, u) in [(View::Xy, false, [1., 0., 0.], [0., 1., 0.]), (View::Xz, false, [1., 0., 0.], [0., 0., 1.]), (View::Yz, false, [0., 1., 0.], [0., 0., 1.]), (View::Xy, true, [-1., 0., 0.], [0., 1., 0.]), (View::Xz, true, [-1., 0., 0.], [0., 0., 1.]), (View::Yz, true, [0., -1., 0.], [0., 0., 1.])] { c.look([0.3, -0.5, 0.7], [0., 1., 0.]); c.view(v, b); let e = norm(sub(c.right(), r)).max(norm(sub(c.up(), u))); assert!(e < 1e-6, "{v:?} back={b}: right {:?} up {:?}", c.right(), c.up()); } println!("fixed views: 6 correct"); }

/// A 3D view in a part of the window: drawing, picking and projection must agree there, and nothing may be drawn outside.
fn offcentre(win: &mut Window) {
    let gl = win.gl.clone(); let font = Gui::new(&gl).font().clone(); let mut v = GraphView::new(&gl, &font); v.smooth = false; let p: Vec<[f32; 4]> = (0..27).map(|i| [(i % 3) as f32 * 2., (i / 3 % 3) as f32 * 2., (i / 9) as f32 * 2., 0.7]).collect(); v.set_pos(&p); v.set_points(&(0..27).map(|i| [i, rgb(0x4090D0)]).collect::<Vec<_>>());
    let r = [200, 70, 330, 290]; let mut cam = Camera::new(); cam.viewport(r); cam.fit(&p); cam.zoom *= 0.6; cam.look([0.5, 0.4, 1.], [0., 1., 0.]); // zoomed in, so that spheres cross the border
    for persp in [false, true] { cam.persp = persp; win.target().bind(); gl.clear(0xFFFFFFFF); v.draw(&cam); let d = win.target().depths(); let (mut hits, mut bad, mut out) = (0, 0, 0);
        for y in 0..480i32 { for x in 0..640i32 { let g = d[(y * 640 + x) as usize]; let inside = (r[0]..r[0] + r[2]).contains(&x) && (r[1]..r[1] + r[3]).contains(&y); if !inside { out += (g < 1.) as i32; continue; } let (ro, rd) = cam.ray(x as f32 + 0.5, y as f32 + 0.5); match pick_point(&p, 1., ro, rd) { Some((_, t)) => { hits += 1; let q = cam.project(madd(ro, rd, t)).unwrap(); let e = (q[2] - g).abs().max((q[0] - x as f32 - 0.5).abs() * 1e-3); bad += (e > 1e-4) as i32; } None => bad += (g < 1.) as i32 } } }
        println!("view in {r:?} persp={persp}: {hits} pixels hit, {bad} differ from the CPU ray (silhouettes), {out} drawn outside"); assert!(hits > 20000 && bad * 200 < hits && out == 0); }
    let mut g = Gui::new(&gl); let w = g.window("2D after 3D", 5, 5, 150); g.label(w, "full window"); g.draw(); save(win, "offcentre"); let px = win.target().pixels(); assert_ne!(px[8 * 640 + 60], [255; 4], "2D drawing must not keep the viewport of the 3D view");
}

/// Depth buffer against the same rays computed on the CPU.
fn depth(win: &mut Window) {
    let gl = win.gl.clone(); let font = Gui::new(&gl).font().clone(); let mut v = GraphView::new(&gl, &font); v.smooth = false; let mut cam = Camera::new(); cam.resize(640, 480);
    let mut s = 1u32; let mut rnd = || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; s as f32 / u32::MAX as f32 }; let p: Vec<[f32; 4]> = (0..60).map(|_| [rnd() * 8. - 4., rnd() * 6. - 3., rnd() * 6. - 3., 0.2 + 0.5 * rnd()]).collect(); let st: Vec<Stick> = (0..59).map(|i| Stick { ci: rgb(0xE05050), cj: rgb(0x50A0E0), ..Stick::new(i, i + 1, 0.12, 0) }).collect();
    v.set_pos(&p); v.set_points(&(0..60).map(|i| [i, rgb(0x4090D0 + i * 0x030000)]).collect::<Vec<_>>()); v.set_sticks(&st); cam.fit(&p); cam.look([0.5, 0.4, 1.], [0., 1., 0.]);
    for (persp, shift) in [(false, 0.), (true, 0.), (false, 0.3), (true, -0.2)] { cam.persp = persp; cam.shift_x = shift;
        // spheres
        v.stick_scale = 0.; v.point_scale = 1.; win.target().bind(); gl.clear(0xFFFFFFFF); v.draw(&cam); let d = win.target().depths(); let (mut worst, mut hits, mut edge) = (0f32, 0, 0);
        for y in 0..480 { for x in 0..640 { let (ro, rd) = cam.ray(x as f32 + 0.5, y as f32 + 0.5); let g = d[y * 640 + x]; match pick_point(&p, 1., ro, rd) { Some((_, t)) if g < 1. => { hits += 1; let q = cam.project(madd(ro, rd, t)).unwrap(); let e = (q[2] - g).abs(); if e > 1e-4 { edge += 1 } else { worst = worst.max(e) } } None if g == 1. => {} _ => edge += 1 } } }
        println!("spheres persp={persp} shift={shift}: {hits} pixels hit, worst depth error {worst:.1e} apart from {edge} silhouette pixels"); assert!(hits > 20000 && worst < 1e-4 && edge * 500 < hits, "sphere depth differs from the CPU ray");
        // sticks: the surface point seen by the GPU must lie at the stick radius from the axis
        v.stick_scale = 1.; v.point_scale = 0.; win.target().bind(); gl.clear(0xFFFFFFFF); v.draw(&cam); let d = win.target().depths(); let (mut worst, mut hits, mut miss) = (0f32, 0, 0); let (n, f) = (cam.project(cam.target).unwrap()[2], cam.fwd());
        for y in (0..480).step_by(3) { for x in (0..640).step_by(3) { let g = d[y * 640 + x]; let (ro, rd) = cam.ray(x as f32 + 0.5, y as f32 + 0.5); let near = st.iter().map(|q| ray_segment(ro, rd, xyz(p[q.i as usize]), xyz(p[q.j as usize])).0).fold(f32::MAX, f32::min); if (near < 0.115) != (g < 1.) && !(0.115..0.125).contains(&near) { miss += 1; } if g == 1. { continue; } hits += 1;
            let (mut a, mut b) = (0f32, 100f32); for _ in 0..50 { let m = 0.5 * (a + b); if cam.project(madd(ro, rd, m)).is_none_or(|q| q[2] < g) { a = m } else { b = m } } let q = madd(ro, rd, a); let r = st.iter().map(|s| (ray_segment(q, rd, xyz(p[s.i as usize]), xyz(p[s.j as usize])), s)).map(|(_, s)| { let (a, b) = (xyz(p[s.i as usize]), xyz(p[s.j as usize])); let u = sub(b, a); let t = (dot(sub(q, a), u) / dot(u, u)).clamp(0., 1.); norm(sub(q, madd(a, u, t))) }).fold(f32::MAX, f32::min); worst = worst.max(r - 0.12); } }
        println!("sticks  persp={persp} shift={shift}: {hits} sampled pixels hit, surface off by at most {worst:.1e} (radius 0.12), {miss} pixels hit/miss mismatch, target depth {n:.3}, fwd {f:.2?}"); assert!(hits > 1000 && worst < 2e-3 && miss * 50 < hits, "stick surface is wrong");
        v.point_scale = 0.6; win.target().bind(); gl.clear(0xFFFFFFFF); v.draw(&cam); save(win, &format!("graph_{}{}", if persp { "persp" } else { "ortho" }, if shift != 0. { "_shift" } else { "" }));
    }
    // picking through the rendered image position: project, then ray back
    let mut worst = 0f32; for q in &p { let s = cam.project(xyz(*q)).unwrap(); let (ro, rd) = cam.ray(s[0], s[1]); let d = sub(xyz(*q), ro); worst = worst.max(norm(sub(d, mul(rd, dot(d, rd))))); } println!("project -> ray round trip: {worst:.1e}"); assert!(worst < 1e-3);
}

/// Soft outlines against the same scene rendered 4x larger and averaged. Depth may change only along edges.
fn smooth(win: &mut Window) {
    let gl = win.gl.clone(); let font = Gui::new(&gl).font().clone(); let mut v = GraphView::new(&gl, &font); let mut cam = Camera::new(); let (w, h) = (480, 360); let p = [[-2., -1.2, 0., 0.8], [1.8, 1., 1., 0.5], [1.5, -1.3, -1., 0.35], [-1.7, 1.4, 0.5, 0.15], [0.2, 0., 2., 0.25], [3., 0.2, 0., 0.45], [-3., 1., 0., 0.05], [-3., 0.5, 0., 0.02]]; // every stick end is inside a sphere: flat ends have hard edges by design
    v.set_pos(&p); v.set_points(&(0..8).map(|i| [i, rgb([0xD04040, 0x4070D0, 0x40A050, 0x303030, 0xE0A020, 0x802080, 0, 0][i as usize])]).collect::<Vec<_>>()); let mut st: Vec<Stick> = [(0, 1), (1, 2), (3, 4), (4, 5), (2, 5)].iter().map(|&(i, j)| Stick { cj: rgb(0x60A0C0), ..Stick::new(i, j, 0.12, rgb(0x707070)) }).collect(); st[4].rj = 0.4; v.set_sticks(&st); v.set_arrows(&[[0.; 4], [0., 0., 0., 0.], [-1., 0.6, 0.3, 0.], [0., -1.2, 0.5, 0.], [0.; 4], [0.; 4], [0.; 4], [0.; 4]]); v.arrow_radius = 0.07;
    let big = Target::new(&gl, w * 4, h * 4, true); let small = Target::new(&gl, w, h, true); cam.resize(w, h); cam.fit(&p); cam.look([0.3, 0.4, 1.], [0., 1., 0.]);
    for persp in [false, true] { cam.persp = persp; if persp { cam.zoom *= 0.8; cam.fov = 1.2; } let mut shot = |t: &Target, cam: &Camera, on: bool| { v.smooth = on; t.bind(); gl.clear(0xFFFFFFFF); v.draw(cam); (t.pixels(), t.depths()) };
        let (hard, dh) = shot(&small, &cam, false); let (soft, ds) = shot(&small, &cam, true); gpu::write_png(&format!("debug/checks/smooth_{}.png", if persp { "persp" } else { "ortho" }), w, h, &soft); gpu::write_png(&format!("debug/checks/hard_{}.png", if persp { "persp" } else { "ortho" }), w, h, &hard); let mut c4 = cam.clone(); c4.resize(w * 4, h * 4); let (b, _) = shot(&big, &c4, false);
        let refr: Vec<[f32; 3]> = (0..(w * h) as usize).map(|i| { let (x, y) = (i % w as usize, i / w as usize); std::array::from_fn(|c| (0..16).map(|k| b[(y * 4 + k / 4) * 4 * w as usize + x * 4 + k % 4][c] as f32).sum::<f32>() / 16.) }).collect();
        let edge: Vec<usize> = (0..refr.len()).filter(|&i| (0..3).any(|c| (hard[i][c] as f32 - refr[i][c]).abs() > 12.)).collect(); let rms = |a: &[[u8; 4]]| (edge.iter().map(|&i| (0..3).map(|c| (a[i][c] as f32 - refr[i][c]).powi(2)).sum::<f32>()).sum::<f32>() / (3 * edge.len()) as f32).sqrt();
        let err: Vec<[u8; 4]> = (0..refr.len()).map(|i| { let e = (0..3).map(|c| (soft[i][c] as f32 - refr[i][c]).abs()).fold(0., f32::max) as u8; [e, e, e, 255] }).collect(); gpu::write_png(&format!("debug/checks/smooth_error_{}.png", if persp { "persp" } else { "ortho" }), w, h, &err);
        let changed = (0..hard.len()).filter(|&i| hard[i] != soft[i]).count(); println!("smooth persp={persp}: rms error on {} edge pixels {:.1} hard, {:.1} soft (of 255); {changed} pixels changed", edge.len(), rms(&hard), rms(&soft)); let nd = (0..dh.len()).filter(|&i| (dh[i] - ds[i]).abs() > 1e-2).count(); assert!(rms(&soft) < 0.4 * rms(&hard) && nd <= edge.len(), "soft outlines are off: {nd} depths changed"); }
    win.target().bind(); gl.check("smooth");
}

/// The eye inside a long wide stick: only back faces of the bounding box are in front of us.
fn inside(win: &mut Window) { let gl = win.gl.clone(); let font = Gui::new(&gl).font().clone(); let mut v = GraphView::new(&gl, &font); let mut cam = Camera::new(); cam.resize(640, 480); cam.persp = true; v.set_pos(&[[0., 0., -9., 0.1], [2., 0., 9., 0.1], [-3., 0., -8., 1.]]); v.set_points(&[[2, rgb(0xFFFF00)]]); v.set_sticks(&[Stick::new(0, 1, 0.2, rgb(0x60C060))]); cam.zoom = 1.; cam.radius = 10.; win.target().bind(); gl.clear(0xFFFFFFFF); v.draw(&cam); save(win, "near"); let n = win.target().depths().iter().filter(|&&d| d < 1.).count(); println!("stick passing the eye: {n} pixels covered"); assert!(n > 3000, "stick beside the eye vanished"); }

fn labels(win: &mut Window) {
    let gl = win.gl.clone(); let font = Gui::new(&gl).font().clone(); let mut v = GraphView::new(&gl, &font); let mut cam = Camera::new(); cam.resize(640, 480); let p: Vec<[f32; 4]> = (0..12).map(|i| [(i % 4) as f32 * 2., (i / 4) as f32 * 2., 0., 0.6]).collect(); v.set_pos(&p); v.set_points(&(0..12).map(|i| [i, rgb(0xC0C0C0)]).collect::<Vec<_>>()); let s: Vec<String> = (0..12).map(|i| format!("C{i}")).collect(); v.set_labels(s.iter().enumerate().map(|(i, s)| (i, s.as_str()))); v.set_arrows(&(0..12).map(|i| [0.1 * i as f32, 1., 0.3, 0.]).collect::<Vec<_>>()); cam.fit(&p);
    let mut l = Lines::new(&gl); l.aabb([-1., -1., -1.], [7., 5., 1.], 1.5, rgb(0x808080)); l.axes([-1., -1., -1.], 2., 3.); l.dashed([0., 0., 1.], [6., 4., 1.], 12, 2., rgb(0xD06000)); l.upload(); let mut m = Mesh::new(&gl); m.quad([[-1., -1., -1.], [7., -1., -1.], [7., 5., -1.], [-1., 5., -1.]], 0x6040A0FF); m.upload(); cam.look([0.3, 0.3, 1.], [0., 1., 0.]);
    win.target().bind(); gl.clear(0xFFFFFFFF); v.draw(&cam); l.draw(&cam); m.draw(&cam); save(win, "labels"); gl.check("labels, lines, mesh");
}

fn compute(win: &Window) { if !win.gl.has_compute() { println!("compute: NOT TESTED, no OpenGL 4.3 here"); return; }
    let gl = &win.gl; let s = Shader::compute(gl, "layout(local_size_x=32) in; layout(rgba32f,binding=0) uniform image2D P; void main(){ ivec2 i=ivec2(gl_GlobalInvocationID.xy); vec4 p=imageLoad(P,i); imageStore(P,i,p*2.+vec4(0,0,0,1)); }"); let mut a = gpu::Array4::new(gl, 3000); a.upload(&(0..3000).map(|i| [i as f32, 0., 0., 0.]).collect::<Vec<_>>()); s.dispatch(&[&a.tex], [32, a.tex.h as u32, 1]); let r = a.read(); let bad = r.iter().enumerate().filter(|(i, v)| **v != [2. * *i as f32, 0., 0., 1.]).count(); println!("compute: {} values, {bad} wrong", r.len()); assert_eq!((r.len(), bad), (3000, 0)); }
