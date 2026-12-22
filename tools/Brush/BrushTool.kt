package com.extemporecreare.app.tools.brush

import com.extemporecreare.app.components.debug.Profiler
import com.extemporecreare.app.components.engine.EngineBridge
import com.extemporecreare.app.components.tools.EngineAnswer
import com.extemporecreare.app.components.tools.EngineTool
import com.extemporecreare.app.components.tools.ToolPointer
import com.extemporecreare.app.components.tools.ToolResult
import com.extemporecreare.app.components.tools.ToolSettingsStore
import org.json.JSONArray
import org.json.JSONObject
import java.nio.ByteBuffer
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicReference

/**
 * The Brush tool: raster painting, as a raster painting app's brush paints; nothing it paints is
 * vector art. The moment the pen goes down the stroke's **splotch** is ready: a raster area the size
 * of the current view plus a buffer, at the zoom's resolution, or an existing splotch that already
 * covers the view at about this zoom. The stroke is painted dab by dab as the pen moves, its layer
 * ([live], [livePixels]) drawn by the canvas over the document, and kept in the splotch on release
 * as one undo step (engine `paint.stroke`'s live form through `EngineBridge.paintBegin` …
 * `paintEnd`).
 *
 * The engine work of a stroke (its dabs, the wet ink's steps and the live pixels for the canvas)
 * runs in order on one worker thread, so the canvas's frames never wait on the simulation; the
 * canvas takes the finished pixels with [takeFrame]. The pen going down, a dry stroke's release and
 * cancelling wait for the worker, since their results change the document.
 *
 * The size is in screen pixels. [setLocked] locks the splotch painted last as the canvas: every
 * stroke paints it whatever the view (it takes in the whole view when the view goes past it), and
 * the size is in its own pixels, so zooming no longer changes it. The engine's Hand tool stays
 * chosen underneath and gets no input. The canvas passes the view's frame in the view state as
 * `"viewport": {"x", "y", "width", "height"}` (document points) with its `"zoom"`.
 */
class BrushTool(store: ToolSettingsStore) : EngineTool<BrushToolSettings>(NAME, store, BrushToolSettings::fromJson) {

    /** A stroke being painted: its splotch's document area and pixel size. */
    data class LiveStroke(val x: Double, val y: Double, val width: Double, val height: Double, val pixelsWide: Int, val pixelsHigh: Int)

    /** Live stroke pixels for the canvas: splotch region ([x], [y], [width] × [height]) as premultiplied RGBA in [pixels]. */
    class Frame(val x: Int, val y: Int, val width: Int, val height: Int, val pixels: ByteBuffer)

    /** The stroke being painted, for the canvas to draw, or `null`. */
    @Volatile var live: LiveStroke? = null
        private set

    /** The locked splotch's id, or `null` when the canvas isn't locked. */
    var locked: Long? = null
        private set

    /** The splotch the last stroke was kept in. */
    private var lastSplotch: Long? = null

    /**
     * Wet ink: the pen is up and the stroke is drying, still shown live, since [dryingSince] (ms of
     * uptime); [lastTick] is when its ink last moved on.
     */
    @Volatile var drying: Boolean = false
        private set
    private var dryingSince = 0L
    private var lastTick = 0L

    /** Whether the canvas should draw every frame for the stroke's wet ink to move on. */
    val wantsFrames: Boolean get() = live != null && settings.wetInk

    /** The stroke's engine work, in order, off the UI thread. */
    private val worker = Executors.newSingleThreadExecutor { r -> Thread(r, "brush-ink").apply { isDaemon = true } }

    /** Worker only: the splotch pixels painted since the last [Frame] was fetched. */
    private var pending: IntArray? = null

    /** The latest fetched pixels, until the canvas takes them; a wet step is under way. */
    private val frame = AtomicReference<Frame?>(null)
    private val stepping = AtomicBoolean(false)

    /** A drying stroke the worker kept, and a dab that failed, for the next [tick] (a failure also for the next drag). */
    private val reached = AtomicReference<ToolResult?>(null)
    private val failure = AtomicReference<String?>(null)

