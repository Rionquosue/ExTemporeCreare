package com.extemporecreare.app.components.tools

import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.extemporecreare.app.components.debug.Profiler
import com.extemporecreare.app.components.engine.EngineBridge
import org.json.JSONArray
import org.json.JSONObject
import java.nio.ByteBuffer
import java.util.concurrent.ConcurrentLinkedQueue
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicReference

/**
 * A raster painting tool (Brush, Ink Brush): it paints as a raster painting app's brush paints; nothing it paints is
 * vector art. The moment the pen goes down the stroke's **splotch** is ready: a raster area the size
 * of the current view plus a buffer, at the zoom's resolution, or an existing splotch that already
 * covers the view at about this zoom. The stroke is painted dab by dab as the pen moves, its layer
 * ([live], [livePixels]) drawn by the canvas over the document, and kept in the splotch on release
 * as one undo step (engine `paint.stroke`'s live form through `EngineBridge.paintBegin` …
 * `paintEnd`).
 *
 * The engine work of a stroke (getting it ready, its dabs, the wet ink's steps, the live pixels and
 * keeping it) runs in order on one worker thread, so neither the pen nor the canvas's frames wait on
 * the simulation. What it reaches comes back as [Event]s, which [tick] takes in on the UI thread
 * before each frame; the canvas takes the finished pixels with [takeFrame]. Only [settle],
 * [deactivate] and [setLocked], which need the document as the strokes leave it, wait for the worker.
 *
 * The size is in screen pixels. [setLocked] locks the splotch painted last as the canvas: every
 * stroke paints it whatever the view (it takes in the whole view when the view goes past it), and
 * the size is in its own pixels, so zooming no longer changes it. The engine's Hand tool stays
 * chosen underneath and gets no input. The canvas passes the view's frame in the view state as
 * `"viewport": {"x", "y", "width", "height"}` (document points) with its `"zoom"`.
 */
abstract class RasterStrokeTool<S : ToolSettings>(name: String, store: ToolSettingsStore, read: (JSONObject) -> S) : EngineTool<S>(name, store, read) {

    /** Whether the stroke lays wet ink, which moves on after the pen. */
    protected abstract val wetInk: Boolean

    /** The brush for the engine's `paint.stroke`. */
    protected abstract fun strokeJson(): JSONObject

    /** A stroke being painted: its splotch's document area and pixel size. */
    data class LiveStroke(val x: Double, val y: Double, val width: Double, val height: Double, val pixelsWide: Int, val pixelsHigh: Int)

    /** Live pixels of stroke [of] for the canvas: splotch region ([x], [y], [width] × [height]) as premultiplied RGBA in [pixels]. */
    class Frame(val of: LiveStroke, val x: Int, val y: Int, val width: Int, val height: Int, val pixels: ByteBuffer)

    /** What the worker reached, in order: a stroke is ready to show, one ended (kept, dropped or never ready), or a dab failed. */
    private sealed interface Event {
        class Began(val stroke: LiveStroke) : Event
        class Ended(val result: ToolResult) : Event
        class Failed(val message: String) : Event
    }

    /** The stroke being painted, for the canvas to draw, or `null` (UI thread). */
    var live: LiveStroke? = null
        private set

    /** The locked splotch's id, or `null` when the canvas isn't locked (Compose state: the settings window follows it). */
    var locked: Long? by mutableStateOf(null)
        private set

    /** The splotch the last stroke was kept in. */
    @Volatile private var lastSplotch: Long? = null

    /** The pen is down on a stroke; when the wet ink last moved on (ms of uptime; UI thread). */
    private var open = false
    private var lastTick = 0L

    /** Strokes begun and not yet ended by the worker. */
    private val unfinished = AtomicInteger(0)

    /** Whether a stroke the pen has left isn't part of the document yet: its ink is drying or it is still being painted. */
    val drying: Boolean get() = unfinished.get() > if (open) 1 else 0

    /** Whether the canvas should call [passTime] every frame for the stroke's wet ink to move on. */
    val wantsFrames: Boolean get() = live != null && wetInk

