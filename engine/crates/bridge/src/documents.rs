//! New documents and the artwork camera saved with them (`uistandards.md` §5.3, §12).
//!
//! - [`new_document`]: the New Document dialog's settings → `file.new`. An **infinite** canvas is a
//!   document without artboards (`filestandard.md` §7A: no artboard, no bounds); the artboard
//!   `file.new` makes is removed before the document's history starts, so it can't be undone back.
//! - [`view`] / [`set_view`]: the camera the document keeps (`DocState::view`), written into the
//!   `.etc` on save and read back on open; the UI sets it before saving.
//! - [`documents`]: the open documents and which have unsaved changes.
//! - [`set_history_budget`]: the most memory undo steps may keep (the Settings page).

use serde_json::{Value, json};
use vectorcraft_doc::SavedView;
use vectorcraft_geom::Point;

use crate::calls::guarded;
use crate::sessions::Bridge;

/// Make a new document from `settings` (`{"name", "infinite": bool, "width", "height" (pt;
/// finite), "units"?, "colorMode"?: "rgb"|"cmyk", "profile"? (a profile of that mode; without it the
/// working space), "ppi"?, "paper"?, "customPaper"?, "paperColor"? (as `document.setup` takes
/// them)}`) → `{"infinite", "artboards"}`.
pub fn new_document(handle: i64, settings: &str) -> String {
    guarded(handle, |b: &mut Bridge| {
        let p: Value = serde_json::from_str(settings).map_err(|e| format!("settings: {e}"))?;
        let infinite = p.get("infinite").and_then(Value::as_bool).unwrap_or(false);
        let stock = match p.get("paper") {
            None => None,
            Some(v) if v == "blank" => None,
            Some(v) => Some(serde_json::from_value::<vectorcraft_doc::paper::PaperStock>(v.clone()).map_err(|_| "unknown paper".to_string())?),
        };
        let mut params = json!({});
        for (from, to) in [("name", "name"), ("width", "width"), ("height", "height"), ("units", "units"), ("colorMode", "colorMode"), ("ppi", "rasterEffectsPpi")] {
            if let Some(v) = p.get(from).filter(|v| !v.is_null()) {
                params[to] = v.clone();
            }
        }
        b.session.execute("file.new", &params).map_err(|e| e.to_string())?;
        if infinite {
            b.session.edit("New Document", |d, _| {
                d.artboards.clear();
                Ok(())
            }).map_err(|e| e.to_string())?;
        }
        let given = |k: &str| p.get(k).filter(|v| !v.is_null());
        if let Some(profile) = given("profile") {
            let model = if p.get("colorMode").is_some_and(|m| m == "cmyk") { "cmyk" } else { "rgb" };
            b.session.execute("edit.assignProfile", &json!({ model: profile })).map_err(|e| e.to_string())?;
        }
        if let Some(color) = given("paperColor") {
            b.session.execute("document.setup", &json!({ "paperColor": color })).map_err(|e| e.to_string())?;
        }
        if let Some(paper) = stock {
            // A fresh sheet per document; the seed is saved with the file.
            let seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos() as u64)
                .wrapping_mul(0x9E37_79B9_7F4A_7C15);
            b.session.execute("document.setup", &json!({ "paper": paper, "customPaper": p.get("customPaper") })).map_err(|e| e.to_string())?;
            b.session.edit("Paper", |d, _| {
                d.setup.paper_seed = seed;
                Ok(())
            }).map_err(|e| e.to_string())?;
            // The sheet's first page ahead of its first frame.
            let side = |k: &str| p.get(k).and_then(Value::as_f64).filter(|_| !infinite).unwrap_or(1536.0);
            let (width, height) = (side("width"), side("height"));
            std::thread::spawn(move || paper.prepare(seed, width, height));
        }
        // The new document's history starts here (a plain finite one has none yet).
        if infinite || stock.is_some() || given("profile").is_some() || given("paperColor").is_some() {
            b.session.execute("edit.clearHistory", &json!({})).map_err(|e| e.to_string())?;
        }
        // Nothing is drawn yet: there is nothing to save.
        b.session.doc_mut().map_err(|e| e.to_string())?.mark_saved();
        let artboards = b.session.doc().map(|st| st.doc.artboards.len()).unwrap_or(0);
        Ok(json!({ "infinite": artboards == 0, "artboards": artboards }))
    })
}

