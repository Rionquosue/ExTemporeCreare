//! The Brush tool's live strokes: raster painting into a splotch while the pen moves
//! (`vectorcraft_engine::cmd::rasterpaint`). The stroke lives beside the session, under
//! its own lock ([`sessions::with_stroke`]), from the pen going down ([`begin`]) to its release
//! ([`end`]), so the session answers other calls while it is painted; meanwhile [`add`] paints the points the pen
//! reached and [`pixels`] hands the app the stroke's layer to draw over the canvas. The splotch's
//! decoded pixels are kept after a stroke, so the next stroke on it starts at once.

use serde_json::{Value, json};
use vectorcraft_engine::cmd::rasterpaint::{self, Stroke};

use crate::calls::{guarded, guarded_stroke};
use crate::sessions::{self, Bridge};

/// The splotch area and size of a stroke as JSON.
fn frame_json(stroke: &Stroke) -> Value {
    let (area, w, h, target) = stroke.frame();
    json!({ "x": area.x0, "y": area.y0, "width": area.width(), "height": area.height(), "pixelsWide": w, "pixelsHigh": h, "splotch": target.map(|id| id.0) })
}

/// The pen went down: get the stroke and its splotch ready (`params` as `paint.stroke` takes them,
/// without `points`, which come through [`add`]; with `"idle"`, the ms since the last stroke was
/// kept, its wet ink moves on by them instead of by the samples' clock) → `{"x", "y", "width", "height" (the
/// splotch's document area), "pixelsWide", "pixelsHigh", "splotch": id | null (new)}`. A stroke
/// left from before is dropped.
pub fn begin(handle: i64, params: &str) -> String {
    sessions::with_stroke(handle, |live| *live = None);
    let mut begun = None;
    let answer = guarded(handle, |b: &mut Bridge| {
        let p: Value = serde_json::from_str(params).map_err(|e| format!("params: {e}"))?;
        let stroke = rasterpaint::begin(&b.session, &p, b.splotch_cache.as_ref()).map_err(|e| e.to_string())?;
        let frame = frame_json(&stroke);
        begun = Some(stroke);
        Ok(frame)
    });
    sessions::with_stroke(handle, |live| *live = begun);
    answer
}

/// Paint the stroke on to `points` (`[[x, y, pressure?]…]`, document points) → `{"painted": [x,
/// y, width, height] | null}`, the splotch pixels this call painted.
pub fn add(handle: i64, points: &str) -> String {
    guarded_stroke(handle, |live| {
        let v: Value = serde_json::from_str(points).map_err(|e| format!("points: {e}"))?;
        let pts = rasterpaint::points_of(&v, "paint").map_err(|e| e.to_string())?;
        let stroke = live.as_mut().ok_or("no stroke is being painted")?;
        Ok(json!({ "painted": stroke.add(&pts) }))
    })
}

/// The stroke's layer over splotch pixels `x`, `y`, `width` × `height`: premultiplied RGBA, rows
/// top to bottom (an Android `ARGB_8888` bitmap's layout). `None`: no session or no stroke.
pub fn pixels(handle: i64, x: u32, y: u32, width: u32, height: u32) -> Option<Vec<u8>> {
    let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        sessions::with_stroke(handle, |live| live.as_ref().map(|s| s.layer_pixels(x, y, width, height))).flatten()
    }));
    run.ok().flatten()
}

/// The pen was released: lay the stroke over its splotch and keep it in the document, one undo
/// step → `{"id", "created", "width", "height"}`.
pub fn end(handle: i64) -> String {
    let live = sessions::with_stroke(handle, Option::take).flatten();
    guarded(handle, |b: &mut Bridge| {
        let stroke = live.ok_or("no stroke is being painted")?;
        let (answer, decoded) = stroke.finish(&mut b.session).map_err(|e| e.to_string())?;
        b.splotch_cache = Some(decoded);
        Ok(answer)
    })
}

/// Let `ms` milliseconds pass for the stroke's wet ink (`inkLoad` above 0), while the pen is
/// held still or after release while it dries → `{"painted": [x, y, width, height] | null (the
/// splotch pixels it changed), "dry": bool}`.
pub fn step(handle: i64, ms: f64) -> String {
    guarded_stroke(handle, |live| {
        let stroke = live.as_mut().ok_or("no stroke is being painted")?;
        let painted = stroke.tick(if ms.is_finite() { ms.clamp(0.0, 1000.0) } else { 0.0 });
        Ok(json!({ "painted": painted, "dry": stroke.is_dry() }))
    })
}

/// The longest [`dry`] works at a time, ms: a stroke that starts meanwhile waits no longer.
const DRY_SLICE_MS: u128 = 6;

/// Between strokes: let the last stroke's wet ink dry on, a slice of work at a time, up to `ms`
/// milliseconds after it was kept, so that the next stroke needn't make up the whole pause. What it
/// finds is the same either way → `{"more": bool (call again at once), "dry": bool (nothing left to
/// do)}`.
pub fn dry(handle: i64, ms: f64) -> String {
    let mut taken = None;
    let answer = guarded(handle, |b: &mut Bridge| {
        let doc = b.session.doc().ok().map(|st| &st.doc);
        taken = b.splotch_cache.as_mut().zip(doc).and_then(|(c, doc)| c.take_drying(doc));
        Ok(json!({ "more": false, "dry": true }))
    });
    let Some(mut drying) = taken else { return answer };
    // The session answers other calls meanwhile.
    let start = std::time::Instant::now();
    let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let ms = if ms.is_finite() { ms.max(0.0) } else { 0.0 };
        let (more, dry) = drying.run(ms, || start.elapsed().as_millis() >= DRY_SLICE_MS);
        (more, dry, drying)
    }));
    guarded(handle, |b: &mut Bridge| {
        let (more, dry, drying) = run.map_err(|_| "the ink could not dry on")?;
        if let Some(cache) = &mut b.splotch_cache {
            cache.put_drying(drying);
        }
        Ok(json!({ "more": more, "dry": dry }))
    })
}