    /** The stroke's engine work, in order, off the UI thread. */
    private val worker = Executors.newSingleThreadExecutor { r -> Thread(r, "brush-ink").apply { isDaemon = true } }

    /** Worker only: the stroke being painted, its pixels painted since the last [Frame] was fetched, when its ink began to dry (0: the pen is down) and when the last stroke was kept (ms of uptime). */
    private var painting: LiveStroke? = null
    private var pending: IntArray? = null
    private var dryingSince = 0L
    private var keptAt = 0L

    /** Brings [dryOn] back to the worker after a while. */
    private val later by lazy { Handler(Looper.getMainLooper()) }

    /** The latest fetched pixels, until the canvas takes them; a wet step is under way; what the worker reached, until [tick]. */
    private val frame = AtomicReference<Frame?>(null)
    private val stepping = AtomicBoolean(false)
    private val events = ConcurrentLinkedQueue<Event>()

    /** Called on the worker when there are new pixels or [Event]s; the canvas redraws. */
    @Volatile var onFrame: (() -> Unit)? = null

    override fun engineToolId(): String = "hand"

    override fun pointer(engine: EngineBridge, event: ToolPointer, viewJson: String): ToolResult = when (event.kind) {
        ToolPointer.Kind.DOWN -> start(engine, event, viewJson)
        ToolPointer.Kind.DRAG -> {
            if (open) queue(engine, event)
            ToolResult.NONE
        }
        ToolPointer.Kind.UP -> {
            if (open) release(engine, event)
            open = false
            ToolResult.NONE
        }
        ToolPointer.Kind.MOVE -> ToolResult.NONE
    }

    override fun deactivate(engine: EngineBridge): ToolResult {
        val kept = settle(engine)
        if (open) {
            open = false
            waitFor { if (painting != null) cancelNow(engine) }
            drain()
        }
        return kept ?: super.deactivate(engine)
    }

    /** Run [job] on the worker after the work queued before it, and wait for its result. */
    private fun <T> waitFor(job: () -> T): T = worker.submit<T> { job() }.get()

    /** Tell the UI thread what the worker reached. */
    private fun post(event: Event) {
        events.add(event)
        onFrame?.invoke()
    }

    /** Paint on to [event]'s point on the worker. */
    private fun queue(engine: EngineBridge, event: ToolPointer) = worker.execute {
        if (painting == null) return@execute
        paintTo(engine, event).error?.let { post(Event.Failed(it)) }
        fetch(engine)
    }

    /** The pen was lifted at [event]: a dry stroke is kept, wet ink begins to dry ([passTime]). */
    private fun release(engine: EngineBridge, event: ToolPointer) = worker.execute {
        if (painting == null) return@execute
        val failed = paintTo(engine, event).error
        when {
            wetInk -> {
                failed?.let { post(Event.Failed(it)) }
                // No points: the pen is up, and the taper it held back is painted.
                EngineAnswer(engine.paintAdd("[]")).okObject?.optJSONArray("painted")?.let { r -> markDirty(IntArray(4) { r.optInt(it) }) }
                dryingSince = SystemClock.uptimeMillis()
                fetch(engine)
            }
            failed != null -> cancelNow(engine, failed)
            else -> finishNow(engine)
        }
    }

    /**
     * Worker only: when the canvas took the last [Frame], fetch the pixels painted since into a new
     * one and tell the canvas; otherwise they wait, joined with later ones.
     */
    private fun fetch(engine: EngineBridge) {
        val d = pending ?: return
        val stroke = painting ?: return
        if (frame.get() != null) return
        val (x, y, w, h) = d.toList()
        pending = null
        if (w <= 0 || h <= 0) return
        val buffer = EngineBridge.renderBuffer(w, h)
        if (Profiler.time("worker.pixels") { engine.paintPixels(x, y, w, h, buffer) }) {
            frame.set(Frame(stroke, x, y, w, h, buffer))
            onFrame?.invoke()
        }
    }

    /** The live stroke's newest pixels for the canvas to copy in, or `null`; the worker may fetch more once they are taken. */
    fun takeFrame(): Frame? = if (frame.get()?.of === live) frame.getAndSet(null) else null