/// The camera the active document keeps → `{"x", "y" (the view's centre), "zoom"}`, or null when
/// it keeps none.
pub fn view(handle: i64) -> String {
    guarded(handle, |b: &mut Bridge| {
        let st = b.session.doc().map_err(|e| e.to_string())?;
        Ok(st.view.as_ref().map_or(Value::Null, |v| json!({ "x": v.center.x, "y": v.center.y, "zoom": v.zoom, "rotation": v.rotation, "flipped": v.flipped })))
    })
}

/// Keep `camera` (`{"x", "y", "zoom", "rotation"? (degrees, clockwise), "flipped"? (View Flip)}`)
/// as the active document's camera, saved with it (not an undo step) → true.
pub fn set_view(handle: i64, camera: &str) -> String {
    guarded(handle, |b: &mut Bridge| {
        let v: Value = serde_json::from_str(camera).map_err(|e| format!("camera: {e}"))?;
        let n = |k: &str| v.get(k).and_then(Value::as_f64).filter(|n| n.is_finite());
        let (x, y, zoom) = match (n("x"), n("y"), n("zoom").filter(|z| *z > 0.0)) {
            (Some(x), Some(y), Some(z)) => (x, y, z),
            _ => return Err("camera is {x, y, zoom}, zoom above 0".into()),
        };
        let rotation = n("rotation").unwrap_or(0.0);
        let flipped = v.get("flipped").and_then(Value::as_bool).unwrap_or(false);
        let st = b.session.doc_mut().map_err(|e| e.to_string())?;
        st.view = Some(SavedView { name: "Artwork".into(), center: Point::new(x, y), zoom, rotation, flipped });
        Ok(Value::Bool(true))
    })
}

/// The open documents, in order → `[{"index", "title", "path" (its file's URI, or null),
/// "modified" (unsaved changes), "active"}]`.
pub fn documents(handle: i64) -> String {
    guarded(handle, |b: &mut Bridge| {
        let active = b.session.active_index();
        let row = |(i, d): (usize, &vectorcraft_engine::DocState)| json!({ "index": i, "title": d.title(), "path": d.path, "modified": d.is_dirty(), "active": active == Some(i) });
        Ok(b.session.documents().iter().enumerate().map(row).collect::<Vec<_>>().into())
    })
}

