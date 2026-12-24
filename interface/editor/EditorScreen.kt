package com.extemporecreare.app.ui.editor

import com.extemporecreare.app.components.documents.CustomPaper
import com.extemporecreare.app.components.debug.ProfileReceiver
import com.extemporecreare.app.ui.document.PaperPicker
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.DragHandle
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.scale
import com.extemporecreare.app.ui.dial.TOOLBAR_REACH
import com.extemporecreare.app.ui.dial.DialToolbar
import androidx.compose.runtime.setValue
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import com.extemporecreare.app.components.tools.EngineAnswer
import com.extemporecreare.app.tools.export.ExportTool
import com.extemporecreare.app.components.debug.DebugMode
import com.extemporecreare.app.ui.canvas.EditorCanvasView
import com.extemporecreare.app.ui.color.ColorWorkspace
import com.extemporecreare.app.ui.common.ConfirmDialog
import com.extemporecreare.app.ui.common.Confirmation
import com.extemporecreare.app.ui.debug.DebugOverlay
import com.extemporecreare.app.ui.dial.ColorControl
import com.extemporecreare.app.ui.dial.DIAL_DIAMETER
import com.extemporecreare.app.ui.dial.DialGrip
import com.extemporecreare.app.ui.dial.DialSizeSlider
import com.extemporecreare.app.ui.dial.DialStepper
import com.extemporecreare.app.ui.dial.RotaryDial
import com.extemporecreare.app.ui.dial.ToolReadout
import com.extemporecreare.app.ui.dial.setSize
import com.extemporecreare.app.ui.dial.sizeOf
import com.extemporecreare.app.ui.panels.LayerCardActions
import com.extemporecreare.app.ui.panels.LayersActions
import com.extemporecreare.app.ui.panels.LayersPanel
import com.extemporecreare.app.ui.panels.LayersViewState
import com.extemporecreare.app.ui.panels.BoardActions
import com.extemporecreare.app.ui.panels.MaskActions
import com.extemporecreare.app.ui.panels.MaskContext
import com.extemporecreare.app.ui.panels.ReferenceBoardPanel
import com.extemporecreare.app.ui.panels.TextureLibraryPanel
import com.extemporecreare.app.ui.theme.EtcColors
import com.extemporecreare.app.ui.tools.export.ExportToolSettingsPanel
import com.extemporecreare.app.ui.topbar.BAR_HEIGHT
import com.extemporecreare.app.ui.topbar.MenuCategory
import com.extemporecreare.app.ui.topbar.MenuEntry
import com.extemporecreare.app.ui.topbar.TopBar
import kotlinx.coroutines.delay
import org.json.JSONArray
import org.json.JSONObject

/** What the editor asks of the activity: the system pickers. */
class EditorRequests(val newDocument: () -> Unit, val saveAs: () -> Unit, val open: () -> Unit, val exportFolder: () -> Unit)

/**
 * The editor workspace (`uistandards.md` §4): the artwork canvas filling the screen under the top
 * bar; the Texture library upper left; Layers (or, while the Export tool is active, Export
 * Settings in its place) upper right; the Reference board lower right; and the rotary dial cropped
 * into the lower-left corner with its colour control, the tool readout beside it and the active
 * tool's settings window above the readout; its grip dragged to an edge docks it there as a toolbar
 * ([DialToolbar]), with the readout, settings and colour workspace beside it. The panels move by holding their headers and dock at
 * the workspace's edges ([MovablePanel]); the left-handed layout ([PanelLayout.leftHanded]) mirrors
 * the dial and the panels; focus mode hides them. While debug mode is on ([DebugMode]) its readout shows at the top.
 */