    /**
     * Take in what the worker reached, before a frame is drawn → the result of a stroke that ended or
     * a dab that failed, or `null`. One result a call: the canvas draws a stroke that ended before the
     * next one shows.
     */
    fun tick(): ToolResult? {
        while (true) {
            val reached = take(events.poll() ?: break) ?: continue
            if (events.isNotEmpty()) onFrame?.invoke()
            return reached
        }
        return null
    }

    /**
     * Let time pass for the stroke's wet ink at [now] (ms of uptime): its ink moves on, and once dry
     * (or after [MAX_DRYING_MS]) the stroke is kept. The worker calls [onFrame] when that gave new pixels.
     */
    fun passTime(engine: EngineBridge, now: Long) {
        if (!wantsFrames) return
        // One step at a time on the worker, over the time since the last one began.
        if (!stepping.compareAndSet(false, true)) return
        val ms = if (lastTick == 0L) 0L else (now - lastTick).coerceIn(0L, 100L)
        lastTick = now
        val queued = System.nanoTime()
        worker.execute {
            try {
                if (painting == null) return@execute
                Profiler.record("worker.stepWait", System.nanoTime() - queued)
                val answer = EngineAnswer(Profiler.time("worker.step") { engine.paintStep(ms.toDouble()) }).okObject ?: return@execute
                answer.optJSONArray("painted")?.let { r -> markDirty(IntArray(4) { r.optInt(it) }) }
                if (dryingSince > 0 && (answer.optBoolean("dry") || SystemClock.uptimeMillis() - dryingSince > MAX_DRYING_MS)) finishNow(engine) else fetch(engine)
            } finally {
                stepping.set(false)
            }
        }
    }

    /** UI thread: take in one [event] → the result to show, or `null`. */
    private fun take(event: Event): ToolResult? = when (event) {
        is Event.Began -> {
            live = event.stroke
            lastTick = 0L
            null
        }
        // The canvas holds the stroke's last pixels until a render includes it.
        is Event.Ended -> {
            live = null
            event.result
        }
        is Event.Failed -> ToolResult.failed(event.message)
    }

    /** UI thread: take in everything the worker reached → its results as one, or `null`. */
    private fun drain(): ToolResult? {
        val results = generateSequence { events.poll() }.mapNotNull(::take).toList()
        if (results.size < 2) return results.firstOrNull()
        val created = JSONArray()
        for (r in results) for (i in 0 until r.created.length()) created.put(r.created.get(i))
        return ToolResult(created = created, error = results.firstNotNullOfOrNull { it.error }, changed = results.any { it.changed })
    }

    /** Keep the strokes the pen has left that are still painted or drying now (their ink settles at once) → the result, or `null` when there were none. */
    fun settle(engine: EngineBridge): ToolResult? {
        if (drying) waitFor { if (painting != null && dryingSince > 0) finishNow(engine) }
        return drain()
    }

    /** Lock the splotch painted last as the canvas ([on]), or unlock it → an error message when there is none to lock. */
    fun setLocked(on: Boolean): ToolResult {
        // A stroke on its way into its splotch counts as painted.
        if (drying) waitFor { }
        if (!on) {
            locked = null
            return ToolResult.NONE
        }
        val id = lastSplotch ?: return ToolResult.failed("Paint a stroke first: the lock keeps the splotch painted last")
        locked = id
        return ToolResult.NONE
    }

    /** Another document is open: its canvas isn't locked, and no splotch of it was painted. */
    fun documentChanged() {
        locked = null
        lastSplotch = null
    }

