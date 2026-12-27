package com.extemporecreare.app.ui.editor

import android.content.ComponentCallbacks2
import android.content.Context
import android.graphics.Bitmap
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.provider.DocumentsContract
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import com.extemporecreare.app.components.color.ColorLibrary
import com.extemporecreare.app.components.boards.ReferenceBoard
import com.extemporecreare.app.components.textures.TextureLibrary
import com.extemporecreare.app.components.debug.DebugMode
import com.extemporecreare.app.components.documents.DocumentSettings
import com.extemporecreare.app.components.documents.RecentFiles
import com.extemporecreare.app.components.debug.PenReading
import com.extemporecreare.app.components.engine.EngineBridge
import com.extemporecreare.app.components.engine.EngineFiles
import com.extemporecreare.app.components.engine.EnginePresets
import com.extemporecreare.app.components.settings.AppSettings
import com.extemporecreare.app.components.storage.ChosenFolders
import com.extemporecreare.app.components.storage.DeviceMemory
import com.extemporecreare.app.components.tools.CanvasTool
import com.extemporecreare.app.components.tools.DragBox
import com.extemporecreare.app.components.tools.EngineAnswer
import com.extemporecreare.app.components.tools.ToolPointer
import com.extemporecreare.app.components.tools.ToolResult
import com.extemporecreare.app.components.tools.ToolSettingsStore
import com.extemporecreare.app.components.tools.RasterStrokeTool
import com.extemporecreare.app.tools.brush.BrushTool
import com.extemporecreare.app.tools.inkbrush.InkBrushTool
import com.extemporecreare.app.tools.crop.CropTool
import com.extemporecreare.app.tools.eraser.EraserTool
import com.extemporecreare.app.tools.export.ExportSliceWriter
import com.extemporecreare.app.tools.export.ExportTool
import com.extemporecreare.app.tools.fill.FillTool
import com.extemporecreare.app.tools.marker.MarkerTool
import com.extemporecreare.app.tools.move.MoveTool
import com.extemporecreare.app.tools.pen.PenTool
import com.extemporecreare.app.tools.pencil.PencilTool
import com.extemporecreare.app.tools.selection.SelectionTool
import com.extemporecreare.app.tools.shapes.ShapesTool
import com.extemporecreare.app.ui.canvas.Camera
import com.extemporecreare.app.ui.common.Confirmation
import com.extemporecreare.app.ui.common.Unsaved
import org.json.JSONObject
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicInteger

/**
 * The editor's state: the engine session, the dial's tools in order, the active tool, the camera,
 * the document's revision (which the canvas and panels follow), the colours, the open document's
 * URI and the message to show. The UI reads it and calls its actions.
 */
class EditorState(private val context: Context) {

    companion object {
        /** How the engine begins its answer when a command has nothing to act on: its own name for it, which isn't shown. */
        private val UNAVAILABLE = Regex("^(command `[^`]*` is not available right now|invalid parameters for `[^`]*`): ")

        /** The recovery copies' folder in the app's files. */
        const val RECOVERY_FOLDER = "recovery"

        /** A Layers panel thumbnail's size in pixels (the card shows it 56 dp square). */
        const val THUMBNAIL_PX = 112
    }

    /** Layers panel thumbnails by row id; each stays until the row's next one is made. */
    private val thumbnails = mutableStateMapOf<Long, ImageBitmap>()

    /** Makes the thumbnails, off the UI thread, into one buffer; the latest request, and the open document's number (thumbnails of an earlier one are dropped). */
    private val thumbnailWorker = Executors.newSingleThreadExecutor { r -> Thread(r, "thumbnails").apply { isDaemon = true; priority = Thread.NORM_PRIORITY - 1 } }
    private val thumbnailBuffer by lazy { EngineBridge.renderBuffer(THUMBNAIL_PX, THUMBNAIL_PX) }
    private val thumbnailRequest = AtomicInteger(0)
    private var thumbnailDocument = 0
    private val main = Handler(Looper.getMainLooper())

    /** Which screen shows: the opening splash, the Settings page or the editor (`uistandards.md` §5.1). */
    enum class Screen { SPLASH, SETTINGS, EDITOR }

    /** The screen showing. */
    var screen by mutableStateOf(Screen.SPLASH)
        private set

    /** The app's global settings. */
    val settings = AppSettings(context)

    /** The default folders' access and names. */
    val folders = ChosenFolders(context)

    /** The recently used documents. */
    val recents = RecentFiles(context)

    /** Goes up when the recent files change. */
    var recentsRevision by mutableIntStateOf(0)
        private set

    /** The floating panels' layout. */
    val layout = PanelLayout(context)

