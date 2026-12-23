package com.extemporecreare.app.ui.canvas

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.PorterDuff
import android.graphics.PorterDuffXfermode
import android.graphics.Rect
import android.graphics.RectF
import android.os.Handler
import android.os.Looper
import android.view.MotionEvent
import android.view.View
import com.extemporecreare.app.components.debug.DebugMode
import com.extemporecreare.app.components.debug.PenReading
import com.extemporecreare.app.components.debug.Profiler
import com.extemporecreare.app.components.engine.EngineBridge
import com.extemporecreare.app.components.tools.DrawsLive
import com.extemporecreare.app.components.tools.LivePath
import com.extemporecreare.app.components.tools.ToolPointer
import com.extemporecreare.app.components.tools.RasterStrokeTool
import com.extemporecreare.app.tools.crop.CropTool
import com.extemporecreare.app.tools.export.ExportTool
import com.extemporecreare.app.ui.editor.EditorState
import java.util.concurrent.Executors
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.sin

/**
 * The artwork canvas: the document rendered by the engine at the camera's zoom (on a worker thread;
 * while a render is pending the last one is drawn moved to the camera), with the active tool's
 * overlays, the stroke being drawn (the Brush's pixels, or a path tool's [LivePath]), the Crop
 * tool's canvas box and the Export tool's slices on top. A finished stroke stays drawn until a
 * render that includes it arrives, so it never blinks out. A stylus or one finger draws with the
 * active tool; two fingers pan, pinch-zoom and twist-rotate the view.
 */
@SuppressLint("ViewConstructor")
class EditorCanvasView(context: Context, private val state: EditorState) : View(context) {

    /** The last render, the camera and revision it was made for. */
    private var rendered: Bitmap? = null
    private var renderedCamera: Camera? = null
    private var renderedRevision = -1

    /** A render is under way. */
    private var rendering = false

    /** The renders' worker thread, and the main thread's handler. */
    private val worker = Executors.newSingleThreadExecutor()
    private val main = Handler(Looper.getMainLooper())

    /** The Brush's live stroke as tiles of its splotch, and the stroke it belongs to. */
    private var liveTiles: LiveTiles? = null
    private var liveFor: RasterStrokeTool.LiveStroke? = null

    /** A path tool's stroke in progress, as last drawn. */
    private var livePath: LivePath? = null

    /**
     * A finished stroke still drawn until a render of document revision [heldUntil] or later
     * arrives: the Brush's splotch bitmap with where it goes, or a path tool's path.
     */
    private var heldTiles: LiveTiles? = null
    private var heldPlace: DoubleArray? = null
    private var heldPath: LivePath? = null
    private var heldUntil = 0