    /** The pen went down: on the worker, keep a stroke still drying, get the new one and its splotch ready and paint the first dab. */
    private fun start(engine: EngineBridge, event: ToolPointer, viewJson: String): ToolResult {
        val view = runCatching { JSONObject(viewJson) }.getOrNull()
        val frame = view?.optJSONObject("viewport") ?: return ToolResult.failed("The brush needs the view's frame to make its canvas")
        val params = strokeJson().put("view", frame).put("zoom", view.optDouble("zoom", 1.0))
        val splotch = locked?.also { params.put("locked", it) }
        val dropped = open
        open = true
        unfinished.incrementAndGet()
        worker.execute {
            if (painting != null) if (dropped) cancelNow(engine) else finishNow(engine)
            // The ink before this stroke moves on by the time since it was kept, not by what the worker lagged behind.
            if (wetInk) params.put("idle", if (keptAt == 0L) 0L else ((event.time ?: 0L) - keptAt).coerceAtLeast(0L))
            val begun = EngineAnswer(Profiler.time("worker.begin") { engine.paintBegin(params.toString()) })
            val f = begun.okObject ?: run {
                // A locked splotch that is gone (deleted, undone) unlocks the canvas.
                if (splotch != null && locked == splotch) locked = null
                ended(ToolResult.failed(begun.error ?: "can't start the brush stroke"))
                return@execute
            }
            val stroke = LiveStroke(f.optDouble("x"), f.optDouble("y"), f.optDouble("width"), f.optDouble("height"), f.optInt("pixelsWide"), f.optInt("pixelsHigh"))
            pending = null
            dryingSince = 0L
            this.frame.set(null)
            painting = stroke
            post(Event.Began(stroke))
            paintTo(engine, event).error?.let { post(Event.Failed(it)) }
            fetch(engine)
        }
        return ToolResult.NONE
    }

    /** Paint the stroke on to [event]'s point (with its time and tilt, for the brush's speed and tip); the painted pixels join the dirty area for the canvas. */
    private fun paintTo(engine: EngineBridge, event: ToolPointer): ToolResult {
        // The canvas reads Android's orientation, which is where the pen's tip points; wet hairs need
        // the side its handle leans to.
        val lean = if (wetInk) -1.0 else 1.0
        val point = JSONArray().put(event.x).put(event.y).put(event.pressure.toDouble())
            .put(event.time ?: JSONObject.NULL)
            .put(event.tiltX?.let { it * lean } ?: JSONObject.NULL)
            .put(event.tiltY?.let { it * lean } ?: JSONObject.NULL)
        val pts = JSONArray().put(point)
        val answer = EngineAnswer(Profiler.time("worker.add") { engine.paintAdd(pts.toString()) })
        val ok = answer.okObject ?: return ToolResult.failed(answer.error ?: "can't paint the stroke")
        val r = ok.optJSONArray("painted") ?: return ToolResult.NONE
        markDirty(IntArray(4) { r.optInt(it) })
        return ToolResult.NONE
    }

    /** Worker only: splotch pixels [now] (x, y, width, height) join the area still to fetch for the canvas. */
    private fun markDirty(now: IntArray) {
        val d = pending
        pending = if (d == null) now else {
            val x0 = minOf(d[0], now[0])
            val y0 = minOf(d[1], now[1])
            intArrayOf(x0, y0, maxOf(d[0] + d[2], now[0] + now[2]) - x0, maxOf(d[1] + d[3], now[1] + now[3]) - y0)
        }
    }

    /** Worker only: keep the stroke in its splotch, one undo step. */
    private fun finishNow(engine: EngineBridge) {
        val answer = EngineAnswer(Profiler.time("worker.end") { engine.paintEnd() })
        keptAt = SystemClock.uptimeMillis()
        val ok = answer.okObject ?: return ended(ToolResult.failed(answer.error ?: "can't keep the brush stroke"))
        lastSplotch = ok.optLong("id")
        val created = if (ok.optBoolean("created")) JSONArray().put(ok.optLong("id")) else JSONArray()
        ended(ToolResult(created = created, changed = true))
        if (wetInk) dryOn(engine)
    }

    /**
     * Worker only: between strokes the kept ink dries on, a few milliseconds of work at a time with
     * the worker free between them, so that a new stroke needn't first make up the whole pause.
     */
    private fun dryOn(engine: EngineBridge) {
        if (unfinished.get() > 0 || engine.isClosed) return
        val text = try {
            Profiler.time("worker.dry") { engine.paintDry((SystemClock.uptimeMillis() - keptAt).toDouble()) }
        } catch (_: IllegalStateException) {
            // The session was closed meanwhile.
            return
        }
        val answer = EngineAnswer(text).okObject ?: return
        if (answer.optBoolean("dry")) return
        val kept = keptAt
        later.postDelayed({ worker.execute { if (kept == keptAt) dryOn(engine) } }, if (answer.optBoolean("more")) DRY_REST_MS else DRY_WAIT_MS)
    }

