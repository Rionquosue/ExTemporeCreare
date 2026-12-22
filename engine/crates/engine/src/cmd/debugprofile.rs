//! Section timing of the brush and wet ink path for debugging (`debug.profile`): switch it on,
//! read the figures, reset or switch it off. The timer lives in `etc_ink::profile`; the app's
//! ADB hook (`ProfileReceiver`) calls this and returns the report over ADB.

use serde_json::{Value, json};

use super::{CommandSpec, Result, Session, always, bad, cmd};

const C: &str = "debug.profile";

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        query "debug.profile",
        "Profile brush sections",
        [],
        None,
        "{action?: \"on\"|\"off\"|\"reset\"|\"report\" (report by default)} section timing of the brush and wet ink path → {enabled, windowMs (since switched on or reset), sections: [{name, calls, totalMs, meanMs, maxMs}]}; sections nest (wet.add includes brush.advance, strands.trace, sheet.tick), so totals are inclusive",
        always,
        profile
    )]
}

fn profile(_: &mut Session, p: &Value) -> Result<Value> {
    use etc_ink::profile as prof;
    match p.get("action").and_then(Value::as_str).unwrap_or("report") {
        "on" => prof::set_enabled(true),
        "off" => prof::set_enabled(false),
        "reset" => prof::reset(),
        "report" => {}
        other => return Err(bad(C, &format!("unknown action `{other}` (on, off, reset, report)"))),
    }
    let (window, figures) = prof::report();
    let sections: Vec<Value> = figures
        .iter()
        .map(|f| {
            json!({
                "name": f.name,
                "calls": f.calls,
                "totalMs": round(f.total_ms),
                "meanMs": round(f.total_ms / f.calls.max(1) as f64),
                "maxMs": round(f.max_ms),
            })
        })
        .collect();
    Ok(json!({"enabled": prof::enabled(), "windowMs": round(window), "sections": sections}))
}

fn round(ms: f64) -> f64 {
    (ms * 1000.).round() / 1000.
}

// GLOSSARY
// - C: "debug.profile". specs(): the command. profile(session, params): switch, reset or report the section timing.
// - round(ms): to the microsecond.
