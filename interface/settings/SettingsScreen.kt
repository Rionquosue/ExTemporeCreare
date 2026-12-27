package com.extemporecreare.app.ui.settings

import androidx.compose.foundation.layout.heightIn
import android.text.format.Formatter
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.outlined.Dashboard
import androidx.compose.material.icons.outlined.Draw
import androidx.compose.material.icons.outlined.FolderOpen
import androidx.compose.material.icons.outlined.Info
import androidx.compose.material.icons.outlined.Speed
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.extemporecreare.app.components.settings.AppSettings
import com.extemporecreare.app.components.settings.CanvasQuality
import com.extemporecreare.app.components.settings.EraserEnd
import com.extemporecreare.app.components.settings.FingerUse
import com.extemporecreare.app.components.settings.InterfaceSize
import com.extemporecreare.app.components.settings.PenButton
import com.extemporecreare.app.components.settings.TwistTurn
import com.extemporecreare.app.components.settings.WorkspaceColour
import com.extemporecreare.app.components.storage.DeviceMemory
import com.extemporecreare.app.components.engine.EngineBridge
import com.extemporecreare.app.components.storage.TempFiles
import com.extemporecreare.app.ui.editor.EditorState
import com.extemporecreare.app.ui.theme.EtcColors
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.util.Locale

/** The page's groups. */
enum class SettingsGroup(val label: String, val icon: ImageVector) {
    PEN("Pen & touch", Icons.Outlined.Draw),
    INTERFACE("Interface", Icons.Outlined.Dashboard),
    FILES("Files & recovery", Icons.Outlined.FolderOpen),
    PERFORMANCE("Performance", Icons.Outlined.Speed),
    ABOUT("About", Icons.Outlined.Info),
}

/** What the page shows: the group, how far it is scrolled, and, under About, the licences or one's text. */
class SettingsView {
    var group by mutableStateOf(SettingsGroup.PEN)
    var licences by mutableStateOf(false)
    var licence by mutableStateOf<Licence?>(null)
    var scroll by mutableStateOf(ScrollState(0))

    /** Show [next] from its top. */
    fun show(next: SettingsGroup, licences: Boolean = false, licence: Licence? = null) {
        group = next
        this.licences = licences
        this.licence = licence
        scroll = ScrollState(0)
    }

    /** One step back within the page → false when there is none. */
    fun back(): Boolean {
        if (licence != null) show(group, licences = true) else if (licences) show(group) else return false
        return true
    }
}

/** What the page asks of the activity: the folder pickers, and the interface laid out again at its new size. */
class SettingsActions(val chooseSaveFolder: () -> Unit, val chooseExportFolder: () -> Unit, val resized: () -> Unit)

/**
 * The Settings page: the app's global settings, full screen, its groups down the left (across the
 * top on a narrow screen) and the chosen group's settings beside them. Every change applies at once
 * and is kept. Back returns to the splash.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SettingsScreen(state: EditorState, view: SettingsView, actions: SettingsActions) {
    val leave = { if (!view.back()) state.closeSettings() }
    BackHandler(onBack = leave)
    BoxWithConstraints(Modifier.fillMaxSize().background(EtcColors.Bg)) {
        if (maxWidth >= 720.dp) {
            Row(Modifier.fillMaxSize()) {
                Column(Modifier.width(264.dp).fillMaxHeight().background(EtcColors.Shell).padding(16.dp), verticalArrangement = Arrangement.spacedBy(20.dp)) {
                    Header(leave)
                    Column(Modifier.selectableGroup(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        for (group in SettingsGroup.entries) GroupTab(group, group == view.group, Modifier.fillMaxWidth()) { view.show(group) }
                    }
                }
                Box(Modifier.width(1.dp).fillMaxHeight().background(EtcColors.Line))
                Page(state, view, actions, Modifier.padding(horizontal = 40.dp, vertical = 24.dp))
            }
        } else {
            Column(Modifier.fillMaxSize()) {
                Column(Modifier.fillMaxWidth().background(EtcColors.Shell).padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Header(leave)
                    FlowRow(Modifier.selectableGroup(), horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        for (group in SettingsGroup.entries) GroupTab(group, group == view.group) { view.show(group) }
                    }
                }
                Page(state, view, actions, Modifier.padding(16.dp))
            }
        }
    }
}

/** The back button and the page's title. */
@Composable
private fun Header(onBack: () -> Unit) {
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        val shape = RoundedCornerShape(14.dp)
        Box(
            Modifier.size(48.dp).background(EtcColors.Panel2, shape).border(1.dp, EtcColors.Line, shape).clickable(role = Role.Button, onClick = onBack).semantics { contentDescription = "Back" },
            contentAlignment = Alignment.Center,
        ) { Icon(Icons.AutoMirrored.Outlined.ArrowBack, null, tint = EtcColors.Text, modifier = Modifier.size(24.dp)) }
        Text("Settings", color = EtcColors.Text, fontSize = 22.sp, modifier = Modifier.semantics { heading() })
    }
}