    /** The engine session. */
    val engine = EngineBridge()

    /** Each tool's saved settings. */
    private val store = ToolSettingsStore(context)

    /** The dial's tools, in dial order (`uistandards.md` §6.1, with Marker and Pencil added). */
    val tools: List<CanvasTool> = listOf(
        BrushTool(store), InkBrushTool(store), MarkerTool(store), PencilTool(store), PenTool(store), EraserTool(store), FillTool(store),
        SelectionTool(store), ShapesTool(store), MoveTool(store), CropTool(store), ExportTool(store),
    )

    /** The active tool's index in [tools]. */
    var activeIndex by mutableIntStateOf(0)
        private set

    /** The active tool. */
    val activeTool: CanvasTool get() = tools[activeIndex]

    /** The artwork camera. */
    var camera by mutableStateOf(Camera())

    /** The reference board (`.etcr`, apart from the document), what changed in it, and its selected image. */
    val board by lazy { ReferenceBoard(context) }

    /** The filters a filter layer can apply (`filter.list`), as (effect id, label). */
    val filters: List<Pair<String, String>> by lazy {
        val list = EngineAnswer(engine.execute("filter.list", "{}")).okObject?.optJSONArray("filters")
        (0 until (list?.length() ?: 0)).mapNotNull { list?.optJSONObject(it) }.map { it.optString("effect") to it.optString("label") }
    }

    /** The Texture library's presets (`tools/Libraries/textures`). */
    val textures by lazy { TextureLibrary(context) }
    var boardRevision by mutableIntStateOf(0)
        private set
    var boardSelected by mutableStateOf<String?>(null)

    /** Goes up whenever the document may have changed: the canvas renders again and panels read again. */
    var revision by mutableIntStateOf(0)
        private set

    /** Goes up when the active tool, the selection or the tool's boxes on the canvas may have changed, which the document's [revision] doesn't tell. */
    var toolRevision by mutableIntStateOf(0)
        private set

    /** Goes up when the pen leaves a raster stroke and when one ends: whether there is a step to undo may have changed. */
    var strokeRevision by mutableIntStateOf(0)
        private set

    /** The primary (stroke) and alternate (fill) colours, `#rrggbb` or null. */
    var primary by mutableStateOf<String?>("#000000")
        private set
    var alternate by mutableStateOf<String?>("#ffffff")
        private set

    /** The colour workspace's swatches and history, and whether it is open. */
    val colors = ColorLibrary(context)
    var colorWorkspaceOpen by mutableStateOf(false)

    /** A question to confirm before a destructive action, or null. */
    var confirm by mutableStateOf<Confirmation?>(null)

    /** A brief message to show (a result), or null; it goes after a few seconds. */
    var message by mutableStateOf<String?>(null)

    /** An error to show until it is dismissed (`uistandards.md` §11), or null. */
    var error by mutableStateOf<String?>(null)

    /** Debug mode: whether it is on (followed by the editor), the last pointer reading and the last render's time. */
    var debugOn by mutableStateOf(false)
    var penReading by mutableStateOf<PenReading?>(null)
    var renderMs by mutableStateOf(0L)

    /** Whether the active tool's settings window is open. */
    var settingsOpen by mutableStateOf(false)

    /** The open document's URI (null: never saved). */
    var documentUri: Uri? = null
        private set

    /** Whether a document is open: the splash then offers the way back to it. */
    var documentOpen by mutableStateOf(false)
        private set

    /** Whether the canvas shows in greyscale; the artwork keeps its colours. */
    var greyscale by mutableStateOf(false)

    /** The question about unsaved changes showing, or null; [askSaveAs] opens the system's Save as, and [afterSave] goes on once it has saved. */
    var unsaved by mutableStateOf<Unsaved?>(null)
        private set
    var askSaveAs: () -> Unit = {}
    private var afterSave: (() -> Unit)? = null

    /** The canvas view's size in pixels. */
    private var viewW = 0
    private var viewH = 0

    /**
     * Install the presets and set up data recovery; a cold launch shows the splash (§5.1), unless a
     * session was interrupted: its recovery copies are opened and the editor shows them.
     */
    fun start() {
        DebugMode.switchedOn = settings.debugReadout
        EngineBridge.setPresetsRoot(EnginePresets.install(context).path)
        limitUndo()
        EngineBridge.setImageBudget(DeviceMemory.images(context))
        EngineBridge.setHybridInk(settings.hybridInk)
        val folder = java.io.File(context.filesDir, RECOVERY_FOLDER).apply { mkdirs() }
        show(EngineAnswer(engine.execute("prefs.set", JSONObject().put("values", JSONObject().put("recoveryFolder", folder.path).put("autosaveRecovery", true)).toString())).error)
        recoverInterrupted()
        board.restore()
    }

