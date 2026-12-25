package com.extemporecreare.app.ui.document

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.extemporecreare.app.components.documents.ColourSpace
import com.extemporecreare.app.components.documents.DocumentSettings
import com.extemporecreare.app.components.engine.EngineBridge
import com.extemporecreare.app.ui.settings.PageButton
import com.extemporecreare.app.ui.theme.EtcColors
import com.extemporecreare.app.ui.theme.EtcScheme
import com.extemporecreare.app.ui.tools.SettingNote
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import kotlin.math.roundToLong

/** The units a size can be typed in. */
private val UNITS = listOf("px", "in", "cm", "mm")

/**
 * New Document (`uistandards.md` §5.3): the name, then two tabs. **Normal** has a preset, the size
 * with its unit, the resolution, colour space and background; **Infinite** has no size, so only the
 * last three. Create or Cancel stay in view while the settings scroll on small screens and above the
 * keyboard.
 */
@Composable
fun NewDocumentDialog(initial: DocumentSettings, engine: EngineBridge, onCreate: (DocumentSettings) -> Unit, onCancel: () -> Unit) {
    var s by remember { mutableStateOf(initial) }
    // The Infinite tab keeps the Normal one's height, so the tabs stay where they are.
    var tallest by remember { mutableIntStateOf(0) }
    val change = { it: DocumentSettings -> s = it }
    val cancel by rememberUpdatedState(onCancel)
    // The window fills the screen, so that it knows what the keyboard covers; a tap beside the panel cancels.
    Dialog(onCancel, DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false)) {
        MaterialTheme(EtcScheme) {
            Box(Modifier.fillMaxSize().pointerInput(Unit) { detectTapGestures { cancel() } }.safeDrawingPadding().padding(8.dp), contentAlignment = Alignment.Center) { Column(
                Modifier
                    .pointerInput(Unit) { detectTapGestures {} }
                    .widthIn(max = 520.dp)
                    .background(EtcColors.Shell, RoundedCornerShape(16.dp))
                    .border(1.dp, EtcColors.Line, RoundedCornerShape(16.dp))
                    .padding(18.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Text("New Document", color = EtcColors.Text, fontSize = 18.sp)
                OutlinedTextField(s.name, { s = s.copy(name = it) }, label = { Text("Name") }, singleLine = true, isError = s.name.isBlank(), modifier = Modifier.fillMaxWidth())
                Row(Modifier.fillMaxWidth().selectableGroup()) {
                    Tab("Normal", !s.infinite, Modifier.weight(1f)) { s = s.copy(infinite = false) }
                    Tab("Infinite", s.infinite, Modifier.weight(1f)) { s = s.copy(infinite = true) }
                }
                Box(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState())) {
                    Column(
                        Modifier.heightIn(min = with(LocalDensity.current) { (if (s.infinite) tallest else 0).toDp() })
                            .onSizeChanged { if (!s.infinite) tallest = it.height },
                        verticalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        if (!s.infinite) SizeFields(s, change)
                        NumberField("PPI / DPI", s.ppi, s.ppi !in 1.0..DocumentSettings.MAX_PPI, Modifier.fillMaxWidth()) { s = s.copy(ppi = it) }
                        PickField("Colour space", ColourSpace.of(s).label, ColourSpace.ALL.map { it to it.label }, Modifier.fillMaxWidth()) {
                            s = s.copy(colorMode = it.mode, profile = it.profile)
                        }
                        BackgroundFields(s, engine, change)
                    }
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    BigButton("Cancel", false, true, Modifier.weight(1f), onCancel)
                    BigButton("Create", true, s.valid, Modifier.weight(1f)) { onCreate(s) }
                }
            } }
        }
    }
}

/** A tab, underlined in gold when [on]. */
@Composable
private fun Tab(text: String, on: Boolean, modifier: Modifier, onClick: () -> Unit) {
    Column(modifier.selectable(on, role = Role.Tab, onClick = onClick), horizontalAlignment = Alignment.CenterHorizontally) {
        Box(Modifier.height(46.dp), contentAlignment = Alignment.Center) { Text(text, color = if (on) EtcColors.Gold else EtcColors.Muted, fontSize = 16.sp) }
        Box(Modifier.fillMaxWidth().height(2.dp).background(if (on) EtcColors.Gold else EtcColors.Line))
    }
}

