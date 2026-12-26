package com.extemporecreare.app.ui.canvas

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.ColorMatrix
import android.graphics.ColorMatrixColorFilter
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.PointF
import android.graphics.PorterDuff
import android.graphics.PorterDuffXfermode
import android.graphics.Rect
import android.graphics.RectF
import android.os.Handler
import android.os.Looper
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import com.extemporecreare.app.components.debug.DebugMode
import com.extemporecreare.app.components.debug.PenReading
import com.extemporecreare.app.components.debug.Profiler
import com.extemporecreare.app.components.engine.EngineBridge
import com.extemporecreare.app.components.settings.EraserEnd
import com.extemporecreare.app.components.settings.FingerUse
import com.extemporecreare.app.components.settings.PenButton
import com.extemporecreare.app.components.settings.TwistTurn
import com.extemporecreare.app.components.tools.DrawsLive
import com.extemporecreare.app.components.tools.LivePath
import com.extemporecreare.app.components.tools.ToolPointer
import com.extemporecreare.app.components.tools.RasterStrokeTool
import com.extemporecreare.app.tools.crop.CropTool
import com.extemporecreare.app.tools.export.ExportTool
import com.extemporecreare.app.ui.editor.EditorState
import java.nio.ByteBuffer
import java.util.Locale
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicReference
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.floor
import kotlin.math.hypot
import kotlin.math.sin

/**
 * The artwork canvas: the document rendered by the engine at the camera's zoom (on a worker thread;
 * while a render is pending the last one is drawn moved to the camera), with the active tool's
 * overlays, the stroke being drawn (the Brush's pixels, or a path tool's [LivePath]), the Crop
 * tool's canvas box and the Export tool's slices on top. A finished stroke stays drawn until a
 * render that includes it arrives, so it never blinks out. A pen draws with the active tool, its
 * button and eraser end doing what the settings say; one finger draws too, or moves the canvas;
 * two fingers pan, pinch-zoom and twist-rotate the view; a two-finger tap undoes and a three-finger
 * tap redoes, when switched on ([AppSettings][com.extemporecreare.app.components.settings.AppSettings]).
 */
@SuppressLint("ViewConstructor")
class EditorCanvasView(context: Context, private val state: EditorState) : View(context) {

    /** The last render, the camera and revision it was made for. */
    private var rendered: Bitmap? = null
    private var renderedCamera: Camera? = null
    private var renderedRevision = -1

    /** A render is under way. */
    private var rendering = false

    /**
     * Kept for the next render: the worker's pixel buffer (worker only), and the bitmap of the render
     * before the last. [retired] is one the canvas has stopped drawing; it is [spare] a frame later,
     * when no frame on its way to the screen shows it any more.
     */
    private var pixels: ByteBuffer? = null
    private var retired: Bitmap? = null
    private val spare = AtomicReference<Bitmap?>(null)

    /** The tools' state as last followed, and what a raster tool's worker calls when there is more to draw. */
    private var followedTools = -1
    private val redraw: () -> Unit = { postInvalidateOnAnimation() }

    /** While the Ink Brush's wet ink moves, lets time pass for it every frame; the canvas is drawn again only for new pixels. */
    private var pumping = false
    private val pump = Runnable {
        pumping = false
        if (isAttachedToWindow && windowVisibility == VISIBLE) moveInk()
    }

    /** The renders' worker thread, and the main thread's handler. */
    private val worker = Executors.newSingleThreadExecutor()
    private val main = Handler(Looper.getMainLooper())

    /** The Brush's live stroke as tiles of its splotch, and the stroke it belongs to. */
    private var liveTiles: LiveTiles? = null
    private var liveFor: RasterStrokeTool.LiveStroke? = null

    /** A path tool's stroke in progress, as last drawn. */
    private var livePath: LivePath? = null

    /**
     * Finished strokes still drawn until a render that includes them arrives: a raster tool's
     * splotches, and a path tool's path (from document revision [heldUntil]).
     */
    private val heldStrokes = ArrayList<HeldStroke>()
    private var heldPath: LivePath? = null
    private var heldUntil = 0