/// Let the undo steps of the open documents keep at most `bytes` of memory together →
/// `{"budget"}` in bytes. The oldest steps over it go.
pub fn set_history_budget(handle: i64, bytes: i64) -> String {
    guarded(handle, |b: &mut Bridge| {
        let bytes = usize::try_from(bytes).ok().filter(|n| *n > 0).ok_or("the undo memory is a number of bytes above 0")?;
        b.session.set_history_budget(bytes);
        Ok(json!({ "budget": bytes }))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{calls, files, paint, sessions};

    fn ok(text: &str) -> Value {
        let v: Value = serde_json::from_str(text).unwrap();
        v.get("ok").cloned().unwrap_or_else(|| panic!("{text}"))
    }

    #[test]
    fn an_infinite_canvas_draws_paints_exports_and_round_trips() {
        let h = sessions::create();
        let made = ok(&new_document(h, r#"{"name": "Sketch", "infinite": true, "paper": "felt"}"#));
        assert_eq!(made, json!({"infinite": true, "artboards": 0}));
        assert_eq!(ok(&calls::state(h))["canvas"], "infinite");
        assert!(serde_json::from_str::<Value>(&calls::execute(h, "edit.undo", "{}")).unwrap().get("ok").is_none(), "nothing to undo back to an artboard");
        ok(&calls::execute(h, "shape.rectangle", r#"{"x": -500, "y": -300, "width": 100, "height": 80}"#));
        let px = calls::render(h, -520.0, -320.0, 140, 120, 1.0).expect("renders without artboards");
        assert!(px.chunks(4).any(|p| p[3] != 0));
        ok(&paint::begin(h, r#"{"view": {"x": -600, "y": -400, "width": 400, "height": 300}, "zoom": 1, "size": 10}"#));
        ok(&paint::add(h, "[[-450, -250, 1], [-400, -250, 1]]"));
        ok(&paint::end(h));
        let slices = ok(&calls::execute(h, "export.slice.list", "{}"));
        assert!(slices["contentBounds"].is_object(), "content bounds without artboards");
        ok(&calls::select_tool(h, "fillArea", "{}"));
        for kind in ["down", "up"] {
            ok(&calls::pointer(h, &json!({"kind": kind, "pos": {"x": 900, "y": 900}}).to_string(), "{}"));
        }
        ok(&set_view(h, r#"{"x": -450, "y": -260, "zoom": 2.5, "rotation": 30, "flipped": true}"#));
        // Save through temporary files and open again: still infinite, camera kept.
        let dir = std::env::temp_dir().join(format!("etc-bridge-infinite-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join("sketch.etc");
        let saved = ok(&files::save(h, "saveAs", &json!({"path": target.to_string_lossy()}).to_string(), &dir.to_string_lossy()));
        let temp = saved["files"][0]["temp"].as_str().unwrap().to_string();
        std::fs::rename(&temp, &target).unwrap();
        ok(&files::save_finish(h, true, ""));
        let h2 = sessions::create();
        ok(&files::open(h2, &target.to_string_lossy(), "sketch.etc", &target.to_string_lossy()));
        assert_eq!(ok(&calls::state(h2))["canvas"], "infinite");
        assert_eq!(ok(&calls::execute(h2, "document.setup", "{}"))["paper"], "felt");
        assert_eq!(ok(&view(h2)), json!({"x": -450.0, "y": -260.0, "zoom": 2.5, "rotation": 30.0, "flipped": true}));
        sessions::destroy(h);
        sessions::destroy(h2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn wet_paper_follows_the_document_or_the_brush_even_on_blank() {
        let stroke = |paper: &str, ink: &str| {
            let h = sessions::create();
            ok(&new_document(h, &json!({"width":128,"height":128,"paper":paper}).to_string()));
            let args = json!({"view":{"x":0,"y":0,"width":128,"height":128},"zoom":1,
                "size":18,"color":"#213544","inkPaper":ink,"inkLoad":70,"granulation":100,
                "points":[[20,50,1,0],[100,60,1,400]]});
            ok(&calls::execute(h, "paint.stroke", &args.to_string()));
            ok(&calls::execute(h, "document.setup", r#"{"paper":"blank"}"#));
            let pixels = calls::render(h,0.,0.,128,128,1.).unwrap();
            sessions::destroy(h);
            pixels
        };
        let soft = stroke("blank","document");
        assert!(soft == stroke("cotton","soft"));
        let felt = stroke("felt","document");
        assert!(felt == stroke("blank","felt"));
        assert!(soft != felt);
        assert!(stroke("gold","document") == stroke("blank","xuan"));
    }

    #[test]
    fn paper_switches_without_changing_art() {
        let h = sessions::create();
        ok(&new_document(h, r#"{"width":128,"height":128,"paper":"blank"}"#));
        let draw = || calls::render(h,0.,0.,64,64,1.).unwrap();
        let blank = draw();
        let mut seen = Vec::new();
        for paper in ["soft","xuan","gold","yunlong","fine","cotton","felt"] {
            ok(&calls::execute(h, "document.setup", &json!({"paper":paper}).to_string()));
            let pixels = draw();
            assert!(pixels != blank);
            let exported = sessions::with(h, |b| {
                let doc = &b.session.doc().unwrap().doc;
                vectorcraft_render::Renderer::new().render_region(
                    doc, vectorcraft_geom::Rect::new(0.,0.,64.,64.), 1., false,
                ).pixels
            }).unwrap();
            assert!(exported == pixels);
            let offset = calls::render(h, 16., 16., 32, 32, 1.).unwrap();
            for row in 0..32 {
                let start = 4*((row+16)*64+16);
                assert_eq!(&offset[row*128..(row+1)*128], &pixels[start..start+128]);
            }
            assert!(!seen.contains(&pixels));
            seen.push(pixels);
        }
        ok(&calls::execute(h, "document.setup", r#"{"paper":"blank"}"#));
        assert_eq!(draw(),blank);
        sessions::destroy(h);
    }

    #[test]
    fn a_finite_document_takes_its_size_and_background() {
        let h = sessions::create();
        ok(&new_document(h, r##"{"name": "Card", "width": 500, "height": 300, "paperColor": "#204060", "profile": "Display P3"}"##));
        let st = ok(&calls::state(h));
        assert_eq!((st["canvas"].as_str(), st["artboards"][0]["width"].as_f64()), (Some("finite"), Some(500.0)));
        sessions::destroy(h);
        let h = sessions::create();
        ok(&new_document(h, r#"{"name": "Clear", "width": 500, "height": 300}"#));
        sessions::destroy(h);
    }
}

// GLOSSARY
// - `new_document`: the New Document dialog's settings → a finite or infinite document.
// - `view`: the camera the active document keeps.
// - `set_view`: keep a camera with the document, saved with it.
// - `documents`: the open documents and which have unsaved changes.
// - `set_history_budget`: the most memory the open documents' undo steps may keep.