/** A Normal document's preset, width and height; the unit is the same for both. */
@Composable
private fun SizeFields(s: DocumentSettings, change: (DocumentSettings) -> Unit) {
    val preset = DOCUMENT_PRESETS.firstOrNull { (_, apply) -> apply(s) == s }?.first ?: "Custom"
    PickField("Preset", preset, DOCUMENT_PRESETS.map { (label, apply) -> apply to label }, Modifier.fillMaxWidth()) { change(it(s)) }
    val (w, h) = s.pixels
    val fits = { px: Double -> px in 1.0..DocumentSettings.MAX_SIDE }
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        NumberField("Width", s.width, !fits(w), Modifier.weight(1f), s.units, UNITS, { change(convertUnits(s, it)) }) { change(s.copy(width = it)) }
        NumberField("Height", s.height, !fits(h), Modifier.weight(1f), s.units, UNITS, { change(convertUnits(s, it)) }) { change(s.copy(height = it)) }
        // Level with the fields' boxes, which sit under their labels.
        Box(Modifier.padding(top = 8.dp)) { PageButton("Swap") { change(s.copy(width = s.height, height = s.width)) } }
    }
    when {
        w > DocumentSettings.MAX_SIDE || h > DocumentSettings.MAX_SIDE ->
            SettingNote("Too large: the most a side can be is ${DocumentSettings.MAX_SIDE.roundToLong()} px.", EtcColors.Gold2)
        s.units != "px" -> SettingNote("${w.roundToLong()} × ${h.roundToLong()} px")
    }
}

/** The background: the paper type (Blank: none) and its colour. */
@Composable
private fun BackgroundFields(s: DocumentSettings, engine: EngineBridge, change: (DocumentSettings) -> Unit) {
    val own by produceState<String?>(null, s.paper) {
        value = null
        if (s.paper != "blank") {
            value = withContext(Dispatchers.Default) {
                runCatching { JSONObject(engine.execute("document.paperColor", JSONObject().put("paper", s.paper).toString())).optString("ok") }.getOrNull()?.takeIf { it.startsWith("#") }
            }
        }
    }
    Text("Background", color = EtcColors.Text, fontSize = 16.sp)
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Box(Modifier.weight(1f)) {
            PaperPicker(s.paper, s.customPaper, engine, { name, open -> PickFace("Paper", name, Modifier.fillMaxWidth(), onClick = open) }) { paper, custom ->
                change(s.copy(paper = paper, customPaper = custom))
            }
        }
        ColourField(s.paperColor, if (s.paper == "blank") "Transparent" else "Paper's own", own, Modifier.weight(1f)) { change(s.copy(paperColor = it)) }
    }
}

/** A window's closing button (Cancel, Create, Save), gold when [primary]. */
@Composable
fun BigButton(text: String, primary: Boolean, enabled: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val shape = RoundedCornerShape(10.dp)
    val gold = primary && enabled
    Box(
        modifier.height(56.dp).background(if (gold) EtcColors.Gold else EtcColors.Panel2, shape).border(1.dp, if (gold) EtcColors.Gold else EtcColors.Line, shape)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) { Text(text, color = if (gold) EtcColors.Bg else if (enabled) EtcColors.Text else EtcColors.Soft, fontSize = 16.sp) }
}

/** [s] in units [u], its width and height converted so the size stays the same. */
private fun convertUnits(s: DocumentSettings, u: String): DocumentSettings {
    if (s.ppi <= 0) return s.copy(units = u)
    val (w, h) = s.pixels
    val back = { px: Double -> when (u) { "in" -> px / s.ppi; "cm" -> px / s.ppi * 2.54; "mm" -> px / s.ppi * 25.4; else -> px } }
    return s.copy(units = u, width = back(w), height = back(h))
}

// GLOSSARY
// - NewDocumentDialog(initial, engine, onCreate, onCancel): the New Document window. UNITS: px, in, cm, mm.
// - Tab(text, on, modifier, onClick): the Normal and Infinite tabs. BigButton(text, primary, enabled, modifier, onClick): a window's closing button.
// - SizeFields(s, change): preset, width, height and unit. BackgroundFields(s, engine, change): paper type and its colour.
// - convertUnits(s, u): settings in other units, the same size.