    /** Called on the worker when new pixels are ready; the canvas redraws. */
    @Volatile var onFrame: (() -> Unit)? = null

    override fun engineToolId(): String = "hand"

    override fun pointer(engine: EngineBridge, event: ToolPointer, viewJson: String): ToolResult = when (event.kind) {
        ToolPointer.Kind.DOWN -> {
            // A stroke still drying is kept first.
            val kept = settle(engine)
            kept?.error?.let { ToolResult.failed(it) } ?: start(engine, event, viewJson)
        }
        ToolPointer.Kind.DRAG -> {
            if (live != null && !drying) queue(engine, event)
            failure.getAndSet(null)?.let { ToolResult.failed(it) } ?: ToolResult.NONE
        }
        ToolPointer.Kind.UP -> when {
            live == null || drying -> ToolResult.NONE
            settings.wetInk -> {
                queue(engine, event)
                startDrying()
            }
            else -> waitFor { paintTo(engine, event).error?.let { cancelNow(engine); ToolResult.failed(it) } ?: finishNow(engine) }.also { ended() }
        }
        ToolPointer.Kind.MOVE -> ToolResult.NONE
    }

    override fun deactivate(engine: EngineBridge): ToolResult {
        val kept = settle(engine)
        cancel(engine)
        return kept ?: super.deactivate(engine)
    }

    /** Run [job] on the worker after the work queued before it, and wait for its result. */
    private fun <T> waitFor(job: () -> T): T = worker.submit<T> { job() }.get()

    /** Paint on to [event]'s point on the worker; a failure waits for the next [tick] or drag. */
    private fun queue(engine: EngineBridge, event: ToolPointer) {
        worker.execute {
            if (live == null) return@execute
            paintTo(engine, event).error?.let { failure.set(it) }
            fetch(engine)
        }
    }

    /**
     * Worker only: when the canvas took the last [Frame], fetch the pixels painted since into a new
     * one and tell the canvas; otherwise they wait, joined with later ones.
     */
    private fun fetch(engine: EngineBridge) {
        val d = pending ?: return
        if (frame.get() != null || live == null) return
        val (x, y, w, h) = d.toList()
        pending = null
        if (w <= 0 || h <= 0) return
        val buffer = EngineBridge.renderBuffer(w, h)
        if (Profiler.time("worker.pixels") { engine.paintPixels(x, y, w, h, buffer) }) {
            frame.set(Frame(x, y, w, h, buffer))
            onFrame?.invoke()
        }
    }

    /** The live stroke's newest pixels for the canvas to copy in, or `null`; the worker may fetch more once they are taken. */
    fun takeFrame(): Frame? = frame.getAndSet(null)

    /** The pen is up with wet ink: the stroke stays live while it dries ([tick]). */
    private fun startDrying(): ToolResult {
        drying = true
        dryingSince = android.os.SystemClock.uptimeMillis()
        return ToolResult.NONE
    }

    /**
     * Let time pass for the stroke's wet ink, at [now] (ms of uptime): its ink moves on, and once
     * dry (or after [MAX_DRYING_MS]) the stroke is kept → the result of keeping it, or `null`.
     */
    fun tick(engine: EngineBridge, now: Long): ToolResult? {
        failure.getAndSet(null)?.let { return ToolResult.failed(it) }
        reached.getAndSet(null)?.let { done ->
            ended()
            return done
        }
        if (live == null || !settings.wetInk) return null
        // One step at a time on the worker, over the time since the last one began.
        if (!stepping.compareAndSet(false, true)) return null
        val ms = if (lastTick == 0L) 0L else (now - lastTick).coerceIn(0L, 100L)
        lastTick = now
        val dryingNow = drying
        val since = dryingSince
        val queued = System.nanoTime()
        worker.execute {
            try {
                if (live == null) return@execute
                Profiler.record("worker.stepWait", System.nanoTime() - queued)
                val answer = EngineAnswer(Profiler.time("worker.step") { engine.paintStep(ms.toDouble()) }).okObject ?: return@execute
                answer.optJSONArray("painted")?.let { r -> markDirty(IntArray(4) { r.optInt(it) }) }
                if (dryingNow && (answer.optBoolean("dry") || now - since > MAX_DRYING_MS)) {
                    reached.set(finishNow(engine))
                    onFrame?.invoke()
                } else {
                    fetch(engine)
                }
            } finally {
                stepping.set(false)
            }
        }
        return null
    }

