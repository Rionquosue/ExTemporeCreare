//! The engine sessions the UI holds, by handle. A handle is a plain number the Kotlin side keeps;
//! the session itself stays here, so no pointer crosses the JNI boundary.

use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use vectorcraft_engine::Session;

/// One open engine session, with the save it is waiting to finish ([`crate::files::save`]), the
/// objects and the document the pointer's last press found ([`crate::calls::pointer`]), the last
/// painted splotch's decoded pixels ([`crate::paint`]), what each row's last thumbnail was made of
/// ([`crate::panels::fresh_thumbnail`]), and the document [`crate::calls::mark`] remembered.
pub struct Bridge {
    pub session: Session,
    pub pending: Option<crate::files::PendingSave>,
    pub gesture_ids: Option<std::collections::HashSet<u64>>,
    pub gesture_doc: Option<Arc<vectorcraft_doc::Document>>,
    pub splotch_cache: Option<vectorcraft_engine::cmd::rasterpaint::Decoded>,
    pub marked_doc: Option<Arc<vectorcraft_doc::Document>>,
    pub thumbnails: HashMap<u64, crate::panels::Shown>,
}

/// The Brush stroke being painted ([`crate::paint`]).
pub type Live = Option<vectorcraft_engine::cmd::rasterpaint::Stroke>;

/// A session, and its stroke under a lock of its own, so painting never holds up the other calls.
#[derive(Clone)]
struct Open {
    bridge: Arc<Mutex<Bridge>>,
    stroke: Arc<Mutex<Live>>,
}

/// The next handle to give out (0 is never a valid handle).
static NEXT: AtomicI64 = AtomicI64::new(1);

fn table() -> &'static Mutex<HashMap<i64, Open>> {
    static TABLE: OnceLock<Mutex<HashMap<i64, Open>>> = OnceLock::new();
    TABLE.get_or_init(Default::default)
}

/// Open a new session; returns its handle.
pub fn create() -> i64 {
    let handle = NEXT.fetch_add(1, Ordering::Relaxed);
    let bridge = Bridge { session: Session::new(), pending: None, gesture_ids: None, gesture_doc: None, splotch_cache: None, marked_doc: None, thumbnails: HashMap::new() };
    table().lock().unwrap_or_else(|e| e.into_inner()).insert(handle, Open { bridge: Arc::new(Mutex::new(bridge)), stroke: Arc::default() });
    handle
}

/// Close session `handle` (an unknown handle is ignored).
pub fn destroy(handle: i64) {
    table().lock().unwrap_or_else(|e| e.into_inner()).remove(&handle);
}

/// Run `f` on session `handle`; `None` when there is no such session.
pub fn with<T>(handle: i64, f: impl FnOnce(&mut Bridge) -> T) -> Option<T> {
    let open = table().lock().unwrap_or_else(|e| e.into_inner()).get(&handle).cloned()?;
    let mut guard = open.bridge.lock().unwrap_or_else(|e| e.into_inner());
    Some(f(&mut guard))
}

/// Run `f` on the stroke session `handle` is painting, without holding the session; `None` when
/// there is no such session. Never call it from inside [`with`], nor [`with`] from inside it.
pub fn with_stroke<T>(handle: i64, f: impl FnOnce(&mut Live) -> T) -> Option<T> {
    let open = table().lock().unwrap_or_else(|e| e.into_inner()).get(&handle).cloned()?;
    let mut guard = open.stroke.lock().unwrap_or_else(|e| e.into_inner());
    Some(f(&mut guard))
}

// GLOSSARY
// - `Bridge`: one open engine session and its pending save; `marked_doc`: the document `calls::mark` remembered; `thumbnails`: what each row's last one was made of.
// - `Live`: the Brush stroke being painted. `Open`: a session and its stroke, each under its own lock.
// - `NEXT`: the next handle to give out.
// - `table`: the open sessions by handle.
// - `create`: open a session and return its handle.
// - `destroy`: close a session.
// - `with`: run a closure on a session by handle.
// - `with_stroke`: run a closure on a session's live stroke by handle, the session itself free meanwhile.