    private val pathPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }

    /** What the current touch does: draw (pointer id) or navigate (two fingers' last centre and span). */
    private var drawing: Int? = null
    private var navigating: Fingers? = null

    private val bitmapPaint = Paint(Paint.FILTER_BITMAP_FLAG)
    private val overlays = OverlayPainter()

    /** Follow the editor: refresh when the [revision] or [camera] the screen holds moved on. */
    fun follow(revision: Int, camera: Camera) {
        if (revision != renderedRevision || camera != renderedCamera) refresh()
    }

    /** Ask for a new render when the camera or the document changed. */
    fun refresh() {
        if (width == 0 || height == 0) return
        if (renderedCamera != state.camera || renderedRevision != state.revision) render()
        invalidate()
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        state.onViewSize(w, h)
        renderedCamera = null
        refresh()
    }

    /** Render the document for the current camera and revision on the worker thread. */
    private fun render() {
        if (rendering) return
        rendering = true
        val (w, h, cam, rev) = Quad(width, height, state.camera, state.revision)
        worker.execute {
            val started = System.nanoTime()
            // The view's document area (its bounding box when the view is rotated) at the camera's zoom.
            val v = cam.viewport(w, h)
            val rw = kotlin.math.ceil(v[2] * cam.zoom).toInt().coerceAtLeast(1)
            val rh = kotlin.math.ceil(v[3] * cam.zoom).toInt().coerceAtLeast(1)
            val buffer = EngineBridge.renderBuffer(rw, rh)
            val ok = Profiler.time("render.engine") { state.engine.render(v[0], v[1], rw, rh, cam.zoom, buffer) }
            val bmp = if (ok) Bitmap.createBitmap(rw, rh, Bitmap.Config.ARGB_8888).also { buffer.rewind(); it.copyPixelsFromBuffer(buffer) } else null
            val ms = (System.nanoTime() - started) / 1_000_000
            main.post {
                rendering = false
                state.renderMs = ms
                DebugMode.log("render", "${bmp?.width}×${bmp?.height} at zoom ${cam.zoom}, rotation ${cam.rotation} in $ms ms (revision $rev)")
                if (bmp != null) {
                    rendered = bmp
                    renderedCamera = cam
                    renderedRevision = rev
                }
                refresh()
            }
        }
    }

    override fun onDraw(canvas: Canvas) {
        val started = if (Profiler.enabled) System.nanoTime() else 0L
        Profiler.strokeLive = (state.activeTool as? RasterStrokeTool<*>)?.live != null
        // Wet ink moves on with time, and a stroke that has dried is kept.
        Profiler.time("ui.tickTools") { state.tickTools(android.os.SystemClock.uptimeMillis()) }
        canvas.drawColor(SURROUND)
        val cam = state.camera
        // The last render, moved from its camera to the current one.
        val bmp = rendered
        val rc = renderedCamera
        if (bmp != null && rc != null) {
            canvas.save()
            // Bitmap pixels → document points (the render's area at its zoom) → screen.
            val v = rc.viewport(width, height)
            val m = android.graphics.Matrix()
            m.postScale((1 / rc.zoom).toFloat(), (1 / rc.zoom).toFloat())
            m.postTranslate(v[0].toFloat(), v[1].toFloat())
            m.postConcat(cam.matrix(width, height))
            canvas.concat(m)
            canvas.drawBitmap(bmp, 0f, 0f, bitmapPaint)
            canvas.restore()
        }
        // Boxes are drawn upright, then turned with the view.
        canvas.save()
        canvas.rotate(cam.screenTurn, width / 2f, height / 2f)
        val upright = cam.upright()
        drawHeld(canvas, upright)
        Profiler.time("ui.liveStroke") { drawLiveStroke(canvas, upright) }
        (state.activeTool as? CropTool)?.canvasBox?.let { b -> overlays.box(canvas, upright.toScreen(b.left, b.top, b.width, b.height, width, height), true) }
        (state.activeTool as? ExportTool)?.let { drawSlices(canvas, upright, it, cam) }
        canvas.restore()
        // A path tool's stroke as it is drawn, in place of the engine's thin outline of it.
        val drawingPath = followLivePath()
        if (drawingPath != null) drawPath(canvas, drawingPath, cam) else overlays.draw(canvas, state.engine.overlays(state.viewJson()), cam.matrix(width, height))
        heldPath?.let { drawPath(canvas, it, cam) }
        // While the Ink Brush's wet ink moves, draw again next frame.
        if ((state.activeTool as? RasterStrokeTool<*>)?.wantsFrames == true) postInvalidateOnAnimation()
    }

    /**
     * The active tool's stroke in progress; when one has just ended, it is held ([heldPath]) until
     * the render that includes it arrives.
     */
    private fun followLivePath(): LivePath? {
        val now = (state.activeTool as? DrawsLive)?.livePath
        val ended = livePath
        if (now == null && ended != null) {
            heldPath = ended
            heldUntil = state.revision
        }
        livePath = now
        return now
    }

    /** [path] drawn [LivePath.width] points wide at the camera's zoom, in the primary colour (an eraser's in translucent grey). */
    private fun drawPath(canvas: Canvas, path: LivePath, cam: Camera) {
        if (path.count == 0) return
        val m = cam.matrix(width, height)
        val pts = FloatArray(path.count * 2) { path.points[it].toFloat() }
        m.mapPoints(pts)
        pathPaint.strokeWidth = (path.width * cam.zoom).toFloat().coerceAtLeast(1f)
        pathPaint.color = if (path.erases) ERASER_TRAIL else state.primary?.let { runCatching { Color.parseColor(it) }.getOrNull() } ?: Color.BLACK
        if (path.count == 1) {
            pathPaint.style = Paint.Style.FILL
            canvas.drawCircle(pts[0], pts[1], pathPaint.strokeWidth / 2, pathPaint)
            pathPaint.style = Paint.Style.STROKE
            return
        }
        val p = android.graphics.Path()
        p.moveTo(pts[0], pts[1])
        for (i in 1 until path.count) p.lineTo(pts[i * 2], pts[i * 2 + 1])
        canvas.drawPath(p, pathPaint)
    }

    /** A finished stroke held until a render includes it ([heldUntil]), then let go. */
    private fun drawHeld(canvas: Canvas, cam: Camera) {
        if (renderedRevision >= heldUntil) {
            heldTiles = null
            heldPlace = null
            heldPath = null
            return
        }
        val t = heldTiles ?: return
        val r = heldPlace ?: return
        t.draw(canvas, cam.toScreen(r[0], r[1], r[2], r[3], width, height), bitmapPaint)
    }

    /**
     * A live stroke's splotch ([wide] × [high] pixels) as [TILE]-pixel tiles made when first
     * painted, each with a one-pixel apron of its neighbours' pixels so filtering shows no seams:
     * new pixels change (and send to the GPU) only the tiles they touch.
     */
    private class LiveTiles(val wide: Int, val high: Int) {
        private val cols = (wide + TILE - 1) / TILE
        private val rows = (high + TILE - 1) / TILE
        private val tiles = arrayOfNulls<Bitmap>(cols * rows)
        private val place = Matrix()
        private val inner = Rect(1, 1, TILE + 1, TILE + 1)
        private val spot = RectF()

        /** Copy [part] in at splotch pixel ([x], [y]), into every tile (apron included) it reaches. */
        fun paint(part: Bitmap, x: Int, y: Int) {
            val c0 = Math.floorDiv(x - 1, TILE).coerceAtLeast(0)
            val c1 = Math.floorDiv(x + part.width, TILE).coerceAtMost(cols - 1)
            val r0 = Math.floorDiv(y - 1, TILE).coerceAtLeast(0)
            val r1 = Math.floorDiv(y + part.height, TILE).coerceAtMost(rows - 1)
            for (r in r0..r1) for (c in c0..c1) {
                val tile = tiles[r * cols + c] ?: Bitmap.createBitmap(TILE + 2, TILE + 2, Bitmap.Config.ARGB_8888).also { tiles[r * cols + c] = it }
                Canvas(tile).drawBitmap(part, (x - c * TILE + 1).toFloat(), (y - r * TILE + 1).toFloat(), REPLACE)
            }
        }

        /** Draw the splotch's tiles filling [dst] (screen). */
        fun draw(canvas: Canvas, dst: RectF, paint: Paint) {
            place.setRectToRect(RectF(0f, 0f, wide.toFloat(), high.toFloat()), dst, Matrix.ScaleToFit.FILL)
            canvas.save()
            canvas.concat(place)
            for (r in 0 until rows) for (c in 0 until cols) {
                val tile = tiles[r * cols + c] ?: continue
                spot.set((c * TILE).toFloat(), (r * TILE).toFloat(), ((c + 1) * TILE).toFloat(), ((r + 1) * TILE).toFloat())
                canvas.drawBitmap(tile, inner, spot, paint)
            }
            canvas.restore()
        }
    }

    /** The Brush's live stroke: the pixels its worker fetched copied into its tiles, the splotch drawn in place. */
    private fun drawLiveStroke(canvas: Canvas, cam: Camera) {
        val brush = state.activeTool as? RasterStrokeTool<*>
        val live = brush?.live ?: run {
            // A stroke that just ended stays drawn until the render that includes it arrives.
            val ended = liveFor
            if (ended != null && liveTiles != null) {
                heldTiles = liveTiles
                heldPlace = doubleArrayOf(ended.x, ended.y, ended.width, ended.height)
                heldUntil = state.revision
            }
            liveTiles = null
            liveFor = null
            return
        }
        if (liveFor == null || liveFor?.pixelsWide != live.pixelsWide || liveFor?.pixelsHigh != live.pixelsHigh || liveFor?.x != live.x || liveFor?.y != live.y) {
            liveTiles = LiveTiles(live.pixelsWide.coerceAtLeast(1), live.pixelsHigh.coerceAtLeast(1))
        }
        liveFor = live
        val target = liveTiles ?: return
        // The worker's newest pixels; it redraws the canvas when it has more.
        brush.onFrame = { postInvalidateOnAnimation() }
        brush.takeFrame()?.let { f ->
            val part = Bitmap.createBitmap(f.width, f.height, Bitmap.Config.ARGB_8888)
            f.pixels.rewind()
            part.copyPixelsFromBuffer(f.pixels)
            target.paint(part, f.x, f.y)
            part.recycle()
        }
        target.draw(canvas, cam.toScreen(live.x, live.y, live.width, live.height, width, height), bitmapPaint)
    }

    /** The Export tool's slices, the automatic content slice, and the box being drawn or edited (with the upright [cam]), over its dotted grid when shown (with [viewCamera]). */
    private fun drawSlices(canvas: Canvas, cam: Camera, tool: ExportTool, viewCamera: Camera) {
        if (tool.slices.grid.visible) {
            canvas.save()
            canvas.rotate(-viewCamera.screenTurn, width / 2f, height / 2f)
            drawGrid(canvas, viewCamera, tool.slices.grid.spacingPx)
            canvas.restore()
        }
        for (s in tool.slices.slices) {
            if (!s.visible) continue
            overlays.box(canvas, cam.toScreen(s.x, s.y, s.width, s.height, width, height), s.id == tool.selectedId)
        }
        tool.autoSlice?.let { b -> overlays.box(canvas, cam.toScreen(b.left, b.top, b.width, b.height, width, height), false, dashed = true) }
        tool.editing?.let { b -> overlays.box(canvas, cam.toScreen(b.left, b.top, b.width, b.height, width, height), true) }
    }

    /**
     * The export grid as dots (`uistandards.md` §9.2) every [spacing] document points, fixed in the
     * document so it stays put under pan and zoom; when the dots would come closer than
     * [MIN_DOT_GAP] screen pixels, every second (fourth…) one is drawn.
     */
    private fun drawGrid(canvas: Canvas, cam: Camera, spacing: Double) {
        if (spacing <= 0) return
        var step = spacing
        while (step * cam.zoom < MIN_DOT_GAP) step *= 2
        val v = cam.viewport(width, height)
        val m = cam.matrix(width, height)
        val pt = FloatArray(2)
        var y = kotlin.math.floor(v[1] / step) * step
        while (y <= v[1] + v[3]) {
            var x = kotlin.math.floor(v[0] / step) * step
            while (x <= v[0] + v[2]) {
                pt[0] = x.toFloat(); pt[1] = y.toFloat()
                m.mapPoints(pt)
                canvas.drawCircle(pt[0], pt[1], 1.5f, GRID_DOT)
                x += step
            }
            y += step
        }
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                drawing = e.getPointerId(0)
                send(ToolPointer.Kind.DOWN, e, 0)
            }
            MotionEvent.ACTION_POINTER_DOWN -> if (e.pointerCount == 2 && e.getToolType(0) != MotionEvent.TOOL_TYPE_STYLUS) {
                // A second finger: the touch navigates; a stroke the first finger began ends here.
                drawing?.let { id -> e.findPointerIndex(id).takeIf { it >= 0 }?.let { send(ToolPointer.Kind.UP, e, it) } }
                drawing = null
                navigating = centreAndSpan(e)
            }
            MotionEvent.ACTION_MOVE -> {
                val nav = navigating
                if (nav != null && e.pointerCount >= 2) {
                    // Two fingers move the view: pan, pinch zoom, twist rotate.
                    val now = centreAndSpan(e)
                    val factor = if (nav.span > 0f) (now.span / nav.span).toDouble() else 1.0
                    val turn = Camera.normalized(now.angle - nav.angle)
                    state.camera = state.camera.navigated(nav.x, nav.y, now.x, now.y, factor, turn, width, height)
                    navigating = now
                } else {
                    drawing?.let { id -> e.findPointerIndex(id).takeIf { it >= 0 }?.let { i -> sendHistory(e, i) } }
                }
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                drawing?.let { id -> e.findPointerIndex(id).takeIf { it >= 0 }?.let { send(ToolPointer.Kind.UP, e, it) } }
                drawing = null
                navigating = null
            }
            MotionEvent.ACTION_POINTER_UP -> if (navigating != null && e.pointerCount <= 2) navigating = null
        }
        refresh()
        return true
    }

    /** Two fingers: their centre, the distance between them and the direction from the first to the second (degrees). */
    private data class Fingers(val x: Float, val y: Float, val span: Float, val angle: Double)

    /** The first two fingers' [Fingers]. */
    private fun centreAndSpan(e: MotionEvent): Fingers {
        val (x0, y0, x1, y1) = listOf(e.getX(0), e.getY(0), e.getX(1), e.getY(1))
        return Fingers((x0 + x1) / 2, (y0 + y1) / 2, hypot(x1 - x0, y1 - y0), Math.toDegrees(kotlin.math.atan2((y1 - y0).toDouble(), (x1 - x0).toDouble())))
    }

    /** A drag's in-between samples, then its latest one. */
    private fun sendHistory(e: MotionEvent, i: Int) {
        for (k in 0 until e.historySize) {
            sendAt(ToolPointer.Kind.DRAG, e.getHistoricalX(i, k), e.getHistoricalY(i, k), e.getHistoricalPressure(i, k), e, i, e.getHistoricalEventTime(k))
        }
        send(ToolPointer.Kind.DRAG, e, i)
    }

    private fun send(kind: ToolPointer.Kind, e: MotionEvent, i: Int) = sendAt(kind, e.getX(i), e.getY(i), e.getPressure(i), e, i, e.eventTime)

    /** One event for the active tool, in document points, with a stylus's pressure and tilt, taken at [time] (ms of uptime). */
    private fun sendAt(kind: ToolPointer.Kind, sx: Float, sy: Float, pressure: Float, e: MotionEvent, i: Int, time: Long) {
        val (x, y) = state.camera.toDoc(sx, sy, width, height)
        val stylus = e.getToolType(i) == MotionEvent.TOOL_TYPE_STYLUS
        var tiltX: Float? = null
        var tiltY: Float? = null
        if (stylus) {
            // Android: tilt from upright (radians) and orientation (radians, 0 pointing up, clockwise).
            val tilt = Math.toDegrees(e.getAxisValue(MotionEvent.AXIS_TILT, i).toDouble())
            val o = e.getAxisValue(MotionEvent.AXIS_ORIENTATION, i).toDouble()
            // The tilt's direction on screen, turned into the document by the view's flip and rotation.
            val (dx, dy) = state.camera.toDocDirection(tilt * sin(o), -tilt * cos(o))
            tiltX = dx.toFloat()
            tiltY = dy.toFloat()
        }
        if (state.debugOn) {
            val reading = PenReading.of(e, i, x, y, tiltX, tiltY)
            state.penReading = reading
            if (kind != ToolPointer.Kind.DRAG || e.historySize == 0) DebugMode.log("pen", reading.line())
        }
        state.pointer(ToolPointer(kind, x, y, if (stylus) pressure.coerceIn(0f, 1f) else 1f, tiltX, tiltY, time = time))
    }

    /** Debug mode: a hovering pen's readings, logged and shown without drawing. */
    override fun onHoverEvent(e: MotionEvent): Boolean {
        if (!state.debugOn) return super.onHoverEvent(e)
        val (x, y) = state.camera.toDoc(e.getX(0), e.getY(0), width, height)
        val reading = PenReading.of(e, 0, x, y, null, null)
        state.penReading = reading
        DebugMode.log("pen", reading.line())
        return true
    }

    override fun onDetachedFromWindow() {
        super.onDetachedFromWindow()
        worker.shutdown()
    }

    /** Four values. */
    private data class Quad(val w: Int, val h: Int, val camera: Camera, val revision: Int)

    companion object {
        /** The workspace round the artwork (`--bg`). */
        val SURROUND = Color.parseColor("#0C131B")

        /** The export grid's dots, and the closest they are drawn in screen pixels. */
        private val GRID_DOT = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.parseColor("#A4AEB7") }
        const val MIN_DOT_GAP = 10.0

        /** An eraser's stroke as it is drawn: translucent grey. */
        private val ERASER_TRAIL = Color.argb(128, 128, 128, 128)

        /** Copies pixels as they are. */
        private val REPLACE = Paint().apply { xfermode = PorterDuffXfermode(PorterDuff.Mode.SRC) }

        /** A live stroke tile's side, in splotch pixels. */
        private const val TILE = 256
    }
}