/// Drop the stroke being painted, changing nothing → `true`.
pub fn cancel(handle: i64) -> String {
    guarded_stroke(handle, |live| {
        *live = None;
        Ok(Value::Bool(true))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(text: &str) -> Value {
        let v: Value = serde_json::from_str(text).unwrap();
        v.get("ok").cloned().unwrap_or_else(|| panic!("{text}"))
    }

    #[test]
    fn a_live_stroke_paints_shows_and_keeps() {
        let h = sessions::create();
        ok(&crate::calls::execute(h, "file.new", r#"{"width": 400, "height": 400}"#));
        let params = json!({"view": {"x": 0, "y": 0, "width": 200, "height": 100}, "zoom": 2, "size": 20, "color": "#00ff00"});
        let frame = ok(&begin(h, &params.to_string()));
        assert_eq!((frame["pixelsWide"].as_u64(), frame["splotch"].is_null()), (Some(480), true));
        let painted = ok(&add(h, "[[50, 50, 1], [80, 50, 1]]"))["painted"].clone();
        let [x, y, w, hh] = [0, 1, 2, 3].map(|i| painted[i].as_u64().unwrap() as u32);
        let layer = pixels(h, x, y, w, hh).unwrap();
        assert!(layer.chunks(4).any(|p| p == [0, 255, 0, 255]), "the stroke's layer shows live");
        let kept = ok(&end(h));
        assert_eq!(kept["created"], true);
        assert!(pixels(h, 0, 0, 1, 1).is_none(), "no stroke after the release");
        // The next stroke over the same view paints the same splotch.
        let again = ok(&begin(h, &params.to_string()));
        assert_eq!(again["splotch"], kept["id"]);
        ok(&cancel(h));
        sessions::destroy(h);
    }

    #[test]
    fn the_paper_remembers_where_water_has_been() {
        let h = sessions::create();
        ok(&crate::calls::execute(h, "file.new", r#"{"width": 400, "height": 400}"#));
        let view = json!({"x": 0, "y": 0, "width": 200, "height": 100});
        let wet = |pts: Value| json!({"view": view, "zoom": 2, "size": 16, "color": "#203010", "spacing": 5, "inkLoad": 70, "spread": 30, "darkEdge": 0, "points": pts});
        let memory = |h: i64| {
            sessions::with(h, |b| {
                let st = b.session.doc().unwrap();
                let mut found = None;
                st.doc.walk(|n| {
                    if let Some((_, _, _, xf)) = vectorcraft_engine::cmd::rasterpaint::block_of(n) {
                        found = found.take().or_else(|| n.extras().wetted.clone().map(|k| (k, xf.inverse())));
                    }
                });
                let (key, to_px) = found?;
                Some((key.clone(), image::load_from_memory(&st.doc.images.get(&key)?.bytes).ok()?.to_luma8(), to_px))
            })
            .flatten()
        };
        // A wet stroke leaves the paper's memory beside its pixels, wet under the stroke only.
        ok(&crate::calls::execute(h, "paint.stroke", &wet(json!([[20, 50, 1, 0], [180, 50, 1, 400]])).to_string()));
        let (key, first, to_px) = memory(h).expect("the splotch has a paper memory");
        // The memory at document point (x, y).
        let px = |m: &image::GrayImage, x: f64, y: f64| {
            let q = to_px * vectorcraft_geom::Point::new(x, y);
            m.get_pixel(q.x as u32, q.y as u32).0[0]
        };
        assert!(px(&first, 100.0, 50.0) > 0 && px(&first, 100.0, 95.0) == 0, "wet under the stroke only");
        // It is saved in the file with the layer and read back.
        let saved = sessions::with(h, |b| etcfile::save_file(&b.session.doc().unwrap().doc)).unwrap();
        let loaded = etcfile::load_file(&saved).unwrap();
        assert!(loaded.doc.images.contains_key(&key), "saved with the layer");
        // A crossing stroke adds to it; undo takes that back.
        ok(&crate::calls::execute(h, "paint.stroke", &wet(json!([[100, 10, 1, 0], [100, 90, 1, 300]])).to_string()));
        let (_, second, _) = memory(h).unwrap();
        assert!(px(&second, 100.0, 20.0) > 0 && px(&second, 100.0, 50.0) >= px(&first, 100.0, 50.0), "the crossing stroke is remembered too");
        ok(&crate::calls::execute(h, "edit.undo", "{}"));
        let (_, undone, _) = memory(h).unwrap();
        assert_eq!(undone.as_raw(), first.as_raw(), "undone with its stroke");
        sessions::destroy(h);
    }
}

// GLOSSARY
// - `frame_json`: a stroke's splotch area and size as JSON.
// - `begin`: the pen went down: get the stroke and its splotch ready.
// - `add`: paint the stroke on to more points → the pixels painted.
// - `pixels`: the stroke's live layer over a region, premultiplied RGBA.
// - `step`: let time pass for the stroke's wet ink → the pixels it changed and whether it is dry.
// - `dry`, `DRY_SLICE_MS`: between strokes, let the last stroke's ink dry on a slice at a time.
// - `end`: the pen was released: keep the stroke, one undo step.
// - `cancel`: drop the stroke being painted.