    /** Open the recovery copies an interrupted session left, if any (§5.1); a failure is shown. */
    private fun recoverInterrupted() {
        val copies = EngineAnswer(engine.execute("file.recovery.list", "{}")).okObject?.optJSONArray("copies") ?: return
        val left = (0 until copies.length()).mapNotNull { copies.optJSONObject(it) }.filter { !it.optBoolean("open") && !it.optBoolean("running") }
        if (left.isEmpty()) return
        val restored = EngineAnswer(engine.execute("file.recovery.restore", "{}"))
        val ok = restored.okObject
        if (ok == null) {
            error = "Couldn't recover the interrupted session: ${restored.error}"
            return
        }
        val failed = ok.optJSONArray("failed")?.length() ?: 0
        if ((ok.optJSONArray("restored")?.length() ?: 0) == 0) {
            error = "Couldn't recover the interrupted session"
            return
        }
        documentUri = activeFile()
        afterDocumentChange()
        message = if (failed > 0) "Recovered the session; $failed recovery copies were damaged" else "Recovered your unsaved work: save it to keep it"
    }

    /** Write a recovery copy of the document's unsaved changes (the app does this every few minutes and when it goes to the background). */
    fun saveRecovery() {
        if (!documentOpen) return
        val error = EngineAnswer(engine.execute("file.recovery.save", "{}")).error
        DebugMode.log("engine", "file.recovery.save → ${error ?: "ok"}")
    }

    /** Going to the background: the reference board's unsaved state is kept, and saved to its file when it has one (`filestandard.md` §7.3). */
    fun backgroundBoard() {
        board.saveIfChanged()?.let { this.error = "Couldn't save the reference board: $it" }
        boardChanged()
    }

    /** Embed board image [id] in the board (`filestandard.md` §7.2): saved inside the `.etcr`. */
    fun boardEmbed(id: String) {
        val error = board.embed(id)
        if (error != null) this.error = error else message = "Embedded: save the board to keep it"
        boardChanged()
    }

    /** Board image [id]'s picture, scaled down, from its file (an embedded one's local copy). Reads files: call off the main thread. */
    fun boardPicture(id: String): android.graphics.Bitmap? = board.fileOf(id)?.let { ReferenceBoard.decode(context, it) }

    /** The reference board changed: its panel reads it again. */
    fun boardChanged() {
        boardRevision++
    }

    /** A reference board file call's result: [error] is shown; the panel reads the board again. */
    fun boardDone(error: String?) {
        if (error != null) this.error = error
        if (boardSelected != null && board.images().none { it.optString("id") == boardSelected }) boardSelected = null
        boardChanged()
    }

    /** A new document from [settings] in place of the open one, the settings kept as the defaults. */
    fun newDocument(settings: DocumentSettings) = replacing {
        val answer = EngineAnswer(engine.newDocument(settings.toEngineJson().toString()))
        if (!answer.isOk) {
            show(answer.error)
            stay()
            return@replacing
        }
        DocumentSettings.keepDefaults(context, settings)
        documentUri = null
        closeOthers()
        afterDocumentChange()
    }

    /** One of the engine's open documents. */
    private class OpenDocument(val index: Int, val name: String, val modified: Boolean, val active: Boolean)

    private fun documents(): List<OpenDocument> {
        val list = JSONObject(engine.documents()).optJSONArray("ok") ?: return emptyList()
        return (0 until list.length()).map { list.getJSONObject(it) }.map { d ->
            val name = if (d.isNull("path")) d.optString("title") else displayName(Uri.parse(d.optString("path")))
            OpenDocument(d.optInt("index"), name, d.optBoolean("modified"), d.optBoolean("active"))
        }
    }

    /** The file of the engine's active document, or null when it was never saved. */
    private fun activeFile(): Uri? = activeDocument()?.takeIf { !it.isNull("path") }?.let { Uri.parse(it.optString("path")) }

    /** The engine's active document as [EngineBridge.documents] lists it, or null when none is open. */
    private fun activeDocument(): JSONObject? {
        val list = JSONObject(engine.documents()).optJSONArray("ok") ?: return null
        return (0 until list.length()).map { list.getJSONObject(it) }.firstOrNull { it.optBoolean("active") }
    }

    /** The file name Save as offers: the document's own name. */
    fun fileName(): String {
        val name = activeFile()?.let { displayName(it) } ?: activeDocument()?.optString("title")?.removeSuffix(" [Recovered]")
        return (name?.removeSuffix(".etc")?.trim().orEmpty().ifEmpty { "Untitled" }) + ".etc"
    }

