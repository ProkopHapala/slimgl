//! All widgets, a 100,000-row table, a plot kept as an image, and the cache flag. F12 shows what is cached and what gets rebuilt. Ctrl and + or - changes the size of the GUI.
//! cargo run --release --example gui [-- --shot out.png]
use slimgl::{gui::*, sys::key, *};
use std::fmt::Write;

fn main() {
    let mut win = Window::from_args("slimgl: gui", 1100, 700); let mut gui = Gui::new(&win.gl);
    // --- plain widgets
    let p = gui.window("Controls", 20, 20, 300);
    let freq = gui.slider(p, "frequency", 3., 0.5, 20.); let damp = gui.slider(p, "damping", 0.8, 0., 5.); let nmode = gui.int_slider(p, "harmonics", 3, 1, 12);
    let r = gui.row(p); let reset = gui.button(r, "Reset"); let copy = gui.button(r, "Copy to log");
    let g = gui.group(p, "Appearance"); let fill = gui.check(g, "fill under curve", true); let color = gui.choice(g, "colour", &["amber", "cyan", "green"], 0); let width = gui.number(g, "line width", 1.5, 0.02);
    let name = gui.text(p, "title", "damped wave"); gui.tip(freq, "drag the bar\ndouble-click or right-click to type\nTab: next field"); let msg = gui.label(p, "drag a slider; double-click to type");
    // --- plot: many primitives, changes rarely -> kept as an image
    let pw = gui.window("Plot (Cache::Image)", 340, 20, 460); let plot = gui.canvas(pw, 260); gui.cache(plot, Cache::Image);
    // --- table: only visible rows are ever formatted
    let tw = gui.window("Table, 100000 rows", 820, 20, 262); let table = gui.table(tw, &[("i", 6, false), ("x", 8, false), ("f(x)", 10, true)], 24); let mut user: std::collections::HashMap<usize, String> = Default::default();
    // --- lists and a scrolled group
    let lw = gui.window("Lists", 20, 300, 300); gui.dock(lw, Side::Bottom, 240); gui.set_docked(lw, false); /* the button in its title docks it */ let names: Vec<String> = ["bonds", "angles", "torsions", "inversions", "non-covalent", "surface", "electrostatics", "tip"].map(String::from).to_vec(); let rf: Vec<&str> = names.iter().map(|s| s.as_str()).collect(); let list = gui.list(lw, &rf, 5, true); gui.select(list, 0); gui.select(list, 3);
    let sc = gui.scroll(lw, 120); for i in 0..60 { gui.slider(sc, &format!("coef_{i:02}"), (i as f64 * 0.7).sin(), -1., 1.); }
    let sw = gui.window("Status (Cache::Live)", 340, 330, 460); let stat = gui.label(sw, ""); let log = gui.label(sw, "log:"); gui.cache(stat, Cache::Live);
    let mut dirty = true; let f = |g: &Gui, x: f64| (1..=g.value(nmode) as usize).map(|k| (x * g.value(freq) * k as f64).sin() / k as f64).sum::<f64>() * (-x * g.value(damp)).exp();
    while win.pump(!gui.needs_redraw() && !dirty) {
        for e in std::mem::take(&mut win.events) { if gui.handle(&e) { continue; } match e { Event::KeyDown { key: key::F12, .. } => gui.debug = !gui.debug, Event::KeyDown { key: k, mods, .. } if mods & key::CTRL != 0 => { let d = match k as u8 { b'+' | b'=' => 0.25, b'-' => -0.25, _ => 0. }; let s = (gui.scale() + d).clamp(0.75, 3.); gui.set_scale(s); } _ => {} } }
        for ev in gui.events() { match ev {
            Ev::Click(i) if i == reset => { gui.set_value(freq, 3.); gui.set_value(damp, 0.8); gui.set_value(nmode, 3.); dirty = true; }
            Ev::Click(i) if i == copy => { let s = format!("log: f={:.2} d={:.2} n={}", gui.value(freq), gui.value(damp), gui.value(nmode)); gui.set_label(log, &s); }
            Ev::Cell { row, text, .. } => { user.insert(row, text); }
            Ev::Select(i, k) if i == list => { let s = format!("{} is now {}", names[k], if gui.is_selected(list, k) { "on" } else { "off" }); gui.set_label(msg, &s); }
            Ev::Text(..) | Ev::Value(..) | Ev::Check(..) | Ev::Select(..) | Ev::Paint(_) => dirty = true, _ => {} } }
        if dirty { dirty = false; let c = [rgb(0xFFC040), rgb(0x40D0FF), rgb(0x60E070)][gui.selected(color).unwrap()]; let (t, lw, on) = (gui.get(name).text.clone(), gui.value(width) as f32, gui.checked(fill)); let y: Vec<f64> = (0..=440).map(|i| f(&gui, i as f64 / 440. * 5.)).collect(); let m = y.iter().fold(1e-9f64, |a, b| a.max(b.abs()));
            gui.paint(plot, |d, w, h| { let (x0, h2) = (0., h * 0.5); let sy = (h2 - 24.) / m as f32; for i in 1..10 { let x = w * i as f32 / 10.; d.rect(x, 0., 1., h, 0x30FFFFFF); d.text(x + 2., h - 16., 6.5, 0xFFA0A0A0, &format!("{:.1}", i as f32 * 0.5)); } d.rect(0., h2, w, 1., 0x80FFFFFF);
                let p = |i: usize| [x0 + i as f32 * w / 440., h2 - y[i] as f32 * sy]; if on { for x in 0..w as usize { let q = p((x as f32 / w * 440.) as usize); d.rect(x as f32, q[1].min(h2), 1., (q[1] - h2).abs(), alpha(c, 50)); } } d.polyline((0..=440).map(p), lw, c); d.text(8., 4., 12., 0xFFFFFFFF, &t); }); }
        gui.fill_table(table, 100_000, |r, c, s| match c { 0 => write!(s, "{r}").unwrap(), 1 => write!(s, "{:.4}", r as f64 * 1e-4).unwrap(), _ => match user.get(&r) { Some(t) => s.push_str(t), None => write!(s, "{:.6}", (r as f64 * 1e-3).sin()).unwrap() } });
        let q = gui.stats; let s = format!("frame {} cpu {:.2} ms gpu {:.2} ms rebuilt {}", win.frame, win.cpu_ms, win.gpu_ms, q.rebuilt); gui.edit_item(stat, |i| i.label = s);
        win.begin(rgb(0x15181C)); gui.draw(); win.swap();
    }
}
