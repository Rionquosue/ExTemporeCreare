package com.extemporecreare.app.components.debug

import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.FrameMetrics
import android.view.Window
import org.json.JSONArray
import org.json.JSONObject
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicLong

/**
 * Section timing on the app side, off unless switched on over ADB ([ProfileReceiver]): named
 * sections ([time]) keep their call count, total and longest time, and every frame the window
 * draws is recorded from Android's FrameMetrics (its total and each phase), apart and again for
 * the frames drawn while a brush stroke is live. While off, [time] costs one volatile read.
 */
object Profiler {

    /** Whether timing is on. */
    @Volatile var enabled = false
        private set

    /** Set by the canvas each frame: a brush stroke is live (pen down or drying); its wall time is kept. */
    @Volatile var strokeLive = false
        set(value) {
            if (value == field) return
            val now = SystemClock.elapsedRealtimeNanos()
            if (value) liveFrom = now else liveNs += now - liveFrom
            field = value
        }

    /** Wall time of live strokes in the window, and when the current one began. */
    @Volatile private var liveNs = 0L
    @Volatile private var liveFrom = 0L

    /** One section's figures: calls, total ns, longest ns. */
    private class Stat {
        val calls = AtomicLong()
        val total = AtomicLong()
        val max = AtomicLong()
        fun add(ns: Long) {
            calls.incrementAndGet()
            total.addAndGet(ns)
            max.accumulateAndGet(ns) { a, b -> maxOf(a, b) }
        }
        fun json(name: String) = JSONObject()
            .put("name", name)
            .put("calls", calls.get())
            .put("totalMs", ms(total.get()))
            .put("meanMs", ms(total.get() / maxOf(1L, calls.get())))
            .put("maxMs", ms(max.get()))
    }

    private val sections = ConcurrentHashMap<String, Stat>()
    private var since = SystemClock.elapsedRealtimeNanos()

    /** The FrameMetrics phases reported, by name (the GPU's from Android 12). */
    private val phases = listOfNotNull(
        "total" to FrameMetrics.TOTAL_DURATION,
        "input" to FrameMetrics.INPUT_HANDLING_DURATION,
        "animation" to FrameMetrics.ANIMATION_DURATION,
        "layout" to FrameMetrics.LAYOUT_MEASURE_DURATION,
        "draw" to FrameMetrics.DRAW_DURATION,
        "sync" to FrameMetrics.SYNC_DURATION,
        "commandIssue" to FrameMetrics.COMMAND_ISSUE_DURATION,
        "swapBuffers" to FrameMetrics.SWAP_BUFFERS_DURATION,
        if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.S) "gpu" to FrameMetrics.GPU_DURATION else null,
    )
    private val frames = phases.associate { it.first to Stat() }
    private val strokeFrames = phases.associate { it.first to Stat() }
    private var window: Window? = null
    private val listener = Window.OnFrameMetricsAvailableListener { _, metrics, _ ->
        val live = strokeLive
        for ((name, id) in phases) {
            val ns = metrics.getMetric(id)
            if (ns < 0) continue
            frames.getValue(name).add(ns)
            if (live) strokeFrames.getValue(name).add(ns)
        }
    }
    private val handler by lazy { Handler(Looper.getMainLooper()) }

    /** Switch timing on (a fresh window), recording [win]'s frames; UI thread. */
    fun start(win: Window) {
        if (enabled) return
        reset()
        win.addOnFrameMetricsAvailableListener(listener, handler)
        window = win
        enabled = true
    }

    /** Switch timing off; UI thread. */
    fun stop() {
        if (!enabled) return
        enabled = false
        window?.removeOnFrameMetricsAvailableListener(listener)
        window = null
    }

    /** Clear every figure and start a new window. */
    fun reset() {
        sections.clear()
        (frames.values + strokeFrames.values).forEach { s -> s.calls.set(0); s.total.set(0); s.max.set(0) }
        since = SystemClock.elapsedRealtimeNanos()
        liveNs = 0L
        liveFrom = since
    }

    /** Run [block], timed as section [name] while timing is on. */
    inline fun <T> time(name: String, block: () -> T): T {
        if (!enabled) return block()
        val t = System.nanoTime()
        try {
            return block()
        } finally {
            record(name, System.nanoTime() - t)
        }
    }

    /** Add [ns] to section [name] (for [time]). */
    fun record(name: String, ns: Long) {
        sections.getOrPut(name) { Stat() }.add(ns)
    }

    /**
     * The app's report: `{enabled, windowMs, sections: [...], frames: {count, fps, phases: [...]},
     * strokeFrames: {liveMs, ...}}`; `fps` is frames per second of the whole window for `frames`, and
     * of the wall time strokes were live (`liveMs`) for `strokeFrames`.
     */
    fun report(): JSONObject {
        val windowNs = SystemClock.elapsedRealtimeNanos() - since
        val liveSpan = liveNs + if (strokeLive) SystemClock.elapsedRealtimeNanos() - maxOf(liveFrom, since) else 0L
        fun frameJson(stats: Map<String, Stat>, span: Long): JSONObject {
            val count = stats.getValue("total").calls.get()
            return JSONObject()
                .put("count", count)
                .put("fps", if (span > 0) Math.round(count * 1e10 / span) / 10.0 else 0.0)
                .put("phases", JSONArray(stats.map { (name, s) -> s.json(name) }))
        }
        return JSONObject()
            .put("enabled", enabled)
            .put("windowMs", ms(windowNs))
            .put("sections", JSONArray(sections.entries.sortedBy { it.key }.map { (name, s) -> s.json(name) }))
            .put("frames", frameJson(frames, windowNs))
            .put("strokeFrames", frameJson(strokeFrames, liveSpan).put("liveMs", ms(liveSpan)))
    }

    private fun ms(ns: Long) = Math.round(ns / 1e3) / 1000.0
}

// GLOSSARY
// - Profiler: app-side section timing and per-frame FrameMetrics, switched over ADB (ProfileReceiver).
// - enabled, strokeLive: whether timing is on; whether a brush stroke is live this frame (set by the canvas).
// - liveNs, liveFrom: wall time strokes were live in the window; when the current one began.
// - Stat: a section's calls, total and longest ns; add(ns), json(name).
// - sections, since: named sections; the window's start.
// - phases, frames, strokeFrames, window, listener, handler: the FrameMetrics phases, their figures for every frame and for frames during a live stroke, the observed window and its listener.
// - start(win), stop(), reset(): switch on (recording win's frames), off; clear.
// - time(name, block), record(name, ns): time a block as a section; add a duration.
// - report(): the JSON report. ms(ns): to the microsecond.