    /** Keep a stroke that is still drying now (its ink settles at once) → the result, or `null` when none was. */
    fun settle(engine: EngineBridge): ToolResult? {
        if (!drying) return null
        // The worker may have kept it already: its result stands.
        val kept = waitFor { reached.getAndSet(null) ?: finishNow(engine) }
        ended()
        return kept
    }

    /** UI thread: the stroke was kept or dropped; the canvas holds its last pixels until a render includes it. */
    private fun ended() {
        live = null
        drying = false
        lastTick = 0L
        frame.set(null)
    }

    /** Lock the splotch painted last as the canvas ([on]), or unlock it → an error message when there is none to lock. */
    fun setLocked(on: Boolean): ToolResult {
        if (!on) {
            locked = null
            return ToolResult.NONE
        }
        val id = lastSplotch ?: return ToolResult.failed("Paint a stroke first: the lock keeps the splotch painted last")
        locked = id
        return ToolResult.NONE
    }

    /** The pen went down: get the stroke and its splotch ready and paint the first dab. */
    private fun start(engine: EngineBridge, event: ToolPointer, viewJson: String): ToolResult {
        cancel(engine)
        val view = runCatching { JSONObject(viewJson) }.getOrNull()
        val frame = view?.optJSONObject("viewport") ?: return ToolResult.failed("The brush needs the view's frame to make its canvas")
        val s = settings
        val params = JSONObject()
            .put("view", frame)
            .put("zoom", view.optDouble("zoom", 1.0))
            .put("size", s.size)
            .put("hardness", s.hardness)
            .put("spacing", s.spacing)
            .put("flow", s.flow)
            .put("opacity", s.opacity)
            .put("pressureSize", s.pressureSize)
            .put("speedSize", s.speedSize)
            .put("speedFlow", s.speedFlow)
            .put("taperIn", s.taperIn)
            .put("taperOut", s.taperOut)
            .put("streamline", s.streamline)
            .put("pressureFlow", s.pressureFlow)
            .put("pressureOpacity", s.pressureOpacity)
            .put("tip", s.tip)
            .put("tipAngleFrom", s.tipAngleFrom)
            .put("tipAngle", s.tipAngle)
            .put("tipRoundness", s.tipRoundness)
            .put("grain", s.grain)
            .put("grainScale", s.grainScale)
            .put("grainStrength", s.grainStrength)
            .put("dryness", s.dryness)
            .put("wetEdges", s.wetEdges)
            .put("inkPaper", s.inkPaper)
            .put("inkLoad", s.inkLoad)
            .put("inkDensity", s.inkDensity)
            .put("absorbency", s.absorbency)
            .put("spread", s.spread)
            .put("feathering", s.feathering)
            .put("fixing", s.fixing)
            .put("granulation", s.granulation)
            .put("drying", s.drying)
            .put("darkEdge", s.darkEdge)
        if (s.simulateStrands && s.tip == BrushToolSettings.TIP_BRISTLE && s.wetInk) {
            params.put("bristleCount", s.bristleCount.coerceIn(1, 512))
            params.put("bristleLength", s.bristleLength)
            params.put("bristleStiffness", s.bristleStiffness)
        }
        locked?.let { params.put("locked", it) }
        val json = params.toString()
        return waitFor {
            val begun = EngineAnswer(Profiler.time("worker.begin") { engine.paintBegin(json) })
            val f = begun.okObject ?: run {
                // A locked splotch that is gone (deleted, undone) unlocks the canvas.
                if (locked != null) locked = null
                return@waitFor ToolResult.failed(begun.error ?: "can't start the brush stroke")
            }
            pending = null
            this.frame.set(null)
            live = LiveStroke(f.optDouble("x"), f.optDouble("y"), f.optDouble("width"), f.optDouble("height"), f.optInt("pixelsWide"), f.optInt("pixelsHigh"))
            paintTo(engine, event).also { fetch(engine) }
        }
    }