    /** Run [action], which puts another document in place of the open ones, once their unsaved changes are saved or discarded. */
    private fun replacing(action: () -> Unit) {
        // What a tool still holds becomes part of the document first.
        settleTools()
        activeTool.deactivate(engine)
        askUnsaved(documents().filter { it.modified }.sortedByDescending { it.active }, action)
    }

    /** Ask about each of [left] in turn, the one asked about showing behind the question, then run [action]; Cancel keeps them all. */
    private fun askUnsaved(left: List<OpenDocument>, action: () -> Unit) {
        val first = left.firstOrNull()
        if (first == null) {
            activeTool.deactivate(engine)
            action()
            return
        }
        if (!first.active) {
            // One of several recovered documents: show which.
            show(EngineAnswer(engine.execute("document.activate", JSONObject().put("index", first.index).toString())).error)
            documentUri = activeFile()
            afterDocumentChange()
        }
        val next = { askUnsaved(left.drop(1), action) }
        unsaved = Unsaved(
            first.name,
            save = { unsaved = null; saveOpen(next) },
            discard = { unsaved = null; next() },
            stay = { unsaved = null; stay() },
        )
    }

    /** Save the open document to its file, or where the user chooses, then go on with [next]. */
    private fun saveOpen(next: () -> Unit) {
        val uri = documentUri
        if (uri == null) {
            afterSave = next
            askSaveAs()
        } else if (save(uri)) {
            next()
        } else {
            stay()
        }
    }

    /** The system's Save as gave [uri], or null when it was cancelled. */
    fun savedAs(uri: Uri?) {
        val next = afterSave
        afterSave = null
        if (uri != null && save(uri)) next?.invoke() else if (next != null) stay()
    }

    /** The open document stays: its tool goes on. */
    private fun stay() = show(activeTool.activate(engine, viewJson()))

    /** Close every document but the active one; their recovery copies go with them. */
    private fun closeOthers() {
        val others = documents().filter { !it.active }.sortedByDescending { it.index }
        for (d in others) show(EngineAnswer(engine.execute("file.close", JSONObject().put("index", d.index).toString())).error)
        // Their decoded images go too.
        if (others.isNotEmpty()) EngineBridge.trimImages(0)
    }

    /** The system asks for memory at [level] (`ComponentCallbacks2`): out of sight, decoded images go down to a quarter of their share, and in the background all of them; they are decoded again when needed. */
    fun trimMemory(level: Int) {
        when {
            level >= ComponentCallbacks2.TRIM_MEMORY_BACKGROUND -> EngineBridge.trimImages(0)
            level >= ComponentCallbacks2.TRIM_MEMORY_UI_HIDDEN -> EngineBridge.trimImages(DeviceMemory.images(context) / 4)
        }
    }

    /** The app ends: the engine session closes. */
    fun close() {
        thumbnailRequest.incrementAndGet()
        thumbnailWorker.shutdown()
        engine.close()
    }

    /** From the splash back to the open document. */
    fun backToDocument() {
        screen = Screen.EDITOR
    }

    /** Back to the splash (Home): the document stays open until another replaces it. */
    fun home() {
        keepCamera()
        screen = Screen.SPLASH
        recentsRevision++
    }

    /** The Settings page, from the splash, and back. */
    fun openSettings() {
        screen = Screen.SETTINGS
    }

    fun closeSettings() {
        screen = Screen.SPLASH
    }

    /** Give the undo steps the settings' share of the device's memory. */
    fun limitUndo() {
        show(EngineAnswer(engine.setHistoryBudget(DeviceMemory.share(context, settings.undoShare))).error)
    }

    /** Show or hide the debug readout. */
    fun showDebug(on: Boolean) {
        settings.debugReadout = on
        DebugMode.switchedOn = on
    }

    /** Take [uri] off the recent files. */
    fun forget(uri: Uri) {
        recents.remove(uri)
        recentsRevision++
    }

    /** Empty the recent files. */
    fun clearRecents() {
        recents.clear()
        recentsRevision++
    }

    /** The canvas view's size: fit the artwork the first time it is known. */
    fun onViewSize(w: Int, h: Int) {
        val first = viewW == 0
        viewW = w
        viewH = h
        if (first) restoreCamera()
    }

