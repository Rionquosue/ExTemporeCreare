package com.extemporecreare.app.ui.editor

import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.layout.layout
import androidx.compose.foundation.layout.wrapContentSize
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.DragHandle
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import com.extemporecreare.app.ui.panels.BOARD_HEIGHT
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.scale
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.toSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import com.extemporecreare.app.components.debug.DebugMode
import com.extemporecreare.app.components.debug.ProfileReceiver
import com.extemporecreare.app.components.documents.CustomPaper
import com.extemporecreare.app.components.tools.EngineAnswer
import com.extemporecreare.app.tools.export.ExportTool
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
import com.extemporecreare.app.ui.dial.DialToolbar
import com.extemporecreare.app.ui.dial.RotaryDial
import com.extemporecreare.app.ui.dial.TOOLBAR_REACH
import com.extemporecreare.app.ui.dial.ToolReadout
import com.extemporecreare.app.ui.dial.setSize
import com.extemporecreare.app.ui.dial.sizeOf
import com.extemporecreare.app.ui.document.PaperPicker
import com.extemporecreare.app.ui.panels.BoardActions
import com.extemporecreare.app.ui.panels.LAYERS_WIDTH
import com.extemporecreare.app.ui.panels.LayerCardActions
import com.extemporecreare.app.ui.panels.LayersActions
import com.extemporecreare.app.ui.panels.LayersPanel
import com.extemporecreare.app.ui.panels.LayersViewState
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
import com.extemporecreare.app.ui.common.FieldFocus
import com.extemporecreare.app.ui.common.LocalFieldFocus
import com.extemporecreare.app.ui.common.leavesFields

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
    val fields = remember { FieldFocus() }
    CompositionLocalProvider(LocalFieldFocus provides fields) { Box(Modifier.fillMaxSize().leavesFields(fields).background(EtcColors.Bg)) {
        AndroidView(
            factory = { EditorCanvasView(it, state) },
            update = { it.follow(state.revision, state.toolRevision, state.camera, state.greyscale) },
            modifier = Modifier.fillMaxSize().padding(top = BAR_HEIGHT),
        )
        EditorTopBar(state, requests, layout) { paper, custom -> paperDialog = paper to custom }
        // The docked panels' sizes: Layers keeps clear of the Reference board, the docked dial's readout of all.
        val sizes = remember { mutableStateMapOf<String, IntSize>() }
        val boardSize = sizes[PanelLayout.BOARD] ?: IntSize.Zero
        val sized = { key: String -> Modifier.onSizeChanged { sizes[key] = it } }
        Box(
            Modifier.fillMaxSize().padding(top = BAR_HEIGHT).onGloballyPositioned {
                workspaceOrigin = it.boundsInRoot().topLeft
                workspaceSize = it.size
            },
        ) {
            if (!layout.focus) {
                // Clear of the dial while it is docked at an edge as a toolbar.
                val beside = layout.toolbarDock.let { d -> PaddingValues(if (d == "left") TOOLBAR_REACH else 0.dp, if (d == "top") TOOLBAR_REACH else 0.dp, if (d == "right") TOOLBAR_REACH else 0.dp, if (d == "bottom") TOOLBAR_REACH else 0.dp) }
                BoxWithConstraints(Modifier.fillMaxSize().padding(beside)) {
                    // Docked above the Reference board, Layers ends where the board begins.
                    val above = mapOf("topEnd" to "bottomEnd", "topStart" to "bottomStart")[layout.places[PanelLayout.LAYERS]?.dock]
                    val under = if (above != null && above == layout.places[PanelLayout.BOARD]?.dock) with(LocalDensity.current) { boardSize.height.toDp() } + PANEL_GAP else 0.dp
                    val layersRoom = (maxHeight - PANEL_GAP * 2 - under).coerceAtLeast(LAYERS_LEAST)
                    // In a low workspace the board's view gives way, so that both fit.
                    val boardView = if (under > 0.dp && layout.layersOpen) (maxHeight - PANEL_GAP * 3 - LAYERS_LEAST - (if (state.boardSelected == null) 140.dp else 196.dp)).coerceIn(100.dp, BOARD_HEIGHT) else BOARD_HEIGHT
                    MovablePanel(PanelLayout.TEXTURES, layout) { header ->
                        TextureLibraryPanel(state.textures, layout.texturesOpen, layout::toggleTextures, { state.insertTexture(it) }, sized(PanelLayout.TEXTURES), header)
                    }
                    MovablePanel(PanelLayout.LAYERS, layout) { header ->
                        val export = state.activeTool as? ExportTool
                        Box(sized(PanelLayout.LAYERS)) {
                            if (export != null) {
                                Column(Modifier.width(LAYERS_WIDTH).heightIn(max = layersRoom)) {
                                    Box(
                                        header.fillMaxWidth().height(18.dp).background(EtcColors.Panel2, RoundedCornerShape(topStart = 12.dp, topEnd = 12.dp)),
                                        contentAlignment = Alignment.Center,
                                    ) { Icon(Icons.Outlined.DragHandle, "Hold to move Export Settings", tint = EtcColors.Soft, modifier = Modifier.size(16.dp)) }
                                    ExportSlot(export, state)
                                }
                            } else {
                                LayersSlot(state, layout, layersView, Modifier.heightIn(max = layersRoom), header)
                            }
                        }
                    }
                    MovablePanel(PanelLayout.BOARD, layout) { header ->
                        ReferenceBoardPanel(state.board, state.boardRevision, state.boardSelected, layout.boardOpen, layout::toggleBoard, board, sized(PanelLayout.BOARD), header, boardView)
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
                    size = sizeOf(state.activeTool),
                    onSize = { state.show(setSize(state.engine, state.activeTool, it)) },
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
                val besideDial = DIAL_CENTRE_X + DIAL_DIAMETER / 2 + 16.dp + dx
                // The dial's centre sits on the workspace's bottom edge near its left, as in the mockup (its right for the left hand).
                RotaryDial(
                    names = state.tools.map { it.name },
                    active = state.activeIndex,
                    onChoose = { state.chooseTool(it) },
                    onActiveTap = { state.settingsOpen = !state.settingsOpen },
                    // Its full size even when the workspace is smaller.
                    modifier = at(DIAL_CENTRE_X - DIAL_DIAMETER / 2 + dx, DIAL_DIAMETER / 2 + dy).wrapContentSize(corner, unbounded = true),
                    mirrored = left,
                )
                // The inner disc: the size slider, the readout and the colour control.
                ToolSizeSlider(state, at(52.dp + dx, (-18).dp + dy))
                Box(at(120.dp + dx, (-30).dp + dy).size(1.dp, 132.dp).background(EtcColors.Line))
                readout(at(134.dp + dx, (-84).dp + dy))
                Box(at(134.dp + dx, (-20).dp + dy).size(60.dp), contentAlignment = Alignment.Center) {
                    colors(Modifier.requiredSize(76.dp).scale(60f / 76f))
                }
                DialGrip(layout, workspaceOrigin, workspaceSize, at((PanelLayout.GRIP_X_DP - 22).dp + dx, (22 - PanelLayout.GRIP_FROM_BOTTOM_DP).dp + dy))
                val density = LocalDensity.current
                val span = with(density) { workspaceSize.width.toDp() }
                // The stepper stands above a panel docked in the far corner that it would lie on.
                val farPanel = if (layout.focus) null else listOf(PanelLayout.TEXTURES, PanelLayout.LAYERS, PanelLayout.BOARD).firstOrNull { layout.places[it]?.dock == if (left) "bottomStart" else "bottomEnd" }
                val far = with(density) { (farPanel?.let { sizes[it] } ?: IntSize.Zero).toSize().toDpSize() }
                val stepX = DIAL_CENTRE_X + DIAL_DIAMETER / 2 + 8.dp + dx
                val stepUp = if (farPanel != null && stepX + STEPPER_WIDTH > span - far.width - PANEL_GAP) far.height + PANEL_GAP else 0.dp
                DialStepper({ state.stepTool(-1) }, { state.stepTool(1) }, at(stepX, (-12).dp + dy - stepUp))
                // Without room beside the dial, the settings go to the workspace's near side and the colour workspace to its far side.
                var settingsWidth by remember { mutableStateOf(340.dp) }
                val settingsX = besideDial + if (state.colorWorkspaceOpen) 336.dp else 0.dp
                val crowded = state.settingsOpen && settingsX + settingsWidth + PANEL_GAP > span
                if (state.colorWorkspaceOpen) workspace(Modifier.nearDial(left, if (crowded) span else 16.dp + dx, (-420).dp + dy, if (crowded) span else besideDial))
                if (state.settingsOpen) settings(Modifier.nearDial(left, if (crowded) PANEL_GAP else settingsX, (if (crowded) -420 else -72).dp + dy).onSizeChanged { settingsWidth = with(density) { it.width.toDp() } })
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
                // On its own ground, so that it shows on light artwork, and beside a panel docked in the same corner.
                val inCorner = when (beside) {
                    Alignment.BottomStart -> "bottomStart"
                    Alignment.BottomEnd -> "bottomEnd"
                    Alignment.TopStart -> "topStart"
                    else -> "topEnd"
                }
                val density = LocalDensity.current
                val into = if (inCorner.endsWith("End")) -1 else 1
                val corners = if (layout.focus) null else listOf(PanelLayout.TEXTURES, PanelLayout.LAYERS, PanelLayout.BOARD).firstOrNull { layout.places[it]?.dock == inCorner }
                val past = corners?.let { with(density) { (sizes[it] ?: IntSize.Zero).width.toDp() } + PANEL_GAP } ?: 0.dp
                // The settings and the colour workspace, open together, stand side by side.
                var settingsWidth by remember { mutableStateOf(0) }
                var colorsWidth by remember { mutableStateOf(0) }
                val pastColors = if (!flat && state.colorWorkspaceOpen) with(density) { colorsWidth.toDp() } + PANEL_GAP else 0.dp
                val pastSettings = if (state.settingsOpen) with(density) { settingsWidth.toDp() } + PANEL_GAP else 224.dp
                readout(
                    Modifier.align(beside).offset(inward.x + side + past * into, inward.y + (16 * along).dp)
                        .background(EtcColors.Panel, RoundedCornerShape(12.dp)).border(1.dp, EtcColors.Line, RoundedCornerShape(12.dp)).padding(horizontal = 12.dp, vertical = 6.dp),
                )
                // As tall as the workspace has room for beyond the toolbar and the readout.
                val room = with(LocalDensity.current) { workspaceSize.height.toDp() } - (if (flat) TOOLBAR_REACH else 0.dp) - PANEL_GAP
                if (state.settingsOpen) settings(Modifier.align(beside).offset(inward.x + side + pastColors * into, inward.y + (92 * along).dp).heightIn(max = (room - 92.dp).coerceAtLeast(120.dp)).onSizeChanged { settingsWidth = it.width })
                if (state.colorWorkspaceOpen) workspace(Modifier.align(above).offset(inward.x + if (flat) (past + 16.dp + pastSettings) * away else 0.dp, inward.y + if (flat) 0.dp else 16.dp).heightIn(max = (room - if (flat) 16.dp else 108.dp).coerceAtLeast(120.dp)).onSizeChanged { colorsWidth = it.width })
            }
            if (state.debugOn) {
                DebugReadout(state, Modifier.align(Alignment.TopCenter).padding(top = 12.dp))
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
            Column(Modifier.align(Alignment.BottomCenter).padding(bottom = if (layout.toolbarDock == "bottom") 24.dp + TOOLBAR_REACH else 72.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(8.dp)) {
                state.error?.let { text ->
                    Row(
                        Modifier.widthIn(max = 520.dp).background(EtcColors.Panel2, RoundedCornerShape(10.dp)).border(1.dp, EtcColors.Gold2, RoundedCornerShape(10.dp))
                            .padding(start = 14.dp, end = 6.dp, top = 4.dp, bottom = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(text, color = EtcColors.Text, fontSize = 13.sp, modifier = Modifier.weight(1f, fill = false))
                        Icon(Icons.Outlined.Close, "Dismiss", tint = EtcColors.Muted, modifier = Modifier.padding(start = 4.dp).size(44.dp).clickable { state.error = null }.padding(12.dp))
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
    } }
}

/*
 * The parts below read the state that changes most (the document's and the tools' revisions, the
 * camera, the tool's size) themselves, so that a change of it doesn't compose the whole editor again.
 */

/** The top bar with its menu; [openPaper] shows the Document paper dialog with the document's paper. */
@Composable
private fun EditorTopBar(state: EditorState, requests: EditorRequests, layout: PanelLayout, openPaper: (String, CustomPaper?) -> Unit) {
    val mirrored by remember(state) { derivedStateOf { state.camera.flipped } }
    val (undo, redo) = remember(state.revision, state.toolRevision, state.strokeRevision) { state.steps() }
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
                    answer.okObject?.let { setup ->
                        val paper = setup.optString("paper", "blank")
                        openPaper(paper, CustomPaper.fromJson(setup.optJSONObject("customPaper"), paper))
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
        onUndo = { state.undo() }.takeIf { undo },
        onRedo = { state.redo() }.takeIf { redo },
        onGreyscale = { state.greyscale = !state.greyscale },
        greyscale = state.greyscale,
        onMirror = { state.mirror() },
        mirrored = mirrored,
    )
}

/** The Layers panel on the document's stack, read again when the document or the selection may have changed. */
@Composable
private fun LayersSlot(state: EditorState, layout: PanelLayout, view: LayersViewState, modifier: Modifier, header: Modifier) {
    val text = remember(state.revision, state.toolRevision) { state.engine.layers() }
    val stack = remember(text) { JSONObject(text).optJSONObject("ok") ?: JSONObject() }
    val rows = remember(stack) { stack.optJSONArray("rows") ?: JSONArray() }
    val masks = MaskContext(stack.optInt("selected"), if (stack.isNull("editingMask")) null else stack.optLong("editingMask"))
    val actions = remember(state, layout) { layersActions(state, layout) }
    if (layout.layersOpen) {
        // The rows that show, whose thumbnails are made: not those in a collapsed folder.
        val shown = remember(rows, view.folders.toMap()) { rowIds(rows) { view.folders[it] ?: true } }
        val all = remember(rows) { rowIds(rows) { true }.toSet() }
        LaunchedEffect(state.revision, shown, all) { state.refreshThumbnails(all, shown) }
    }
    LayersPanel(rows, masks, layout.layersOpen, layout::toggleLayers, actions, view, modifier, header)
}

/** The ids of [rows] and of the rows in the folders that are [open], in order. */
private fun rowIds(rows: JSONArray, open: (Long) -> Boolean): List<Long> = (0 until rows.length()).mapNotNull { rows.optJSONObject(it) }.flatMap { row ->
    val id = row.optLong("id")
    val inside = row.optJSONArray("children")?.takeIf { open(id) }?.let { rowIds(it, open) }
    listOf(id) + inside.orEmpty()
}

/** Export Settings on the document's slices, read again when the document or what is selected may have changed. */
@Composable
private fun ExportSlot(export: ExportTool, state: EditorState) {
    // Both only go up, so their sum changes when either does.
    ExportToolSettingsPanel(export, state.engine, state.revision + state.toolRevision) { state.show(it); state.touched() }
}

/** The dial's size slider for the active tool. */
@Composable
private fun ToolSizeSlider(state: EditorState, modifier: Modifier) {
    DialSizeSlider(sizeOf(state.activeTool)?.first, { state.show(setSize(state.engine, state.activeTool, it)) }, modifier)
}

/** Debug mode's readout. */
@Composable
private fun DebugReadout(state: EditorState, modifier: Modifier) {
    DebugOverlay(state.penReading, state.activeTool.name, state.camera.zoom, state.renderMs, modifier)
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

/** The space around a docked panel, as [MovablePanel] leaves it. */
private val PANEL_GAP = 14.dp

/** How wide the dial's two stepping buttons are. */
private val STEPPER_WIDTH = 92.dp

/** How tall Layers can be at least. */
private val LAYERS_LEAST = 240.dp

/**
 * Places a window with its lower corner [x] in from the dial's side of the workspace (the right one
 * when [left]-handed) and [y] from the bottom, moved as far as it needs to stay wholly in the
 * workspace. A window too tall to fit above [y] goes to [beside] in from that side instead.
 */
private fun Modifier.nearDial(left: Boolean, x: Dp, y: Dp, beside: Dp = x): Modifier = layout { m, c ->
    val gap = PANEL_GAP.roundToPx()
    val p = m.measure(Constraints(maxWidth = (c.maxWidth - 2 * gap).coerceAtLeast(0), maxHeight = (c.maxHeight - 2 * gap).coerceAtLeast(0)))
    val bottom = c.maxHeight + y.roundToPx()
    val inward = (if (bottom - p.height < gap) beside else x).roundToPx()
    layout(c.maxWidth, c.maxHeight) {
        p.place(
            (if (left) c.maxWidth - inward - p.width else inward).coerceIn(gap, (c.maxWidth - gap - p.width).coerceAtLeast(gap)),
            (bottom - p.height).coerceIn(gap, (c.maxHeight - gap - p.height).coerceAtLeast(gap)),
        )
    }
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
// - EditorTopBar(state, requests, layout, openPaper), LayersSlot(state, layout, view, modifier, header), ExportSlot(export, state), ToolSizeSlider(state, modifier), DebugReadout(state, modifier): the parts that follow the document, the tools or the camera, each composed again on its own.
// - rowIds(rows, open): the rows' ids, those in open folders included.
// - layersActions(state, layout): the Layers panel's engine commands (Texture opens the Texture library).
// - findCurrent(rows): the current row.
// - fields: leaves the number field being typed in when something else is touched (FieldFocus). sizes, sized(key): the panels' sizes; past: how far the docked dial's readout stands in beside the panel in its corner; pastColors, pastSettings: the settings and the colour workspace side by side.
// - layersRoom, boardSize, boardView: how tall Layers may be above the Reference board, the board's size, and its view's height. LAYERS_LEAST: Layers' least height, 240 dp. PANEL_GAP: the space around a docked panel, 14 dp.
// - span, crowded, settingsWidth: the workspace's width; whether the settings have no room beside the undocked dial; how wide they are. farPanel, stepX, stepUp, STEPPER_WIDTH: the dial's stepping buttons, kept off a panel docked in the far corner.
// - nearDial(left, x, y, beside): places a window near the rotary dial, kept wholly in the workspace.
// - DIAL_CENTRE_X: the rotary dial's centre from the left edge (the right one for the left hand), 35 dp (on the bottom edge).