    /** Worker only: drop the stroke, for [error] if there is one. */
    private fun cancelNow(engine: EngineBridge, error: String? = null) {
        engine.paintCancel()
        ended(ToolResult.failedOrNone(error))
    }

    /** Worker only: the stroke is over, with [result]. */
    private fun ended(result: ToolResult) {
        painting = null
        pending = null
        dryingSince = 0L
        unfinished.decrementAndGet()
        post(Event.Ended(result))
    }

    companion object {
        /** The longest a stroke dries live after release before it is kept (ms). */
        const val MAX_DRYING_MS = 4000L

        /** The rest between two slices of a pause's drying, and the wait once it has caught up with the pause (ms). */
        const val DRY_REST_MS = 4L
        const val DRY_WAIT_MS = 100L
    }
}

// GLOSSARY
// - RasterStrokeTool: a raster painting tool's live strokes, painted into splotches (view-sized raster areas), one undo step each.
// - wetInk: whether the stroke lays wet ink. strokeJson(): the brush for the engine.
// - LiveStroke: the live stroke's splotch area (document points) and pixel size. Frame: live pixels for the canvas (their stroke, splotch region, RGBA).
// - worker, waitFor(job): the strokes' engine work in order on one thread; wait for a job's result (settle, deactivate, setLocked only). queue(engine, event): paint on to a point; release(engine, event): the pen was lifted.
// - Event (Began, Ended, Failed), events, post(event), take(event), drain(): what the worker reached, handed to the UI thread in order; take in one, or all as one result.
// - painting, pending, fetch(engine), frame, takeFrame(), onFrame: the worker's stroke and its pixels painted since the last fetch; the newest fetched pixels for the canvas; the worker's redraw call.
// - stepping: a wet step under way. dryingSince, keptAt: when the worker's stroke began to dry, and when the last one was kept.
// - dryOn(engine), later, DRY_REST_MS, DRY_WAIT_MS: between strokes the kept ink dries on in slices on the worker, 4 ms apart, or 100 ms once it has caught up.
// - ended(result): the worker's stroke is over.
// - Profiler sections: worker.begin, worker.add, worker.step (and worker.stepWait, its time queued), worker.dry, worker.pixels, worker.end.
// - live: the stroke being painted, for the canvas (UI thread).
// - open, unfinished, drying: the pen is down; strokes begun and not ended; whether a stroke the pen left isn't in the document yet.
// - locked: the locked splotch's id, or null, as Compose state.
// - lastSplotch: the splotch the last stroke was kept in.
// - engineToolId(): "hand" (gets no input).
// - pointer(engine, event, viewJson): start, paint and keep the stroke, all queued on the worker (wet ink dries live first; a new stroke keeps one still drying).
// - lastTick, wantsFrames: when the wet ink last moved on, and whether the canvas should let time pass every frame.
// - tick(): take in what the worker reached, one result a call. passTime(engine, now): one wet step at a time on the worker. settle(engine): keep the strokes the pen has left now.
// - markDirty(now): pixels join the area to fetch. MAX_DRYING_MS: the longest live drying, 4 s.
// - deactivate(engine): keep a drying stroke, drop one left open.
// - setLocked(on): lock the splotch painted last as the canvas, or unlock.
// - documentChanged(): forget the lock and the splotch painted last, which belong to the document that was open.
// - start(engine, event, viewJson): the pen went down: splotch ready, first dab (with "idle", the time since the last stroke was kept, for wet ink).
// - paintTo(engine, event): paint on to a point (with time and tilt, turned to the handle's lean for wet ink), growing the dirty area.
// - finishNow(engine): keep the stroke, one undo step (worker).
// - cancelNow(engine, error): drop the stroke (worker).