    /** Fit the first artboard in the view; on an infinite canvas, the artwork (else the origin at 100 %). */
    fun fitArtwork() {
        if (viewW == 0) return
        val a = EngineAnswer(engine.state()).okObject?.optJSONArray("artboards")?.optJSONObject(0)
            ?: EngineAnswer(engine.execute("export.slice.list", "{}")).okObject?.optJSONObject("contentBounds")
        camera = if (a == null) {
            Camera(0.0, 0.0, 1.0, camera.flipped, camera.rotation)
        } else {
            Camera.fit(a.optDouble("x"), a.optDouble("y"), a.optDouble("width"), a.optDouble("height"), viewW, viewH, camera.rotation).copy(flipped = camera.flipped)
        }
    }

    /** Zoom the view by [factor] about its centre. */
    fun zoomBy(factor: Double) {
        if (viewW == 0) return
        camera = camera.zoomedAbout(factor, viewW / 2f, viewH / 2f, viewW, viewH)
    }

    /** The view at 100 % (one screen pixel a point), its centre kept. */
    fun actualSize() {
        camera = camera.copy(zoom = 1.0)
    }

    /** Keep the camera (centre, zoom, rotation, mirroring) with the document, so a save writes it (§12). */
    private fun keepCamera() {
        engine.setView(JSONObject().put("x", camera.cx).put("y", camera.cy).put("zoom", camera.zoom).put("rotation", camera.rotation).put("flipped", camera.flipped).toString())
    }

    /** The camera the document keeps (with its rotation and mirroring), else an upright, unmirrored view fitting the artwork. */
    private fun restoreCamera() {
        val v = runCatching { JSONObject(engine.view()).optJSONObject("ok") }.getOrNull()
        if (v != null && viewW > 0) {
            camera = Camera(v.optDouble("x"), v.optDouble("y"), v.optDouble("zoom", 1.0), v.optBoolean("flipped", false), v.optDouble("rotation", 0.0))
        } else {
            camera = Camera()
            fitArtwork()
        }
    }

    /** The view state the tools take: the zoom and the view's frame in document points. */
    fun viewJson(): String {
        val v = camera.viewport(viewW.coerceAtLeast(1), viewH.coerceAtLeast(1))
        val frame = JSONObject().put("x", v[0]).put("y", v[1]).put("width", v[2]).put("height", v[3])
        return JSONObject().put("zoom", camera.zoom).put("viewport", frame).toString()
    }

    /** Make tool [index] the active one (the dial turned it into the sight). */
    fun chooseTool(index: Int) {
        if (index == activeIndex) return
        engine.mark()
        show(activeTool.deactivate(engine))
        DebugMode.log("tool", "chose ${tools[index].name}")
        activeIndex = index
        settingsOpen = false
        show(activeTool.activate(engine, viewJson()))
        // The tool left may have finished what it held.
        if (engine.changedSinceMark()) revision++
        toolRevision++
    }

    /** The tool the pen's button or eraser end took over from, and whether its settings window was open. */
    private var lentFrom: Pair<Int, Boolean>? = null

    /** The Eraser for one stroke of the pen's eraser end or button ([returnEraser] after it). */
    fun borrowEraser() {
        if (activeTool is EraserTool) return
        lentFrom = activeIndex to settingsOpen
        chooseTool(tools.indexOfFirst { it is EraserTool })
    }

    /** Back to the tool the Eraser took over from, if it did. */
    fun returnEraser() {
        val (index, open) = lentFrom ?: return
        lentFrom = null
        chooseTool(index)
        settingsOpen = open
    }

    /** Feed a canvas pointer event to the active tool. */
    fun pointer(event: ToolPointer) {
        val started = System.nanoTime()
        val r = activeTool.pointer(engine, event, viewJson())
        if (event.kind != ToolPointer.Kind.DRAG || r.error != null) {
            DebugMode.log("tool", "${activeTool.name} ${event.kind} (${"%.2f".format(event.x)}, ${"%.2f".format(event.y)}) in ${(System.nanoTime() - started) / 1_000_000} ms → created ${r.created} changed ${r.changed} error ${r.error}")
        }
        show(r)
        val up = event.kind == ToolPointer.Kind.UP
        if (activeTool is RasterStrokeTool<*>) {
            // Its worker tells when the document has the stroke ([tickTools]).
            if (up) strokeRevision++
            if (r.changed) revision++
        } else {
            if (up || r.changed) revision++
            if (up || event.kind == ToolPointer.Kind.DOWN) toolRevision++
        }
    }

    /** Before the canvas draws a frame: take in what a raster tool's worker reached; a stroke it kept has changed the document. */
    fun tickTools() {
        val kept = (activeTool as? RasterStrokeTool<*>)?.tick() ?: return
        show(kept)
        strokeRevision++
        if (kept.changed) revision++
    }

    /** Whether the active tool's wet ink moves: the canvas then calls [passTime] every frame. */
    val inkMoves: Boolean get() = (activeTool as? RasterStrokeTool<*>)?.wantsFrames == true