@Composable
fun EditorScreen(state: EditorState, requests: EditorRequests, board: BoardActions) {
    val layout = state.layout
    // The Layers panel's scroll and collapsed folders, kept while Export Settings takes its place.
    var paperDialog by remember { mutableStateOf<Pair<String, CustomPaper?>?>(null) }
    val layersView = remember { LayersViewState(ScrollState(0), mutableStateMapOf()) }
    val revision = state.revision
    // The workspace under the top bar: its place in the root and its size, in pixels (for the dial's grip).
    var workspaceOrigin by remember { mutableStateOf(Offset.Zero) }
    var workspaceSize by remember { mutableStateOf(IntSize.Zero) }
    // The screen stays on while a document is open, when the settings say so.
    val view = androidx.compose.ui.platform.LocalView.current
    androidx.compose.runtime.DisposableEffect(state.settings.keepScreenOn) {
        view.keepScreenOn = state.settings.keepScreenOn
        onDispose { view.keepScreenOn = false }
    }
    // A recovery copy of unsaved work every few minutes (§5.1), as often as the settings say.
    LaunchedEffect(state.settings.recoveryMinutes) {
        while (true) {
            delay(state.settings.recoveryMinutes * 60_000L)
            state.saveRecovery()
        }
    }
    // Section timing answers ADB broadcasts while the editor is open (ProfileReceiver).
    val context = androidx.compose.ui.platform.LocalContext.current
    androidx.compose.runtime.DisposableEffect(state) {
        var c = context
        while (c !is android.app.Activity && c is android.content.ContextWrapper) c = c.baseContext
        val receiver = (c as? android.app.Activity)?.let { ProfileReceiver(it) { state.engine } }
        receiver?.register()
        onDispose { receiver?.unregister() }
    }
    // Debug mode follows its switches (DebugMode: ADB, the Settings page), checked every second.
    LaunchedEffect(Unit) {
        while (true) {
            val on = DebugMode.isOn
            if (on != state.debugOn) {
                state.debugOn = on
                if (!on) state.penReading = null
            }
            delay(1000)
        }
    }
    Box(Modifier.fillMaxSize().background(EtcColors.Bg)) {
        AndroidView(
            factory = { EditorCanvasView(it, state) },
            update = { it.follow(state.revision, state.camera, state.greyscale) },
            modifier = Modifier.fillMaxSize().padding(top = BAR_HEIGHT),
        )
        TopBar(
            menu = listOf(
                MenuCategory("File", listOf(
                    MenuEntry("New document…") { requests.newDocument() },
                    MenuEntry("Open…") { requests.open() },
                    MenuEntry("Save as…") { requests.saveAs() },
                    MenuEntry("Export…") { requests.exportFolder() },
                    MenuEntry("Home") { state.home() },
                )),
                MenuCategory("Document", listOf(
                    MenuEntry("Document paper…") {
                        val answer = EngineAnswer(state.engine.execute("document.setup"))
                        state.show(answer.error)
                        paperDialog = answer.okObject?.let { setup ->
                            val paper = setup.optString("paper", "blank")
                            paper to CustomPaper.fromJson(setup.optJSONObject("customPaper"), paper)
                        }
                    },
                )),
                MenuCategory("View", listOf(
                    MenuEntry("Zoom in") { state.zoomBy(1.25) },
                    MenuEntry("Zoom out") { state.zoomBy(0.8) },
                    MenuEntry("Fit artwork") { state.fitArtwork() },
                    MenuEntry("Actual size (100 %)") { state.actualSize() },
                )),
                MenuCategory("Window", listOf(
                    MenuEntry(if (layout.focus) "Leave focus mode" else "Focus mode") { layout.toggleFocus() },
                    MenuEntry("Reset panel layout") { layout.reset() },
                )),
            ),
            onSave = { state.documentUri?.let { state.save(it) } ?: requests.saveAs() },
            onUndo = { state.undo() },
            onRedo = { state.redo() },
            onGreyscale = { state.greyscale = !state.greyscale },
            greyscale = state.greyscale,
            onMirror = { state.mirror() },
            mirrored = state.camera.flipped,
        )
        Box(
            Modifier.fillMaxSize().padding(top = BAR_HEIGHT).onGloballyPositioned {
                workspaceOrigin = it.boundsInRoot().topLeft
                workspaceSize = it.size
            },
        ) {
            if (!layout.focus) {
                BoxWithConstraints(Modifier.fillMaxSize()) {
                    MovablePanel(PanelLayout.TEXTURES, layout) { header ->
                        TextureLibraryPanel(state.textures, layout.texturesOpen, layout::toggleTextures, { state.insertTexture(it) }, headerModifier = header)
                    }
                    MovablePanel(PanelLayout.LAYERS, layout) { header ->
                        val export = state.activeTool as? ExportTool
                        Box {
                            if (export != null) {
                                Column(Modifier.width(368.dp)) {
                                    Box(
                                        header.fillMaxWidth().height(18.dp).background(EtcColors.Panel2, RoundedCornerShape(topStart = 12.dp, topEnd = 12.dp)),
                                        contentAlignment = Alignment.Center,
                                    ) { Icon(Icons.Outlined.DragHandle, "Hold to move Export Settings", tint = EtcColors.Soft, modifier = Modifier.size(16.dp)) }
                                    ExportToolSettingsPanel(export, state.engine, revision) { state.show(it); state.touched() }
                                }
                            } else {
                                val stack = remember(revision) { JSONObject(state.engine.layers()).optJSONObject("ok") ?: JSONObject() }
                                val rows = stack.optJSONArray("rows") ?: JSONArray()
                                val masks = MaskContext(stack.optInt("selected"), if (stack.isNull("editingMask")) null else stack.optLong("editingMask"))
                                LayersPanel(rows, masks, layout.layersOpen, layout::toggleLayers, layersActions(state, layout), layersView, headerModifier = header)
                            }
                        }
                    }
                    MovablePanel(PanelLayout.BOARD, layout) { header ->
                        ReferenceBoardPanel(state.board, state.boardRevision, state.boardSelected, layout.boardOpen, layout::toggleBoard, board, headerModifier = header)
                    }
                }
            }
            val dock = layout.toolbarDock
            // The dial's corner, and a place in from it: mirrored for the left hand.
            val left = layout.leftHanded
            val corner = if (left) Alignment.BottomEnd else Alignment.BottomStart
            val at = { x: Dp, y: Dp -> Modifier.align(corner).offset(if (left) -x else x, y) }
            val readout = @Composable { m: Modifier ->
                ToolReadout(
                    name = state.activeTool.name,
                    size = remember(revision, state.activeIndex, state.settingsOpen) { sizeOf(state.activeTool) },
                    onSize = { state.show(setSize(state.engine, state.activeTool, it)); state.touched() },
                    onTap = { state.settingsOpen = !state.settingsOpen },
                    modifier = m,
                    alignEnd = if (dock == null || dock == "top" || dock == "bottom") left else dock == "right",
                )
            }
            val colors = @Composable { m: Modifier ->
                ColorControl(state.primary, state.alternate, { state.swapColors() }, { state.colorWorkspaceOpen = !state.colorWorkspaceOpen }, m)
            }
            val workspace = @Composable { m: Modifier ->
                ColorWorkspace(state.primary, state.alternate, state.colors, state::setColor, { state.colorWorkspaceOpen = false }, m)
            }
            val settings = @Composable { m: Modifier -> Box(m) { ToolSettingsHost(state) { requests.saveAs() } } }
            // While the grip is dragged near an edge: where the toolbar would dock.
            layout.toolbarPreview?.takeIf { it != dock }?.let { edge ->
                val band = when (edge) {
                    "left" -> Modifier.align(Alignment.CenterStart).fillMaxHeight().width(TOOLBAR_REACH)
                    "right" -> Modifier.align(Alignment.CenterEnd).fillMaxHeight().width(TOOLBAR_REACH)
                    "top" -> Modifier.align(Alignment.TopCenter).fillMaxWidth().height(TOOLBAR_REACH)
                    else -> Modifier.align(Alignment.BottomCenter).fillMaxWidth().height(TOOLBAR_REACH)
                }
                Box(band.padding(8.dp).background(EtcColors.Gold.copy(alpha = 0.18f), RoundedCornerShape(16.dp)).border(2.dp, EtcColors.Gold, RoundedCornerShape(16.dp)))
            }
            if (dock == null) {
                val dx = layout.dialX.dp
                val dy = layout.dialY.dp
                // The dial's centre sits on the workspace's bottom edge near its left, as in the mockup (its right for the left hand).
                RotaryDial(
                    names = state.tools.map { it.name },
                    active = state.activeIndex,
                    onChoose = { state.chooseTool(it) },
                    onActiveTap = { state.settingsOpen = !state.settingsOpen },
                    modifier = at(DIAL_CENTRE_X - DIAL_DIAMETER / 2 + dx, DIAL_DIAMETER / 2 + dy),
                    mirrored = left,
                )
                // The inner disc: the size slider, the readout and the colour control.
                DialSizeSlider(
                    remember(revision, state.activeIndex, state.settingsOpen) { sizeOf(state.activeTool)?.first },
                    { state.show(setSize(state.engine, state.activeTool, it)); state.touched() },
                    at(52.dp + dx, (-18).dp + dy),
                )
                Box(at(120.dp + dx, (-30).dp + dy).size(1.dp, 132.dp).background(EtcColors.Line))
                readout(at(134.dp + dx, (-96).dp + dy))
                Box(at(134.dp + dx, (-20).dp + dy).size(60.dp), contentAlignment = Alignment.Center) {
                    colors(Modifier.requiredSize(76.dp).scale(60f / 76f))
                }
                DialGrip(layout, workspaceOrigin, workspaceSize, at((PanelLayout.GRIP_X_DP - 22).dp + dx, (22 - PanelLayout.GRIP_FROM_BOTTOM_DP).dp + dy))
                DialStepper({ state.stepTool(-1) }, { state.stepTool(1) }, at(DIAL_CENTRE_X + DIAL_DIAMETER / 2 + 8.dp + dx, (-12).dp + dy))
                if (state.colorWorkspaceOpen) workspace(at(16.dp + dx, (-420).dp + dy))
                if (state.settingsOpen) settings(at(DIAL_CENTRE_X + DIAL_DIAMETER / 2 + 16.dp + dx, (-72).dp + dy))
            } else {
                // The dial docked as a toolbar: its readout, colour workspace and settings beside it.
                val (bar, beside, above) = when (dock) {
                    "left" -> Triple(Alignment.CenterStart, Alignment.BottomStart, Alignment.TopStart)
                    "right" -> Triple(Alignment.CenterEnd, Alignment.BottomEnd, Alignment.TopEnd)
                    "top" -> (if (left) Alignment.TopEnd else Alignment.TopStart).let { Triple(Alignment.TopCenter, it, it) }
                    else -> Triple(Alignment.BottomCenter, corner, corner)
                }
                val inward = when (dock) {
                    "left" -> DpOffset(TOOLBAR_REACH, 0.dp)
                    "right" -> DpOffset(-TOOLBAR_REACH, 0.dp)
                    "top" -> DpOffset(0.dp, TOOLBAR_REACH)
                    else -> DpOffset(0.dp, -TOOLBAR_REACH)
                }
                val along = if (dock == "top") 1 else -1
                DialToolbar(
                    edge = dock,
                    names = state.tools.map { it.name },
                    active = state.activeIndex,
                    onChoose = { state.chooseTool(it) },
                    onActiveTap = { state.settingsOpen = !state.settingsOpen },
                    grip = { DialGrip(layout, workspaceOrigin, workspaceSize) },
                    colors = colors,
                    modifier = Modifier.align(bar).padding(8.dp),
                )
                val flat = dock == "top" || dock == "bottom"
                val away = if (left) -1 else 1
                val side = if (flat) 16.dp * away else 0.dp
                readout(Modifier.align(beside).offset(inward.x + side, inward.y + (16 * along).dp))
                if (state.settingsOpen) settings(Modifier.align(beside).offset(inward.x + side, inward.y + (72 * along).dp))
                if (state.colorWorkspaceOpen) workspace(Modifier.align(above).offset(inward.x + if (flat) 240.dp * away else 0.dp, inward.y + if (flat) 0.dp else 16.dp))
            }
            if (state.debugOn) {
                DebugOverlay(state.penReading, state.activeTool.name, state.camera.zoom, state.renderMs, Modifier.align(Alignment.TopCenter).padding(top = 12.dp))
            }
            paperDialog?.let { (paper, custom) ->
                androidx.compose.material3.AlertDialog(
                    onDismissRequest = { paperDialog = null },
                    title = { androidx.compose.material3.Text("Document paper") },
                    text = { PaperPicker(paper, custom, state.engine) { p, c -> paperDialog = p to c } },
                    confirmButton = {
                        androidx.compose.material3.TextButton(onClick = {
                            if (state.run("document.setup", JSONObject().put("paper", paper).put("customPaper", custom?.toJson() ?: JSONObject.NULL))) paperDialog = null
                        }) { androidx.compose.material3.Text("Apply") }
                    },
                    dismissButton = {
                        androidx.compose.material3.TextButton(onClick = { paperDialog = null }) { androidx.compose.material3.Text("Cancel") }
                    },
                )
            }
            state.confirm?.let { c -> ConfirmDialog(c) { state.confirm = null } }
            Column(Modifier.align(Alignment.BottomCenter).padding(bottom = if (layout.toolbarDock == "bottom") 24.dp + TOOLBAR_REACH else 24.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(8.dp)) {
                state.error?.let { text ->
                    Row(
                        Modifier.widthIn(max = 520.dp).background(EtcColors.Panel2, RoundedCornerShape(10.dp)).border(1.dp, EtcColors.Gold2, RoundedCornerShape(10.dp))
                            .padding(start = 14.dp, end = 6.dp, top = 4.dp, bottom = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(text, color = EtcColors.Text, fontSize = 13.sp, modifier = Modifier.weight(1f, fill = false))
                        Icon(Icons.Outlined.Close, "Dismiss", tint = EtcColors.Muted, modifier = Modifier.padding(start = 8.dp).size(36.dp).clickable { state.error = null }.padding(8.dp))
                    }
                }
                state.message?.let { text ->
                    LaunchedEffect(text) {
                        delay(3500)
                        if (state.message == text) state.message = null
                    }
                    Text(
                        text,
                        color = EtcColors.Text,
                        fontSize = 13.sp,
                        modifier = Modifier.background(EtcColors.Panel2, RoundedCornerShape(10.dp)).padding(horizontal = 14.dp, vertical = 8.dp),
                    )
                }
            }
        }
    }
}

/** The Layers panel's actions on the document through engine commands. */
private fun layersActions(state: EditorState, layout: PanelLayout): LayersActions {
    val ids = { id: Long -> JSONArray().put(id) }
    return LayersActions(
        card = LayerCardActions(
            select = { id -> state.run("layer.setCurrent", JSONObject().put("id", id)) },
            setVisible = { id, on -> state.run("layer.setProps", JSONObject().put("id", id).put("visible", on)) },
            setLocked = { id, on -> state.run("layer.setProps", JSONObject().put("id", id).put("locked", on)) },
            thumbnail = { id -> state.thumbnail(id) },
            setOpacity = { id, v -> state.run("transparency.set", JSONObject().put("ids", ids(id)).put("opacity", v)) },
            setFill = { id, v -> state.run("layer.setFill", JSONObject().put("ids", ids(id)).put("fill", v)) },
            setTextureScale = { id, percent -> state.run("texture.set", JSONObject().put("id", id).put("scale", percent / 100.0)) },
            mask = MaskActions(
                add = { id, mode -> state.run("layer.mask.add", JSONObject().put("id", id).put("mode", mode)) },
                fromSelection = { id -> state.run("layer.mask.fromSelection", JSONObject().put("id", id)) },
                paint = { id -> state.paintMask(id) },
                invert = { id -> state.run("layer.mask.invert", JSONObject().put("id", id)) },
                setEnabled = { id, on -> state.run("layer.mask.setEnabled", JSONObject().put("id", id).put("enabled", on)) },
                delete = { id -> state.run("layer.mask.delete", JSONObject().put("id", id)) },
                reset = { id, mode ->
                    state.run("layer.mask.delete", JSONObject().put("id", id))
                    state.run("layer.mask.add", JSONObject().put("id", id).put("mode", mode))
                },
            ),
            setBlend = { id, mode -> state.run("transparency.set", JSONObject().put("ids", ids(id)).put("blend", mode)) },
            addStyle = { id, command, params ->
                params.remove("_label")
                state.run(command, params.put("ids", ids(id)))
            },
        ),
        move = { id, target, place -> state.run("layer.move", JSONObject().put("ids", ids(id)).put("target", target).put("place", place)) },
        newVector = { state.run("layer.new", JSONObject().put("name", "Vector layer").put("role", "vector")) },
        newRaster = { state.run("layer.new", JSONObject().put("name", "Raster layer").put("role", "raster")) },
        newTexture = { if (!layout.texturesOpen) layout.toggleTextures() },
        filters = { state.filters },
        newFilter = { effect -> state.run("filter.new", JSONObject().put("effect", effect)) },
        newFolder = { state.run("layer.new", JSONObject().put("name", "Folder").put("role", "folder")) },
        deleteCurrent = {
            val rows = EngineAnswer(state.engine.layers()).okObject?.optJSONArray("rows")
            val current = rows?.let { findCurrent(it) }
            when {
                current == null -> state.message = "Select a row to delete"
                (current.optJSONArray("children")?.length() ?: 0) > 0 -> state.confirm = Confirmation(
                    "Delete “${current.optString("name")}” and everything in it?",
                    "Delete",
                ) { state.run("layer.delete", JSONObject().put("ids", ids(current.optLong("id")))) }
                else -> state.run("layer.delete", JSONObject().put("ids", ids(current.optLong("id"))))
            }
        },
    )
}

/** The rotary dial's centre: this far from the workspace's left edge, on its bottom edge. */
private val DIAL_CENTRE_X = 35.dp

/** The current row in [rows] (depth first), or null. */
private fun findCurrent(rows: JSONArray): JSONObject? {
    for (i in 0 until rows.length()) {
        val r = rows.optJSONObject(i) ?: continue
        if (r.optBoolean("current")) return r
        r.optJSONArray("children")?.let { findCurrent(it) }?.let { return it }
    }
    return null
}

// GLOSSARY
// - EditorRequests: the system pickers the editor asks the activity for.
// - EditorScreen(state, requests, board): the editor workspace; board: the Reference board panel's actions. Registers the ADB section-timing hook (ProfileReceiver) while open.
// - layersActions(state, layout): the Layers panel's engine commands (Texture opens the Texture library).
// - findCurrent(rows): the current row.
// - DIAL_CENTRE_X: the rotary dial's centre from the left edge (the right one for the left hand), 35 dp (on the bottom edge).