// GLOSSARY
// - EditorCanvasView: the artwork canvas view: renders, draws tool feedback, routes touch to the tool or navigation.
// - rendered, renderedCamera, renderedRevision, rendering: the last render and whether one is under way.
// - worker, main: the render thread and the main thread's handler.
// - liveTiles, liveFor: the Brush's live stroke tiles and its stroke. LiveTiles: a splotch as 256-pixel tiles with a one-pixel apron; paint(part, x, y), draw(canvas, dst, paint). livePath: a path tool's stroke in progress.
// - heldTiles, heldPlace, heldPath, heldUntil: a finished stroke drawn until a render of revision heldUntil arrives. pathPaint: a live path's paint.
// - drawing, navigating: what the current touch does.
// - follow(revision, camera): refresh when the editor moved on.
// - refresh(): render again if needed and redraw.
// - render(): render the document on the worker thread.
// - onDraw: time for the tools (wet ink), the render moved to the camera, the live stroke, the Crop box, Export slices, overlays; every frame while wet ink moves.
// - Profiler sections: ui.tickTools, ui.liveStroke (onDraw), render.engine (render worker); onDraw sets Profiler.strokeLive while a Brush stroke is live.
// - drawLiveStroke(canvas, cam): copy the stroke's newest worker pixels in and draw its splotch; hold it when it ends.
// - followLivePath(): the active tool's stroke in progress; hold one that just ended. drawPath(canvas, path, cam): a live path in the primary colour. drawHeld(canvas, cam): a held stroke until its render arrives.
// - drawSlices(canvas, cam, tool): the Export tool's slices and boxes, over its grid.
// - drawGrid(canvas, cam, spacing): the export grid's dots. GRID_DOT, MIN_DOT_GAP: their paint and closest gap, 10 px.
// - onTouchEvent: draw with one finger or a stylus; navigate with two fingers.
// - onHoverEvent(e): debug mode's hovering pen readings.
// - Fingers: two fingers' centre, span and angle. centreAndSpan(e), sendHistory(e, i), send(kind, e, i), sendAt(...): touch to tool events.
// - Quad: a render's size, camera and revision.
// - SURROUND: the workspace colour. ERASER_TRAIL: an eraser's live stroke. REPLACE: a copy-as-is paint. TILE: live tile side, 256 px.