    /** Time passes for the active tool's wet ink at [now] (ms of uptime). */
    fun passTime(now: Long) {
        (activeTool as? RasterStrokeTool<*>)?.passTime(engine, now)
    }

    /** Keep an ink stroke still drying before something else changes the document. */
    private fun settleTools() {
        (activeTool as? RasterStrokeTool<*>)?.settle(engine)?.let {
            show(it)
            strokeRevision++
            if (it.changed) revision++
        }
    }

    /** Whether there is a step to undo (a stroke still drying is one) and one to redo. */
    fun steps(): Pair<Boolean, Boolean> {
        val s = EngineAnswer(engine.state()).okObject
        val drying = (activeTool as? RasterStrokeTool<*>)?.drying == true
        return (drying || s?.optBoolean("undo") == true) to (s?.optBoolean("redo") == true)
    }

    /** Undo or redo one step. */
    fun undo() = step("edit.undo")
    fun redo() = step("edit.redo")

    private fun step(command: String) {
        settleTools()
        show(EngineAnswer(engine.execute(command, "{}")).error)
        (activeTool as? ExportTool)?.refresh(engine)
        revision++
    }

    /** Horizontal mirror: mirror the view across the document's up/down axis. */
    fun mirror() {
        camera = camera.mirrored()
    }

    /** Swap the primary and alternate colours (the colour control's tap). */
    fun swapColors() {
        val values = JSONObject().put("stroke", alternate ?: JSONObject.NULL).put("fill", primary ?: JSONObject.NULL)
        readColors(engine.setPaintDefaults(values.toString()))
    }

    /** Set the [which] colour ("primary" or "alternate") to [hex], noted in the colour history. */
    fun setColor(which: String, hex: String) {
        val key = if (which == "primary") "stroke" else "fill"
        readColors(engine.setPaintDefaults(JSONObject().put(key, hex).toString()))
        colors.used(hex)
    }

    /** Read the colours from an answer of the paint defaults (else ask the engine). */
    private fun readColors(answer: String = engine.paintDefaults()) {
        val c = EngineAnswer(answer).okObject ?: return
        primary = c.optString("stroke").takeIf { !c.isNull("stroke") && it.isNotEmpty() }
        alternate = c.optString("fill").takeIf { !c.isNull("fill") && it.isNotEmpty() }
    }

    /** Run an engine command for a panel and read the document again → whether it worked. */
    fun run(command: String, params: JSONObject): Boolean {
        val error = EngineAnswer(engine.execute(command, params.toString())).error
        DebugMode.log("engine", "$command $params → ${error ?: "ok"}")
        show(error)
        revision++
        return error == null
    }

    /**
     * Start or stop painting layer [id]'s mask (`transparency.editOpacityMask`): while painting,
     * the tools draw into the mask, where white shows the layer, black hides it and greys partly
     * show it; another layer's mask being painted is left first.
     */
    fun paintMask(id: Long) {
        val stack = EngineAnswer(engine.layers()).okObject
        val editing = stack?.takeIf { !it.isNull("editingMask") }?.optLong("editingMask")
        if (editing != null) run("transparency.stopEditingOpacityMask", JSONObject())
        if (editing != id) run("transparency.editOpacityMask", JSONObject().put("id", id))
    }

    /** Layers panel row [id]'s thumbnail as last made ([refreshThumbnails]), or null when it has nothing to show. */
    fun thumbnail(id: Long): ImageBitmap? = thumbnails[id]

    /**
     * The document may have changed: make the thumbnails of the rows in view ([shown]) whose art did
     * again, off the UI thread; those of rows that are gone (not in [all]) go. A later call takes over
     * from one still at work.
     */
    fun refreshThumbnails(all: Set<Long>, shown: List<Long>) {
        if (engine.isClosed) return
        thumbnails.keys.filter { it !in all }.forEach { thumbnails.remove(it) }
        val request = thumbnailRequest.incrementAndGet()
        val document = thumbnailDocument
        thumbnailWorker.execute {
            for (id in shown) {
                if (thumbnailRequest.get() != request) return@execute
                val image = makeThumbnail(id, thumbnails.containsKey(id)) ?: continue
                main.post { if (document == thumbnailDocument) image.bitmap?.let { thumbnails[id] = it } ?: thumbnails.remove(id) }
            }
        }
    }

    /** A thumbnail made on the worker: null when the row has nothing to show. */
    private class MadeThumbnail(val bitmap: ImageBitmap?)

