//! Replay fixed Inkflow strokes through the application bridge. See docs/optimization/profiling-and-validation.md.
use etcbridge::{calls, colors, create, destroy, files, paint, panels};
use serde_json::{Value, json};
use std::io::Write;
use std::time::Instant;

fn ok(t: &str) -> Value {
    let v: Value = serde_json::from_str(t).unwrap();
    v.get("ok").cloned().unwrap_or_else(|| panic!("{t}"))
}
fn hash(b: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64 ^ b.len() as u64;
    let (w, rest) = b.as_chunks::<8>();
    for c in w {
        h = (h.rotate_left(5) ^ u64::from_le_bytes(*c)).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
    for c in rest {
        h = (h.rotate_left(5) ^ u64::from(*c)).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
    h ^ (h >> 29)
}
#[derive(Default)]
struct Times(std::collections::BTreeMap<&'static str, (u32, f64, f64)>);
impl Times {
    fn run<T>(&mut self, k: &'static str, f: impl FnOnce() -> T) -> T {
        let t = Instant::now();
        let r = f();
        let ms = t.elapsed().as_secs_f64() * 1e3;
        let e = self.0.entry(k).or_default();
        *e = (e.0 + 1, e.1 + ms, e.2.max(ms));
        r
    }
}

static PICS: std::sync::Mutex<std::collections::BTreeMap<(i64, u64), Vec<u8>>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());
struct Run {
    h: i64,
    out: String,
    t: Times,
    view: Value,
    zoom: f64,
    clock: f64,
    kept: Option<f64>,
    canvas: Vec<u8>,
    size: (usize, usize),
    pixels: u64,
    tmp: String,
}
fn standard() -> Value {
    json!({"tip":"bristle","tipAngleFrom":"direction","grain":"paper","grainStrength":70,"size":40,"hardness":100,"spacing":1,"tipRoundness":70,
        "inkLoad":70,"inkDensity":80,"bristleCount":64,"bristleLength":100,"bristleStiffness":100,"speedSize":60,"speedFlow":30,"taperIn":60,"taperOut":0,"streamline":20,"pressureOpacity":30})
}
fn wet() -> Value {
    with(
        standard(),
        json!({"hardness":0,"inkLoad":100,"speedSize":40,"speedFlow":10}),
    )
}
fn dry() -> Value {
    with(
        standard(),
        json!({"inkLoad":30,"inkDensity":100,"speedSize":40}),
    )
}
fn brush() -> Value {
    json!({"size":20,"hardness":80,"spacing":25,"flow":100,"opacity":100,"pressureSize":true})
}
fn with(mut a: Value, b: Value) -> Value {
    for (k, v) in b.as_object().unwrap() {
        a[k] = v.clone();
    }
    a
}
type Pt = [f64; 4]; // x, y, pressure, ms from the stroke's start
/// A wavy stroke of `ms` from (x, y), `w` wide and `a` high.
fn wave(x: f64, y: f64, w: f64, a: f64, ms: f64) -> Vec<Pt> {
    let n = (ms / 8.) as usize;
    (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            let p = 0.35 + 0.6 * (std::f64::consts::PI * t).sin().powf(0.7);
            [
                x + w * t,
                y + a * (std::f64::consts::TAU * t).sin(),
                p,
                8. * i as f64,
            ]
        })
        .collect()
}
impl Run {
    fn new(name: &str, doc: Value, paper: Option<&str>) -> Self {
        let h = create();
        ok(&calls::execute(h, "file.new", &doc.to_string()));
        if let Some(p) = paper {
            ok(&calls::execute(
                h,
                "document.setup",
                &json!({"paper": p}).to_string(),
            ));
        }
        let tmp = format!(
            "{}/tmp-{name}-{}",
            std::env::args().nth(1).unwrap(),
            std::process::id()
        );
        std::fs::create_dir(&tmp).unwrap();
        Self {
            h,
            out: String::new(),
            t: Times::default(),
            view: json!({"x":0,"y":0,"width":1600,"height":1100}),
            zoom: 1.,
            clock: 50_000.,
            kept: None,
            canvas: vec![],
            size: (0, 0),
            pixels: 0,
            tmp,
        }
    }
    fn note(&mut self, what: &str, v: u64) {
        self.out.push_str(&format!("{what} {v:016x}\n"));
    }
    fn paste(&mut self, answer: &str) {
        let v = ok(answer);
        let Some(r) = v["painted"].as_array() else {
            return;
        };
        let [x, y, w, h] = [0, 1, 2, 3].map(|i| r[i].as_u64().unwrap() as usize);
        if w == 0 || h == 0 {
            return;
        }
        let hd = self.h;
        let px = self
            .t
            .run("pixels", || {
                paint::pixels(hd, x as u32, y as u32, w as u32, h as u32)
            })
            .unwrap();
        self.pixels += (w * h) as u64;
        let (cw, ch) = self.size;
        for row in 0..h.min(ch - y) {
            let n = w.min(cw - x) * 4;
            self.canvas[((y + row) * cw + x) * 4..][..n].copy_from_slice(&px[row * w * 4..][..n]);
        }
    }
    fn live(&mut self) {
        let v = hash(&self.canvas);
        self.note("live", v);
    }
    /// One stroke as the app paints it: a sample every 8 ms, a wet step every 16, then `drying` ms of
    /// drying, then kept. `every`: canvas hash each so many samples.
    fn stroke(&mut self, brush: &Value, pts: &[Pt], drying: f64, pause: f64, cancel: bool) {
        let hd = self.h;
        // The pause as the app spends it: every 16 ms of it a few slices of drying, in real order.

        if self.kept.is_some() && std::env::var_os("NOAHEAD").is_none() {
            let mut t = 0.;
            'pause: while t < pause {
                loop {
                    let at = self.clock + t - self.kept.unwrap();
                    let a = ok(&self.t.run("dry slice", || paint::dry(hd, at)));
                    if a["dry"] == true {
                        break 'pause;
                    }
                    if a["more"] != true {
                        break;
                    }
                }
                t += 16.;
            }
        }
        self.clock += pause;
        let is_wet = brush.get("inkLoad").is_some();
        let mut p = with(brush.clone(), json!({"view": self.view, "zoom": self.zoom}));
        if is_wet {
            p["idle"] = json!(self.kept.map_or(0., |k| (self.clock - k).max(0.)));
        }
        let f = ok(&self.t.run("begin", || paint::begin(hd, &p.to_string())));
        self.size = (
            f["pixelsWide"].as_u64().unwrap() as usize,
            f["pixelsHigh"].as_u64().unwrap() as usize,
        );
        self.canvas = vec![0; self.size.0 * self.size.1 * 4];
        let start = self.clock;
        for (i, q) in pts.iter().enumerate() {
            let tilt = if i % 40 < 20 {
                json!([Value::Null, Value::Null])
            } else {
                json!([-20.0, 25.0])
            };
            let s = json!([[q[0], q[1], q[2], start + q[3], tilt[0], tilt[1]]]).to_string();
            let a = self.t.run(if i == 0 { "add first" } else { "add" }, || {
                paint::add(hd, &s)
            });
            self.paste(&a);
            if is_wet && i % 2 == 1 {
                let a = self.t.run("step", || paint::step(hd, 16.));
                self.paste(&a);
            }
            if i % 4 == 3 {
                self.live();
            }
        }
        self.clock = start + pts.last().unwrap()[3];
        if cancel {
            ok(&paint::cancel(hd));
            return;
        }
        if is_wet {
            let a = self.t.run("add", || paint::add(hd, "[]"));
            self.paste(&a);
            self.live();
            let mut left = drying;
            while left > 0. {
                let a = self.t.run("step", || paint::step(hd, 16.));
                self.paste(&a);
                if (left / 16.) as u32 % 8 == 0 {
                    self.live();
                }
                left -= 16.;
                self.clock += 16.;
                if ok(&a)["dry"] == true {
                    break;
                }
            }
            self.live();
        }
        ok(&self.t.run("end", || paint::end(hd)));
        self.kept = Some(self.clock);
        self.render();
    }
    fn render(&mut self) {
        let hd = self.h;
        let v = self.view.clone();
        let n = |k: &str| v[k].as_f64().unwrap();
        let z = self.zoom;
        let (w, h) = ((n("width") * z) as u32, (n("height") * z) as u32);
        let px = self
            .t
            .run("render", || calls::render(hd, n("x"), n("y"), w, h, z))
            .unwrap();
        let v = hash(&px);
        self.note("render", v);
    }
    fn thumbs(&mut self) {
        let rows = ok(&panels::layers(self.h))["rows"].clone();
        for r in rows.as_array().unwrap() {
            let (hd, id) = (self.h, r["id"].as_u64().unwrap());
            let px = {
                let key = (hd, id);
                let mut pics = PICS.lock().unwrap();
                let shown = self.t.run("thumbnail", || {
                    panels::fresh_thumbnail(hd, id, 112, pics.contains_key(&key))
                });
                match shown {
                    panels::Thumbnail::Nothing => {
                        pics.remove(&key);
                    }
                    panels::Thumbnail::Same => {
                        self.t.run("thumbnail same", || ());
                    }
                    panels::Thumbnail::Made(px) => {
                        pics.insert(key, px);
                    }
                }
                // What the kept picture must equal: one made anew.
                let plain = panels::thumbnail(hd, id, 112);
                assert_eq!(pics.get(&key).cloned(), plain, "row {id}");
                plain
            };
            if let Some(px) = px {
                self.note("thumbnail", hash(&px));
            }
        }
    }
    fn cmd(&mut self, c: &str, p: Value) -> Value {
        ok(&calls::execute(self.h, c, &p.to_string()))
    }
    /// The document as saved: every image's decoded pixels and the layers.
    fn saved(&mut self) {
        let a = ok(&files::save(
            self.h,
            "copy",
            &json!({"path": "content://x/a.etc", "format": "etc"}).to_string(),
            &self.tmp,
        ));
        for f in a["files"].as_array().unwrap() {
            let bytes = std::fs::read(f["temp"].as_str().unwrap()).unwrap();
            let doc = etcfile::load_file(&bytes).unwrap().doc;
            self.out
                .push_str(&format!("# file bytes {}\n", bytes.len()));
            let mut keys: Vec<_> = doc.images.iter().collect();
            keys.sort_by(|a, b| a.0.cmp(b.0));
            for (k, blob) in keys {
                let img = image::load_from_memory(&blob.bytes).unwrap().to_rgba8();
                let (n, v) = (blob.bytes.len(), hash(img.as_raw()));
                self.out.push_str(&format!("# png {k} {n}\n"));
                self.note(&format!("image {k}"), v);
                if std::env::var_os("KEEP").is_some() {
                    img.save(format!("{}/{k}.png", self.tmp)).unwrap();
                }
            }
            let layers = serde_json::to_string(&doc.layers).unwrap();
            self.note("layers", hash(layers.as_bytes()));
        }
        files::save_finish(self.h, false, "");
    }
    /// A pointer stroke of the active engine tool, → ids created.
    fn point(&mut self, pts: &[Pt], section: &'static str) -> Value {
        let hd = self.h;
        let view = json!({"zoom": self.zoom, "viewport": self.view}).to_string();
        let mut created = Value::Null;
        for (i, q) in pts.iter().enumerate() {
            let kind = if i == 0 {
                "down"
            } else if i + 1 == pts.len() {
                "up"
            } else {
                "drag"
            };
            let ev = json!({"kind": kind, "pos": {"x": q[0], "y": q[1]}, "pressure": q[2], "pen": {"tilt": [10.0 + 20. * q[2], -15.0]}}).to_string();
            let a = self
                .t
                .run(if kind == "up" { "pointer up" } else { section }, || {
                    calls::pointer(hd, &ev, &view)
                });
            created = ok(&a)["created"].clone();
            let o = self.t.run("overlays", || calls::overlays(hd, &view));
            self.note("overlay", hash(o.as_bytes()));
        }
        created
    }
}
fn doc() -> Value {
    json!({"width": 1600, "height": 1100})
}
fn ink_three(name: &str, b: Value, paper: Option<&str>) -> Run {
    let mut r = Run::new(name, doc(), paper);
    r.stroke(&b, &wave(250., 450., 1000., 120., 2000.), 1000., 0., false);
    r.stroke(&b, &wave(300., 520., 900., -150., 2000.), 400., 700., false);
    r.stroke(
        &b,
        &wave(260., 600., 1000., 180., 2000.),
        4000.,
        1500.,
        false,
    );
    r.saved();
    r
}
fn case(name: &str) -> Run {
    let size = |b: Value, s: f64| with(b, json!({"size": s}));
    match name {
        "std40" => ink_three(name, standard(), None),
        "std202" => ink_three(name, size(standard(), 202.), None),
        "wet40" => ink_three(name, wet(), None),
        "wet202" => ink_three(name, size(wet(), 202.), None),
        "dry60" => ink_three(name, size(dry(), 60.), Some("felt")),
        "yunlong60" => ink_three(
            name,
            with(
                standard(),
                json!({"size": 60, "taperOut": 80, "spacing": 30}),
            ),
            Some("yunlong"),
        ),
        "xuan60" => ink_three(
            name,
            with(
                wet(),
                json!({"size": 60, "opacity": 55, "color": "#a03010"}),
            ),
            Some("xuan"),
        ),
        // Light over dark, a pause longer than any drying, strokes let go while wet, a tap, a cancelled stroke, undo and redo between.
        "mixed" => {
            let mut r = Run::new(name, doc(), Some("cotton"));
            let (dark, light) = (
                size(standard(), 70.),
                with(
                    wet(),
                    json!({"size": 50, "color": "#f8f0d0", "opacity": 80}),
                ),
            );
            r.stroke(&dark, &wave(300., 400., 700., 100., 900.), 300., 0., false);
            r.stroke(
                &light,
                &wave(320., 380., 650., 160., 900.),
                300.,
                200.,
                false,
            );
            r.stroke(&light, &wave(320., 480., 650., -160., 300.), 0., 60., false);
            r.stroke(&light, &[[600., 400., 0.7, 0.]], 500., 90., false);
            r.stroke(&light, &wave(500., 300., 100., 160., 400.), 0., 50., true);
            r.stroke(
                &light,
                &wave(500., 300., 100., 160., 400.),
                200.,
                350.,
                false,
            );
            r.cmd("edit.undo", json!({}));
            r.render();
            r.stroke(
                &light,
                &wave(700., 300., 100., 160., 400.),
                200.,
                350.,
                false,
            );
            r.cmd("edit.undo", json!({}));
            r.cmd("edit.redo", json!({}));
            r.render();
            r.stroke(
                &light,
                &wave(700., 350., -300., 160., 400.),
                200.,
                350.,
                false,
            );
            r.stroke(
                &light,
                &wave(700., 350., -300., 100., 400.),
                600.,
                60_000.,
                false,
            );
            r.thumbs();
            r.saved();
            r
        }
        // Many quick strokes one after the other over the same place.
        "quick40" | "quick202" => {
            let mut r = Run::new(name, doc(), None);
            let b = size(standard(), if name == "quick40" { 40. } else { 202. });
            for i in 0..(if name == "quick40" { 12 } else { 6 }) {
                let f = f64::from(i);
                r.stroke(
                    &b,
                    &wave(300. + 40. * f, 300. + 50. * f, 500., 60., 250.),
                    if i % 3 == 0 { 160. } else { 0. },
                    120.,
                    false,
                );
            }
            r.saved();
            r
        }
        "mask" => {
            let mut r = Run::new(name, doc(), None);
            let id = r.cmd(
                "shape.rectangle",
                json!({"x": 200, "y": 200, "width": 900, "height": 600}),
            )["id"]
                .clone();
            r.cmd("paint.setFill", json!({"ids": [id], "color": "#207040"}));
            r.render();
            let row = ok(&panels::layers(r.h))["rows"][0]["id"].clone();
            r.cmd("transparency.makeOpacityMask", json!({"ids": [row]}));
            r.stroke(
                &with(standard(), json!({"size": 90, "color": "#404040"})),
                &wave(300., 450., 700., 100., 800.),
                300.,
                0.,
                false,
            );
            r.stroke(
                &with(brush(), json!({"size": 60, "color": "#ffffff"})),
                &wave(300., 500., 700., 100., 800.),
                0.,
                100.,
                false,
            );
            r.cmd("transparency.stopEditingOpacityMask", json!({}));
            r.render();
            r.thumbs();
            r.saved();
            r
        }
        "brush12" => {
            let mut r = Run::new(name, doc(), None);
            let kinds = [
                json!({}),
                json!({"size": 120, "hardness": 20, "opacity": 40, "color": "#3060c0"}),
                json!({"tipAngleFrom": "direction", "tipRoundness": 30, "grain": "paper", "wetEdges": 60, "size": 50}),
                json!({"speedSize": 60, "taperIn": 80, "taperOut": 120, "streamline": 50, "pressureFlow": 50, "size": 40}),
            ];
            for i in 0..12 {
                let f = f64::from(i);
                r.stroke(
                    &with(brush(), kinds[i as usize % 4].clone()),
                    &wave(200. + 20. * f, 200. + 50. * f, 900., 60., 500.),
                    0.,
                    150.,
                    false,
                );
                r.thumbs();
            }
            r.view = json!({"x": 300, "y": 250, "width": 533, "height": 366});
            r.zoom = 3.;
            r.stroke(
                &brush(),
                &wave(350., 350., 300., 40., 500.),
                0.,
                150.,
                false,
            );
            r.view = json!({"x": 100, "y": 120, "width": 1600, "height": 1100});
            r.zoom = 1.;
            r.render();
            r.saved();
            r
        }
        "zoomink" => {
            let mut r = Run::new(name, doc(), Some("fine"));
            r.zoom = 3.;
            r.view = json!({"x": 300, "y": 250, "width": 533, "height": 366});
            for i in 0..3 {
                r.stroke(
                    &size(wet(), 80.),
                    &wave(380., 350. + 20. * f64::from(i), 300., 40., 600.),
                    300.,
                    250.,
                    false,
                );
            }
            r.saved();
            r
        }
        "pencil" => {
            let mut r = Run::new(name, doc(), None);
            let hd = r.h;
            ok(&calls::select_tool(hd, "paintbrush", "{}"));
            let params = json!({"angle":0,"roundness":100,"size":1,"shape":"ellipse","variation":[0,0,0],"modes":["fixed","fixed","fixed"],"cone":20});
            for (i, s) in [1.0, 6.0, 12.0].into_iter().enumerate() {
                r.cmd("edit.undoGroup.begin", json!({"label": "Pencil"}));
                let edited = calls::execute(
                    hd,
                    "brush.options",
                    &json!({"name":"Pencil Tip","params":params}).to_string(),
                );
                if !edited.contains("\"ok\"") {
                    r.cmd(
                        "brush.new",
                        json!({"type":"calligraphic","name":"Pencil Tip","params":params}),
                    );
                }
                r.cmd("brush.setCurrent", json!({"name":"Pencil Tip"}));
                let ids = r.point(
                    &wave(250., 300. + 120. * i as f64, 1000., 90., 2000.),
                    "pointer",
                );
                r.cmd("stroke.set", json!({"ids": ids, "weight": s}));
                r.cmd("effect.apply", json!({"ids": ids, "effect":"stylize.pencilGrain","params":{"scale":0.6,"strength":60}}));
                r.cmd("edit.undoGroup.end", json!({}));
                r.render();
                r.thumbs();
            }
            ok(&calls::select_tool(hd, "eraser", "{}"));
            ok(&calls::set_tool_option(hd, "size", "40"));
            r.point(&wave(400., 200., 100., 500., 800.), "eraser");
            r.render();
            // The Marker's chisel tip, turned by the pen.
            ok(&calls::select_tool(hd, "paintbrush", "{}"));
            let params = json!({"angle":0,"roundness":20,"size":1,"shape":"rectangle","variation":[180,0,0],"modes":["bearing","fixed","fixed"]});
            r.cmd(
                "brush.new",
                json!({"type":"calligraphic","name":"Marker Tip","params":params}),
            );
            r.cmd("brush.setCurrent", json!({"name":"Marker Tip"}));
            let ids = r.point(&wave(250., 700., 1000., 90., 1000.), "pointer");
            r.cmd("stroke.set", json!({"ids": ids, "weight": 20}));
            r.cmd(
                "effect.apply",
                json!({"ids": ids, "effect":"stylize.feather","params":{"radius":3}}),
            );
            r.render();
            r.thumbs();
            r.saved();
            r
        }
        "filters" => {
            let mut r = Run::new(name, doc(), None);
            r.stroke(
                &with(brush(), json!({"size": 90, "color": "#c04020"})),
                &wave(200., 300., 1000., 100., 600.),
                0.,
                0.,
                false,
            );
            r.stroke(
                &size(standard(), 80.),
                &wave(200., 600., 1000., 100., 600.),
                200.,
                100.,
                false,
            );
            let id = r.cmd(
                "shape.ellipse",
                json!({"x": 700, "y": 300, "width": 500, "height": 500}),
            )["id"]
                .clone();
            r.cmd("paint.setFill", json!({"ids": [id], "color": "#2050a0"}));
            r.render();
            let list = r.cmd("filter.list", json!({}));
            for want in ["artistic.coloredPencil", "artistic.cutout"] {
                assert!(
                    list["filters"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|f| f["effect"] == want),
                    "{want} in {list}"
                );
                r.cmd("filter.new", json!({"effect": want}));
                let hd = r.h;
                let px =
                    r.t.run(
                        if want.ends_with("Pencil") {
                            "render coloredPencil"
                        } else {
                            "render cutout"
                        },
                        || calls::render(hd, 0., 0., 1600, 1100, 1.),
                    )
                    .unwrap();
                r.note(want, hash(&px));
                let px =
                    r.t.run("render filter zoom 2", || {
                        calls::render(hd, 300., 200., 1600, 1100, 2.)
                    })
                    .unwrap();
                r.note(want, hash(&px));
                r.cmd("edit.undo", json!({}));
            }
            r
        }
        _ => panic!("no case {name}"),
    }
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    const CASES: &[&str] = &[
        "brush12",
        "dry60",
        "filters",
        "mask",
        "mixed",
        "pencil",
        "quick202",
        "quick40",
        "std202",
        "std40",
        "wet202",
        "wet40",
        "xuan60",
        "yunlong60",
        "zoomink",
    ];
    if a.is_empty() || a[1..].iter().any(|name| !CASES.contains(&name.as_str())) {
        eprintln!(
            "Usage: inkflow_replay OUTDIR [CASE ...]\nCases: {}",
            CASES.join(" ")
        );
        std::process::exit(2);
    }
    let cases: Vec<_> = if a.len() == 1 {
        CASES.to_vec()
    } else {
        a[1..].iter().map(String::as_str).collect()
    };
    std::fs::create_dir_all(&a[0]).unwrap();
    calls::set_presets_root(&std::env::var("PRESETS").unwrap_or_default());
    for name in cases {
        etc_ink::profile::reset();
        etc_ink::profile::set_enabled(true);
        let t = Instant::now();
        let mut r = case(name);
        let total = t.elapsed().as_secs_f64();
        let _ = colors::paint_defaults(r.h);
        std::fs::write(format!("{}/{name}.txt", a[0]), &r.out).unwrap();
        let mut f = std::fs::File::create(format!("{}/{name}.times", a[0])).unwrap();
        writeln!(
            f,
            "{name}: {total:.2} s, live pixels fetched {:.1} M",
            r.pixels as f64 / 1e6
        )
        .unwrap();
        for (k, (n, sum, max)) in &r.t.0 {
            writeln!(f, "  {k:24} {n:5}x {sum:10.1} ms  longest {max:8.1}").unwrap();
        }
        for s in etc_ink::profile::report().1 {
            writeln!(
                f,
                "  . {:22} {:5}x {:10.1} ms  longest {:8.1}",
                s.name, s.calls, s.total_ms, s.max_ms
            )
            .unwrap();
        }
        print!(
            "{}",
            std::fs::read_to_string(format!("{}/{name}.times", a[0])).unwrap()
        );
        if std::env::var_os("KEEP").is_none() {
            let _ = std::fs::remove_dir_all(&r.tmp);
        }
        r.out.clear();
        destroy(r.h);
    }
}