/** A group in the list, gold-edged when it is the one shown. */
@Composable
private fun GroupTab(group: SettingsGroup, on: Boolean, modifier: Modifier = Modifier, onClick: () -> Unit) {
    val shape = RoundedCornerShape(12.dp)
    val tint = if (on) EtcColors.Gold else EtcColors.Text
    Row(
        modifier.heightIn(min = 48.dp).background(if (on) EtcColors.Panel2 else EtcColors.Shell, shape).border(1.dp, if (on) EtcColors.Gold else EtcColors.Shell, shape)
            .selectable(on, role = Role.Tab, onClick = onClick).padding(horizontal = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Icon(group.icon, null, tint = tint, modifier = Modifier.size(22.dp))
        Text(group.label, color = tint, fontSize = 15.sp)
    }
}

/** The shown group's settings, scrolling when they don't fit. */
@Composable
private fun Page(state: EditorState, view: SettingsView, actions: SettingsActions, modifier: Modifier) {
    Box(Modifier.fillMaxSize().verticalScroll(view.scroll).then(modifier)) {
        Column(Modifier.widthIn(max = 720.dp).fillMaxWidth()) {
            val title = view.licence?.covers ?: if (view.licences) "Licences" else view.group.label
            Text(title, color = EtcColors.Text, fontSize = 22.sp, modifier = Modifier.padding(top = 10.dp, bottom = 10.dp).semantics { heading() })
            val licence = view.licence
            when {
                licence != null -> LicenceText(licence)
                view.licences -> LicenceList { view.show(SettingsGroup.ABOUT, licences = true, licence = it) }
                else -> when (view.group) {
                    SettingsGroup.PEN -> PenSettings(state.settings)
                    SettingsGroup.INTERFACE -> InterfaceSettings(state, actions)
                    SettingsGroup.FILES -> FileSettings(state, actions)
                    SettingsGroup.PERFORMANCE -> PerformanceSettings(state)
                    SettingsGroup.ABOUT -> About(state) { view.show(SettingsGroup.ABOUT, licences = true) }
                }
            }
        }
    }
}

/** Pen & touch. */
@Composable
private fun PenSettings(s: AppSettings) {
    PageChoice("One finger", FingerUse.entries.map { it to it.label }, s.fingerUse, "Two fingers always move and zoom the canvas.") { s.fingerUse = it }
    PageLine()
    PressureCurveSetting(s.pressureCurve) { s.pressureCurve = it }
    PageLine()
    PageChoice("Pen button", PenButton.entries.map { it to it.label }, s.penButton, "While the button is held.") { s.penButton = it }
    PageLine()
    PageChoice("Pen's eraser end", EraserEnd.entries.map { it to it.label }, s.eraserEnd) { s.eraserEnd = it }
    PageLine()
    PageSwitch("Tap to undo and redo", s.tapUndo, "Two fingers undo, three fingers redo.") { s.tapUndo = it }
    PageLine()
    PageChoice("Rotate the canvas by twisting", TwistTurn.entries.map { it to it.label }, s.twistTurn) { s.twistTurn = it }
}

/** Interface. */
@Composable
private fun InterfaceSettings(state: EditorState, actions: SettingsActions) {
    val s = state.settings
    PageChoice("Hand you draw with", listOf(false to "Right", true to "Left"), state.layout.leftHanded, "Left mirrors the dial and the panels.") { state.layout.chooseHand(it) }
    PageLine()
    PageChoice("Interface size", InterfaceSize.entries.map { it to it.label }, s.interfaceSize) {
        if (it != s.interfaceSize) {
            s.interfaceSize = it
            actions.resized()
        }
    }
    PageLine()
    PageChoice("Workspace colour", WorkspaceColour.entries.map { it to it.label }, s.workspaceColour, "Around the artwork.", swatch = { Color(it.argb) }) { s.workspaceColour = it }
    PageLine()
    PageSwitch("Keep the screen on", s.keepScreenOn, "While a document is open.") { s.keepScreenOn = it }
    PageLine()
    var reset by remember { mutableStateOf(false) }
    PageAction("Panel layout", if (reset) "Back to the default places." else "Puts the dial and panels back in their default places.") {
        PageButton("Reset") {
            state.layout.reset()
            reset = true
        }
    }
}

/** Files & recovery. */
@Composable
private fun FileSettings(state: EditorState, actions: SettingsActions) {
    val s = state.settings
    PageChoice("Recovery copy", AppSettings.RECOVERY_MINUTES.map { it to if (it == 1) "Every minute" else "Every $it minutes" }, s.recoveryMinutes, "Keeps unsaved work if the app is interrupted.") { s.recoveryMinutes = it }
    PageLine()
    FolderSetting(state, "Default save folder", s.saveFolder, "Not set: Save as opens where the system chooses.", actions.chooseSaveFolder) { s.saveFolder = null }
    PageLine()
    FolderSetting(state, "Default export folder", s.exportFolder, "Not set: Export asks for a folder each time.", actions.chooseExportFolder) { s.exportFolder = null }
    PageLine()
    val recent = remember(state.recentsRevision) { state.recents.list().size }
    PageAction("Recent files", if (recent == 0) "None listed." else "$recent listed. Clearing the list leaves the files themselves.") {
        PageButton("Clear", enabled = recent > 0) { state.clearRecents() }
    }
}

/** A default folder: its name, or [unset]; Choose, and Remove when one is set. */
@Composable
private fun FolderSetting(state: EditorState, title: String, folder: String?, unset: String, onChoose: () -> Unit, onRemove: () -> Unit) {
    val note by produceState(if (folder == null) unset else "", folder) {
        value = if (folder == null) unset else withContext(Dispatchers.IO) { state.folders.name(folder) } ?: "This folder can't be reached any more."
    }
    PageAction(title, note) {
        if (folder != null) PageButton("Remove", onClick = onRemove)
        PageButton("Choose…", onClick = onChoose)
    }
}

/** Performance. */
@Composable
private fun PerformanceSettings(state: EditorState) {
    val s = state.settings
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    PageChoice("Canvas quality", CanvasQuality.entries.map { it to it.label }, s.canvasQuality, "How finely the artwork is shown on screen. Files and exports are always full quality.") { s.canvasQuality = it }
    PageLine()
    PageSwitch(
        "Hybrid CPU/GPU ink (experimental)", s.hybridInk,
        "Use the GPU for wet ink transfers between tiles. Uses the CPU if GPU compute is unavailable.",
    ) {
        s.hybridInk = it
        EngineBridge.setHybridInk(it)
    }
    PageLine()
    val total = remember { DeviceMemory.total(context) }
    PageSlider(
        "Undo memory", s.undoShare, AppSettings.UNDO_SHARES, AppSettings.UNDO_SHARE,
        note = "The most memory undo steps may use. Older steps go first. This device has ${memory(total)}.",
        text = { memory(total / 100 * it) },
    ) {
        s.undoShare = it
        state.limitUndo()
    }
    PageLine()
    var cleared by remember { mutableIntStateOf(0) }
    val used by produceState<Long?>(null, cleared) { value = withContext(Dispatchers.IO) { TempFiles.size(context) } }
    PageAction("Temporary files", used?.let { "${Formatter.formatShortFileSize(context, it)} used." } ?: "Measuring…") {
        PageButton("Clear", enabled = (used ?: 0L) > 0L) {
            scope.launch {
                withContext(Dispatchers.IO) { TempFiles.clear(context) }
                cleared++
            }
        }
    }
}

/** [bytes] of memory in words. */
private fun memory(bytes: Long): String {
    val mb = bytes shr 20
    return if (mb >= 1024) String.format(Locale.ROOT, "%.1f GB", mb / 1024.0) else "$mb MB"
}

/** About. */
@Composable
private fun About(state: EditorState, onLicences: () -> Unit) {
    val context = LocalContext.current
    val version = remember { runCatching { context.packageManager.getPackageInfo(context.packageName, 0).versionName }.getOrNull() ?: "unknown" }
    PageAction("Ex-Tempore Creare", "Version $version") {}
    PageLine()
    PageAction("Licences", "The app's licence and those of what it is built with.") { PageButton("Show", onClick = onLicences) }
    PageLine()
    PageSwitch("Debug readout", state.settings.debugReadout, "Shows pen readings and render times over the canvas.") { state.showDebug(it) }
}

// GLOSSARY
// - SettingsGroup: the page's groups with their icons. SettingsView: the group, licence and scroll shown; show(next, licences, licence), back().
// - SettingsActions: what the page asks of the activity (folder pickers, the interface laid out again).
// - SettingsScreen(state, view, actions): the Settings page. Header(onBack), GroupTab(group, on, modifier, onClick), Page(state, view, actions, modifier): its parts.
// - PenSettings(s), InterfaceSettings(state, actions), FileSettings(state, actions), PerformanceSettings(state), About(state, onLicences): the groups.
// - FolderSetting(state, title, folder, unset, onChoose, onRemove): a default folder. memory(bytes): an amount of memory in words.