    /** Worker only: row [id]'s thumbnail, or null when it is as the one shown ([kept]: there is one). */
    private fun makeThumbnail(id: Long, kept: Boolean): MadeThumbnail? {
        val made = try {
            engine.thumbnail(id, THUMBNAIL_PX, kept, thumbnailBuffer)
        } catch (_: IllegalStateException) {
            // The session was closed meanwhile.
            return null
        }
        return when (made) {
            EngineBridge.THUMBNAIL_SAME -> null
            EngineBridge.THUMBNAIL_MADE -> {
                thumbnailBuffer.rewind()
                MadeThumbnail(Bitmap.createBitmap(THUMBNAIL_PX, THUMBNAIL_PX, Bitmap.Config.ARGB_8888).also { it.copyPixelsFromBuffer(thumbnailBuffer) }.asImageBitmap())
            }
            else -> MadeThumbnail(null)
        }
    }

    /** Insert [texture] as a texture layer (`uistandards.md` §7.4): a live pattern, editable, not baked in. */
    fun insertTexture(texture: TextureLibrary.Texture) {
        val file = runCatching { textures.file(texture) }.getOrElse { error = "Couldn't read the texture ${texture.name}"; return }
        if (run("texture.new", JSONObject().put("path", file.path).put("name", texture.name))) message = "Added texture ${texture.name}"
    }

    /** Save to [uri] (the document's own, or a new one from Save As) → whether it was saved. */
    fun save(uri: Uri): Boolean {
        settleTools()
        keepCamera()
        val answer = EngineAnswer(EngineFiles(context, engine).save(uri))
        if (answer.isOk) {
            documentUri = uri
            recents.add(uri, displayName(uri))
            recentsRevision++
            message = "Saved"
        } else {
            show(answer.error)
        }
        return answer.isOk
    }

    /** Open the document at [uri] in place of the open one. */
    fun open(uri: Uri) = replacing {
        val answer = EngineAnswer(EngineFiles(context, engine).open(uri))
        if (!answer.isOk) {
            show(answer.error)
            stay()
            return@replacing
        }
        documentUri = uri
        recents.add(uri, displayName(uri))
        recentsRevision++
        closeOthers()
        afterDocumentChange()
    }

    /** [uri]'s display name. */
    private fun displayName(uri: Uri): String =
        com.extemporecreare.app.components.engine.UriReplace(context).displayName(uri).ifEmpty { uri.lastPathSegment ?: "Document" }

    /** Export the regions the Export tool's scope writes into folder [tree] (the main menu's Export). */
    fun exportTo(tree: Uri) {
        val export = tools.filterIsInstance<ExportTool>().first()
        export.refresh(engine)
        val artboards = EngineAnswer(engine.state()).okObject?.optJSONArray("artboards")
        val boxes = (0 until (artboards?.length() ?: 0)).mapNotNull { i ->
            artboards?.optJSONObject(i)?.let { DragBox.of(it.optDouble("x"), it.optDouble("y"), it.optDouble("width"), it.optDouble("height")) }
        }
        val writer = ExportSliceWriter(context)
        val regions = writer.regions(export.slices, export.scope, export.selectedId, boxes)
        if (regions.isEmpty()) {
            message = "Nothing to export"
            return
        }
        val parent = DocumentsContract.buildDocumentUriUsingTree(tree, DocumentsContract.getTreeDocumentId(tree))
        var written = 0
        for (region in regions) {
            val (mime, ext) = when (region.format) {
                "jpg" -> "image/jpeg" to "jpg"
                "webp" -> "image/webp" to "webp"
                else -> "image/png" to "png"
            }
            val target = runCatching { DocumentsContract.createDocument(context.contentResolver, parent, mime, "${region.name}.$ext") }.getOrNull()
            val error = if (target == null) "can't create ${region.name}.$ext" else writer.write(engine, region, target)
            if (error != null) show(error) else written++
        }
        if (written == regions.size) message = "Exported $written ${if (written == 1) "file" else "files"}"
    }

    /** After a new or opened document: colours, tool, camera and panels again. */
    private fun afterDocumentChange() {
        tools.forEach { (it as? RasterStrokeTool<*>)?.documentChanged() }
        thumbnailDocument++
        thumbnails.clear()
        readColors()
        show(activeTool.activate(engine, viewJson()))
        restoreCamera()
        documentOpen = true
        screen = Screen.EDITOR
        revision++
    }

    /** Something outside the tools changed the document (a panel, a settings window): read it again. */
    fun touched() {
        revision++
    }

    /** Step the dial one tool on ([by] 1) or back (−1), the stepped alternative to turning it (§13.2). */
    fun stepTool(by: Int) = chooseTool((activeIndex + by).mod(tools.size))