    /** Paint the stroke on to [event]'s point (with its time and tilt, for the brush's speed and tip); the painted pixels join the dirty area for the canvas. */
    private fun paintTo(engine: EngineBridge, event: ToolPointer): ToolResult {
        val point = JSONArray().put(event.x).put(event.y).put(event.pressure.toDouble())
            .put(event.time ?: JSONObject.NULL)
            .put(event.tiltX?.toDouble() ?: JSONObject.NULL)
            .put(event.tiltY?.toDouble() ?: JSONObject.NULL)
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

    /** Worker only: the pen was released: keep the stroke in its splotch, one undo step ([ended] follows on the UI thread). */
    private fun finishNow(engine: EngineBridge): ToolResult {
        pending = null
        val answer = EngineAnswer(Profiler.time("worker.end") { engine.paintEnd() })
        val ok = answer.okObject ?: return ToolResult.failed(answer.error ?: "can't keep the brush stroke")
        lastSplotch = ok.optLong("id")
        val created = if (ok.optBoolean("created")) JSONArray().put(ok.optLong("id")) else JSONArray()
        return ToolResult(created = created, changed = true)
    }

    /** Drop a stroke left open (after the work queued for it). */
    private fun cancel(engine: EngineBridge) {
        if (live == null) return
        waitFor { cancelNow(engine) }
        reached.set(null)
        failure.set(null)
        ended()
    }

    /** Worker only: drop a stroke left open ([ended] follows on the UI thread). */
    private fun cancelNow(engine: EngineBridge) {
        pending = null
        engine.paintCancel()
    }

    companion object {
        /** The tool's dial name and settings key. */
        const val NAME = "Brush"

        /** The longest a stroke dries live after release before it is kept (ms). */
        const val MAX_DRYING_MS = 4000L
    }
}

// GLOSSARY
// - BrushTool: the raster Brush tool, painting live strokes into splotches (view-sized raster areas), one undo step each.
// - LiveStroke: the live stroke's splotch area (document points) and pixel size. Frame: live pixels for the canvas (splotch region, RGBA).
// - worker, waitFor(job): the stroke's engine work in order on one thread; wait for a job's result. queue(engine, event): paint on to a point on the worker.
// - pending, fetch(engine), frame, takeFrame(), onFrame: pixels painted since the last fetch; the newest fetched pixels for the canvas; the worker's redraw call.
// - stepping, reached, failure: a wet step under way; a drying stroke the worker kept; a failed dab, for the next tick or drag.
// - ended(): the stroke was kept or dropped (UI thread).
// - Profiler sections: worker.begin, worker.add, worker.step (and worker.stepWait, its time queued), worker.pixels, worker.end.
// - live: the stroke being painted, for the canvas.
// - locked: the locked splotch's id, or null.
// - lastSplotch: the splotch the last stroke was kept in.
// - engineToolId(): "hand" (gets no input).
// - pointer(engine, event, viewJson): start, paint and keep the stroke (with wet ink: dry it live first; a new stroke keeps one still drying).
// - drying, dryingSince, lastTick, wantsFrames: a wet stroke drying after release, and whether the canvas should draw every frame.
// - startDrying(): the pen is up with wet ink. tick(engine, now): one wet step at a time on the worker; hand on a stroke the worker kept. settle(engine): keep a drying stroke now.
// - markDirty(now): pixels join the area to fetch. MAX_DRYING_MS: the longest live drying, 4 s.
// - deactivate(engine): keep a drying stroke, drop one left open.
// - setLocked(on): lock the splotch painted last as the canvas, or unlock.
// - start(engine, event, viewJson): the pen went down: splotch ready, first dab.
// - paintTo(engine, event): paint on to a point (with time and tilt), growing the dirty area.
// - finishNow(engine): keep the stroke, one undo step (worker).
// - cancel(engine), cancelNow(engine): drop a stroke left open (after queued work; on the worker).
// - NAME: "Brush".