    private val pathPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }

    /** What the current touch does, the pointer doing it and where it last was, and two fingers' last centre and span. */
    private var touch = Touch.NONE
    private var pointer = -1
    private var lastX = 0f
    private var lastY = 0f
    private var navigating: Fingers? = null

    /** While two fingers turn the view: the rotation they have turned it to, before it catches at a straight one. */
    private var turned = 0.0

    /**
     * Telling a tap from a stroke: whether the touch may still be a tap, where its pointers landed,
     * the most fingers it had, the camera it began with, and a first finger's events held back
     * until it moves or [HOLD_MS] pass.
     */
    private var tapping = false
    private val landed = HashMap<Int, PointF>()
    private var mostFingers = 0
    private var touchCamera = state.camera
    private val held = ArrayList<MotionEvent>()
    private val release = Runnable { releaseHeld(); refresh() }
    private val slop = ViewConfiguration.get(context).scaledTouchSlop

    /** The colour being picked with the pen's button. */
    private var picking: Picked? = null
    private val pickPaint = Paint(Paint.ANTI_ALIAS_FLAG)

    /** Rendered pixels per screen pixel (the canvas quality; the settings are changed away from the editor). */
    private val quality = state.settings.canvasQuality.scale

    private val bitmapPaint = Paint(Paint.FILTER_BITMAP_FLAG)
    private val overlays = OverlayPainter()

    /** Draws the canvas in greyscale; null for colour. */
    private var greyPaint: Paint? = null

    /** Follow the editor: refresh when the [revision] or [camera] the screen holds moved on, draw again when the tools' state ([tools]) did, or the view turned [grey] or back. */
    fun follow(revision: Int, tools: Int, camera: Camera, grey: Boolean) {
        if (tools != followedTools) {
            followedTools = tools
            invalidate()
        }
        if (grey != (greyPaint != null)) {
            greyPaint = if (grey) Paint().apply { colorFilter = ColorMatrixColorFilter(ColorMatrix().apply { setSaturation(0f) }) } else null
            invalidate()
        }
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
            // The view's document area (its bounding box when the view is rotated) at the camera's zoom and the canvas quality.
            val v = cam.viewport(w, h)
            val scale = cam.zoom * quality
            val rw = kotlin.math.ceil(v[2] * scale).toInt().coerceAtLeast(1)
            val rh = kotlin.math.ceil(v[3] * scale).toInt().coerceAtLeast(1)
            val bytes = rw.toLong() * rh * 4
            val buffer = pixels?.takeIf { it.capacity() in bytes..bytes * KEPT_MOST } ?: EngineBridge.renderBuffer(rw, rh).also { pixels = it }
            val ok = Profiler.time("render.engine") { state.engine.render(v[0], v[1], rw, rh, scale, buffer) }
            val bmp = if (ok) bitmapOf(rw, rh, bytes).also { buffer.rewind(); it.copyPixelsFromBuffer(buffer) } else null
            val ms = (System.nanoTime() - started) / 1_000_000
            main.post {
                rendering = false
                state.renderMs = ms
                DebugMode.log("render", "${bmp?.width}×${bmp?.height} at zoom ${cam.zoom}, rotation ${cam.rotation} in $ms ms (revision $rev)")
                if (bmp != null) {
                    retired = rendered
                    rendered = bmp
                    renderedCamera = cam
                    renderedRevision = rev
                }
                refresh()
            }
        }
    }

    /** Worker only: a bitmap of [w] × [h] pixels ([bytes]), the [spare] one when it is large enough (and not far too large). */
    private fun bitmapOf(w: Int, h: Int, bytes: Long): Bitmap {
        val kept = spare.getAndSet(null)?.takeIf { it.allocationByteCount in bytes..bytes * KEPT_MOST }
        return kept?.apply { reconfigure(w, h, Bitmap.Config.ARGB_8888) } ?: Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
    }

    /** While wet ink moves: let time pass for it now, and again next frame. */
    private fun moveInk() {
        if (pumping || !state.inkMoves) return
        Profiler.time("ui.passTime") { state.passTime(android.os.SystemClock.uptimeMillis()) }
        pumping = true
        postOnAnimation(pump)
    }

    override fun onDraw(canvas: Canvas) {
        val started = if (Profiler.enabled) System.nanoTime() else 0L
        Profiler.strokeLive = (state.activeTool as? RasterStrokeTool<*>)?.live != null
        // The worker redraws the canvas when it has more; wet ink moves on with time.
        (state.activeTool as? RasterStrokeTool<*>)?.onFrame = redraw
        Profiler.time("ui.tickTools") { state.tickTools() }
        moveInk()
        retired?.let { old ->
            retired = null
            postOnAnimation { spare.set(old) }
        }
        // The workspace colour stays inside the view, off the system bars.
        canvas.clipRect(0, 0, width, height)
        val grey = greyPaint?.let { canvas.saveLayer(null, it) }
        canvas.drawColor(state.settings.workspaceColour.argb)
        val cam = state.camera
        // The last render, moved from its camera to the current one.
        val bmp = rendered
        val rc = renderedCamera
        if (bmp != null && rc != null) {
            canvas.save()
            canvas.concat(renderMatrix(rc))
            canvas.drawBitmap(bmp, 0f, 0f, bitmapPaint)
            canvas.restore()
        }
        // Boxes are drawn upright, then turned with the view.
        canvas.save()
        canvas.rotate(cam.screenTurn, width / 2f, height / 2f)
        val upright = cam.upright()
        holdEnded()
        drawHeld(canvas, upright)
        Profiler.time("ui.liveStroke") { drawLiveStroke(canvas, upright) }
        (state.activeTool as? CropTool)?.canvasBox?.let { b -> overlays.box(canvas, upright.toScreen(b.left, b.top, b.width, b.height, width, height), true) }
        (state.activeTool as? ExportTool)?.let { drawSlices(canvas, upright, it, cam) }
        canvas.restore()
        // A path tool's stroke as it is drawn, in place of the engine's thin outline of it.
        val drawingPath = followLivePath()
        if (drawingPath != null) drawPath(canvas, drawingPath, cam) else overlays.draw(canvas, state.engine.overlays(state.viewJson()), cam.matrix(width, height))
        heldPath?.let { drawPath(canvas, it, cam) }
        grey?.let { canvas.restoreToCount(it) }
        drawPicked(canvas)
    }

    /** The last render's bitmap pixels, made for camera [rc] → document points → the screen now. */
    private fun renderMatrix(rc: Camera): Matrix = Matrix().apply {
        val v = rc.viewport(width, height)
        val scale = (1 / (rc.zoom * quality)).toFloat()
        postScale(scale, scale)
        postTranslate(v[0].toFloat(), v[1].toFloat())
        postConcat(state.camera.matrix(width, height))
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

    /** A finished raster stroke's [tiles], drawn until a render of document revision [until] or later. */
    private class HeldStroke(val stroke: RasterStrokeTool.LiveStroke, val tiles: LiveTiles, val until: Int)

    /** Finished strokes held until a render includes them, then let go. */
    private fun drawHeld(canvas: Canvas, cam: Camera) {
        if (renderedRevision >= heldUntil) heldPath = null
        heldStrokes.removeAll { renderedRevision >= it.until }
        for (h in heldStrokes) h.tiles.draw(canvas, cam.toScreen(h.stroke.x, h.stroke.y, h.stroke.width, h.stroke.height, width, height), bitmapPaint)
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

    /** A raster stroke that just ended is held, from this frame on, until the render that includes it arrives; a new one gets its tiles. */
    private fun holdEnded() {
        val live = (state.activeTool as? RasterStrokeTool<*>)?.live
        if (live === liveFor) return
        val ended = liveFor
        val tiles = liveTiles
        if (ended != null && tiles != null) heldStrokes.add(HeldStroke(ended, tiles, state.revision))
        liveTiles = live?.let { LiveTiles(it.pixelsWide.coerceAtLeast(1), it.pixelsHigh.coerceAtLeast(1)) }
        liveFor = live
    }

    /** The Brush's live stroke: the pixels its worker fetched copied into its tiles, the splotch drawn in place. */
    private fun drawLiveStroke(canvas: Canvas, cam: Camera) {
        val brush = state.activeTool as? RasterStrokeTool<*>
        val live = brush?.live
        if (brush == null || live == null) return
        val target = liveTiles ?: return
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
        // Samsung's S Pen sends actions of its own while its button is held.
        val action = SPEN_ACTIONS[e.actionMasked] ?: e.actionMasked
        val button = action != e.actionMasked || e.buttonState and PEN_BUTTONS != 0
        when (action) {
            MotionEvent.ACTION_DOWN -> {
                touchCamera = state.camera
                landed.clear()
                mostFingers = 1
                tapping = isFinger(e, 0)
                land(e, 0)
                begin(e, 0, button)
            }
            MotionEvent.ACTION_POINTER_DOWN -> pointerLanded(e, e.actionIndex, button)
            MotionEvent.ACTION_MOVE -> moved(e)
            MotionEvent.ACTION_POINTER_UP -> pointerLifted(e, e.actionIndex)
            MotionEvent.ACTION_UP -> {
                end(e, e.actionIndex)
                if (tapping && state.settings.tapUndo && e.eventTime - e.downTime <= TAP_MS) tapped()
            }
            MotionEvent.ACTION_CANCEL -> {
                // What was held back or being picked is dropped; a stroke begun ends here.
                picking = null
                if (held.isNotEmpty()) dropHeld() else e.findPointerIndex(pointer).takeIf { it >= 0 }?.let { end(e, it) }
                touch = Touch.NONE
            }
        }
        // A raster stroke's new pixels redraw the canvas when its worker has them, not the pen's moves.
        val painting = action == MotionEvent.ACTION_MOVE && (touch == Touch.DRAW || touch == Touch.ERASE) && held.isEmpty() && state.activeTool is RasterStrokeTool<*>
        if (!painting || renderedCamera != state.camera || renderedRevision != state.revision) refresh()
        return true
    }

    /** Whether pointer [i] is a finger, and whether it is a pen (either end). */
    private fun isFinger(e: MotionEvent, i: Int) = e.getToolType(i) == MotionEvent.TOOL_TYPE_FINGER
    private fun isPen(e: MotionEvent, i: Int) = e.getToolType(i) == MotionEvent.TOOL_TYPE_STYLUS || e.getToolType(i) == MotionEvent.TOOL_TYPE_ERASER

    /** Note where pointer [i] landed, to tell a tap from a drag. */
    private fun land(e: MotionEvent, i: Int) {
        landed[e.getPointerId(i)] = PointF(e.getX(i), e.getY(i))
    }

    /** Pointer [i] starts a touch: what it does follows the settings for the finger, the pen's [button] and its eraser end. */
    private fun begin(e: MotionEvent, i: Int, button: Boolean) {
        val set = state.settings
        pointer = e.getPointerId(i)
        lastX = e.getX(i)
        lastY = e.getY(i)
        touch = when {
            e.getToolType(i) == MotionEvent.TOOL_TYPE_ERASER -> if (set.eraserEnd == EraserEnd.ERASER) Touch.ERASE else Touch.IGNORE
            isPen(e, i) && button -> when (set.penButton) {
                PenButton.NOTHING -> Touch.DRAW
                PenButton.ERASER -> Touch.ERASE
                PenButton.PICKER -> Touch.PICK
                PenButton.PAN -> Touch.PAN
            }
            isFinger(e, i) && set.fingerUse == FingerUse.PAN -> Touch.PAN
            else -> Touch.DRAW
        }
        when (touch) {
            Touch.ERASE -> {
                state.borrowEraser()
                send(ToolPointer.Kind.DOWN, e, i)
            }
            // A finger that may be the first of a tap or a pinch waits a moment before it marks the paper.
            Touch.DRAW -> if (tapping) {
                held.add(MotionEvent.obtain(e))
                postDelayed(release, HOLD_MS)
            } else {
                send(ToolPointer.Kind.DOWN, e, i)
            }
            Touch.PICK -> pick(e.getX(i), e.getY(i))
            else -> {}
        }
    }

    /** Another pointer landed: a pen takes over from fingers, fingers beside a pen are ignored, and two fingers move the view. */
    private fun pointerLanded(e: MotionEvent, i: Int, button: Boolean) {
        val current = e.findPointerIndex(pointer)
        if (touch != Touch.NAVIGATE && touch != Touch.NONE && current >= 0 && isPen(e, current)) return
        land(e, i)
        if (!isFinger(e, i)) tapping = false
        mostFingers = maxOf(mostFingers, e.pointerCount)
        if (held.isNotEmpty()) dropHeld() else if (current >= 0) end(e, current)
        if (isPen(e, i)) {
            begin(e, i, button)
        } else {
            touch = Touch.NAVIGATE
            navigating = fingers(e)
            turned = state.camera.rotation
        }
    }

    /** The pointers moved: the touch goes on. */
    private fun moved(e: MotionEvent) {
        if (tapping && (0 until e.pointerCount).any { i -> landed[e.getPointerId(i)]?.let { hypot(e.getX(i) - it.x, e.getY(i) - it.y) > slop } == true }) tapping = false
        if (touch == Touch.NAVIGATE) {
            if (e.pointerCount >= 2) navigate(e)
            return
        }
        val i = e.findPointerIndex(pointer).takeIf { it >= 0 } ?: return
        when (touch) {
            Touch.DRAW, Touch.ERASE -> if (held.isNotEmpty()) {
                held.add(MotionEvent.obtain(e))
                if (!tapping) releaseHeld()
            } else {
                sendHistory(e, i)
            }
            Touch.PAN -> {
                state.camera = state.camera.panned(e.getX(i) - lastX, e.getY(i) - lastY)
                lastX = e.getX(i)
                lastY = e.getY(i)
            }
            Touch.PICK -> pick(e.getX(i), e.getY(i))
            else -> {}
        }
    }

    /** One of several pointers lifted: the touch's own ends it; two fingers left go on moving the view from where they are. */
    private fun pointerLifted(e: MotionEvent, i: Int) {
        if (touch == Touch.NAVIGATE) {
            if (e.pointerCount > 2) navigating = fingers(e, i) else touch = Touch.IGNORE
        } else if (e.getPointerId(i) == pointer) {
            end(e, i)
            touch = Touch.IGNORE
        }
    }

    /** The touch ends at pointer [i]: a stroke is finished (and a lent eraser given back), a picked colour is taken. */
    private fun end(e: MotionEvent, i: Int) {
        when (touch) {
            Touch.DRAW -> {
                releaseHeld()
                send(ToolPointer.Kind.UP, e, i)
            }
            Touch.ERASE -> {
                send(ToolPointer.Kind.UP, e, i)
                state.returnEraser()
            }
            Touch.PICK -> picking?.let { state.setColor("primary", String.format(Locale.ROOT, "#%06x", it.color and 0xFFFFFF)) }
            else -> {}
        }
        picking = null
        touch = Touch.NONE
    }

    /** Draw the touch held back so far: it turned out to be a stroke, not a tap. */
    private fun releaseHeld() {
        if (held.isEmpty()) return
        removeCallbacks(release)
        tapping = false
        held.forEachIndexed { n, e ->
            val i = e.findPointerIndex(pointer)
            if (i >= 0) if (n == 0) send(ToolPointer.Kind.DOWN, e, i) else sendHistory(e, i)
            e.recycle()
        }
        held.clear()
    }

    /** Forget the touch held back: it draws nothing. */
    private fun dropHeld() {
        removeCallbacks(release)
        held.forEach { it.recycle() }
        held.clear()
    }

    /** The fingers tapped: two undo, three redo, the view as it was before the tap. */
    private fun tapped() {
        if (mostFingers != 2 && mostFingers != 3) return
        state.camera = touchCamera
        if (mostFingers == 2) state.undo() else state.redo()
    }

    /** Two fingers move the view: pan, pinch zoom, and twist as the settings have it. */
    private fun navigate(e: MotionEvent) {
        val was = navigating ?: return
        val now = fingers(e)
        val cam = state.camera
        val factor = if (was.span > 0f) (now.span / was.span).toDouble() else 1.0
        val twist = Camera.normalized(now.angle - was.angle)
        val turn = when (state.settings.twistTurn) {
            TwistTurn.OFF -> 0.0
            TwistTurn.ON -> twist
            TwistTurn.SNAP -> {
                // The fingers' own turn is kept apart, so the view leaves a straight position when they go on.
                turned = Camera.normalized(turned + if (cam.flipped) -twist else twist)
                val straight = Math.round(turned / 90) * 90.0
                val to = if (abs(turned - straight) <= SNAP_DEGREES) straight else turned
                Camera.normalized(to - cam.rotation).let { if (cam.flipped) -it else it }
            }
        }
        state.camera = cam.navigated(was.x, was.y, now.x, now.y, factor, turn, width, height)
        navigating = now
    }

    /** The artwork's colour under screen point ([x], [y]), shown beside it while the pen is down; none on an empty spot. */
    private fun pick(x: Float, y: Float) {
        picking = null
        val bmp = rendered ?: return
        val back = Matrix()
        if (!renderMatrix(renderedCamera ?: return).invert(back)) return
        val p = floatArrayOf(x, y)
        back.mapPoints(p)
        val (px, py) = floor(p[0]).toInt() to floor(p[1]).toInt()
        if (px !in 0 until bmp.width || py !in 0 until bmp.height) return
        val c = bmp.getPixel(px, py)
        if (Color.alpha(c) > 0) picking = Picked(x, y, c or (0xFF shl 24))
    }

    /** The colour being picked: a disc above the pen. */
    private fun drawPicked(canvas: Canvas) {
        val p = picking ?: return
        val r = PICK_DP * resources.displayMetrics.density
        val y = if (p.y > 3 * r) p.y - 2 * r else p.y + 2 * r
        pickPaint.style = Paint.Style.FILL
        pickPaint.color = p.color
        canvas.drawCircle(p.x, y, r, pickPaint)
        pickPaint.style = Paint.Style.STROKE
        pickPaint.strokeWidth = r / 8
        pickPaint.color = Color.WHITE
        canvas.drawCircle(p.x, y, r, pickPaint)
        pickPaint.color = SURROUND
        canvas.drawCircle(p.x, y, r + pickPaint.strokeWidth, pickPaint)
    }

    /** What the touch under way does. */
    private enum class Touch { NONE, DRAW, ERASE, PICK, PAN, NAVIGATE, IGNORE }

    /** A colour under the pen, and where. */
    private data class Picked(val x: Float, val y: Float, val color: Int)

    /** Two fingers: their centre, the distance between them and the direction from the first to the second (degrees). */
    private data class Fingers(val x: Float, val y: Float, val span: Float, val angle: Double)

    /** The first two pointers' [Fingers], leaving out pointer [lifted]. */
    private fun fingers(e: MotionEvent, lifted: Int = -1): Fingers {
        val (a, b) = (0 until e.pointerCount).filter { it != lifted }
        val (x0, y0, x1, y1) = listOf(e.getX(a), e.getY(a), e.getX(b), e.getY(b))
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

    /** One event for the active tool, in document points, with a pen's pressure (through the pressure curve) and tilt, taken at [time] (ms of uptime). */
    private fun sendAt(kind: ToolPointer.Kind, sx: Float, sy: Float, pressure: Float, e: MotionEvent, i: Int, time: Long) {
        val (x, y) = state.camera.toDoc(sx, sy, width, height)
        val stylus = isPen(e, i)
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
        state.pointer(ToolPointer(kind, x, y, if (stylus) state.settings.pressureCurve.apply(pressure) else 1f, tiltX, tiltY, time = time))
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
        dropHeld()
        removeCallbacks(pump)
        pumping = false
        worker.shutdown()
    }

    /** Four values. */
    private data class Quad(val w: Int, val h: Int, val camera: Camera, val revision: Int)

    companion object {
        /** The app's deep background (`--bg`). */
        val SURROUND = Color.parseColor("#0C131B")

        /** The export grid's dots, and the closest they are drawn in screen pixels. */
        private val GRID_DOT = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.parseColor("#A4AEB7") }
        const val MIN_DOT_GAP = 10.0

        /** An eraser's stroke as it is drawn: translucent grey. */
        private val ERASER_TRAIL = Color.argb(128, 128, 128, 128)

        /** Copies pixels as they are. */
        private val REPLACE = Paint().apply { xfermode = PorterDuffXfermode(PorterDuff.Mode.SRC) }

        /** A tap's longest time, and how long a first finger is held back while it may be one (ms). */
        private const val TAP_MS = 300L
        private const val HOLD_MS = 100L

        /** How near a straight position (0°, 90°, 180°, 270°) a twist catches, in degrees. */
        private const val SNAP_DEGREES = 7.0

        /** The picked colour's disc radius, in dp. */
        private const val PICK_DP = 28f

        /** The pen's buttons, and the S Pen's own actions while its button is held (down, up, move, cancel). */
        private const val PEN_BUTTONS = MotionEvent.BUTTON_STYLUS_PRIMARY or MotionEvent.BUTTON_STYLUS_SECONDARY
        private val SPEN_ACTIONS = mapOf(211 to MotionEvent.ACTION_DOWN, 212 to MotionEvent.ACTION_UP, 213 to MotionEvent.ACTION_MOVE, 214 to MotionEvent.ACTION_CANCEL)

        /** A kept buffer or bitmap is used again for a render that needs at least this part of it (one in …). */
        private const val KEPT_MOST = 4L

        /** A live stroke tile's side, in splotch pixels. */
        private const val TILE = 256
    }
}

// GLOSSARY
// - EditorCanvasView: the artwork canvas view: renders, draws tool feedback, routes touch to the tool or navigation.
// - rendered, renderedCamera, renderedRevision, rendering: the last render and whether one is under way.
// - pixels, retired, spare, bitmapOf(w, h, bytes), KEPT_MOST: the last renders' buffer and bitmap, used again when they are large enough and at most four times too large.
// - moveInk(), pump, pumping: time for wet ink every frame while it moves, without drawing. redraw: what a raster tool's worker calls.
// - worker, main: the render thread and the main thread's handler.
// - liveTiles, liveFor: the Brush's live stroke tiles and its stroke. LiveTiles: a splotch as 256-pixel tiles with a one-pixel apron; paint(part, x, y), draw(canvas, dst, paint). livePath: a path tool's stroke in progress.
// - holdEnded(): hold a raster stroke that just ended, before the held ones are drawn.
// - heldStrokes (HeldStroke), heldPath, heldUntil: finished strokes drawn until a render of their revision arrives. pathPaint: a live path's paint.
// - touch, pointer, lastX, lastY, navigating, turned: what the current touch does (Touch), its pointer, two fingers' last pose and their own turn.
// - tapping, landed, mostFingers, touchCamera, held, release, slop: telling a tap from a stroke. quality: rendered pixels per screen pixel.
// - picking, pickPaint, Picked: the colour being picked. renderMatrix(rc): the render's pixels → the screen.
// - follow(revision, tools, camera, grey), followedTools: refresh when the editor moved on, draw again when the tools did. greyPaint: the greyscale view's paint.
// - refresh(): render again if needed and redraw.
// - render(): render the document on the worker thread.
// - onDraw: what the raster tool's worker reached, the render moved to the camera, the live stroke, the Crop box, Export slices, overlays; only when something shown has changed.
// - Profiler sections: ui.tickTools, ui.liveStroke (onDraw), ui.passTime (moveInk), render.engine (render worker); onDraw sets Profiler.strokeLive while a Brush stroke is live.
// - drawLiveStroke(canvas, cam): copy the stroke's newest worker pixels in and draw its splotch; hold it when it ends.
// - followLivePath(): the active tool's stroke in progress; hold one that just ended. drawPath(canvas, path, cam): a live path in the primary colour. drawHeld(canvas, cam): a held stroke until its render arrives.
// - drawSlices(canvas, cam, tool): the Export tool's slices and boxes, over its grid.
// - drawGrid(canvas, cam, spacing): the export grid's dots. GRID_DOT, MIN_DOT_GAP: their paint and closest gap, 10 px.
// - onTouchEvent: a touch by the settings: draw, erase, pick a colour or pan with one pointer; navigate with two fingers; tap to undo or redo.
// - isFinger(e, i), isPen(e, i), land(e, i): a pointer's kind and where it landed.
// - begin(e, i, button), pointerLanded(e, i, button), moved(e), pointerLifted(e, i), end(e, i): a touch from start to end.
// - releaseHeld(), dropHeld(): draw or forget a finger held back. tapped(): undo or redo. navigate(e): two fingers move the view.
// - pick(x, y), drawPicked(canvas): the colour under the pen, and its disc.
// - onHoverEvent(e): debug mode's hovering pen readings.
// - Fingers, fingers(e, lifted): two fingers' centre, span and angle. sendHistory(e, i), send(kind, e, i), sendAt(...): touch to tool events.
// - Quad: a render's size, camera and revision.
// - TAP_MS, HOLD_MS: a tap's longest time, 300 ms; a first finger held back, 100 ms. SNAP_DEGREES: 7. PICK_DP: 28. PEN_BUTTONS, SPEN_ACTIONS: the pen's buttons and the S Pen's own actions.
// - SURROUND: the app's deep background colour. ERASER_TRAIL: an eraser's live stroke. REPLACE: a copy-as-is paint. TILE: live tile side, 256 px.