    /** Show [r]'s error, if any. */
    fun show(r: ToolResult) = show(r.error)

    /** Show [error] until it is dismissed, if not null. */
    fun show(error: String?) {
        if (error != null) this.error = error.replace(UNAVAILABLE, "").replaceFirstChar { it.uppercase() }
    }
}

// GLOSSARY
// - EditorState: the editor's engine session, tools, active tool, camera, revision, colours, document URI, message and error.
// - engine: the engine session. store: the tools' saved settings.
// - tools: the dial's tools in order. activeIndex, activeTool: the active one.
// - camera: the artwork camera. revision: goes up when the document may have changed. toolRevision: when the tool, the selection or the tool's boxes may have. strokeRevision: when the pen leaves a raster stroke or one ends.
// - primary, alternate: the stroke and fill defaults. message: a brief result. error: an error shown until dismissed. settingsOpen: the tool settings window.
// - documentOpen, backToDocument(): whether a document is open, and the way back to it from the splash. greyscale: the canvas shown in greyscale.
// - unsaved, replacing(action), askUnsaved(left, action): Save, Discard or Cancel before another document takes the open one's place.
// - OpenDocument, documents(), closeOthers(): the engine's open documents. stay(): the open document stays.
// - saveOpen(next), savedAs(uri), askSaveAs, afterSave: save the document being left, through Save as when it has no file.
// - documentUri: the open document's URI. activeDocument(), activeFile(): the engine's active document and its file. fileName(): the name Save as offers. viewW, viewH: the canvas size.
// - debugOn, penReading, renderMs: debug mode's state for the readout.
// - settings: the app's global settings. folders: the default folders' access and names. openSettings(), closeSettings(): the Settings page. limitUndo(): the undo memory limit. showDebug(on): the debug readout.
// - lentFrom, borrowEraser(), returnEraser(): the Eraser for one stroke of the pen's eraser end or button.
// - Screen, screen: the splash, the Settings page or the editor. recents, recentsRevision: the recent files. layout: the panels' layout.
// - RECOVERY_FOLDER: the recovery folder (the interval is a setting).
// - start(): presets, recovery setup, an interrupted session recovered. recoverInterrupted(): open its copies. saveRecovery(): write a copy.
// - board, boardRevision, boardSelected: the reference board, what changed in it, its selected image.
// - boardEmbed(id): embed a board image in the board. boardPicture(id): a board image's picture.
// - paintMask(id): start or stop painting a layer's mask.
// - textures, insertTexture(texture): the Texture library and inserting a texture layer. filters: the filter layers' filters.
// - backgroundBoard(): keep or save the board going to the background. boardChanged(), boardDone(error): the board panel reads it again.
// - stepTool(by): step the dial. newDocument(settings): a new finite or infinite document. home(): back to the splash.
// - forget(uri), clearRecents(): change the recent files.
// - zoomBy(factor), actualSize(): view controls. keepCamera(), restoreCamera(): the camera kept with the document.
// - displayName(uri): a document's name.
// - onViewSize(w, h): the canvas size; restores the camera the first time. fitArtwork(): fit the first artboard or the artwork.
// - viewJson(): the zoom and view frame for the tools.
// - chooseTool(index): make a tool active. pointer(event): feed a canvas event to the active tool.
// - undo(), redo(), step(command): one step back or forward. steps(): whether there is one to undo and to redo. UNAVAILABLE: the start of an engine message that isn't shown.
// - colors, colorWorkspaceOpen: the colour workspace's library and whether it is open. setColor(which, hex): set primary or alternate.
// - confirm: a question to confirm before a destructive action.
// - mirror(): mirror the view across the document's up/down axis. swapColors(): swap primary and alternate. readColors(answer): read the defaults.
// - run(command, params): a panel's engine command.
// - save(uri), open(uri): the document's file. exportTo(tree): write the export regions into a folder.
// - afterDocumentChange(): colours, tool, camera and panels after a new or opened document.
// - touched(): the document changed outside the tools.
// - show(r), show(error): show an error.
// - THUMBNAIL_PX, thumbnails, thumbnail(id): Layers panel thumbnails, 112 px, as last made. refreshThumbnails(all, shown), makeThumbnail(id, kept), MadeThumbnail: make those whose art changed, on thumbnailWorker into thumbnailBuffer (thumbnailRequest: the latest call; thumbnailDocument: the open document's number; main: the main thread's handler).
// - trimMemory(level): give decoded images back to the system. close(): the engine session closes.
// - tickTools(): take in what a raster tool's worker reached, before a frame. inkMoves, passTime(now): time for the active tool's wet ink. settleTools(): keep a drying stroke before undo, redo or save.
